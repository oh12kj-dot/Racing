#include "SimWorker.h"
#include "CourseLook.h"
#include "BrakeLockSmoke.h"
#include "RaceSpectator.h"
#include "SimCoords.h"

#include "HAL/PlatformTime.h"
#include "HAL/PlatformProcess.h"
#include "HAL/RunnableThread.h"

FSimWorker::FSimWorker(FSimRaceInputs InInputs, FSimRecording& InRecording)
	: Inputs(MoveTemp(InInputs))
	, Recording(InRecording)
	, FieldFinish(Inputs.Setup.total_laps, Inputs.bFromSetup)
{
}

FSimWorker::~FSimWorker()
{
	StopAndJoin();
}

bool FSimWorker::Start()
{
	Thread = FRunnableThread::Create(this, TEXT("SimWorker"), 0, TPri_Normal);
	return Thread != nullptr;
}

void FSimWorker::StopAndJoin()
{
	if (Thread)
	{
		Stop();
		Thread->WaitForCompletion();
		delete Thread;
		Thread = nullptr;
	}
}

void FSimWorker::SetPlayerInput(const SimPlayerInput& Input)
{
	FScopeLock Lock(&PlayerLock);
	PlayerInput = Input;
}

FString FSimWorker::GetError() const
{
	return Error;
}

void FSimWorker::SetError(const FString& What, int32 Code)
{
	// sim_last_error is thread-local: read it here, on the thread that made the failing call.
	const char* Raw = sim_last_error();
	Error = FString::Printf(TEXT("%s code=%d last_error=%s"), *What, Code, Raw ? UTF8_TO_TCHAR(Raw) : TEXT(""));
	bFailed.store(true, std::memory_order_release);
}

bool FSimWorker::PreparePenaltyFrame(SimRace* Race,RacePenalty::Readback& Penalty)
{
    while (!bStopRequested.load(std::memory_order_acquire))
    {
        RacePenalty::Reservation Bound{};
        const auto Result=Penalty.Prepare(Race,Bound);
        if (Result==RacePenalty::Readback::Result::Invalid)
        {
            SetError(TEXT("penalty pre-step evidence invalid"),SIM_ERR_INCIDENT);
            return false;
        }
        if (Result==RacePenalty::Readback::Result::Ready)
        {
            if (Recording.ReservePenaltyFrame(Bound))
            {
                bPenaltyCapacityPending.store(false,std::memory_order_release);
                return true;
            }
            Penalty.Cancel();
            if (Recording.PenaltyRecordingFailed())
            {
                SetError(TEXT("penalty recording invalid"),SIM_ERR_INCIDENT);
                return false;
            }
        }
        // Do not advance/drop records under allocation pressure. Old frames remain available.
        bPenaltyCapacityPending.store(true,std::memory_order_release);
        FPlatformProcess::SleepNoStats(1.f);
    }
    return false;
}

bool FSimWorker::RecordFrame(SimRace* Race,RacePenalty::Readback* Penalty)
{
	FSimFrame* F = Recording.BeginAppend();
	if (!F)
	{
		if(Penalty) SetError(TEXT("reserved penalty frame unavailable"), SIM_ERR_INCIDENT);
        return false; // legacy recording full remains a normal end
	}
	SimRaceClock Clock{};
	int32 Rc = sim_race_clock(Race, &Clock);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_clock"), Rc); return false; }
	F->SimTick = Clock.sim_tick;
	F->GreenTick = Clock.green_tick;

	uint32 Written = 0;
	Rc = sim_race_body_poses(Race, F->Body, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_body_poses"), Rc); return false; }
	F->CarCount = Written;
	Rc = sim_race_wheel_poses(Race, F->Wheel, SimMaxCars * 4, &Written);
	if (Rc != SIM_OK || Written != F->CarCount * 4) { SetError(TEXT("sim_race_wheel_poses"), Rc); return false; }
	Rc = sim_race_car_status(Race, F->Status, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_car_status"), Rc); return false; }
	Rc = sim_race_pedals(Race, F->Pedals, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_pedals"), Rc); return false; }
    // A missing or invalid display-only steering sample is never interpreted
    // as a real zero, and does not stop or alter the simulation.
    if (Inputs.ReadSteering)
    {
        uint32 SteeringWritten=0;
        F->bSteeringValid=Inputs.ReadSteering(Race,F->Steering,SimMaxCars,&SteeringWritten)==SIM_OK
            && SteeringWritten==F->CarCount;
        for (uint32 C=0; F->bSteeringValid && C<F->CarCount; ++C)
            F->bSteeringValid=FMath::IsFinite(F->Steering[C]) && FMath::Abs(F->Steering[C])<=1.f;
    }

	Rc = sim_race_classification(Race, F->Classification, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_classification"), Rc); return false; }
	F->ClassCount = Written;
	Rc = sim_race_engine_rpm(Race, F->EngineRpm, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_engine_rpm"), Rc); return false; }
	Rc = sim_race_gears(Race, F->Gear, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_gears"), Rc); return false; }
	if (!RecordTyres(Race, *F)) { return false; }
    if (Inputs.bStrategy && (!ReadPasses(Race,F->SimTick) || !RecordStrategy(Race,*F))) { return false; }
	for (uint32 C=0; C<F->CarCount; ++C)
	{
		const bool bRacing=F->SimTick>=F->GreenTick && F->Status[C].run_state==SIM_RUN_RUNNING;
		Afterfire[C].Step(C,F->SimTick,bRacing,F->Status[C].speed_mps,F->EngineRpm[C],
			F->Pedals[C].throttle,F->AfterfireAge[C],F->AfterfirePower[C]);
	}

    RecordGrime(Race,*F);
    RacePenalty::Readback::Batch Batch{};
    if (Penalty && (!Penalty->ReadAfter(Race,Batch)
        || !Recording.RecordPenaltyFrame(*F,Batch.Views,Batch.NumViews,Batch.Penalties,Batch.NumPenalties,Batch.Status,Batch.Official,Batch.NumOfficial)
        || !Penalty->Commit()))
    {
        SetError(TEXT("penalty post-step evidence invalid; recording stopped at last complete frame"),SIM_ERR_INCIDENT);
        return false;
    }
    if (!Recording.Publish())
    {
        SetError(TEXT("penalty publication failed"),SIM_ERR_INCIDENT);
        return false;
    }
    const bool bFieldDone=Inputs.bStopAtFieldFinish && FieldFinish.Add(*F);
    const bool bPassesOk=Inputs.bStrategy || ReadPasses(Race);
    if (bPassesOk && bFieldDone && Penalty && Batch.Status.status==RacePenalty::Final)
        Recording.SealOfficial();
    return bPassesOk && (!bFieldDone || (Penalty && Batch.Status.status!=RacePenalty::Final));
}

/** The four tyres of every car, rounded to what the screen shows; the compound windows once a race. */
bool FSimWorker::RecordTyres(SimRace* Race, FSimFrame& F)
{
	uint32 Written = 0;
	if (Recording.NumPublished() == 0)
	{
		const int32 Rc = sim_race_tyre_windows(Race, Recording.TyreWindow, SimMaxCars, &Written);
		if (Rc != SIM_OK || Written != F.CarCount) { SetError(TEXT("sim_race_tyre_windows"), Rc); return false; }
	}
	SimTyreState Tyres[SimMaxCars * 4];
	const int32 Rc = sim_race_tyres(Race, Tyres, SimMaxCars * 4, &Written);
	if (Rc != SIM_OK || Written != F.CarCount * 4) { SetError(TEXT("sim_race_tyres"), Rc); return false; }
	for (uint32 I = 0; I < Written; ++I)
	{
		const SimTyreState& T = Tyres[I];
		F.TyreTempC[I / 4][I % 4] = FMath::IsFinite(T.temp_c)
			? static_cast<int16>(FMath::Clamp(FMath::RoundToInt(T.temp_c), -100, 1000)) : SimNoTyreTemp;
		F.TyreRemainPct[I / 4][I % 4] = FMath::IsFinite(T.wear)
			? static_cast<uint8>(FMath::Clamp(FMath::RoundToInt(100.0 * (1.0 - T.wear)), 0, 100)) : SimNoTyreRemain;
	}
	return true;
}

bool FSimWorker::RecordStrategy(SimRace* Race,const FSimFrame& F)
{
    FSimStrategyFrame Frame{};
    SimStrategyCarStatus Cars[SimMaxCars]{};
    uint32 Written=0;
    const int32 Rc=Inputs.StrategyApi.Status(Race,Cars,SimMaxCars,&Written);
    auto Fail=[this](){SetError(TEXT("invalid strategy readback; recording stopped at last complete frame"),SIM_ERR_INVALID_ARGUMENT);return false;};
    if(Rc!=SIM_OK||Written!=F.CarCount)return Fail();
    bool bNewWindow=false;
    uint32 Seen=0;
    for(uint32 I=0;I<Written;++I)
    {
        const auto& S=Cars[I];
        if(S.size!=sizeof(S)||S.version!=1||S.tick!=F.SimTick||S.car>=F.CarCount||(Seen&(1u<<S.car))
            ||S.compound_id<1||S.compound_id>8||S.stint_laps>255||S.stops>3||S.pace_mode>2
            ||S.first>30||S.last>30||S.window_state>3||S.extra_stop_possible>1
            ||S.compound_id!=F.Status[S.car].compound_id)return Fail();
        Seen|=1u<<S.car;
        Frame.Cars[S.car]={uint8(S.compound_id),uint8(S.stint_laps),uint8(S.stops),uint8(S.pace_mode),
            uint8(S.first),uint8(S.last),uint8(S.window_state),uint8(S.extra_stop_possible)};
        bNewWindow|=!Recording.HasStrategyTyreWindow(S.compound_id);
    }
    if(bNewWindow)
    {
        SimTyreWindow Windows[SimMaxCars]{};
        if(sim_race_tyre_windows(Race,Windows,SimMaxCars,&Written)!=SIM_OK||Written!=F.CarCount)return Fail();
        for(uint32 I=0;I<Written;++I)
            if(!Recording.SetStrategyTyreWindow(Frame.Cars[I].Compound,Windows[I]))return Fail();
    }
    // The event export is a committed-prefix cursor, not a tick. Read suffix only.
    SimStrategyEvent Events[256];
    do
    {
        if(Inputs.StrategyApi.Events(Race,Recording.StrategyEventCount(),Events,UE_ARRAY_COUNT(Events),&Written)!=SIM_OK
            ||Written>UE_ARRAY_COUNT(Events))return Fail();
        for(uint32 I=0;I<Written;++I)
        {
            const auto& E=Events[I];
            if(E.size!=sizeof(E)||E.version!=1||E.tick>F.SimTick||E.car>=F.CarCount||E.kind<1||E.kind>8
                ||E.compound_id>8||E.stop_count>3||E.reserved!=0||!Recording.RecordStrategyEvent(E))return Fail();
        }
    }while(Written==UE_ARRAY_COUNT(Events));
    Frame.EventEnd=Recording.StrategyEventCount();
    Frame.PassEnd=StrategyPassEnd;
    Frame.PassThroughTick=F.SimTick;
    Frame.bIncidentCoverage=Inputs.bPenaltyRecording; // publish only after incident ReadAfter+Commit
    return Recording.RecordStrategyFrame(Frame)?true:Fail();
}

void FSimWorker::RecordGrime(SimRace* Race,FSimFrame& F)
{
    F.SurfaceMarkCount=0;
    F.LockCount=0;
    F.bWheelAudio=false;
    FMemory::Memzero(F.BrakeSlip);
    for (uint32 C=0; C<F.CarCount; ++C) { F.Grime[C]=Grime[C].Sample; }
    if (!ReadSurfaces || F.SimTick<F.GreenTick) { return; } // grid cars are clean/dry
    SimRaceSurface Samples[SimMaxCars]{};
    uint32 Written=0;
    if (ReadSurfaces(Race,Samples,SimMaxCars,&Written)!=SIM_OK || Written!=F.CarCount) { return; }

    F.bWheelAudio=true;
    if (ReadBrakeSlip)
    {
        SimWheelBrakeSlip Slips[SimMaxCars]{};
        uint32 Count=0;
        if (ReadBrakeSlip(Race,Slips,SimMaxCars,&Count)==SIM_OK && Count==F.CarCount)
            for (uint32 C=0; C<F.CarCount; ++C)
                for (int32 W=0; W<4; ++W)
                    F.BrakeSlip[C][W]=uint8(FMath::RoundToInt(FMath::Clamp(-Slips[C].ratio[W],0.f,1.f)*255.f));
    }
    FMemory::Memzero(F.WheelAudio);
    for (uint32 C=0; C<F.CarCount; ++C)
    {
        if (F.Status[C].run_state!=SIM_RUN_RUNNING) { continue; }
        for (int32 W=0; W<4; ++W)
        {
            const auto& T=Samples[C].wheel[W];
            if (!T.surface || T.surface>5 || !FMath::IsFinite(T.load) ||
                !FMath::IsFinite(T.slip) || T.load<300.f) { continue; }
            const uint16 Load=uint16(FMath::RoundToInt(FMath::Clamp(T.load/5200.f,0.f,1.f)*63.f));
            const uint16 Slip=uint16(FMath::RoundToInt(FMath::Clamp(T.slip/.45f,0.f,1.f)*127.f));
            F.WheelAudio[C][W]=uint16(T.surface)|(Load<<3)|(Slip<<9);
        }
    }

    const auto Quant=[](float Unit) { return uint8(FMath::Clamp(FMath::RoundToInt(Unit*255.f),0,255)); };
    const bool bMark=F.SimTick%SimMarkCadence==0 && MarkCells.Num()<SimMarkLimit;
    for (uint32 C=0; C<F.CarCount; ++C)
    {
        if (F.Status[C].run_state!=SIM_RUN_RUNNING) { continue; }
        // No dry smoke in rain; the rain renderer follows contact instead.
        if (!Inputs.bWet && F.SimTick%SimLockCadence==0 && F.LockCount<SimLockEvents)
        {
            const float Speed=F.Status[C].speed_mps;
            const FVector Direction=SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector();
            for (int32 W=0; W<4 && F.LockCount<SimLockEvents; ++W)
            {
                const auto& T=Samples[C].wheel[W];
                if ((T.surface!=1 && T.surface!=2 && T.surface!=5) ||
                    !FMath::IsFinite(T.point[0]) || !FMath::IsFinite(T.point[1]) || !FMath::IsFinite(T.point[2])) continue;
                const float Level=FBrakeLockSmoke::Strength(Speed,F.Pedals[C].brake,T.load,F.BrakeSlip[C][W]/255.f);
                if (Level<=0.f) continue;
                auto& Event=F.LockSmoke[F.LockCount++];
                Event.Point=FVector3f(T.point[0]*100.f,T.point[2]*100.f,T.point[1]*100.f);
                Event.Velocity=FVector3f(Direction)*(Speed*100.f);
                Event.Level=Level;
            }
        }
        auto& A=Grime[C];
        const auto& S=Samples[C];
        const float Speed=float(F.Status[C].speed_mps);
        const FVector Forward=SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector();
        // A sliding tyre smears along the way the car moves, not along its nose.
        FVector Travel=Forward;
        if (bMark && CourseLook::ClassTyreMarks() && Recording.NumPublished()>0)
        {
            const FVector Step=SimCoords::ToUeLocation(F.Body[C].position)
                -SimCoords::ToUeLocation(Recording.Get(Recording.NumPublished()-1).Body[C].position);
            if (Step.SizeSquared()>25.) { Travel=Step.GetSafeNormal(); }
        }
        // Insect/road film and brake dust are visual models of real distance
        // at speed and braking energy, not random replay-time changes.
        if (Speed>18.f)
            A.Nose=FMath::Min(.72f,A.Nose+(Speed-18.f)*.0000011f);
        A.Dust=FMath::Clamp(A.Dust+float(F.Pedals[C].brake)*Speed*.000047f,0.f,.66f);
        for (int32 Side=0;Side<2;++Side)
        {
            float Pickup=0.f;
            for (int32 W=Side;W<4;W+=2)
            {
                const auto& T=S.wheel[W];
                const bool bSoil=T.surface==3 || T.surface==4;
                if (bSoil && T.load>380.f && Speed>3.f)
                    Pickup+=FMath::Min(1.f,T.load/2300.f)*(T.surface==4 ? .0042f : .0030f);
                if (!bMark || F.SurfaceMarkCount>=SimMarksPerFrame || T.surface!=1
                    || T.load<800.f || T.slip<.14f || Speed<13.f || MarkCells.Num()>=SimMarkLimit) { continue; }

                const FVector3f P(T.point[0]*100.f,T.point[2]*100.f,T.point[1]*100.f);
                // Only tire-generated locations. Wide roaming rails, seeds
                // unrelated to driving and synthetic parallel tracks are absent.
                const bool bFragments=T.slip>.22f && ((F.SimTick/SimMarkCadence+C+W)%5==0);
                const uint8 Kind=bFragments?2:1;
                const FIntVector Key(FMath::FloorToInt(P.X/110.f),FMath::FloorToInt(P.Y/95.f),Kind);
                if (MarkCells.Contains(Key)) { continue; }
                MarkCells.Add(Key);
                auto& Mark=F.SurfaceMarks[F.SurfaceMarkCount++];
                Mark.Point=P;
                Mark.Normal=FVector3f(T.normal[0],T.normal[2],T.normal[1]).GetSafeNormal();
                Mark.Direction=FVector3f(Travel);
                Mark.Kind=Kind;
                Mark.Wheel=uint8(W);
                Mark.Speed=uint8(FMath::Clamp(FMath::RoundToInt(Speed),0,255));
                Mark.Strength=Quant(FMath::Clamp((T.slip-.12f)*4.5f+.2f,.18f,1.f));
            }
            A.Soil[Side]=FMath::Clamp(A.Soil[Side]+Pickup,0.f,.85f);
        }
        if (S.contact_n>2400.f && S.contact_n>A.PeakN)
        {
            const FVector Hit(S.contact_point[0]*100.,S.contact_point[2]*100.,S.contact_point[1]*100.);
            const FVector Local=SimCoords::ToUeRotation(F.Body[C].orientation)
                .UnrotateVector(Hit-SimCoords::ToUeLocation(F.Body[C].position));
            A.PeakN=S.contact_n;
            A.Sample.Scuff=Quant(FMath::Clamp(S.contact_n/29000.f,.18f,.85f));
            A.Sample.ContactX=int16(FMath::Clamp(Local.X,-350.,350.));
            A.Sample.ContactY=int16(FMath::Clamp(Local.Y,-145.,145.));
            A.Sample.ContactZ=int16(FMath::Clamp(Local.Z,-90.,110.));
        }
        A.Sample.Nose=Quant(A.Nose);
        A.Sample.SoilLeft=Quant(A.Soil[0]); A.Sample.SoilRight=Quant(A.Soil[1]);
        A.Sample.BrakeDust=Quant(A.Dust);
        F.Grime[C]=A.Sample;
    }
}

bool FSimWorker::ReadPasses(SimRace* Race,uint64 ThroughTick)
{
	if (PassScratch.Num() == 0)
	{
		PassScratch.SetNumZeroed(256);
	}
	uint32 Written = 0;
	for (;;)
	{
		const int32 Rc = sim_race_passes(Race, PassScratch.GetData(), static_cast<uint32>(PassScratch.Num()), &Written);
		if (Rc != SIM_OK) { SetError(TEXT("sim_race_passes"), Rc); return false; }
        if (Inputs.bStrategy && Written>static_cast<uint32>(PassScratch.Num()))
        {
            SetError(TEXT("invalid strategy pass prefix length"),SIM_ERR_INVALID_ARGUMENT);return false;
        }
		if (Written < static_cast<uint32>(PassScratch.Num()))
		{
			break;
		}
		PassScratch.SetNumZeroed(PassScratch.Num() * 2); // full: there may be more, read again
	}
    FScopeLock Lock(&PassLock);
    if (Inputs.bStrategy)
    {
        if (Written<static_cast<uint32>(Passes.Num()))
        {
            SetError(TEXT("strategy pass prefix shrank"),SIM_ERR_INVALID_ARGUMENT);return false;
        }
        if (Passes.Num())
        {
            const auto& Old=Passes.Last(); const auto& Read=PassScratch[Passes.Num()-1];
            if (Old.tick!=Read.tick||Old.car!=Read.car||Old.opponent!=Read.opponent)
            {
                SetError(TEXT("strategy pass prefix changed"),SIM_ERR_INVALID_ARGUMENT);return false;
            }
        }
        uint64 Previous=Passes.Num()?Passes.Last().tick:0;
        for (int32 I=Passes.Num();I<static_cast<int32>(Written);++I)
        {
            const auto& P=PassScratch[I];
            if (P.tick<Previous||P.tick>ThroughTick||P.car>=SimMaxCars||P.opponent<-1||P.opponent>=SimMaxCars)
            {
                SetError(TEXT("invalid strategy pass timestamp or participant"),SIM_ERR_INVALID_ARGUMENT);return false;
            }
            Previous=P.tick;
        }
        StrategyPassEnd=Written;
    }
	for (int32 I = Passes.Num(); I < static_cast<int32>(Written); ++I)
	{
		Passes.Add(PassScratch[I]);
	}
	return true;
}

void FSimWorker::CopyPasses(int32 From, TArray<SimPassEvent>& Out) const
{
	FScopeLock Lock(&PassLock);
	const int32 Limit=PublishedPassCountLocked();
	for (int32 I = FMath::Max(0, From); I < Limit; ++I)
	{
		Out.Add(Passes[I]);
	}
}

int32 FSimWorker::PublishedPassCountLocked() const
{
    if (!Inputs.bStrategy) return Passes.Num();
    const auto* Frame=Recording.GetStrategyFrame(Recording.NumPublished()-1);
    return Frame?FMath::Min(Passes.Num(),static_cast<int32>(Frame->PassEnd)):0;
}

int32 FSimWorker::NumPasses() const
{
    FScopeLock Lock(&PassLock);
    return PublishedPassCountLocked();
}

int32 FSimWorker::CreateRace(SimRace*& Race)
{
	const char* const Track = Inputs.TrackJson.c_str();
	const char* const Spec = Inputs.SpecJson.c_str();
	const char* const Pit = Inputs.PitJson.c_str();
	if (Inputs.bFromSetup)
	{
		Inputs.Chosen.conditions = &Inputs.Conditions; // the inputs were moved here
		if (!Inputs.TrackId.empty())
		{
			const SimCourse Course{Inputs.CatalogJson.c_str(), Inputs.TrackId.c_str(), Inputs.RulesJson.c_str()};
			const uint32 Log = Inputs.bPenaltyRecording || Inputs.bStrategy ? (Inputs.bPenaltyRecording ? 1u : 0u) : 0u;
			const int32 CourseRc = sim_race_create_on_course(&Course, Track, Spec, Pit, &Inputs.Chosen,
				Inputs.bPersona ? 1 : 0, Inputs.RosterSeed, Log, Log, Inputs.bStrategy ? 1 : 0, &Race);
			if (CourseRc != SIM_OK) { SetError(TEXT("sim_race_create_on_course"), CourseRc); }
			return CourseRc;
		}
		const int32 Rc = Inputs.bStrategy
            ? Inputs.StrategyApi.Create(Track,Spec,Pit,&Inputs.Chosen,Inputs.bPersona?1:0,Inputs.RosterSeed,Inputs.bPenaltyRecording?1:0,Inputs.bPenaltyRecording?1:0,1,&Race)
            : Inputs.bPenaltyRecording
            ? Inputs.PenaltyApi.Create(Track,Spec,Pit,&Inputs.Chosen,Inputs.bPersona?1:0,Inputs.RosterSeed,1,1,&Race)
            : Inputs.bPersona
			? Inputs.PersonaApi.CreateFromSetup(Track, Spec, Pit, &Inputs.Chosen, Inputs.RosterSeed, &Race)
			: sim_race_create_from_setup(Track, Spec, Pit, &Inputs.Chosen, &Race);
		if (Rc != SIM_OK) { SetError(TEXT("sim_race_create_from_setup"), Rc); }
		return Rc;
	}
	if (Inputs.bPersona)
	{
		const auto Create = Inputs.bAbilities ? Inputs.AbilityApi.Create : Inputs.PersonaApi.Create;
		const int32 Rc = Create(Track, Spec, Pit, &Inputs.Setup, Inputs.CreateWetRace ? 1 : 0, Inputs.RosterSeed, &Race);
		if (Rc != SIM_OK) { SetError(TEXT("sim_race_create_with_personas"), Rc); }
		return Rc;
	}
	const int32 Rc = Inputs.CreateWetRace ? Inputs.CreateWetRace(Track, Spec, Pit, &Inputs.Setup, 1, &Race)
		: sim_race_create_with_setup(Track, Spec, Pit, &Inputs.Setup, &Race);
	if (Rc != SIM_OK) { SetError(Inputs.CreateWetRace ? TEXT("sim_race_create_with_weather") : TEXT("sim_race_create_with_setup"), Rc); }
	return Rc;
}

uint32 FSimWorker::Run()
{
	Abi = sim_ffi_abi_version();
    if (Inputs.bPenaltyRecording && (!Inputs.bFromSetup || Inputs.bPlayerDrive || !Inputs.PenaltyApi.Complete() || (Abi<9 || Abi>13)))
    {
        SetError(TEXT("invalid penalty mode/ABI"),SIM_ERR_INCIDENT);
        return 1;
    }
    if (Inputs.bStrategy && (!Inputs.bFromSetup || Inputs.bPlayerDrive || !Inputs.StrategyApi.Complete() || Abi<10))
    {
        SetError(TEXT("invalid strategy mode/ABI"),SIM_ERR_INVALID_ARGUMENT);
        return 1;
    }
    SimRace* Race = nullptr;
	if (CreateRace(Race) != SIM_OK) { return 1; }
    if (Inputs.EnableContactDamage)
    {
        const int32 DamageRc=Inputs.EnableContactDamage(Race,1);
        if (DamageRc!=SIM_OK)
        {
            SetError(TEXT("sim_race_enable_contact_consequence"),DamageRc);
            sim_race_destroy(Race);
            return 1;
        }
    }
    if (!Inputs.VenueJson.empty())
    {
        const int32 VenueRc = sim_race_set_venue(Race, Inputs.VenueJson.c_str());
        if (VenueRc != SIM_OK)
        {
            SetError(TEXT("sim_race_set_venue"), VenueRc);
            sim_race_destroy(Race);
            return 1;
        }
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue physics enabled"));
    }
	if (sim_race_vehicle_count(Race) > static_cast<uint32>(SimMaxCars))
	{
		Error = FString::Printf(TEXT("vehicle_count %u > %d"), sim_race_vehicle_count(Race), SimMaxCars);
		bFailed.store(true, std::memory_order_release);
		sim_race_destroy(Race);
		return 1;
	}

    // An older library can still run the race without wear. No DLL may be unloaded
    // by a race worker on exit; optional exports share the already loaded module.
    ReadSurfaces=Inputs.ReadSurfaces;
    ReadBrakeSlip=Inputs.ReadBrakeSlip;
	if (Inputs.bPlayerDrive)
	{
		const int32 PlayerRc = sim_race_set_player(Race, Inputs.PlayerCar, 1);
		if (PlayerRc != SIM_OK)
		{
			SetError(TEXT("sim_race_set_player"), PlayerRc);
			sim_race_destroy(Race);
			return 1;
		}
	}
	RacePenalty::Readback Readback(Inputs.PenaltyApi,sim_race_vehicle_count(Race));
    RacePenalty::Readback* Penalty=Inputs.bPenaltyRecording?&Readback:nullptr;
    if (Penalty && !Recording.EnablePenaltyRecording(sim_race_vehicle_count(Race)))
    {
        SetError(TEXT("penalty recording initialization failed"),SIM_ERR_INCIDENT);
        sim_race_destroy(Race);
        return 1;
    }
    if (Inputs.bStrategy && !Recording.EnableStrategyRecording())
    {
        SetError(TEXT("strategy recording initialization failed"),SIM_ERR_INVALID_ARGUMENT);
        sim_race_destroy(Race);
        return 1;
    }
    const double T0 = FPlatformTime::Seconds();
    double NextTickAt = 0.0;
    bool bOk = (!Penalty || PreparePenaltyFrame(Race,*Penalty)) && RecordFrame(Race,Penalty); // frame 0: state right after creation
	while (bOk && !bStopRequested.load(std::memory_order_acquire))
	{
		if (Inputs.bPlayerDrive)
		{
			// Real time: one tick per 1/60 s of wall clock. A late worker resyncs instead of
			// racing ahead of the human, so the latest input is never older than a tick.
			const double Dt = 1.0 / SimFrameHz;
			NextTickAt = NextTickAt > 0.0 ? NextTickAt + Dt : FPlatformTime::Seconds() + Dt;
			for (;;)
			{
				const double Now = FPlatformTime::Seconds();
				if (Now >= NextTickAt || bStopRequested.load(std::memory_order_acquire)) { if (Now - NextTickAt > 0.25) NextTickAt = Now; break; }
				FPlatformProcess::SleepNoStats(Now + 0.0015 < NextTickAt ? 0.001f : 0.f);
			}
			SimPlayerInput In;
			{
				FScopeLock Lock(&PlayerLock);
				In = PlayerInput;
			}
			sim_race_set_player_input(Race, &In);
		}
        if (Penalty && !PreparePenaltyFrame(Race,*Penalty)) { break; }
		const int32 StepRc = sim_race_step(Race, 1);
		if (StepRc != SIM_OK)
		{
			if (Penalty) { Penalty->Cancel(); Recording.CancelPenaltyFrame(); }
            SetError(TEXT("sim_race_step"), StepRc);
			break;
		}
		bOk = RecordFrame(Race,Penalty);
	}
	if (Penalty && bStopRequested.load(std::memory_order_acquire))
    {
        // An interrupted/blocked simulation is not an official final result.
        if (Recording.NumPublished()==0 || bPenaltyCapacityPending.load(std::memory_order_acquire))
            SetError(TEXT("penalty recording stopped while pending"),SIM_ERR_INCIDENT);
        bPenaltyCapacityPending.store(false,std::memory_order_release);
    }
    ComputeSeconds = FPlatformTime::Seconds() - T0;
    ReadSurfaces=nullptr;
    ReadBrakeSlip=nullptr;

	sim_race_destroy(Race);
	bFinished.store(true, std::memory_order_release);
	return HasFailed() ? 1 : 0;
}

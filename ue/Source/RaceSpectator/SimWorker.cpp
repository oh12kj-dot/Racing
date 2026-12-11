#include "SimWorker.h"
#include "RaceSpectator.h"

#include "HAL/PlatformTime.h"
#include "HAL/RunnableThread.h"

FSimWorker::FSimWorker(FSimRaceInputs InInputs, FSimRecording& InRecording)
	: Inputs(MoveTemp(InInputs))
	, Recording(InRecording)
	, FieldFinish(Inputs.Setup.total_laps)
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

bool FSimWorker::RecordFrame(SimRace* Race)
{
	FSimFrame* F = Recording.BeginAppend();
	if (!F)
	{
		return false; // recording full: normal end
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
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_wheel_poses"), Rc); return false; }
	Rc = sim_race_car_status(Race, F->Status, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_car_status"), Rc); return false; }
	Rc = sim_race_pedals(Race, F->Pedals, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_pedals"), Rc); return false; }
	Rc = sim_race_classification(Race, F->Classification, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_classification"), Rc); return false; }
	F->ClassCount = Written;
	Rc = sim_race_engine_rpm(Race, F->EngineRpm, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_engine_rpm"), Rc); return false; }
	Rc = sim_race_gears(Race, F->Gear, SimMaxCars, &Written);
	if (Rc != SIM_OK || Written != F->CarCount) { SetError(TEXT("sim_race_gears"), Rc); return false; }
	for (uint32 C=0; C<F->CarCount; ++C)
	{
		const bool bRacing=F->SimTick>=F->GreenTick && F->Status[C].run_state==SIM_RUN_RUNNING;
		Afterfire[C].Step(C,F->SimTick,bRacing,F->Status[C].speed_mps,F->EngineRpm[C],
			F->Pedals[C].throttle,F->AfterfireAge[C],F->AfterfirePower[C]);
	}

	Recording.Publish();
	return ReadPasses(Race) && (!Inputs.bStopAtFieldFinish || !FieldFinish.Add(*F));
}

bool FSimWorker::ReadPasses(SimRace* Race)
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
		if (Written < static_cast<uint32>(PassScratch.Num()))
		{
			break;
		}
		PassScratch.SetNumZeroed(PassScratch.Num() * 2); // full: there may be more, read again
	}
	FScopeLock Lock(&PassLock);
	for (int32 I = Passes.Num(); I < static_cast<int32>(Written); ++I)
	{
		Passes.Add(PassScratch[I]);
	}
	return true;
}

void FSimWorker::CopyPasses(int32 From, TArray<SimPassEvent>& Out) const
{
	FScopeLock Lock(&PassLock);
	for (int32 I = FMath::Max(0, From); I < Passes.Num(); ++I)
	{
		Out.Add(Passes[I]);
	}
}

int32 FSimWorker::NumPasses() const
{
	FScopeLock Lock(&PassLock);
	return Passes.Num();
}

uint32 FSimWorker::Run()
{
	Abi = sim_ffi_abi_version();
	SimRace* Race = nullptr;
	const int32 Rc = sim_race_create_with_setup(Inputs.TrackJson.c_str(), Inputs.SpecJson.c_str(), Inputs.PitJson.c_str(),
		&Inputs.Setup, &Race);
	if (Rc != SIM_OK)
	{
		SetError(TEXT("sim_race_create_with_setup"), Rc);
		return 1;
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

	const double T0 = FPlatformTime::Seconds();
	bool bOk = RecordFrame(Race); // frame 0: state right after creation
	while (bOk && !bStopRequested.load(std::memory_order_acquire))
	{
		const int32 StepRc = sim_race_step(Race, 1);
		if (StepRc != SIM_OK)
		{
			SetError(TEXT("sim_race_step"), StepRc);
			break;
		}
		bOk = RecordFrame(Race);
	}
	ComputeSeconds = FPlatformTime::Seconds() - T0;

	sim_race_destroy(Race);
	bFinished.store(true, std::memory_order_release);
	return HasFailed() ? 1 : 0;
}

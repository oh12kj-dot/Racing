// The sound of the race: start, one picture of the recording at a time, seeks and the end.
// The other parts of FRaceAudio are listed in docs/ue-architecture.md.
#include "RaceAudio.h"
#include "SimAppOptions.h"
#include "RaceAudioTone.h"
#include "VenueSpectatorBanks.h"
#include "RoadSportRoster.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "TrackMesh.h"
#include "RaceOutputWave.h"

#include "Components/AudioComponent.h"
#include "GameFramework/Actor.h"
#include "HAL/PlatformTime.h"
#include "Misc/App.h"
#include "Misc/FileHelper.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Dom/JsonObject.h"

using namespace RaceTone;

void FRaceAudio::ReadOptions()
{
    const FSimAppOptions& Options=FSimAppOptions::Get();
    Options.AudioCapture.Read(CapturePath);
    bCaptureStems=!CapturePath.IsEmpty() && Options.bAudioCaptureStems;
    // How much of the run the WAV keeps: the first 135 s, or a whole race for a listening check. The whole race leaves
    // the pauses out (the recording may still be computed for a long time before the start).
    if(Options.AudioCaptureSeconds.Read(CaptureSeconds))
    { CaptureSeconds=FMath::Clamp(CaptureSeconds,1,1800); bCapturePlayingOnly=true; }
    bReferenceAcoustics=!CapturePath.IsEmpty() && Options.bAudioReferenceAcoustics;
    bCaptureNoDownshift=!CapturePath.IsEmpty() && Options.bAudioCaptureNoDownshift;
    bEnabled=!Options.bNoRaceAudio &&
        (!Options.bNoSound || !CapturePath.IsEmpty() || HasSubtitles());
    Options.VoiceCastReport.Read(VoiceReportPath);
    // Commentary variety (docs/commentary/design-contract.md): every part is on unless its switch turns it off.
    bTopicScore=!Options.bNoTopicScore;
    bFactMemory=!Options.bNoFactMemory;
    bHeardMemory=!Options.bNoHeardMemory;
    bStorylines=!Options.bNoStorylines;
    bPredictions=!Options.bNoPredictions;
    bRadioStrategy=!Options.bNoRadioStrategy;
    bIncidentReplay=!Options.bNoIncidentReplay;
    bAsides=!Options.bNoAsides;
    bPostRace=!Options.bNoPostRace;
    bCornerCompare=!Options.bNoCornerCompare;
    bStrategyTalk=!Options.bNoStrategyTalk;
    bIntensity=!Options.bNoIntensity;
    bGridTalk=!Options.bNoGridTalk;
    bSeriesTalk=!Options.bNoSeriesTalk;
}

void FRaceAudio::LoadTyreWidth(int32 S,const FString& Assets)
{
    // Use the average tread width in the existing vehicle spec as a
    // proxy for rolling-noise strength. Missing data uses 265 mm.
    RoadTyreWidth[S]=.265f;
    FString Text;
    TSharedPtr<FJsonObject> Spec;
    const TSharedPtr<FJsonObject> *Tyre=nullptr, *Front=nullptr, *Rear=nullptr;
    double FrontWidth=0., RearWidth=0.;
    if(FFileHelper::LoadFileToString(Text,*(Assets/FString::Printf(TEXT("vehicles/%s.spec.json"),RoadSportRoster::SpecNames[Sounds[S].Model])))
        && FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Spec) && Spec.IsValid()
        && Spec->TryGetObjectField(TEXT("tyre"),Tyre) && (*Tyre)->TryGetObjectField(TEXT("front"),Front)
        && (*Tyre)->TryGetObjectField(TEXT("rear"),Rear)
        && (*Front)->TryGetNumberField(TEXT("width"),FrontWidth) && (*Rear)->TryGetNumberField(TEXT("width"),RearWidth)
        && FrontWidth>=.10 && FrontWidth<=.60 && RearWidth>=.10 && RearWidth<=.60)
        RoadTyreWidth[S]=float(.5*(FrontWidth+RearWidth));
}

void FRaceAudio::GiveEngines(const TArray<int32>& Styles)
{
    const ERaceClass RaceClass=bSingleSeater ? ERaceClass::Formula : bRoadSport ? ERaceClass::Road : ERaceClass::GT3;
    const bool bMixed=RaceLineup::IsMixed();
    Sounds.Reset();
    if(!bMixed) for(int32 S=0;S<StyleCount(bRoadSport);++S) Sounds.Add({RaceClass,S});
    for(int32 C=0;C<MaxCars;++C)
    {
        auto& V=Voice[C];
        const ERaceClass Class=RaceLineup::ClassOf(C,RaceClass);
        const int32 Style=Styles.IsValidIndex(C) ? Styles[C] : INDEX_NONE;
        const bool bKnown=Style>=0 && Style<StyleCount(Class==ERaceClass::Road);
        V.bFormula=Class==ERaceClass::Formula; V.bRoad=Class==ERaceClass::Road;
        V.Model=bKnown ? Style : 0;
        if(bMixed && !Styles.IsValidIndex(C)) { V.Style=0; continue; }
        V.Style=bMixed ? Sounds.AddUnique({Class,V.Model}) : V.Model;
        if(!bKnown) continue;
        ++StyleCounts[V.Style];
        if(!CapturePath.IsEmpty()) Trace+=FString::Printf(TEXT("engine car=%d style=%d\n"),C+1,V.Style);
    }
}

void FRaceAudio::Init(AActor* Owner,const FTrackGeometry& Track,const FString& Assets,const TArray<int32>& Styles,uint64 RaceSeed,bool bFormula,bool bRoad,bool bPenalties)
{
    const FSimAppOptions& Options=FSimAppOptions::Get();
    bSingleSeater=bFormula;
    bRoadSport=bRoad;
    bRaceOpeningCommitted=false;
    RaceOpeningWording=ForcedOpeningWording=INDEX_NONE;
    bGridPreviewPlayed=false;
    ReadOptions();
    SeriesBefore=nullptr; SeriesNow=nullptr; bSeriesTraced=false;
    if(!Owner || !bEnabled)
    {
        if(!VoiceReportPath.IsEmpty()) LoadVoiceCast(Assets,RaceSeed,bPenalties);
        return;
    }
    Geometry=Track.Stations.Num()>1 ? &Track : nullptr;
    Corners=RaceCorners::Build(Track);
    std::vector<RaceCompare::FBend> Bends;
    if(bCornerCompare) for(const RaceCorners::FCorner& C:Corners) Bends.push_back({C.S0,C.S1,C.Apex});
    Variety->Compare.Build(Bends,Track.Length);
    if(Geometry)
    {
        Stands[0]=Track.ToUe(3937.,-32.,5.0); Stands[1]=Track.ToUe(4020.,-32.,5.0);
        BankCrowd.Reset();
        if(VenueSpectatorBanks::Enabled() && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
            for(const auto& SpectatorBank:VenueSpectatorBanks::Banks)
                for(double S=SpectatorBank.From+20.;S<SpectatorBank.To;S+=40.)
                    BankCrowd.Add(Track.ToUe(S,SpectatorBank.bLeft?SpectatorBank.Crest:-SpectatorBank.Crest,3.0));
        for(const auto& Strip:Track.VenueSurfaces)
        for(const auto& Quad:Strip.Quads)
        {
            if(Quad.Material>4) continue; // do not make paint lines or pit verges sound like gravel
            FPatch Patch;
            Patch.Kind=(Quad.Material<=1)?1:(Quad.Material==2?2:3);
            FBox B(ForceInit);
            for(int32 I=0;I<4;++I)
            {
                const auto& P=Quad.P[I];
                Patch.P[I]=FVector(P.X,P.Z,P.Y)*100.;
                B+=Patch.P[I];
            }
            const FIntPoint A=Cell(B.Min), Z=Cell(B.Max);
            const int32 N=Patches.Add(Patch);
            for(int32 X=A.X;X<=Z.X;++X)
                for(int32 Y=A.Y;Y<=Z.Y;++Y) Cells.FindOrAdd({X,Y}).Add(N);
        }
    }
    RefL.SetNumZeroed(ReflectionSize); RefR.SetNumZeroed(ReflectionSize);
    if(Geometry) SetupAcoustics(Track,Assets);
    LoadMono(Assets/TEXT("Audio/green.wav"),PA[0]);
    LoadMono(Assets/TEXT("Audio/finish.wav"),PA[1]);
    VenuePA.Load(Assets/TEXT("Audio/PA"),[this](const FString& File,TArray<float>& Out) { LoadMono(File,Out); });
    VenuePA.Configure(RaceSeed,0);
    bVenuePALift=!Options.bNoVenuePALift;
    bVenuePAEcho=!Options.bNoVenuePAEcho;
    ClearVenueSpeakers();
    bReplayHoldPA=!Options.bNoReplayHoldPA;
    LoadSettings();
    bReferenceCabinContacts=Options.bAudioReferenceCabinContacts;
    CabinKerbCount[0]=CabinKerbCount[1]=CabinBrakeScrubBlocks=0;
    LoadVoiceCast(Assets,RaceSeed,bPenalties);
    LatestSpeechFrame=-1;
    ResetRadioFactHistory();

    if(!CapturePath.IsEmpty() && Options.AudioSolo.Read(Solo))
        Solo=FMath::Clamp(Solo-1,0,MaxCars-1);
    GiveEngines(Styles);

    // Build native wave tables, not pitch-shifted footage. A two-revolution cycle lets
    // us model the firing order, unequal bank paths and subharmonic exhaust resonances.
    Sine.SetNumUninitialized(TableSize+1);
    static_assert(UE_ARRAY_COUNT(AxBandRpm)==EngineBandCapacity);
    const auto IsFormula=[this](int32 S) { return Sounds[S].Class==ERaceClass::Formula; };
    const auto BandsOf=[&IsFormula](int32 S) { return IsFormula(S) ? int32(UE_ARRAY_COUNT(AxBandRpm)) : int32(UE_ARRAY_COUNT(GtBandRpm)); };
    for(int32 S=0;S<Sounds.Num();++S)
    {
        const int32 Bands=BandsOf(S);
        if(Sounds[S].Class==ERaceClass::GT3) LoadMono(Assets/FString::Printf(TEXT("Audio/engine-texture-%d.wav"),Sounds[S].Model),EngineTexture[S]);
        if(Sounds[S].Class==ERaceClass::Road) LoadTyreWidth(S,Assets);
        for(int32 K=0;K<Bands;++K) { Soft[S][K].SetNumZeroed(TableSize+1); Hard[S][K].SetNumZeroed(TableSize+1); }
    }
    for(int32 S=0;S<Sounds.Num();++S)
    {
    const bool bFormulaSound=IsFormula(S);
    const int32 Bands=BandsOf(S);
    const float* RefRpm=bFormulaSound ? AxBandRpm : GtBandRpm;
    const FProfile Model=ProfileFor(bFormulaSound,Sounds[S].Class==ERaceClass::Road,Sounds[S].Model);
    float Real[73]={}, Imag[73]={};
    for(int32 H=1;H<=72;++H)
        for(int32 J=0;J<Model.Pulses;++J)
        {
            const float T=TAU*H*(float(J)/Model.Pulses+Model.Delay[J]);
            Real[H]+=Model.Weights[J]*FMath::Cos(T)/Model.Pulses;
            Imag[H]+=Model.Weights[J]*FMath::Sin(T)/Model.Pulses;
        }
    float ExhaustGain[UE_ARRAY_COUNT(AxBandRpm)][73];
    for(int32 K=0;K<Bands;++K)
        for(int32 H=1;H<=72;++H)
        {
            const float Hz=H*RefRpm[K]/120.f;
            // Give the measured low-order exhaust body room without retiming the firing pulses.
            const float Body=FMath::Lerp(Model.BodyGain,1.f,Ease(100.f,300.f,Hz));
            const float Upper=FMath::Lerp(1.f,Model.UpperGain,Ease(470.f,1350.f,Hz));
            ExhaustGain[K][H]=Body*Upper;
        }
    for(int32 I=0;I<=TableSize;++I)
    {
        const float P=float(I)/TableSize;
        Sine[I]=FMath::Sin(TAU*P);
        for(int32 K=0;K<Bands;++K)
        for(int32 H=1;H<=72;++H)
        {
            const float Hz=H*RefRpm[K]/120.f;
            const float R=.54f+.95f*Resonance(Hz,Model.Low,Model.Low*.46f)+.65f*Resonance(Hz,Model.High,Model.High*.28f);
            float A=(Real[H]*FMath::Cos(TAU*P*H)-Imag[H]*FMath::Sin(TAU*P*H))*ExhaustGain[K][H];
            // Avoid high-band aliasing at maximum positive Doppler; high-RPM response
            // stays smooth even when the car crosses the microphone's position.
            if(bFormulaSound) A*=1.f-Ease(14300.f,18100.f,Hz);
            const float LowCut=FMath::Square(Hz)/(FMath::Square(Hz)+FMath::Square(90.f));
            Soft[S][K][I]+=A*.87f*R*LowCut/FMath::Pow(float(H),.43f)/(1.f+FMath::Square(Hz/(Model.Damping*(590.f+K*205.f))));
            Hard[S][K][I]+=A*1.07f*R*LowCut/FMath::Pow(float(H),.34f)/(1.f+FMath::Square(Hz/(Model.Damping*(1430.f+K*495.f))));
        }
    }
    }
    for(int32 I=0;I<MaxCars;++I)
    {
        auto& V=Voice[I];
        V.Phase=Wrap(I*.381966f);
        V.TexturePos=Wrap(I*.618034f)*EngineTexture[V.Style].Num();
    }
    OutputOwner=Owner;
    if(Options.bSurround51) bSurround=true;
    if(Options.bNoSurround51) bSurround=false;
    CreateOutput();
}

void FRaceAudio::CreateOutput()
{
    const FSimAppOptions& Options=FSimAppOptions::Get();
    AActor* Owner=OutputOwner.Get();
    if(!Owner) return;
    if(FApp::CanEverRenderAudio() && !Options.bNoSound)
    {
        auto* A=NewObject<UAudioComponent>(Owner);
        auto* W=NewObject<URaceOutputWave>(A);
        // 2 = stereo (default). 6 = 5.1 in the mixer's order FL FR FC LFE SL SR.
        W->NumChannels=OutputChannels(); W->SetSampleRate(Rate);
        W->Duration=INDEFINITELY_LOOPING_DURATION; W->bLooping=true;
        W->VirtualizationMode=EVirtualizationMode::PlayWhenSilent;
        A->bAutoActivate=false;
        A->bAllowSpatialization=false;
        A->bIsUISound=true;
        A->SetSound(W);
        Owner->AddInstanceComponent(A);
        A->RegisterComponent();
        if(Options.bAudioSilentDeviceCheck)
        {
            FApp::SetUnfocusedVolumeMultiplier(1.f);
            FApp::SetVolumeMultiplier(1.f);
            A->SetVolumeMultiplier(.008f);
        }
        Component=A; Stream=W;
    }
}

void FRaceAudio::ReplayCut(double LiveSeconds)
{
    const int64 Live=FMath::FloorToInt64(LiveSeconds*SimFrameHz+1.e-7);
    if(!ReplayVoice.bActive && !bRecapShown) InsertSince=Live;
    // Back to the live picture in the middle of the analyst's line: it names nobody, so it is said to its end.
    bCarryLine=ReplayVoice.bActive && ReplayVoice.bPlayed && Speech==ESpeech::Broadcast && Clip>=0 && ActiveVoice && !QueuedVoice;
    if(bCarryLine)
    {
        ReplayVoice.bCarried=true;
        CastFrom=Live; ClipEndFrame=Live+(ActiveVoice->PCM.Num()-ClipIndex+Rate/SimFrameHz-1)/(Rate/SimFrameHz);
    }
    ResetSpeechAtReplay(Live);
    // Discontinuity clears the speech once more, so the kept values go through it.
    const FSpeechMemory Keep=SpeechMemory();
    Discontinuity();
    RestoreSpeechMemory(Keep);
}

void FRaceAudio::Discontinuity()
{
    ++SeekCount; LastFrame=-1; bHaveListener=false;
    ResetSpeech();
    Master=0.f; Cheer=0.f; PAKind=-1; PAIndex=0;
    VenuePA.StopSpeaking();
    ClearVenueSpeakers();
    RainGlass=RainTargetGlass=RainTick=0.f; RainCountdown=0;
    RainRandom=0xe93481a5u^uint32(VoiceSeed); if(!RainRandom) RainRandom=1u;
    for(auto& V:Voice)
    {
        for(int32 S=0;S<2;++S)
            V.RoadK[S]=V.RoadS[S]=V.RoadBreak[S]=V.RoadEnvelope[S]=V.RoadTone[S]=V.ScrubEnv[S]=V.KerbEdge[S]=0.f;
        V.bContactCabin=false;
        V.WetRoad=V.WetRoadEnvelope=0.f;
        V.Pop=V.Shift=V.Amp=V.GearAmp=V.Kerb=V.Gravel=V.Slip=V.Smooth=V.Rasp=V.KerbOut=V.GravelOut=V.SlipOut=0.f;
        V.ShiftPitch=V.DownStrength=V.DownPhase=0.f; V.DownAge=1.f;
        V.Cut=V.Spool=V.Intake=V.EdgeLow=V.Texture=V.Lift=0.f; V.Rev=V.TRpm; V.Dop=V.TDop; V.PreviousLoad=V.Load=V.TLoad;
    }
    if(RefL.Num()) FMemory::Memzero(RefL.GetData(),RefL.Num()*sizeof(float));
    if(RefR.Num()) FMemory::Memzero(RefR.GetData(),RefR.Num()*sizeof(float));
    RefAt=0;
    FormulaPackL=FormulaPackR=FormulaPackTargetL=FormulaPackTargetR=0.f;
    if(auto* W=Stream.Get(); W && !bCarryLine) { W->ResetRaceAudio(); LastQueued=0; }
    HeardRoom=TargetRoom=0.f; CutFade=0; bHaveWallQuery=false;
}

void FRaceAudio::Dispatch(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin)
{
    for(int64 I=FMath::Max<int64>(1,From+1);I<=To;++I)
    {
        const auto& A=Rec.Get(I-1);
        const auto& B=Rec.Get(I);
        if(B.SimTick>=B.GreenTick && A.SimTick<A.GreenTick)
        {
            ++StartEvents; Cheer=.75f; PAKind=VenuePA.IsLoaded() || (Speech==ESpeech::Broadcast && HasCue(ECall::RaceGreen,BroadcastMask)) ? -1 : 0; PAIndex=0; PAClock=0.f;
        }
        if(I==Finish)
        {
            ++FinishEvents; Cheer=1.f; PAKind=Rec.PenaltyTimeline() || VenuePA.IsLoaded() || (Speech==ESpeech::Broadcast && HasCue(ECall::RaceFinish,BroadcastMask)) ? -1 : 1; PAIndex=0; PAClock=0.f;
        }
        for(int32 C=0; C<FMath::Min(int32(B.CarCount),MaxCars);++C)
        {
            auto& V=Voice[C];
            if(B.AfterfireAge[C]==1 && B.AfterfirePower[C]>.02f && V.TAmp>.0025f)
            {
                ++PopEvents; V.Pop=1.f; V.PopSize=B.AfterfirePower[C];
                if(!CapturePath.IsEmpty())
                    Trace+=FString::Printf(TEXT("fire tick=%lld car=%d audio_s=%.3f\n"),I,C+1,Capture.Num()/2./Rate);
            }
            if(A.Gear[C]<=0 || B.Gear[C]<=0 || A.Gear[C]==B.Gear[C] || V.TAmp<.001f) continue;
            const bool bDown=B.Gear[C]<A.Gear[C], bCabin=C==Cabin;
            if(bDown && bCaptureNoDownshift) continue;
            ++StyleShifts[V.Style];
            V.Shift=1.f; V.ShiftPitch=bDown ? -1.f : 1.f;
            V.DownAge=bDown ? 0.f : 1.f;
            V.DownPhase=0.f;
            V.DownStrength=bDown ? FMath::Lerp(.66f,1.f,Ease(130.f,1900.f,float(B.EngineRpm[C]-A.EngineRpm[C]))) : 0.f;
            if(bDown) { if(bCabin) ++DownCabinEvents; else ++DownTrackEvents; }
            else { if(bCabin) ++UpCabinEvents; else ++UpTrackEvents; }
            if(bCabin) ++ShiftEvents; // keep legacy cabin-only total
            if(!CapturePath.IsEmpty())
                Trace+=FString::Printf(TEXT("shift tick=%lld car=%d audio_s=%.4f dir=%s from=%d to=%d cabin=%d dist=%.2f gain=%.5f rpm_before=%.0f rpm_after=%.0f\n"),
                    I,C+1,Capture.Num()/2./Rate,bDown?TEXT("down"):TEXT("up"),A.Gear[C],B.Gear[C],bCabin,V.TRange,V.TAmp,
                    A.EngineRpm[C],B.EngineRpm[C]);
        }
    }
}

// How many samples are due: by the clock of the recording in a capture, else what the output has room for.
int32 FRaceAudio::FramesToMake(URaceOutputWave* W,double Dt)
{
    int32 Frames=0;
    if(!CapturePath.IsEmpty())
    {
        FracSamples+=FMath::Clamp(Dt,0.,.10)*Rate;
        Frames=int32(FracSamples); FracSamples-=Frames;
        if(W && bDidPlay && W->GetAvailableAudioByteCount()>Rate*OutputFrameBytes()/3) { W->ResetRaceAudio(); LastQueued=0; }
    }
    else if(W)
        Frames=FMath::Clamp(TargetFrames-W->GetAvailableAudioByteCount()/OutputFrameBytes(),0,TargetFrames);
    else if(HasSubtitles())
        Frames=FMath::RoundToInt(FMath::Clamp(Dt,0.,.1)*Rate);
    return Frames;
}

void FRaceAudio::QueueBlock(URaceOutputWave& W)
{
    const TArray<int16>& Out=bSurround ? Surround : Block;
    LastQueued=W.GetAvailableAudioByteCount()+Out.Num()*2;
    W.QueueRaceAudio(reinterpret_cast<const uint8*>(Out.GetData()),Out.Num()*2);
    SurroundBlocks+=bSurround;
    if(auto* AC=Component.Get(); AC && (!bDidPlay || !AC->IsPlaying()))
    {
        AC->Play(); bDidPlay=true;
    }
}

void FRaceAudio::Update(const FSimRecording& Rec,double Time,double Dt,double Speed,bool bRunning,
    const FTransform& Listener,int32 Cabin,int64 Finish,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes,bool bGridPreview)
{
    if(!bEnabled || Sine.IsEmpty() || !Rec.NumPublished()) return;
    bRunning=bRunning && Speed<3.99 && (!bMuted || HasSubtitles());
    if(!bRunning && bWasAudible) Discontinuity();
    bWasAudible=bRunning;
    if(GridFrame<0 && !bGridTicked) EndGridTalk();
    bGridTicked=false;
    const double Tick=Time*SimFrameHz;
    const int64 I=FMath::Clamp<int64>(FMath::FloorToInt64(Tick+1.e-7),0,Rec.NumPublished()-1);
    // Real rewinds allow the old race fact again. Under-run pauses and
    // listener changes can reset the mixer without moving the replay back.
    const bool bReplayNow=ReplayVoice.bActive || bRecapShown;
    UpdateSpeechHistory(Rec,I,bReplayNow);
    const int64 J=FMath::Min(I+1,Rec.NumPublished()-1);
    const auto& A=Rec.Get(I); const auto& B=Rec.Get(J);
    const auto& P=Rec.Get(FMath::Max<int64>(0,I-2));
    const auto& N=Rec.Get(FMath::Min(I+2,Rec.NumPublished()-1));
    const float T=float(FMath::Clamp(Tick-I,0.,1.));
    const double DeltaSim=(N.SimTick>P.SimTick) ? (N.SimTick-P.SimTick)/60. : 1./60.;
    const FVector Eye=Listener.GetLocation(), Right=Listener.GetRotation().GetRightVector();
    FVector EyeV=FVector::ZeroVector;
    const bool bAcousticCut=!bReferenceAcoustics && bHaveListener && FVector::DistSquared(LastListener,Eye)>FMath::Square(850.);
    if(bAcousticCut && bRunning) { CutFade=Rate/7; ++CutCount; }
    if(bHaveListener && !bAcousticCut && Dt>1.e-4 && Dt<.16 && Speed>.0)
        EyeV=((Eye-LastListener)*(.01/(Dt*Speed))).GetClampedToMaxSize(110.);
    LastListener=Eye; bHaveListener=true;
    TargetRoom=!bReferenceAcoustics && Cabin<0 ? PitRoomWeight(Eye) : 0.f;
    if(!bReferenceAcoustics && Cabin<0) RefreshAcousticWalls(Eye);
    const double ToGreen=A.GreenTick==TNumericLimits<uint64>::Max()
        ? (120.0-double(A.SimTick))/SimFrameHz : double(int64(A.GreenTick)-int64(A.SimTick))/SimFrameHz;
    bool bGridRev=false,bBehindWall=false;
    TargetSceneGain=GetVolume(Cabin>=0 ? ERaceAudioBus::Cabin : ERaceAudioBus::Live);
    const ESpeech Mode=!bRunning || !FMath::IsNearlyEqual(Speed,1.) ? ESpeech::Off
        : Cabin>=0 ? (HasSubtitles() || (bRadioEnabled && GetVolume(ERaceAudioBus::Radio)>.001f) ? ESpeech::Radio : ESpeech::Off)
        : ((bBroadcast || ReplayVoice.bActive) && (HasSubtitles() || (bCommentaryEnabled && GetVolume(ERaceAudioBus::Commentary)>.001f)) ? ESpeech::Broadcast : ESpeech::Off);
    const int32 SpeechTarget=Mode==ESpeech::Radio ? Cabin : INDEX_NONE;
    if(Speech!=Mode || SpeechCar!=SpeechTarget || I<LastFrame || I-LastFrame>48)
    {
        if(!bReplayNow) PenaltyTalk.SkipThrough(Rec.Get(I).SimTick);
        CancelStewardCamera();OfficialShotFrame=-1;
        if(Speech!=Mode || SpeechCar!=SpeechTarget)
        {
            if(!CapturePath.IsEmpty()) Trace+=FString::Printf(TEXT("speech_mode mode=%d tick=%lld car=%d\n"),int32(Mode),I,SpeechTarget+1);
            if((Clip>=0 || SpeechDuck>0.001f) && Stream.IsValid()) { Stream->ResetRaceAudio(); LastQueued=0; }
        }
        // A replay starting or ending resets the mixer but is not a rewind of the race: what the broadcast has said
        // and when it said it carries over (docs/commentary-phase456.md 4.1).
        if(Mode!=ESpeech::Broadcast) bCarryLine=false;
        if(bReplayNow!=bPrevReplay) ResetSpeechAtReplay(I); else ResetSpeech();
        Speech=Mode; SpeechCar=SpeechTarget;
        // Do not attribute earlier frames or another car's cue to the new view.
    }
    else if(Mode==ESpeech::Broadcast && ReplayVoice.bActive) DispatchReplay(Rec,I,Time);
    else if(Mode!=ESpeech::Off && LastFrame>=0) DispatchSpeech(Rec,LastFrame,I,Finish,Cabin,RaceLaps,Passes);
    // With a contextual deck the first spoken broadcast is the green flag,
    // not a second, fixed preview talking over the start of the same race.
    // A legacy bank keeps its original preview and format cues verbatim.
    if(bGridPreview && !bGridPreviewPlayed && Mode==ESpeech::Broadcast && !HasOpeningDeck(RaceOpeningCue(SpokenLaps)))
        bGridPreviewPlayed=PlaySpeech(Wetness>.5f ? Situational(ECall::CastGridPreviewWet) : ECall::CastGridPreview,3,I,INDEX_NONE);
    if(!bReplayNow) PenaltyTalk.Observe(Rec.Get(I).SimTick);
    RetryOfficialWinner(Rec,I,Dt,Mode==ESpeech::Broadcast && !bReplayNow && I==LastFrame);
    if(I<LastFrame || I-LastFrame>48) LastFrame=-1;
    const bool bReplayEnded=bPrevReplay && !bReplayNow;
    bPrevReplay=bReplayNow; bCarryLine=false;
    double Score[MaxCars]={};
    float BestDistance=2000.f;
    float Gain[MaxCars]={}, AmpSum=0., Weighted=0.;
    int32 Used=0;
    bCaptureSoloValid=!CapturePath.IsEmpty() && Solo>=0 && Solo<int32(A.CarCount) && A.Status[Solo].run_state!=SIM_RUN_WITHDRAWN;
    for(int32 C=0;C<MaxCars;++C)
    {
        auto& V=Voice[C]; V.TAmp=0.; V.TFence=0.f;
        if(C>=int32(A.CarCount) || (Solo>=0 && C!=Solo) || A.Status[C].run_state==SIM_RUN_WITHDRAWN) continue;
        const auto Rot=SimCoords::ToUeRotation(A.Body[C].orientation);
        const FVector CA=SimCoords::ToUeLocation(A.Body[C].position), CB=SimCoords::ToUeLocation(B.Body[C].position);
        const FVector Pos=FMath::Lerp(CA,CB,T)-Rot.GetForwardVector()*120.;
        const FVector Ray=Pos-Eye, Dir=Ray.GetSafeNormal();
        const FVector Vel=(SimCoords::ToUeLocation(N.Body[C].position)-SimCoords::ToUeLocation(P.Body[C].position))*(.01/DeltaSim);
        const float Range=float(Ray.Size()*.01);
        V.TRange=Range;
        BestDistance=FMath::Min(BestDistance,Range);
        V.TSpeed=FMath::Lerp(float(A.Status[C].speed_mps),float(B.Status[C].speed_mps),T);
        V.TRpm=FMath::Clamp(FMath::Lerp(float(A.EngineRpm[C]),float(B.EngineRpm[C]),T),0.f,V.bFormula ? 12200.f : 9600.f);
        if(!CapturePath.IsEmpty())
            CaptureRecordedRpm[C]=FMath::Lerp(float(A.EngineRpm[C]),float(B.EngineRpm[C]),T);
        V.TLoad=Sat(FMath::Lerp(float(A.Pedals[C].throttle),float(B.Pedals[C].throttle),T));
        if(!bReferenceAcoustics && bRunning && ToGreen>0. && ToGreen<=2.1 && FMath::Abs(V.TSpeed)<1.4f && Range<210.f
            && A.Status[C].run_state==SIM_RUN_RUNNING && A.Status[C].pit_phase==SIM_PIT_RACING)
        {
            // The cars are already idling. Stagger only the audible throttle
            // anticipation as the real recorded grid lights count down.
            const float Fade=Ease(.075f,.21f,float(ToGreen));
            const uint64 Key=(VoiceSeed^(0x9e3779b97f4a7c15ull*uint64(C+1)));
            const float Slot=float((Key^(Key>>27))%997ull)/997.f;
            const float Onset=1.48f-.91f*Slot;
            const float Stage=Fade*Ease(0.f,.30f,Onset-float(ToGreen));
            const float AudibleRpm=1050.f+Stage*(930.f+1100.f*(1.f-Slot));
            V.TRpm=FMath::Max(V.TRpm,AudibleRpm);
            V.TLoad=FMath::Max(V.TLoad,Stage*(.19f+.14f*Slot));
            bGridRev|=Stage>.1f;
        }
        V.TFence=!bReferenceAcoustics && Cabin<0 ? BarrierWeight(Eye,Pos) : 0.f;
        bBehindWall|=(V.TFence>.1f && Range<120.f);
        V.TGear=float(FMath::Clamp(A.Gear[C],0,V.bFormula ? 8 : 7));
        V.TCabin=C==Cabin ? 1.f : 0.f;
        V.TPan=C==Cabin ? -.16f : FMath::Clamp(float(FVector::DotProduct(Right,Dir)),-.96f,.96f);
        // 5.1 only: how far in front of the listener. The stereo mix never reads it.
        V.TFront=C==Cabin ? .85f : Sat(.5f+.5f*float(FVector::DotProduct(Listener.GetRotation().GetForwardVector(),Dir)));
        V.TRear=Sat(.5f+.5f*float(FVector::DotProduct(-Dir,-Rot.GetForwardVector())));
        V.TDop=C==Cabin ? 1.f : FMath::Clamp(float((343.+FVector::DotProduct(EyeV,Dir))/
            (343.+FVector::DotProduct(Vel,Dir))),.76f,1.28f);
        // Separate an approaching quieter/front-obscured engine from the stronger,
        // brighter exhaust after the camera is alongside. Do not angle-gate a cabin.
        const auto& Profile=FamilyFor(V.bFormula,V.bRoad,V.Model);
        const float RearArc=Ease(.47f,.94f,V.TRear);
        const float FrontArc=1.f-Ease(.06f,.53f,V.TRear);
        const float Direction=FMath::Lerp(FMath::Lerp(Profile.Side,Profile.Front,FrontArc),Profile.Rear,RearArc);
        // Broadcast cameras retain near passes as recorded, but give the
        // approaching pack a little more weight before it reaches the camera.
        // This branch is independent of K/commentary and never touches the cabin.
        const float LiveLift=bBroadcast && Cabin<0
            ? 1.f+(V.bFormula?.22f:.43f)*Ease(18.f,95.f,Range)*(1.f-.60f*Ease(325.f,620.f,Range)) : 1.f;
        const float G=C==Cabin ? .87f : TrackEngineGain(Range)*LiveLift*Direction*(Cabin>=0?.29f:1.f)*(1.f-.21f*V.TFence);
        Gain[C]=V.TRpm>240.f ? G : G*.15f;
        Score[C]=Gain[C]*(C==Cabin ? 4. : 1.)*(V.Amp>.003f ? 1.10 : 1.);
        AmpSum+=Gain[C]; Weighted+=Gain[C]*V.TRpm;
    }
    bool K=false,G=false,L=false,bWetRolling=false;
    RainTargetGlass=0.f;
    if(Wetness>0.f) for(auto& V:Voice) V.WetRoad=0.f;
    bool bBrakeScrub=false;
    for (FVoice& V:Voice)
    {
        V.bContactCabin=false;
        for (int32 S=0;S<2;++S) {V.RoadK[S]=V.RoadS[S]=V.RoadBreak[S]=0.f;}
    }
    for(;Used<VoiceLimit;++Used)
    {
        int32 C=INDEX_NONE;
        for(int32 Q=0;Q<MaxCars;++Q)
            if(Score[Q]>.001 && (C==INDEX_NONE || Score[Q]>Score[C])) C=Q;
        if(C==INDEX_NONE) break;
        Score[C]=0.;
        auto& V=Voice[C];
        V.TAmp=Gain[C];
        if(bRunning) ++StyleBlocks[V.Style];
        V.TSpeed=FMath::Abs(V.TSpeed);
        float Kerb=0, Gravel=0, Slide=0;
        if(bRunning && V.TSpeed>5.f)
        {
            if(Geometry)
                for(int32 W=0;W<4;++W)
                {
                    const FVector Hub=SimCoords::ToUeLocation(A.Wheel[C*4+W].position);
                    const double Offset=V.bFormula ? (W<2 ? 1.836 : -1.564) : (W<2 ? 1.375 : -1.375);
                    const int32 Kind=Ground(Hub,W<2 ? (V.bFormula ? 35.25f : FrontRadius) : RearRadius,*Geometry,A.Status[C].s+Offset);
                    if(Kind==1) Kerb+=.25f; else if(Kind==2) Gravel+=.25f;
                }
            const FQuat Rot=SimCoords::ToUeRotation(A.Body[C].orientation);
            const FVector Vcm=(SimCoords::ToUeLocation(N.Body[C].position)-SimCoords::ToUeLocation(P.Body[C].position))*(.01/DeltaSim);
            const double Lateral=FMath::Abs(FVector::DotProduct(Rot.GetRightVector(),Vcm));
            Slide=Ease(1.7f,7.1f,Lateral)*Ease(7.f,19.f,V.TSpeed)*(1.f-.78f*Gravel);
            // Estimate driven-wheel overspeed / lock from wheel spin, only at the frame
            // rate where the rotation delta stays below pi, and not on loose gravel.
            if(I>0 && V.TSpeed<53.f && V.TSpeed>9.f)
            {
                const auto& Prev=Rec.Get(I-1);
                const FQuat BodyOld=SimCoords::ToUeRotation(Prev.Body[C].orientation);
                for(int32 W=2;W<4;++W)
                {
                    const FQuat Now=Rot.Inverse()*SimCoords::ToUeRotation(A.Wheel[C*4+W].orientation);
                    const FQuat Before=BodyOld.Inverse()*SimCoords::ToUeRotation(Prev.Wheel[C*4+W].orientation);
                    const FQuat Delta=Now*Before.Inverse();
                    const float WheelMps=2.f*FMath::Atan2(FMath::Abs(float(Delta.Y)),FMath::Abs(float(Delta.W)))*.355f*60.f;
                    if(WheelMps<61.f) Slide=FMath::Max(Slide,.65f*Ease(4.f,18.f,FMath::Abs(WheelMps-V.TSpeed))*(1.f-Gravel));
                }
            }
        }
        V.bContactCabin=C==Cabin && A.bWheelAudio && !bReferenceCabinContacts;
        if(V.bContactCabin && bRunning)
        {
            const float Brake=Sat(float(A.Pedals[C].brake));
            const float SpeedMask=Ease(5.f,19.f,V.TSpeed);
            for(int32 W=0;W<4;++W)
            {
                const uint16 S=A.WheelAudio[C][W];
                const uint16 Kind=S&7u;
                const float Load=float((S>>3)&63u)/63.f, Slip=float(S>>9)*(.45f/127.f);
                const int32 Side=W%2;
                if(Kind==2)
                    V.RoadK[Side]+=Load*Ease(2.f,18.f,V.TSpeed)*(W<2 ? .68f:.47f);
                if(Kind==1 || Kind==2 || Kind==5)
                {
                    const float Rub=Load*Ease(.065f,.23f,Slip)*SpeedMask;
                    V.RoadS[Side]+=Rub*(W<2 ? .55f:.32f);
                    if(W<2) V.RoadBreak[Side]+=Rub*Ease(.12f,.64f,Brake);
                }
            }
            for(int32 Side=0;Side<2;++Side)
            {
                if(V.RoadK[Side]>.13f)
                {
                    ++CabinKerbCount[Side];
                    K=true;
                }
                L|=V.RoadS[Side]>.16f;
                bBrakeScrub|=V.RoadBreak[Side]>.09f;
            }
        }
        if(Wetness>0.f && bRunning)
        {
            // Codec contact kinds 1/2/5: asphalt, kerb and pit service pavement.
            // Do not give a hung or unloaded tyre the sound of a road spray jet.
            float Contact=1.f-.85f*Gravel, SlipWet=0.f;
            if(A.bWheelAudio)
            {
                Contact=0.f;
                for(int32 W=0;W<4;++W)
                {
                    const uint16 State=A.WheelAudio[C][W], Kind=State&7u;
                    if(Kind!=1 && Kind!=2 && Kind!=5) continue;
                    const float Load=float((State>>3)&63u)/63.f;
                    Contact+=.25f*FMath::Sqrt(Load);
                    SlipWet+=.25f*Load*Ease(.025f,.20f,float(State>>9)*(.45f/127.f));
                }
            }
            V.WetRoad=Wetness*Sat(Contact+.35f*SlipWet)*Ease(2.f,56.f,V.TSpeed)*(1.f-.36f*V.TFence);
            bWetRolling|=V.WetRoad>.025f;
            if(C==Cabin)
                RainTargetGlass=Wetness*(.75f+.25f*Ease(5.f,47.f,V.TSpeed));
        }
        V.Kerb=V.bContactCabin ? 0.f : Kerb;
        V.Slip=V.bContactCabin ? 0.f : Slide;
        V.Gravel=Gravel;
        K|=Kerb>.0f; G|=Gravel>.0f; L|=Slide>.16f;
    }
    MaxVoices=FMath::Max(MaxVoices,Used);
    if(bRunning)
    {
        if(bWetRolling) ++RainRoadBlocks;
        if(RainTargetGlass>.001f) ++RainGlassBlocks;
        if(TargetRoom>.14f) ++PitRoomBlocks;
        if(bBehindWall) ++FenceBlocks;
        if(bGridRev) ++GridRevBlocks;
        if(bBrakeScrub) ++CabinBrakeScrubBlocks;
        if(!CapturePath.IsEmpty() && Cabin>=0 && I/12!=LastFrame/12 && Voice[Cabin].bContactCabin)
        {
            const auto& V=Voice[Cabin];
            Trace+=FString::Printf(TEXT("cabin_contact tick=%lld style=%d kL=%.3f kR=%.3f scrubL=%.3f scrubR=%.3f brakeL=%.3f brakeR=%.3f\n"),
                I,V.Style,V.RoadK[0],V.RoadK[1],V.RoadS[0],V.RoadS[1],V.RoadBreak[0],V.RoadBreak[1]);
        }
    }
    DistantT=Sat((AmpSum-.40f)*.12f)*.018f + .014f*TrackEngineGain(BestDistance);
    if(Cabin>=0) DistantT*=.22f;
    if(Solo>=0) DistantT=0.f;
    bFormulaExterior=bSingleSeater && Cabin<0;
    FormulaPackTargetL=FormulaPackTargetR=0.f;
    if(bFormulaExterior && Solo<0)
    {
        // Cars outside the direct voice budget still belong to the field. A continuous,
        // stereo, diffuse bed complements (does not duplicate) the six direct voices.
        float EnergyL=0.f, EnergyR=0.f, RpmEnergy=0.f, Energy=0.f;
        int32 High=0, HighMask=0;
        for(int32 C=0;C<MaxCars;++C)
        {
            const auto& V=Voice[C]; if(!V.bFormula) continue;
            if(V.TAmp>.001f && V.TRpm>7750.f) { ++High; HighMask|=1<<V.Style; }
            if(Gain[C]<=.001f || V.TRpm<240.f) continue;
            const float Direct=Sat(FMath::Max(V.Amp,V.TAmp*.76f)/Gain[C]);
            const float R=FMath::Square(Gain[C])*Ease(12.f,80.f,V.TRange)
                *(1.f-.91f*Direct)*(.30f+.70f*V.TLoad);
            EnergyL+=R*(.5f-.32f*V.TPan);
            EnergyR+=R*(.5f+.32f*V.TPan);
            RpmEnergy+=R*V.TRpm*V.TDop;
            Energy+=R;
        }
        FormulaPackTargetL=.073f*FMath::Sqrt(EnergyL);
        FormulaPackTargetR=.073f*FMath::Sqrt(EnergyR);
        if(Energy>.00001f) FormulaPackRpmTarget=RpmEnergy/Energy;
        DistantT*=.65f;
        if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
            Trace+=FString::Printf(TEXT("ax_mix tick=%lld high=%d high_profiles=%d pack_l=%.4f pack_r=%.4f rpm=%.0f\n"),
                I,High,HighMask,FormulaPackTargetL,FormulaPackTargetR,FormulaPackRpmTarget);
    }
    DistantRPM=AmpSum>.002f ? Weighted/AmpSum : 2300.f;
    CrowdT=0.f; CrowdPan=PAPan=0.f;
    AimVenueSpeakers(Eye,Right);
    if(Geometry)
    {
        for(const auto& S:Stands)
        {
            const FVector Dir=S-Eye;
            const float D=Dir.Size()*.01f;
            const float C=.045f*DistGain(D*.64)*(1.f-Ease(70.f,180.f,D))*(Cabin>=0?.20f:1.f);
            if(C>CrowdT)
            {
                CrowdT=C;
                PAPan=CrowdPan=float(FVector::DotProduct(Dir.GetSafeNormal(),Right));
            }
        }
        // The banks hold fewer people, spread along the corner: a little quieter than a stand.
        for(const auto& S:BankCrowd)
        {
            const FVector Dir=S-Eye;
            const float D=Dir.Size()*.01f;
            const float C=.030f*DistGain(D*.64)*(1.f-Ease(60.f,150.f,D))*(Cabin>=0?.20f:1.f);
            if(C>CrowdT)
            {
                CrowdT=C;
                CrowdPan=float(FVector::DotProduct(Dir.GetSafeNormal(),Right));
            }
        }
    }
    if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
        Trace+=FString::Printf(TEXT("mix tick=%lld audio_s=%.4f closest=%.2f voices=%d cabin=%d\n"),
            I,Capture.Num()/2./Rate,BestDistance,Used,Cabin+1);
    if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
        Trace+=FString::Printf(TEXT("acoustic tick=%lld room=%.3f barrier=%d cut=%d grid_rev=%d\n"),I,TargetRoom,bBehindWall,bAcousticCut,bGridRev);
    VenuePA.Configure(VoiceSeed,RaceLaps);
    bVenuePAOneX=bRunning && FMath::IsNearlyEqual(Speed,1.) && !bReplayNow; bVenuePACabin=Cabin>=0;
    if(bRunning && !bMuted && LastFrame>=0 && !ReplayVoice.bActive) Dispatch(Rec,LastFrame,I,Finish,Cabin);
    // The venue PA only speaks at 1x and only about the newest second of frames, so a catch-up never backfills
    // old announcements; it waits while a commentary line covers the frame.
    if(bRunning && LastFrame>=0 && !bReplayNow)
        for(int64 F=FMath::Max<int64>(1,LastFrame+1);F<=I;++F)
            VenuePA.Dispatch(F,Rec.Get(F-1),Rec.Get(F),Finish,bVenuePAOneX && I-F<=SimFrameHz,CommentaryCovers(F),Rec.PenaltyTimeline()!=nullptr);
    {
        FString PATrace=VenuePA.TakeTrace();
        if(!PATrace.IsEmpty() && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())) VoiceTrace+=PATrace;
    }
    LastFrame=bRunning ? I : -1;
    // The leader finished during a replay (which the finish ends): the next frame starts at the line, not after it.
    if(bRunning && bReplayEnded && Finish>InsertSince && I>=Finish && I-Finish<=SimFrameHz/2) LastFrame=Finish-1;
    auto* W=Stream.Get();
    if(W && bDidPlay) DeviceSamples+=FMath::Max(0,LastQueued-W->GetAvailableAudioByteCount())/OutputFrameBytes();
    const int32 Frames=FramesToMake(W,Dt);
    if(Frames)
    {
        const int32 CaptureFrames=!CapturePath.IsEmpty() && (bRunning || !bCapturePlayingOnly)
            ? FMath::Clamp(Rate*CaptureSeconds-Capture.Num()/2,0,Frames) : 0;
        if(CaptureFrames>0)
        {
            const double Start=FPlatformTime::Seconds();
            Generate<true>(Frames,bRunning,CaptureFrames);
            CaptureTimings.Add({Capture.Num()/2,Frames,(FPlatformTime::Seconds()-Start)*1000.});
        }
        else
            Generate<false>(Frames,bRunning);
        if(W) QueueBlock(*W);
        if(CaptureFrames>0) Capture.Append(Block.GetData(),2*CaptureFrames);
        ++Blocks;
        if(bRunning && !bMuted)
        {
            AudibleSamples+=Frames;
            if(Cabin>=0) ++CabinBlocks; else ++TrackBlocks;
            if(K) ++KerbBlocks; if(G) ++GravelBlocks; if(L) ++SlipBlocks;
        }
        else
        {
            PausedSamples+=Frames;
            if(Speed>=3.99) ++HighSpeedBlocks; else ++PausedBlocks;
        }
    }
}

void FRaceAudio::Stop()
{
    if(auto* A=Component.Get()) A->Stop();
    if(auto* W=Stream.Get()) W->ResetRaceAudio();
}

void FRaceAudio::UpdateSpeechHistory(const FSimRecording& Rec,int64 I,bool bReplayNow)
{
    if(!bReplayNow && I+SimFrameHz<LatestSpeechFrame)
    {
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_history_reset tick=%lld latest=%lld reason=1\n"),I,LatestSpeechFrame);
        PenaltyTalk.SkipThrough(Rec.Get(I).SimTick);CancelStewardCamera();OfficialShotFrame=-1;
        ResetRadioFactHistory();
        ResetBroadcastHistory();
        VenuePA.ResetHistory();
        LatestSpeechFrame=I;
    }
    else if(!bReplayNow) LatestSpeechFrame=FMath::Max(LatestSpeechFrame,I);
}

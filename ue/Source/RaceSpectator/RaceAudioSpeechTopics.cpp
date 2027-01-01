// What is said when nothing happens: scored topics, corners, the series, predictions and the drivers.
#include "RaceAudio.h"
#include "SimAppOptions.h"
#include "RaceAudioCues.h"
#include "RaceRoster.h"
#include "DriverBios.h"
#include "SimRecording.h"
#include "TrackMesh.h"

using namespace RaceCues;

void FRaceAudio::DispatchQuiet(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet)
{
    // voice_silence: what held the fills back while nothing was playing.
    const auto EndSilence=[&]()
    {
        if(SilenceFrom>=0 && Frame-SilenceFrom>6*SimFrameHz && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_silence start=%lld end=%lld pass=%d incident=%d pit=%d urgent=%d young=%d no_topic=%d hush=%lld\n"),
                SilenceFrom,Frame,SilenceBy[0],SilenceBy[1],SilenceBy[2],SilenceBy[3],SilenceBy[4],SilenceBy[5],HushFrames);
        SilenceFrom=-1; FMemory::Memzero(SilenceBy); HushFrames=0;
    };
    if(bPredictions) JudgePrediction(Frame,B);
    TrackSeries(Frame,B);
    if(Busy(Frame)) { EndSilence(); return; }
    if(Lead==INDEX_NONE) return;
    if(SilenceFrom<0) SilenceFrom=Frame;
    if(TryQuietSteward(Frame,B)){EndSilence();return;}
    const bool bUrgent=Wants.ContainsByPredicate([Frame](const FWant& W){ return W.bUrgent && Frame<=W.Expiry && Frame<=W.Deadline; });
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    // Phase 5: the topic inventory may speak 2.5 s (2 s in the closing laps) after the last clip, from 20 s after green; the older fills
    // keep their own spacing and start at 30 s. A line that is waiting for its car to come on screen holds back the older fills, but
    // after 3 s it no longer silences the broadcast: the topics that name nobody may speak (and give way when the line is ready).
    const int64 TopicGap=int64((RacePhase==EPhase::Closing ? 2.0 : 2.5)*SimFrameHz);
    const bool bYoung=SinceGreen<20*SimFrameHz || Frame-ClipEndedAt<TopicGap;
    int64 HeldSince=TNumericLimits<int64>::Max();
    if(PendingPass.bValid) HeldSince=FMath::Min(HeldSince,PendingPass.EventFrame);
    if(PendingIncident.bValid) HeldSince=FMath::Min(HeldSince,PendingIncident.Frame);
    if(PendingFastest!=INDEX_NONE) HeldSince=FMath::Min(HeldSince,PendingFastestAt);
    if(PitCar!=INDEX_NONE) HeldSince=FMath::Min(HeldSince,PitAt);
    const bool bHeld=HeldSince!=TNumericLimits<int64>::Max();
    if(bUrgent || bYoung || bHeld)
    {
        ++SilenceBy[bUrgent ? 3 : bYoung ? 4 : PendingPass.bValid ? 0 : PendingIncident.bValid ? 1 : 2];
        if(!bUrgent && !bYoung && Frame-HeldSince>=3*SimFrameHz)
        {
            if(bTopicScore) DispatchScored(Frame,B,Lead,Second,LapNow,RaceLaps,bWet,true);
            else DispatchTopics(Frame,B,Lead,LapNow,true);
        }
        return;
    }
    // Commentary variety stage 1 A: the topics are scored and drawn (docs/commentary/design-contract.md). The fixed order
    // below stays for -SimAppNoTopicScore.
    if(bTopicScore) { if(!DispatchScored(Frame,B,Lead,Second,LapNow,RaceLaps,bWet,false)) ++SilenceBy[5]; return; }
    if(SinceGreen<30*SimFrameHz || Frame-LastFillAt<FillSpacing()) { if(!DispatchTopics(Frame,B,Lead,LapNow)) ++SilenceBy[5]; return; }
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    const auto Say=[&](ECall Cue,int32 Car,int32 Slot,double Value,int32 Car2=INDEX_NONE)
    {
        FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Car2;
        if(!PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        LastFillAt=Frame;
        if(Slot!=INDEX_NONE) TraceFact(Frame,Cue,Car,Slot,Value);
        return true;
    };
    const int32 ToGo=int32(RaceLaps)-int32(LapNow)+1;
    // 1. The battle on screen: within a second, the presenter asks and the analyst answers (item 5), up to
    // three times a race; otherwise the gap.
    if(OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        int32 Front=OnAir.Car, Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        const double G=B.Status[Back].position==B.Status[Front].position+1 && SameClass(Front,Back) ? GapFact(Front,Back,B.SimTick) : -1.;
        if(G>0. && G<1. && AskBattleCount<3 && Frame-LastAskBattleAt>=90*SimFrameHz &&
            Say(ECall::CastAskBattle,Back,INDEX_NONE,G,Front)) { ++AskBattleCount; LastAskBattleAt=Frame; return; }
        const int32 Slot=CastGapSlot(G);
        if(Slot!=INDEX_NONE && Say(ECall::CastGapChasing,Back,Slot,G,Front)) return;
    }
    // Item 5: late in the race with a clear leader, "Is it over?" and the analyst's answer, once.
    if(!bAskLateSaid && ToGo>=1 && ToGo<=2 && Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) &&
        GapFact(Lead,Second,B.SimTick)>=2. && Say(ECall::CastAskLate,Lead,INDEX_NONE,0.)) { bAskLateSaid=true; return; }
    // 2. The lead.
    if(Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) && Frame-LastLeadingByAt>=90*SimFrameHz)
    {
        const double G=GapFact(Lead,Second,B.SimTick);
        const int32 Slot=CastGapSlot(G);
        if(Slot!=INDEX_NONE && Say(ECall::CastLeadingBy,Lead,Slot,G)) { LastLeadingByAt=Frame; return; }
    }
    // 3. Laps to go: the slot is the whole line.
    if(CastLapsSlot(ToGo)!=INDEX_NONE && LapsSaid!=ToGo && Geometry && B.Status[Lead].s<Geometry->Length*.4)
    {
        FParts Parts; Parts.Slot=CastLapsSlot(ToGo); Parts.bSlotOnly=true;
        if(PlayComposed(ECall::CastLeadingBy,1,Frame,INDEX_NONE,Parts))
        { LapsSaid=ToGo; LastFillAt=Frame; TraceFact(Frame,ECall::CastLeadingBy,INDEX_NONE,Parts.Slot,ToGo); return; }
    }
    // 4. Who holds the fastest lap, with the time when it can be read out (item 7).
    if(FastestCar>=0 && FastestCar<Cars && OnAir.Shows(FastestCar) && Racing(FastestCar) && Frame-LastRecapAt>=120*SimFrameHz &&
        Frame-LastKind[int32(ECall::CastFastestLap)]>=60*SimFrameHz)
    {
        FParts Parts; Parts.bForceCallout=true;
        if(CastLapTimeSlots(FastestLap,Parts.Slot,Parts.Slot2,Parts.Slot3) && HasCue(ECall::CastRecapTime,BroadcastMask) &&
            PlayComposed(ECall::CastRecapTime,1,Frame,FastestCar,Parts))
        {
            LastFillAt=LastRecapAt=Frame;
            TraceFact(Frame,ECall::CastRecapTime,FastestCar,Parts.Slot,FastestLap);
            return;
        }
        if(Say(ECall::CastFastestRecap,FastestCar,INDEX_NONE,0.)) { LastRecapAt=Frame; return; }
    }
    // 5. The biggest mover, when they are on screen.
    if(!bBigMoverSaid && SinceGreen>=90*SimFrameHz)
    {
        int32 Best=INDEX_NONE, Gain=2;
        for(int32 C=0;C<Cars;++C)
        {
            const int32 G=int32(GridPos[C])-int32(B.Status[C].position);
            if(B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].position>0 && G>Gain) { Best=C; Gain=G; }
        }
        if(Best!=INDEX_NONE && Racing(Best) && OnAir.Shows(Best) &&
            Say(ECall::CastBigMover,Best,CastPositionSlot(B.Status[Best].position),B.Status[Best].position))
        { bBigMoverSaid=true; return; }
    }
    // The driver's story and the background facts take turns.
    if(SinceGreen>=60*SimFrameHz &&
        (bLastWhoBio ? (DispatchBackground(Frame,B) || DispatchBio(Frame,B,RaceLaps)) : (DispatchBio(Frame,B,RaceLaps) || DispatchBackground(Frame,B)))) return;
    // Item 5: the presenter asks about the tyres and the analyst answers, once, from the third lap in the dry.
    if(!bAskTyresSaid && !bWet && LapNow>=3 && PlaySpeech(ECall::CastAskTyres,1,Frame,INDEX_NONE))
    { bAskTyresSaid=true; LastFillAt=Frame; return; }
    // 6. A word from the analyst, twice at most.
    if(QuietFills<2)
    {
        const ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps
            ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
        if(PlaySpeech(Quiet,1,Frame,INDEX_NONE)) { ++QuietFills; LastFillAt=Frame; return; }
    }
    if(!DispatchTopics(Frame,B,Lead,LapNow)) ++SilenceBy[5];
}

int32 FRaceAudio::CornerOfS(double S,int32& Part) const
{
    // Entry [s0-150, apex], exit (apex, s1+150]; the nearer apex wins an overlap (the same zones as the pass evidence).
    int32 Best=0; double BestD=1.e9; Part=0;
    for(const auto& C:Corners)
    {
        const double Da=Geometry->Delta(C.Apex,S);
        const double Ds0=Geometry->Delta(C.S0-RaceCorners::ApproachM,S);
        const double De=Geometry->Delta(C.S1+RaceCorners::ExitM,S);
        const bool bEntry=Da<=0. && Ds0>=0., bExit=Da>0. && De<=0.;
        if((bEntry || bExit) && FMath::Abs(Da)<BestD) { BestD=FMath::Abs(Da); Best=C.Id; Part=bEntry ? 1 : 2; }
    }
    return Best;
}

bool FRaceAudio::DispatchTopics(int64 Frame,const FSimFrame& B,int32 Lead,uint32 LapNow,bool bNoNameOnly)
{
    if(!Geometry || Corners.IsEmpty()) return false;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    // Once every wording has been heard (3 for gap and recall, 7 for the talk) a topic comes back only after a long rest, so a long race never runs dry.
    const auto Ready=[&](int32 T){ const bool bAll=TopicUses[T]>=(T>=TopicCraft ? 7 : 3); return Frame-TopicAt[T]>=(bAll ? 300 : 90)*SimFrameHz; };
    const auto Go=[&](ECall Cue,int32 Topic,int32 Car,FParts Parts,int32 Corner,double Value)->bool
    {
        Parts.bYield=true; Parts.Topic=Topic;
        if(!HasCue(Cue,BroadcastMask) || !PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        TopicAt[Topic]=Frame; ++TopicUses[Topic];
        if(Cue==ECall::CastGapDown || Cue==ECall::CastGapUp) TraceFact(Frame,Cue,Car,Parts.Slot,Value);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_topic tick=%lld topic=%d corner=%d air_car=%d air_s=%.1f value=%.2f\n"),
                Frame,Topic,Corner,OnAir.Car+1,OnAir.Car>=0 && OnAir.Car<Cars ? B.Status[OnAir.Car].s : -1.,Value);
        return true;
    };
    // 1. The pair on screen closing or opening: the gap at the last line crossing against the one before it.
    if(!bNoNameOnly && OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        int32 Front=OnAir.Car, Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1 && SameClass(Front,Back))
        {
            const double G=GapFact(Front,Back,B.SimTick);
            double Then=-1.;
            const FLineCross& Older=LineCross[Back][1];
            if(Older.Laps)
                for(const FLineCross& C:LineCross[Front])
                    if(C.Laps==Older.Laps) { Then=C.Tick<=Older.Tick ? double(Older.Tick-C.Tick)/SimFrameHz : -1.; break; }
            if(G>0. && Then>0.)
            {
                const double Change=Then-G;
                const int32 Slot=CastGapSlot(G);
                FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Front;
                if(Slot!=INDEX_NONE && Change>=.3 && G<2. && Ready(TopicGapDown) && Go(ECall::CastGapDown,TopicGapDown,Back,Parts,0,G)) return true;
                if(Slot!=INDEX_NONE && Change<=-.3 && G<3. && Ready(TopicGapUp) && Go(ECall::CastGapUp,TopicGapUp,Back,Parts,0,G)) return true;
            }
        }
    }
    // 2. Remember the pass made here earlier.
    if(!bNoNameOnly && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) && Ready(TopicRecall))
    {
        int32 Part=0; const int32 Corner=CornerOfS(B.Status[OnAir.Car].s,Part);
        if(Corner>0 && Part==1 && PassNotes.ContainsByPredicate([&](const FPassNote& N){ return N.Car==OnAir.Car && N.Corner==Corner && Frame-N.Tick>=60*SimFrameHz; }))
        {
            FParts Parts; Parts.bForceCallout=true;
            if(Go(ECall::CastRecallPass,TopicRecall,OnAir.Car,Parts,Corner,0.)) return true;
        }
    }
    // 3. Where the passes have come, once from the third lap.
    if(!bTallySaid && LapNow>=3 && bAoyama())
    {
        int32 Count[RaceCorners::MaxCorners+1]={};
        for(const auto& N:PassNotes) if(N.Corner>=1 && N.Corner<=RaceCorners::MaxCorners) ++Count[N.Corner];
        int32 Top=0, TopCount=0, Ties=0;
        for(int32 K=1;K<=RaceCorners::MaxCorners;++K)
        { if(Count[K]>TopCount) { Top=K; TopCount=Count[K]; Ties=1; } else if(Count[K]==TopCount && TopCount>0) ++Ties; }
        if(Top>0 && TopCount>=2 && Ties==1)
        {
            FParts Parts; Parts.Slot=CastFirstTurnIn+Top-1; Parts.bNoCallout=true;
            if(Go(ECall::CastPassTally,TopicTally,INDEX_NONE,Parts,Top,TopCount)) { bTallySaid=true; return true; }
        }
    }
    // 4. The corner the main car is in, by kind of corner.
    if(bAoyama() && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car))
    {
        const double S=B.Status[OnAir.Car].s;
        int32 Part=0; const int32 Corner=CornerOfS(S,Part);
        int32 Kind=-1;
        if(Corner>0) Kind=Corner<=Corners.Num() ? int32(Corners[Corner-1].Kind==RaceCorners::EKind::Hairpin ? 0 : Corners[Corner-1].Kind==RaceCorners::EKind::Esses ? 1 :
            Corners[Corner-1].Kind==RaceCorners::EKind::Fast ? 2 : 3) : -1;
        else if(S>Corners.Last().S1+RaceCorners::ExitM) Kind=4;
        if(Kind>=0 && Frame-CornerKindAt[Kind]>=(CornerUses[Kind]>=4 ? 240 : 90)*SimFrameHz)
        {
            static const ECall Cues[5]={ECall::CastCornerHairpin,ECall::CastCornerEsses,ECall::CastCornerFast,ECall::CastCornerMedium,ECall::CastCornerStraight};
            FParts Parts; Parts.bNoCallout=true;
            if(Go(Cues[Kind],TopicCorner,INDEX_NONE,Parts,Corner,Kind)) { CornerKindAt[Kind]=Frame; ++CornerUses[Kind]; CornerKindSaid|=1u<<Kind; return true; }
        }
    }
    // 5. General talk, rotating; nothing about a particular car or the present state.
    static const ECall Talk[3]={ECall::CastTalkCraft,ECall::CastTalkTyres,ECall::CastTalkTrack};
    for(int32 K=0;K<3;++K)
    {
        const int32 T=TopicCraft+(K+int32(TopicUses[TopicCraft]+TopicUses[TopicTyres]+TopicUses[TopicTrack]))%3;
        if(T==TopicTrack && !bAoyama()) continue;
        if(!Ready(T)) continue;
        FParts Parts; Parts.bNoCallout=true;
        if(Go(Talk[T-TopicCraft],T,INDEX_NONE,Parts,0,0.)) return true;
    }
    return false;
}

void FRaceAudio::SetSeries(const RaceSeries::FStore* Before,const RaceSeries::FRace* Now,bool bTopTen)
{
    SeriesBefore=Before; SeriesNow=Now; bSeriesTopTen=bTopTen;
    if(!Before || bSeriesTraced || (VoiceReportPath.IsEmpty() && CapturePath.IsEmpty())) return;
    bSeriesTraced=true;
    VoiceTrace+=FString::Printf(TEXT("voice_series_state races=%d length=%d\n"),Before->Races,RaceSeries::Length);
    for(int32 I=0;I<Before->Races;++I)
        for(int32 C=0;C<MaxCars;++C)
            VoiceTrace+=FString::Printf(TEXT("voice_series_past race=%d car=%d position=%d dnf=%d\n"),I+1,C+1,Before->Race[I].Position[C],Before->Race[I].bDnf[C] ? 1 : 0);
    for(int32 A=0;A<MaxCars;++A)
        for(int32 B=A+1;B<MaxCars;++B)
            if(Before->Contacts[A][B] || Before->Passes[A][B] || Before->Passes[B][A])
                VoiceTrace+=FString::Printf(TEXT("voice_series_pair a=%d b=%d passes_ab=%d passes_ba=%d contacts=%d\n"),
                    A+1,B+1,Before->Passes[A][B],Before->Passes[B][A],Before->Contacts[A][B]);
}

int32 FRaceAudio::SeriesLeaderWith(const RaceSeries::FStore& Before,const RaceSeries::FRace& Now)
{
    const TUniquePtr<RaceSeries::FStore> After=MakeUnique<RaceSeries::FStore>(Before);
    After->AddRace(Now);
    return After->Leader();
}

RaceSeries::FRace FRaceAudio::SeriesOrder(const FSimFrame& B)
{
    RaceSeries::FRace Out;
    for(int32 C=0;C<FMath::Min(int32(B.CarCount),MaxCars);++C)
    { Out.Position[C]=int32(B.Status[C].position); Out.bDnf[C]=B.Status[C].dnf_reason!=SIM_DNF_NONE; }
    return Out;
}

void FRaceAudio::TrackSeries(int64 Frame,const FSimFrame& B)
{
    // Twice a second: who would lead the standings if the race ended in the order of this frame, and since when.
    if(!bSeriesTalk || !SeriesBefore || SeriesBefore->Races==0 || Frame%(SimFrameHz/2)!=0) return;
    const int32 Now=SeriesLeaderWith(*SeriesBefore,SeriesOrder(B));
    if(Now!=SeriesLeads || SeriesSeen<0 || Frame-SeriesSeen>SimFrameHz || Frame<SeriesSeen) { SeriesLeads=Now; SeriesLeadsSince=Frame; }
    SeriesSeen=Frame;
}

void FRaceAudio::TraceSeries(int64 Frame,ECall Cue,int32 Car,int32 Car2,const RaceSeries::FRace* Order)
{
    if(VoiceReportPath.IsEmpty() && CapturePath.IsEmpty()) return;
    VoiceTrace+=FString::Printf(TEXT("voice_series tick=%lld cue=%d car=%d car2=%d\n"),Frame,int32(Cue),Car+1,Car2+1);
    if(Order)
        for(int32 C=0;C<MaxCars;++C)
            VoiceTrace+=FString::Printf(TEXT("voice_series_order tick=%lld car=%d position=%d dnf=%d\n"),Frame,C+1,Order->Position[C],Order->bDnf[C] ? 1 : 0);
}

void FRaceAudio::JudgePrediction(int64 Frame,const FSimFrame& B)
{
    // Stage 2 J: settle the analyst's open prediction from the recording, then offer the line that says so for 20 s.
    if(PredictionSaid!=0 && Frame>PredictionSaidUntil) PredictionSaid=0;
    if(!Prediction.bOpen) return;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const int32 C=Prediction.Chaser, F=Prediction.Front;
    if(C<0 || C>=Cars || F<0 || F>=Cars) { Prediction.Reset(); return; }
    const auto& X=B.Status[C]; const auto& Y=B.Status[F];
    const bool bRunning=X.run_state==SIM_RUN_RUNNING && Y.run_state==SIM_RUN_RUNNING && X.pit_phase==SIM_PIT_RACING && Y.pit_phase==SIM_PIT_RACING;
    if(!bRunning) { Prediction.Reset(); return; }   // a stop or a retirement ends it unsaid: neither right nor wrong
    const int32 Result=Prediction.Judge(Frame,int32(X.position),int32(Y.position));
    if(Result==0) return;
    // "Wrong" only when the two are still next to each other in the same order; otherwise nothing is said.
    const bool bStillThere=Result<0 && Y.position+1==X.position;
    if(Result>0 || bStillThere) { PredictionSaid=Result; PredictionSaidUntil=Frame+20*SimFrameHz; }
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_predict tick=%lld chaser=%d front=%d made=%lld due=%lld result=%d chaser_pos=%u front_pos=%u\n"),
            Frame,C+1,F+1,Prediction.Made,Prediction.Due,Result,X.position,Y.position);
    Prediction.Reset();
}

RaceStewardSpeech::Candidate FRaceAudio::StewardCandidate(int64 Frame,const FSimFrame& B,bool bOnScreen,uint64_t OnlyId,uint32_t OnlyCue) const
{
    if (FSimAppOptions::Get().bNoPenalties || !Recording || ReplayVoice.bActive || Speech!=ESpeech::Broadcast
        || Frame-LastIncidentAt<12*SimFrameHz) return {};
    const auto* Timeline=Recording->PenaltyTimeline();
    const auto* Cursor=Recording->GetPenaltyCursor(Frame);
    if (!Timeline || !Cursor) return {};
    uint32 Visible=0, Available=0;
    for(int32 Car=0;Car<int32(B.CarCount)&&Car<MaxCars;++Car)
        if(!bOnScreen || (OnAir.Shows(Car)&&Settled(Frame,Car))) Visible|=1u<<Car;
    static constexpr ECall Cues[]={ECall::Count,ECall::CastStewardReview,ECall::CastStewardWarning,ECall::CastStewardFive,ECall::CastStewardTen};
    for(uint32 K=1;K<UE_ARRAY_COUNT(Cues);++K) if(HasCue(Cues[K],BroadcastMask)) Available|=1u<<K;
    if(!Visible||!Available) return {};
    return PenaltyTalk.Pick(*Timeline,*Cursor,B.SimTick,Visible,Available,OnlyId,OnlyCue);
}

bool FRaceAudio::SpeakSteward(const RaceStewardSpeech::Candidate& C,int64 Frame,const FSimFrame& B)
{
    if(!C.Id||FSimAppOptions::Get().bNoPenalties||ReplayVoice.bActive||!OnAir.Shows(C.Car))return false;
    static constexpr ECall Cues[]={ECall::Count,ECall::CastStewardReview,ECall::CastStewardWarning,ECall::CastStewardFive,ECall::CastStewardTen};
    if(C.Cue==0||C.Cue>=UE_ARRAY_COUNT(Cues))return false;
    FParts Parts;Parts.bForceCallout=true;Parts.bYield=true;
    if(!PlayComposed(Cues[C.Cue],1,Frame,int32(C.Car),Parts))return false;
    // Candidate was selected from the immutable exact-frame cursor; same game thread.
    const bool Accepted=PenaltyTalk.Accept(C,B.SimTick);
    check(Accepted);
    if(!Accepted)return false;
    LastIncidentAt=LastFillAt=Frame;
    CancelStewardCamera();
    if(!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_steward tick=%lld sim_tick=%llu id=%llu kind=%u car=%u opp=%u fact=%llu known=%llu rule=%u air=%d cue=%d\n"),
            Frame,B.SimTick,C.Id,C.Cue,C.Car+1,C.Other+1,C.Fact,C.Known,C.Rule,int32(OnAir.Shows(C.Car)),int32(Cues[C.Cue]));
    return true;
}

void FRaceAudio::TraceStewardFacts(const FSimRecording& Rec,int64 Frame,const FSimFrame& B)
{
    if(VoiceReportPath.IsEmpty()&&CapturePath.IsEmpty())return;
    const auto* Timeline=Rec.PenaltyTimeline();const auto* Current=Rec.GetPenaltyCursor(Frame);
    const auto* Prev=Rec.GetPenaltyCursor(Frame-1);
    if(!Timeline||!Current)return;
    const auto* Result=Timeline->Read(*Current,B.SimTick);
    if(RacePenalty::CanSealOfficial(Result,Rec.IsOfficialSealed(),Frame,Rec.NumPublished()) && Result->CarCount
       && Result->OfficialRows[0].checker_tick!=RacePenalty::Missing)
        VoiceTrace+=FString::Printf(TEXT("voice_steward_seal tick=%lld sim_tick=%llu car=%u\n"),Frame,B.SimTick,Result->OfficialRows[0].car+1);
    for(uint64 i=Prev?Prev->Views:0;i<Current->Views;++i){
        const auto* V=Timeline->ReadView(*Current,size_t(i),B.SimTick);
        if(!V||V->Value.event.kind!=RacePenalty::Contact)continue;
        VoiceTrace+=FString::Printf(TEXT("voice_steward_fact tick=%lld sim_tick=%llu id=%llu phase=%u kind=0 car=%d opp=%d fact=%llu known=%llu rule=0\n"),
            Frame,B.SimTick,V->Value.event.incident_id,V->Value.phase,V->Value.event.car+1,V->Value.event.opponent+1,V->Value.observed_tick,V->AvailableFrameTick);
    }
    for(uint64 i=Prev?Prev->Penalties:0;i<Current->Penalties;++i){
        const auto* P=Timeline->ReadPenalty(*Current,size_t(i),B.SimTick);if(!P)continue;
        const auto& V=P->Value;const uint32 Kind=V.seconds==10?4:V.seconds==5?3:2;
        VoiceTrace+=FString::Printf(TEXT("voice_steward_fact tick=%lld sim_tick=%llu id=%llu phase=0 kind=%u car=%u opp=%u fact=%llu known=%llu rule=%u\n"),
            Frame,B.SimTick,V.incident_id,Kind,V.car+1,V.opponent+1,V.decision_tick,P->AvailableFrameTick,V.rule);
    }
}

bool FRaceAudio::DispatchScored(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet,bool bNoNameOnly)
{
    // Stage 1 A: every topic that may be said now is a candidate with a score (how much the story matters, how new the
    // fact is, the race phase, how long since that kind of topic was heard). The pick is drawn by weight from a hash
    // of the frame and seed, so it is not always the top one, and nothing is said when no candidate reaches the bar.
    using namespace RaceCommentary;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    const int32 ToGo=int32(RaceLaps)-int32(LapNow)+1;
    const bool bClosing=RacePhase==EPhase::Closing, bEarly=RacePhase==EPhase::Early;
    // A breath after the last line whose length depends on when that line ended: 2.5-6.5 s (2.0-4.0 s late on).
    const uint64 BreathHash=SpeechHash(ClipEndedAt,991,VoiceSeed);
    const double BreathS=bClosing ? 2.+double(BreathHash%41)*.05 : 2.5+double(BreathHash%41)*.1;
    if(Frame-ClipEndedAt<int64(BreathS*SimFrameHz)) return false;

    // The pair on screen, when they are next to each other in the order.
    int32 Front=INDEX_NONE, Back=INDEX_NONE;
    double G=-1., Then=-1.;
    if(OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        Front=OnAir.Car; Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1 && SameClass(Front,Back))
        {
            G=GapFact(Front,Back,B.SimTick);
            const FLineCross& Older=LineCross[Back][1];
            if(Older.Laps)
                for(const FLineCross& X:LineCross[Front])
                    if(X.Laps==Older.Laps) { Then=X.Tick<=Older.Tick ? double(Older.Tick-X.Tick)/SimFrameHz : -1.; break; }
        }
        else Front=Back=INDEX_NONE;
    }
    const bool bPair=Front!=INDEX_NONE && G>0.;

    // Stage 1 D: the two cars on screen a few tenths apart into a braking zone: let the cars and the crowd carry it.
    if(Front!=INDEX_NONE && Geometry && Geometry->Length>0.)
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        const double Seconds=D/FMath::Max(1.,double(B.Status[Back].speed_mps));
        int32 Part=0, PartAhead=0;
        CornerOfS(B.Status[Back].s,Part);
        CornerOfS(FMath::Fmod(B.Status[Back].s+100.,Geometry->Length),PartAhead);
        if(Seconds<.35 && (Part==1 || PartAhead==1)) { ++HushFrames; return false; }
    }

    const uint32 PairGapKey=bPair ? FactKey(EFact::PairGap,Front,Back) : 0u, PairTalkKey=Front!=INDEX_NONE ? FactKey(EFact::PairTalk,Front,Back) : 0u;
    const auto Nov=[&](uint32 Key,double Value,double MinChange,int32 RefreshS,bool bBands)
    { return bFactMemory ? Facts.Novelty(Key,Value,Frame,MinChange,int64(RefreshS)*SimFrameHz,bBands) : 1.; };
    // The same two cars are not talked about again within 60 s, whichever line it would be (a hard rule, not a weight).
    const double PairRest=Front!=INDEX_NONE && bFactMemory && Facts.LastAt(PairTalkKey)>=0 && Frame-Facts.LastAt(PairTalkKey)<60*SimFrameHz ? 0. : 1.;
    ECall SaidCue=ECall::Count;   // the last line of a pair that went out, for the trace of its intensity
    const auto NotePair=[&](double Gap)
    {
        if(!bPair) return;
        Facts.Note(PairTalkKey,0.,Frame);
        NoteIntensity(Frame,Front,Back,false,SaidCue);
        if(Gap>0.) Facts.Note(PairGapKey,Gap,Frame);
    };
    // The longer the quiet, the lower the bar: after 20 s even a general word may come.
    const double QuietBonus=FMath::Clamp(double(Frame-ClipEndedAt)/(20.*SimFrameHz),0.,1.)*.35;
    constexpr double Threshold=.45;
    // From 14 s of quiet, whatever may still be said gets there by 22 s, even a kind of topic heard not long ago.
    const double LongQuiet=FMath::Clamp((double(Frame-ClipEndedAt)/SimFrameHz-14.)/8.,0.,1.)*Threshold;
    const auto PhaseMul=[&](int32 Id)->double
    {
        switch(Id)
        {
        case CandWho: return bEarly ? .7 : bClosing ? .4 : 1.2;
        case CandStoryPayoff: case CandProject: case CandLapsToGo: case CandAskLate: return bClosing ? 1.3 : 1.;
        case CandGapChasing: case CandGapTrend: case CandPredict: case CandBattle: return bClosing ? 1.2 : 1.;
        case CandTalk: case CandAside: case CandCorner: case CandQuiet: return bClosing ? .4 : 1.;
        default: return 1.;
        }
    };
    FCandidate Cands[CandCount];
    int32 N=0;
    const auto Offer=[&](int32 Id,double Base,double Novelty,int32 RestS)
    {
        if(Base<=0. || Novelty<=0.) return;
        const double Rest=Rested(Frame,CandidateAt[Id],int64(RestS)*SimFrameHz);
        Cands[N++]={Id,(Base*PhaseMul(Id)*Novelty+QuietBonus)*Rest+LongQuiet};
    };
    const auto Ready=[&](int32 T){ const bool bAll=TopicUses[T]>=(T>=TopicCraft ? 7 : 3); return Frame-TopicAt[T]>=(bAll ? 300 : 90)*SimFrameHz; };
    // The fills that a waiting pass cannot cut short wait for it; only the yieldable topics speak while it is held.
    const bool bLegacyOk=SinceGreen>=30*SimFrameHz && !bNoNameOnly;

    // Pair topics.
    int32 TrendTopic=TopicNone;
    if(bPair && Then>0.)
    {
        const double Change=Then-G;
        if(Change>=.3 && G<2. && Ready(TopicGapDown)) TrendTopic=TopicGapDown;
        else if(Change<=-.3 && G<3. && Ready(TopicGapUp)) TrendTopic=TopicGapUp;
    }
    const int32 CatchLaps=bPair && Then>0. ? LapsToCatch(G,Then,ToGo) : -1;
    if(!bNoNameOnly && bPair && bLegacyOk)
    {
        if(G<1. && AskBattleCount<3 && Frame-LastAskBattleAt>=90*SimFrameHz) Offer(CandAskBattle,.9,PairRest,90);
        if(CastGapSlot(G)!=INDEX_NONE) Offer(CandGapChasing,.7,Nov(PairGapKey,G,.3,180,true)*PairRest,30);
        if(bPredictions && CatchLaps>0) Offer(CandProject,.9,Nov(PairGapKey,G,.3,180,true)*PairRest,120);
        if(bPredictions && !bEarly && G<.6 && !Prediction.bOpen && PredictionCount<2) Offer(CandPredict,.8,PairRest,120);
    }
    // The battle the director is showing, in words without a number. It used to have a timer of its own. It follows six
    // seconds of quiet, when the general topics can reach the bar too, so it is one of several and not the only one.
    if(!bNoNameOnly && Frame-ClipEndedAt>=6*SimFrameHz && Frame-LastOnAirBattleAt>=25*SimFrameHz && Front!=INDEX_NONE && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:"))) &&
        B.Status[Front].laps==B.Status[Back].laps && Geometry && Geometry->Length>0. && Settled(Frame,Front) && Settled(Frame,Back))
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        if(D/FMath::Max(1.,double(B.Status[Back].speed_mps))<=1.5) Offer(CandBattle,.75,PairRest,90);
    }
    if(!bNoNameOnly && bPair && TrendTopic!=TopicNone && CastGapSlot(G)!=INDEX_NONE) Offer(CandGapTrend,.85,PairRest,45);
    if(bPredictions && !bNoNameOnly && PredictionSaid!=0 && Frame<=PredictionSaidUntil)
    {
        const bool bRight=PredictionSaid>0;
        // Said about the pair on screen: the cars must still be there for the viewer to follow it.
        if(OnAir.Car!=INDEX_NONE) Offer(CandPredictSaid,bRight ? 1.5 : .9,1.,0);
    }
    // The lead, laps to go, the fastest lap, the biggest mover and its payoff.
    if(!bNoNameOnly && bLegacyOk && !bAskLateSaid && ToGo>=1 && ToGo<=2 && Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) &&
        GapFact(Lead,Second,B.SimTick)>=2.) Offer(CandAskLate,1.3,1.,0);
    double LeadGap=-1.;
    if(Second!=INDEX_NONE && Racing(Lead) && Racing(Second)) LeadGap=GapFact(Lead,Second,B.SimTick);
    if(!bNoNameOnly && bLegacyOk && LeadGap>0. && OnAir.Shows(Lead) && Frame-LastLeadingByAt>=90*SimFrameHz && CastGapSlot(LeadGap)!=INDEX_NONE)
        Offer(CandLeadingBy,.7,Nov(FactKey(EFact::LeadGap,Lead),LeadGap,.5,240,true),90);
    if(bLegacyOk && CastLapsSlot(ToGo)!=INDEX_NONE && LapsSaid!=ToGo && Geometry && B.Status[Lead].s<Geometry->Length*.4)
        Offer(CandLapsToGo,1.,1.,0);
    if(!bNoNameOnly && bLegacyOk && FastestCar>=0 && FastestCar<Cars && OnAir.Shows(FastestCar) && Racing(FastestCar) &&
        Frame-LastRecapAt>=120*SimFrameHz && Frame-LastKind[int32(ECall::CastFastestLap)]>=60*SimFrameHz) Offer(CandRecap,.5,1.,120);
    int32 Mover=INDEX_NONE;
    if(!bBigMoverSaid && SinceGreen>=90*SimFrameHz)
    {
        int32 Gain=2;
        for(int32 C=0;C<Cars;++C)
        {
            const int32 Gn=int32(GridPos[C])-int32(B.Status[C].position);
            if(B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].position>0 && Gn>Gain) { Mover=C; Gain=Gn; }
        }
        if(Mover!=INDEX_NONE && !(Racing(Mover) && OnAir.Shows(Mover))) Mover=INDEX_NONE;
    }
    if(!bNoNameOnly && Mover!=INDEX_NONE) Offer(CandBigMover,1.,1.,0);
    int32 Payoff=INDEX_NONE;
    if(bStorylines && !bNoNameOnly)
        for(int32 C=0;C<Cars && Payoff==INDEX_NONE;++C)
        {
            const int32 Pos=int32(B.Status[C].position);
            if(StoryLedger.CanPay(C,Frame,Pos,120*SimFrameHz) && (Pos<=3 || Pos<=StoryLedger.SetupPosition[C]-2) && Racing(C) && OnAir.Shows(C) &&
                CastPositionSlot(uint32(Pos))!=INDEX_NONE) Payoff=C;
        }
    if(Payoff!=INDEX_NONE) Offer(CandStoryPayoff,1.3,1.,0);
    // Strategy (stage 2 H): a car on screen that has not stopped yet, once others have, in the formats with a stop.
    int32 Unstopped=INDEX_NONE;
    if(!bNoNameOnly && bLegacyOk && bMustStop && LapNow>=3 && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) &&
        B.Status[OnAir.Car].stops==0 && B.Status[OnAir.Car].position<=10 && Facts.LastAt(FactKey(EFact::StillToStop,OnAir.Car))<0)
    {
        bool bOthers=false;
        for(int32 C=0;C<Cars;++C) bOthers|=B.Status[C].stops>0;
        if(bOthers) Unstopped=OnAir.Car;
    }
    if(Unstopped!=INDEX_NONE) Offer(CandStillToStop,.6,1.,60);
    // Where one of the two cars on screen gains on the other, two laps running (design-contract-2.md 2), four times a
    // race at most. These and the strategy lines are offered only when the bank has them, so an older bank draws the
    // same topics as before.
    FCompareFact Compare[3];
    if(bCornerCompare && bAoyama() && !bNoNameOnly && bPair && bLegacyOk && CompareCount<4 && PairRest>0.)
    {
        if(HasCue(ECall::CastCornerGain,BroadcastMask) && HasCue(ECall::CastCornerLose,BroadcastMask)) Compare[0]=FindCompare(1,Front,Back,Frame);
        if(HasCue(ECall::CastStraightBehind,BroadcastMask) && HasCue(ECall::CastStraightAhead,BroadcastMask)) Compare[1]=FindCompare(2,Front,Back,Frame);
        if(HasCue(ECall::CastBrakeLater,BroadcastMask)) Compare[2]=FindCompare(3,Front,Back,Frame);
        for(int32 K=0;K<3;++K) if(Compare[K].bValid) Offer(CandCompareCorner+K,.8,PairRest,120);
    }
    // Strategy (design-contract-2.md 3), in the formats with a stop: the fresher tyres of the pair on screen, and a
    // change of pace of the car on screen unless its radio call is on the way.
    const bool bStrategy=bStrategyTalk && !bNoNameOnly && bLegacyOk && RaceLaps>=8 && (!Recording || !Recording->GetStrategyFrame(Frame));
    int32 Fresher=INDEX_NONE;
    if(bStrategy && Front!=INDEX_NONE && Facts.LastAt(FactKey(EFact::FresherTyres,Front,Back))<0 && HasCue(ECall::CastFresherTyres,BroadcastMask))
    {
        const int32 Diff=int32(B.Status[Front].stint_laps)-int32(B.Status[Back].stint_laps);
        if(FMath::Abs(Diff)>=3) Fresher=Diff>0 ? Back : Front;
    }
    if(Fresher!=INDEX_NONE) Offer(CandFresher,.6,PairRest,60);
    const ECall PaceCue=PaceNews.Mode==SIM_PACE_PUSH ? ECall::CastPacePush : ECall::CastPaceSave;
    if(PaceNews.Car!=INDEX_NONE && (PaceNews.Car>=Cars || Frame-PaceNews.Frame>20*SimFrameHz || B.Status[PaceNews.Car].pace_mode!=PaceNews.Mode)) PaceNews={};
    if(bStrategy && PaceNews.Car!=INDEX_NONE && PaceNews.Car==OnAir.Car && Racing(PaceNews.Car) && PendingRadio.Car!=PaceNews.Car && HasCue(PaceCue,BroadcastMask))
        Offer(CandPace,.65,1.,60);
    // The series: the pair on screen has met in an earlier race; the car on screen would lead the standings as they run.
    const bool bSeries=bSeriesTalk && SeriesBefore && SeriesBefore->Races>0 && !bNoNameOnly && bLegacyOk;
    ECall SeriesPair=ECall::Count;
    // No gap is said, so the two only have to be together now; the measured gap is known for a third of a lap at a time.
    bool bTogether=bPair && G<=1.5;
    if(!bTogether && bSeries && Front!=INDEX_NONE && Geometry && Geometry->Length>0. && B.Status[Front].laps==B.Status[Back].laps)
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        bTogether=D/FMath::Max(1.,double(B.Status[Back].speed_mps))<=1.5;
    }
    // Only in a shot that holds both cars: after a pass the camera stays with one of them.
    bTogether=bTogether && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:")));
    if(bSeries && bTogether && SeriesPairs<2 && Facts.LastAt(FactKey(EFact::SeriesRivals,Front,Back))<0)
        SeriesPair=SeriesBefore->Contacts[Front][Back]>0 ? ECall::CastSeriesRivals :
            SeriesBefore->Passes[Front][Back]>0 && SeriesBefore->Passes[Back][Front]>0 ? ECall::CastSeriesTraded : ECall::Count;
    if(SeriesPair!=ECall::Count && HasCue(SeriesPair,BroadcastMask)) Offer(CandSeriesPair,1.1,PairRest,90);
    if(bSeries && !bSeriesLeadSaid && LapNow*2>RaceLaps && SeriesLeads!=INDEX_NONE && SeriesLeads!=SeriesBefore->Leader() && SeriesLeads==OnAir.Car &&
        Frame-SeriesLeadsSince>=10*SimFrameHz && Racing(SeriesLeads) && HasCue(ECall::CastSeriesProvisional,BroadcastMask))
        Offer(CandSeriesLead,1.3,1.,0);
    // Who the drivers are, the tyres, a general word.
    if(!bNoNameOnly && SinceGreen>=60*SimFrameHz) Offer(CandWho,.6,1.,45);
    if(bLegacyOk && !bAskTyresSaid && !bWet && LapNow>=3) Offer(CandAskTyres,.6,1.,0);
    if(bLegacyOk && QuietFills<2) Offer(CandQuiet,.25,1.,120);
    // Topic fills of docs/commentary-phase456.md section 3, now drawn with the rest.
    int32 RecallCorner=0;
    if(!bNoNameOnly && Corners.Num() && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) && Ready(TopicRecall))
    {
        int32 Part=0; const int32 Corner=CornerOfS(B.Status[OnAir.Car].s,Part);
        if(Corner>0 && Part==1 && PassNotes.ContainsByPredicate([&](const FPassNote& P){ return P.Car==OnAir.Car && P.Corner==Corner && Frame-P.Tick>=60*SimFrameHz; }))
            RecallCorner=Corner;
    }
    if(RecallCorner) Offer(CandRecall,.6,1.,90);
    int32 TallyTop=0, TallyCount=0;
    if(!bTallySaid && LapNow>=3 && bAoyama())
    {
        int32 Count[RaceCorners::MaxCorners+1]={};
        for(const auto& P:PassNotes) if(P.Corner>=1 && P.Corner<=RaceCorners::MaxCorners) ++Count[P.Corner];
        int32 Ties=0;
        for(int32 K=1;K<=RaceCorners::MaxCorners;++K)
        { if(Count[K]>TallyCount) { TallyTop=K; TallyCount=Count[K]; Ties=1; } else if(Count[K]==TallyCount && TallyCount>0) ++Ties; }
        if(!(TallyTop>0 && TallyCount>=2 && Ties==1)) TallyTop=0;
    }
    if(TallyTop) Offer(CandTally,.7,1.,0);
    int32 CornerKind=-1, CornerId=0;
    if(bAoyama() && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car))
    {
        const double S=B.Status[OnAir.Car].s;
        int32 Part=0; CornerId=CornerOfS(S,Part);
        if(CornerId>0 && CornerId<=Corners.Num())
        {
            const auto Kind=Corners[CornerId-1].Kind;
            CornerKind=Kind==RaceCorners::EKind::Hairpin ? 0 : Kind==RaceCorners::EKind::Esses ? 1 : Kind==RaceCorners::EKind::Fast ? 2 : 3;
        }
        else if(CornerId<=0 && S>Corners.Last().S1+RaceCorners::ExitM) CornerKind=4;
        if(CornerKind>=0 && Frame-CornerKindAt[CornerKind]<(CornerUses[CornerKind]>=4 ? 240 : 90)*SimFrameHz) CornerKind=-1;
    }
    if(CornerKind>=0 && Ready(TopicCorner)) Offer(CandCorner,.45,1.,60);
    // General talk: the kind heard least so far, ties broken by the hash (never a fixed rotation).
    int32 TalkTopic=TopicNone;
    {
        const uint64 H=SpeechHash(Frame,557,VoiceSeed);
        int32 Best=1000;
        for(int32 K=0;K<3;++K)
        {
            const int32 T=TopicCraft+int32((uint64(K)+H)%3);
            if((T==TopicTrack && !bAoyama()) || !Ready(T)) continue;
            if(TopicUses[T]<Best) { Best=TopicUses[T]; TalkTopic=T; }
        }
    }
    if(TalkTopic!=TopicNone) Offer(CandTalk,.36,1.,90);
    if(bAsides && AsideCount<3 && !bClosing && Frame-LastIncidentAt>=60*SimFrameHz && Frame-LastPassClassAt>=20*SimFrameHz &&
        Frame-LastKind[int32(ECall::CastContact)]>=60*SimFrameHz && Frame-LastKind[int32(ECall::CastYellow)]>=60*SimFrameHz)
        Offer(CandAside,.3,1.,150);

    const auto Steward=bNoNameOnly?RaceStewardSpeech::Candidate{}:StewardCandidate(Frame,B);
    if(Steward.Id)Offer(CandSteward,Steward.Cue==RaceStewardSpeech::Review?1.15:1.7,1.,12);

    // Draw. A refused call (no clip in an older bank, a car off screen) takes that candidate out and draws again.
    const auto Topic=[&](ECall Cue,int32 T,int32 Car,FParts Parts,int32 Corner,double Value)->bool
    { return SpeakScoredTopic(Cue,T,Car,Parts,Corner,Value,Frame,B,Cars); };
    const auto Say=[&](ECall Cue,int32 Car,int32 Slot,double Value,int32 Car2=INDEX_NONE,ECall Follow=ECall::Count)
    {
        FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Car2; Parts.Follow=Follow;
        Parts.bNameInTurn=Car2!=INDEX_NONE;   // the pair on screen: no name right after a line that opened with one
        if(!PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        LastFillAt=Frame;
        if(Slot!=INDEX_NONE) TraceFact(Frame,Cue,Car,Slot,Value);
        return true;
    };
    // The analyst's answer to a gap, by which way it moved since it was last said (stage 2 F).
    const auto TrendFollow=[&](uint32 Key,double Value)->ECall
    {
        if(!bFactMemory || Facts.LastAt(Key)<0 || (SpeechHash(Frame,613,VoiceSeed)&1)) return ECall::Count;
        const int32 T=Facts.Trend(Key,Value,.3);
        const ECall F=T<0 ? ECall::CastGapTrendCloser : T>0 ? ECall::CastGapTrendWider : ECall::CastGapTrendSteady;
        return HasCue(F,BroadcastMask) ? F : ECall::Count;
    };
    const auto Try=[&](int32 Id)->bool
    {
        switch(Id)
        {
        case CandSteward: return SpeakSteward(Steward,Frame,B);
        case CandAskBattle:
            if(!Say(ECall::CastAskBattle,Back,INDEX_NONE,G,Front)) return false;
            ++AskBattleCount; LastAskBattleAt=Frame; NotePair(G); return true;
        case CandGapChasing:
        {
            const ECall F=TrendFollow(PairGapKey,G);
            if(!Say(ECall::CastGapChasing,Back,CastGapSlot(G),G,Front,F)) return false;
            NotePair(G); return true;
        }
        case CandBattle:
        {
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=Front;
            const ECall Cue=ByIntensity(ECall::CastBattleCalm,ECall::CastOnAirBattle,ECall::CastBattleHot,Frame,Front,Back);
            if(!PlayComposed(Cue,1,Frame,Back,Parts)) return false;
            NoteIntensity(Frame,Front,Back,false,Cue);
            LastFillAt=LastOnAirBattleAt=Frame; Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                double D=B.Status[Front].s-B.Status[Back].s;
                if(D<0. && Geometry) D+=Geometry->Length;
                VoiceTrace+=FString::Printf(TEXT("voice_story mode=2 tick=%lld car=%d opponent=%d beat=6 gap_m=%.2f\n"),Frame,Back+1,Front+1,D);
            }
            return true;
        }
        case CandGapTrend:
        {
            FParts Parts; Parts.Slot=CastGapSlot(G); Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=Front;
            ECall Cue=TrendTopic==TopicGapDown ? ECall::CastGapDown : ECall::CastGapUp;
            if(Cue==ECall::CastGapDown && ((bClosing && G<.6) || IntensityTier(Frame,Front,Back)==2)) Cue=HotOr(ECall::CastGapDownHot,ECall::CastGapDown,true,Frame);
            if(!Topic(Cue,TrendTopic,Back,Parts,0,G)) return false;
            SaidCue=Cue; NotePair(G); return true;
        }
        case CandProject:
        {
            FParts Parts; Parts.Slot=CastCatchLapsSlot(CatchLaps); Parts.bForceCallout=true; Parts.Car2=Front;
            if(!HasCue(ECall::CastProjectCatch,BroadcastMask) || !PlayComposed(ECall::CastProjectCatch,1,Frame,Back,Parts)) return false;
            LastFillAt=Frame; TraceFact(Frame,ECall::CastProjectCatch,Back,Parts.Slot,CatchLaps);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_project tick=%lld car=%d front=%d gap=%.3f gap_lap_ago=%.3f laps=%d to_go=%d\n"),
                    Frame,Back+1,Front+1,G,Then,CatchLaps,ToGo);
            NotePair(G); return true;
        }
        case CandPredict:
            if(!HasCue(ECall::CastPredictMove,BroadcastMask) || !PlaySpeech(ECall::CastPredictMove,1,Frame,INDEX_NONE)) return false;
            Prediction.Make(Back,Front,Frame,75*SimFrameHz); ++PredictionCount; NotePair(-1.);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_predict tick=%lld chaser=%d front=%d made=%lld due=%lld result=2 chaser_pos=%u front_pos=%u\n"),
                    Frame,Back+1,Front+1,Frame,Prediction.Due,B.Status[Back].position,B.Status[Front].position);
            return true;
        case CandPredictSaid:
        {
            const ECall Cue=PredictionSaid>0 ? ECall::CastPredictRight : ECall::CastPredictWrong;
            if(!HasCue(Cue,BroadcastMask) || !PlaySpeech(Cue,1,Frame,INDEX_NONE)) return false;
            PredictionSaid=0; return true;
        }
        case CandAskLate:
            if(!Say(ECall::CastAskLate,Lead,INDEX_NONE,0.)) return false;
            bAskLateSaid=true; return true;
        case CandLeadingBy:
        {
            const uint32 Key=FactKey(EFact::LeadGap,Lead);
            if(!Say(ECall::CastLeadingBy,Lead,CastGapSlot(LeadGap),LeadGap,INDEX_NONE,TrendFollow(Key,LeadGap))) return false;
            LastLeadingByAt=Frame; Facts.Note(Key,LeadGap,Frame); return true;
        }
        case CandLapsToGo:
        {
            FParts Parts; Parts.Slot=CastLapsSlot(ToGo); Parts.bSlotOnly=true;
            if(!PlayComposed(ECall::CastLeadingBy,1,Frame,INDEX_NONE,Parts)) return false;
            LapsSaid=ToGo; LastFillAt=Frame; TraceFact(Frame,ECall::CastLeadingBy,INDEX_NONE,Parts.Slot,ToGo); return true;
        }
        case CandRecap:
        {
            FParts Parts; Parts.bForceCallout=true;
            if(CastLapTimeSlots(FastestLap,Parts.Slot,Parts.Slot2,Parts.Slot3) && HasCue(ECall::CastRecapTime,BroadcastMask) &&
                PlayComposed(ECall::CastRecapTime,1,Frame,FastestCar,Parts))
            { LastFillAt=LastRecapAt=Frame; TraceFact(Frame,ECall::CastRecapTime,FastestCar,Parts.Slot,FastestLap); return true; }
            if(!Say(ECall::CastFastestRecap,FastestCar,INDEX_NONE,0.)) return false;
            LastRecapAt=Frame; return true;
        }
        case CandBigMover:
        {
            const uint32 Pos=B.Status[Mover].position;
            if(!Say(ECall::CastBigMover,Mover,CastPositionSlot(Pos),Pos)) return false;
            bBigMoverSaid=true;
            // Stage 2 G: the big mover is a storyline set up now and paid off if the climb goes on.
            if(bStorylines) StoryLedger.Setup(Mover,EStory::Mover,Frame,int32(Pos));
            if(bStorylines && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
                VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=1 step=1 position=%u grid=%d\n"),Frame,Mover+1,Pos,int32(GridPos[Mover]));
            return true;
        }
        case CandStoryPayoff:
        {
            const uint32 Pos=B.Status[Payoff].position;
            FParts Parts; Parts.Slot=CastPositionSlot(Pos); Parts.bForceCallout=true;
            if(!HasCue(ECall::CastStoryPayoff,BroadcastMask) || !PlayComposed(ECall::CastStoryPayoff,1,Frame,Payoff,Parts)) return false;
            StoryLedger.Pay(Payoff); LastFillAt=Frame; TraceFact(Frame,ECall::CastStoryPayoff,Payoff,Parts.Slot,Pos);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=1 step=2 position=%u setup_position=%d setup_tick=%lld\n"),
                    Frame,Payoff+1,Pos,StoryLedger.SetupPosition[Payoff],StoryLedger.SetupAt[Payoff]);
            return true;
        }
        case CandStillToStop:
            if(!HasCue(ECall::CastStillToStop,BroadcastMask) || !Say(ECall::CastStillToStop,Unstopped,INDEX_NONE,0.)) return false;
            Facts.Note(FactKey(EFact::StillToStop,Unstopped),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld car=%d stops=%u lap=%u\n"),Frame,Unstopped+1,B.Status[Unstopped].stops,LapNow);
            return true;
        case CandCompareCorner: case CandCompareStraight: case CandCompareBrake:
        {
            const FCompareFact& F=Compare[Id-CandCompareCorner];
            const auto& Z=Variety->Compare.Zones[F.Zone];
            const ECall Cue=F.Kind==1 ? (F.Sign<0 ? ECall::CastCornerGain : ECall::CastCornerLose) :
                F.Kind==2 ? (F.Sign>0 ? ECall::CastStraightBehind : ECall::CastStraightAhead) : ECall::CastBrakeLater;
            const bool bFrontSaid=Cue==ECall::CastStraightAhead;
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=bFrontSaid ? Back : Front;
            if(F.Kind!=2) Parts.Slot=(Z.Part==RaceCompare::Entry ? CastFirstTurnIn : CastFirstTurnOut)+Z.Corner-1;
            if(!PlayComposed(Cue,1,Frame,bFrontSaid ? Front : Back,Parts)) return false;
            ++CompareCount; LastFillAt=Frame; NotePair(-1.);
            Facts.Note(CompareKey(Z,F.Kind,F.Sign),F.Value,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                VoiceTrace+=FString::Printf(TEXT("voice_corner_compare tick=%lld kind=%d cue=%d corner=%d part=%d front=%d back=%d value=%.3f"),
                    Frame,F.Kind,int32(Cue),Z.Corner,Z.Part,Front+1,Back+1,F.Value);
                for(int32 K=0;K<2;++K)
                {
                    const auto& X=F.Laps.Front[K]; const auto& Y=F.Laps.Back[K];
                    VoiceTrace+=FString::Printf(TEXT(" fin%d=%.3f fout%d=%.3f ftop%d=%.3f fbrake%d=%.2f bin%d=%.3f bout%d=%.3f btop%d=%.3f bbrake%d=%.2f"),
                        K,X.In,K,X.Out,K,X.Top,K,X.Brake,K,Y.In,K,Y.Out,K,Y.Top,K,Y.Brake);
                }
                VoiceTrace+=TEXT("\n");
            }
            return true;
        }
        case CandFresher:
        {
            const int32 Older=Fresher==Front ? Back : Front;
            FParts Parts; Parts.bForceCallout=true; Parts.Car2=Older;
            if(!PlayComposed(ECall::CastFresherTyres,1,Frame,Fresher,Parts)) return false;
            LastFillAt=Frame; Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame); Facts.Note(FactKey(EFact::FresherTyres,Front,Back),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=2 cue=%d car=%d other=%d stint=%u other_stint=%u\n"),
                    Frame,int32(ECall::CastFresherTyres),Fresher+1,Older+1,B.Status[Fresher].stint_laps,B.Status[Older].stint_laps);
            return true;
        }
        case CandPace:
        {
            if(!Say(PaceCue,PaceNews.Car,INDEX_NONE,0.)) return false;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=3 cue=%d car=%d mode=%u changed=%lld now_mode=%u push=%d\n"),
                    Frame,int32(PaceCue),PaceNews.Car+1,PaceNews.Mode,PaceNews.Frame,B.Status[PaceNews.Car].pace_mode,PaceCue==ECall::CastPacePush);
            PaceNews={}; return true;
        }
        case CandWho:
            return bLastWhoBio ? (DispatchBackground(Frame,B) || DispatchBio(Frame,B,RaceLaps)) : (DispatchBio(Frame,B,RaceLaps) || DispatchBackground(Frame,B));
        case CandAskTyres:
            if(!PlaySpeech(ECall::CastAskTyres,1,Frame,INDEX_NONE)) return false;
            bAskTyresSaid=true; LastFillAt=Frame; return true;
        case CandSeriesPair:
        {
            FParts Parts; Parts.bNoCallout=true; Parts.Car2=Front;
            if(!PlayComposed(SeriesPair,1,Frame,Back,Parts)) return false;
            ++SeriesPairs; LastFillAt=Frame;
            Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame); Facts.Note(FactKey(EFact::SeriesRivals,Front,Back),0.,Frame);
            TraceSeries(Frame,SeriesPair,Back,Front,nullptr);
            return true;
        }
        case CandSeriesLead:
        {
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true;
            const RaceSeries::FRace Order=SeriesOrder(B);
            if(SeriesLeaderWith(*SeriesBefore,Order)!=SeriesLeads || !PlayComposed(ECall::CastSeriesProvisional,1,Frame,SeriesLeads,Parts)) return false;
            bSeriesLeadSaid=true; LastFillAt=Frame;
            TraceSeries(Frame,ECall::CastSeriesProvisional,SeriesLeads,INDEX_NONE,&Order);
            return true;
        }
        case CandQuiet:
        {
            const ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
            if(!PlaySpeech(Quiet,1,Frame,INDEX_NONE)) return false;
            ++QuietFills; LastFillAt=Frame; return true;
        }
        case CandRecall:
        {
            FParts Parts; Parts.bForceCallout=true;
            return Topic(ECall::CastRecallPass,TopicRecall,OnAir.Car,Parts,RecallCorner,0.);
        }
        case CandTally:
        {
            FParts Parts; Parts.Slot=CastFirstTurnIn+TallyTop-1; Parts.bNoCallout=true;
            if(!Topic(ECall::CastPassTally,TopicTally,INDEX_NONE,Parts,TallyTop,TallyCount)) return false;
            bTallySaid=true; return true;
        }
        case CandCorner:
        {
            static const ECall Cues[5]={ECall::CastCornerHairpin,ECall::CastCornerEsses,ECall::CastCornerFast,ECall::CastCornerMedium,ECall::CastCornerStraight};
            FParts Parts; Parts.bNoCallout=true;
            if(!Topic(Cues[CornerKind],TopicCorner,INDEX_NONE,Parts,CornerId,CornerKind)) return false;
            CornerKindAt[CornerKind]=Frame; ++CornerUses[CornerKind]; CornerKindSaid|=1u<<CornerKind; return true;
        }
        case CandTalk:
        {
            static const ECall Talk[3]={ECall::CastTalkCraft,ECall::CastTalkTyres,ECall::CastTalkTrack};
            FParts Parts; Parts.bNoCallout=true;
            return Topic(Talk[TalkTopic-TopicCraft],TalkTopic,INDEX_NONE,Parts,0,0.);
        }
        case CandAside:
        {
            FParts Parts; Parts.bNoCallout=true; Parts.bYield=true;
            if(!HasCue(ECall::CastAside,BroadcastMask) || !PlayComposed(ECall::CastAside,1,Frame,INDEX_NONE,Parts)) return false;
            ++AsideCount; return true;
        }
        default: return false;
        }
    };
    for(int32 Attempt=0;Attempt<4;++Attempt)
    {
        const int32 Pick=PickWeighted(Cands,N,SpeechHash(Frame,733+Attempt,VoiceSeed),Threshold);
        if(Pick<0) return false;
        const int32 Id=Cands[Pick].Id;
        const double Score=Cands[Pick].Score;
        TGuardValue<bool> Fresh(bFreshOnly,true);
        if(Try(Id))
        {
            CandidateAt[Id]=Frame; LastScoredAt=Frame;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                double Best=0.; int32 Over=0;
                for(int32 I=0;I<N;++I) { Best=FMath::Max(Best,Cands[I].Score); Over+=Cands[I].Score>=Threshold; }
                VoiceTrace+=FString::Printf(TEXT("voice_topic_score tick=%lld picked=%d score=%.3f best=%.3f offered=%d over=%d quiet_bonus=%.3f no_name=%d\n"),
                    Frame,Id,Score,Best,N,Over,QuietBonus,bNoNameOnly);
            }
            return true;
        }
        Cands[Pick].Score=0.;
    }
    return false;
}

bool FRaceAudio::DispatchBackground(int64 Frame,const FSimFrame& B)
{
    // Common gaps item 9: who the driver on screen is, once for each driver and four times a race at most:
    // their nation, their team or where they started.
    const int32 Car=OnAir.Car;
    if(BackgroundCount>=4 || Car<0 || Car>=FMath::Min(int32(B.CarCount),MaxCars) || (BackgroundSaid&(1u<<Car)) ||
        !RaceRoster::Find(Car) || B.Status[Car].run_state!=SIM_RUN_RUNNING || B.Status[Car].pit_phase!=SIM_PIT_RACING) return false;
    // Not on the heels of a driver's story: 45 s after any, 120 s for the same car.
    if(Frame-LastBioAt<45*SimFrameHz || (WhoSaidAt.IsValidIndex(Car) && Frame-WhoSaidAt[Car]<120*SimFrameHz)) return false;
    const int32 Nation=CastNationSlot(Car);
    const ECall Cues[3]={ECall::CastFromNation,ECall::CastTeam,ECall::CastStartedFrom};
    const int32 Slots[3]={Nation,CastTeamSlot(Car),GridPos[Car]>0 ? CastPositionSlot(uint32(GridPos[Car])) : INDEX_NONE};
    const double Values[3]={double(Nation-CastFirstNation+1),double(Car+1),double(GridPos[Car])};
    const int32 First=int32(SpeechHash(Frame,Car+307,VoiceSeed)%3);
    for(int32 K=0;K<3;++K)
    {
        const int32 N=(First+K)%3;
        if(Slots[N]==INDEX_NONE || !HasCue(Cues[N],BroadcastMask)) continue;
        FParts Parts; Parts.Slot=Slots[N]; Parts.bForceCallout=true;
        if(PlayComposed(Cues[N],1,Frame,Car,Parts))
        {
            BackgroundSaid|=1u<<Car; ++BackgroundCount; LastFillAt=Frame;
            LastWhoAt=Frame; bLastWhoBio=false;
            if(WhoSaidAt.IsValidIndex(Car)) WhoSaidAt[Car]=Frame;
            TraceFact(Frame,Cues[N],Car,Slots[N],Values[N]);
            return true;
        }
        if(LastDropReason!=1) return false;
    }
    return false;
}

bool FRaceAudio::DispatchBio(int64 Frame,const FSimFrame& B,uint32 RaceLaps)
{
    // docs/driver-backstories.md 3.2: a fictional story about the driver on screen, once for each driver, in the
    // middle of the race only, with the analyst's note on it.
    const int32 Car=OnAir.Car;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    if(!bBioReady || RacePhase!=EPhase::Middle || bFinishHeard || Car<0 || Car>=Cars || (BioSaid&(1u<<Car)) ||
        BioCount>=(RaceLaps<=5 ? 3 : 4) || int64(B.SimTick-B.GreenTick)<90*SimFrameHz) return false;
    if(!RaceRoster::Find(Car) || B.Status[Car].run_state!=SIM_RUN_RUNNING || B.Status[Car].pit_phase!=SIM_PIT_RACING ||
        !HasCue(ECall::CastBio,BroadcastMask)) return false;
    if(Frame-LastBioAt<90*SimFrameHz || Frame-LastWhoAt<45*SimFrameHz || !WhoSaidAt.IsValidIndex(Car) ||
        Frame-WhoSaidAt[Car]<120*SimFrameHz) return false;
    // Not near an incident, and nothing urgent waiting.
    if(Frame-LastIncidentAt<30*SimFrameHz || Frame-LastKind[int32(ECall::CastContact)]<30*SimFrameHz ||
        Frame-LastKind[int32(ECall::CastYellow)]<30*SimFrameHz || Frame-IncidentSpokenAt[Car]<60*SimFrameHz ||
        PendingContact.bValid || PendingYellow.bValid || PendingStop.bValid || PendingRadio.Car!=INDEX_NONE) return false;
    // The fight on screen belongs to the battle calls.
    const int32 Other=OnAir.Car2;
    if(Other>=0 && Other<Cars && B.Status[Other].run_state==SIM_RUN_RUNNING && B.Status[Other].pit_phase==SIM_PIT_RACING)
    {
        int32 Front=Car, Back=Other;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1 && SameClass(Front,Back))
        {
            const double G=GapFact(Front,Back,B.SimTick);
            if(G>=0. && G<1.) return false;
        }
    }
    const int32 Kind=BioKindOf[Car], Option=BioOptionOf[Car];
    if(Kind<0 || Option<0) return false;
    // The analyst's note: one of two wordings by a hash of the frame, never one already used in this race.
    const int32 First=1+int32(SpeechHash(Frame,409+Car,VoiceSeed)&1);
    int32 Wording=0;
    for(int32 T=0;T<2 && !Wording;++T)
    {
        const int32 Try=1+((First-1+T)&1);
        if(!(BioNoteUsed&(1ull<<DriverBios::NoteBit(Kind,Option,Try)))) Wording=Try;
    }
    if(!Wording) return false;
    FParts Parts; Parts.BioWording=Wording; Parts.bNoCallout=true;
    if(PlayComposed(ECall::CastBio,1,Frame,Car,Parts))
    {
        BioSaid|=1u<<Car; ++BioCount; LastFillAt=LastBioAt=LastWhoAt=WhoSaidAt[Car]=Frame; bLastWhoBio=true;
        BioNoteUsed|=1ull<<DriverBios::NoteBit(Kind,Option,Wording);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_bio tick=%lld car=%d pool=%d kind=%d option=%d wording=%d lead=%d seed=%llu\n"),
                Frame,Car+1,RaceRoster::PoolIndexOf(Car)+1,Kind,Option,Wording,bLastBioLead ? 1 : 0,VoiceSeed);
        return true;
    }
    if(LastDropReason==1) BioSaid|=1u<<Car;   // a part is missing: do not try this driver again
    return false;
}

bool FRaceAudio::SpeakScoredTopic(ECall Cue,int32 T,int32 Car,FParts Parts,int32 Corner,double Value,int64 Frame,const FSimFrame& B,int32 Cars)
{
        Parts.bYield=true; Parts.Topic=T;
        if(!HasCue(Cue,BroadcastMask) || !PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        TopicAt[T]=Frame; ++TopicUses[T];
        if(Cue==ECall::CastGapDown || Cue==ECall::CastGapUp || Cue==ECall::CastGapDownHot) TraceFact(Frame,Cue,Car,Parts.Slot,Value);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_topic tick=%lld topic=%d corner=%d air_car=%d air_s=%.1f value=%.2f\n"),
                Frame,T,Corner,OnAir.Car+1,OnAir.Car>=0 && OnAir.Car<Cars ? B.Status[OnAir.Car].s : -1.,Value);
        return true;
}

void FRaceAudio::CancelStewardCamera()
{
    StewardCamera.Cancel();
    Wants.RemoveAll([](const FWant& W){return W.Source==EWant::Steward;});
}

void FRaceAudio::RefreshStewardCamera(int64 Frame,const FSimFrame& B)
{
    if(!Recording || !Recording->PenaltyTimeline())return;
    if(FSimAppOptions::Get().bNoPenalties || Speech!=ESpeech::Broadcast || ReplayVoice.bActive){
        CancelStewardCamera();return;
    }
    const auto Active=StewardCamera.Active;
    if(Active.Id && !StewardCamera.Keep(StewardCandidate(Frame,B,false,Active.Id,Active.Cue),B.SimTick))
        Wants.RemoveAll([](const FWant& W){return W.Source==EWant::Steward;});
    if(!StewardCamera.Active.Id && !StewardCandidate(Frame,B).Id){
        const auto C=StewardCandidate(Frame,B,false);
        if(StewardCamera.Start(C,B.SimTick) && (!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_steward_camera tick=%lld sim_tick=%llu id=%llu kind=%u car=%u known=%llu until=%llu\n"),
                Frame,B.SimTick,C.Id,C.Cue,C.Car+1,C.Known,StewardCamera.Until);
    }
    const auto& C=StewardCamera.Active;
    if(!C.Id)return;
    // Lower than passes and urgent scenes: the existing director may redirect
    // only a natural cut. Keep the shot while waiting for the actual line.
    Want(EWant::Steward,int32(C.Car),INDEX_NONE,C.Cue==RaceStewardSpeech::Review?68:72,false,Frame,0,
        Frame+int64(StewardCamera.Until-B.SimTick));
}

bool FRaceAudio::TryQuietSteward(int64 Frame,const FSimFrame& B)
{
    const auto& C=StewardCamera.Active;
    if(!C.Id || Busy(Frame) || Frame-ClipEndedAt<2.5*SimFrameHz ||
       PendingPass.bValid || PendingIncident.bValid || PendingFastest!=INDEX_NONE || PitCar!=INDEX_NONE ||
       Wants.ContainsByPredicate([Frame](const FWant& W){return W.bUrgent&&Frame<=W.Expiry&&Frame<=W.Deadline;}))return false;
    const auto OnScreen=StewardCandidate(Frame,B,true,C.Id,C.Cue);
    return OnScreen.Id && SpeakSteward(OnScreen,Frame,B);
}

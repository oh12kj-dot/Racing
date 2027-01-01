// What is said about one event: the grid, a pass, an incident, a replay and the end of the race.
#include "RaceAudio.h"
#include "RaceAudioCues.h"
#include "RaceRoster.h"
#include "SimRecording.h"
#include "TrackMesh.h"

#include "Algo/BinarySearch.h"

using namespace RaceCues;

void FRaceAudio::EndGridTalk()
{
    // The grid pictures are over. A line still sounding means they were skipped: it stops, and the opening call follows.
    if(Speech==ESpeech::Broadcast && Clip>=0 && GridFrame<ClipEndFrame)
    {
        FadeIndex=0; FadeOut.Reset();
        if(ActiveVoice && ClipIndex<ActiveVoice->PCM.Num())
        {
            FadeOut.Append(ActiveVoice->PCM.GetData()+ClipIndex,FMath::Min(Rate/12,ActiveVoice->PCM.Num()-ClipIndex));
            FadeBase=.72f*ClipGain;
        }
        Clip=INDEX_NONE; ActiveVoice=nullptr; QueuedVoice=nullptr; ClipIndex=0; ClipPriority=0;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_grid_cut tick=%lld until=%lld\n"),GridFrame,ClipEndFrame);
    }
    if(ClipEndFrame<0 || GridFrame<ClipEndFrame) ClipEndFrame=-1;
    GridFrame=0; GridCar=INDEX_NONE;
}

void FRaceAudio::DispatchGridTalk(int64 Frame,int64 ShowFrames,const FSimFrame& Grid,uint32 RaceLaps,int32 Shown,double ShownSince,double ShownLeft)
{
    // docs/commentary/design-contract-2.md 5. The announcer speaks 3 s and 13 s into the show (FRaceVenuePA::DispatchGrid);
    // a line goes after each, and ends before the next voice: 0.2 s before the announcer, 1.5 s before the race.
    if(!bGridTalk || Speech!=ESpeech::Broadcast || !HasCastSlots() || Frame>=0) return;
    if(ClipEndFrame==-1) ClipEndFrame=-36000;   // "nothing said yet" is a time before the show
    const int64 At=Frame+ShowFrames, SecondCall=13*SimFrameHz;
    const int32 Part=At<SecondCall ? 0 : 1;
    if((GridTold&(1<<Part)) || At<(Part==0 ? 6*SimFrameHz : 17*SimFrameHz-6) || Busy(Frame) || Frame<VenuePA.SpeakingUntil()+SimFrameHz/2) return;
    const int64 Until=Part==0 ? SecondCall-ShowFrames-SimFrameHz/5 : -SimFrameHz*3/2;
    const int32 PerFrame=Rate/SimFrameHz;
    const int64 Room=(Until-Frame)*PerFrame;   // in samples
    if(Room<Rate) { GridTold|=uint8(1<<Part); return; }
    GridCar=ShownSince>=.4 ? Shown : INDEX_NONE;
    // A driver's strong or weak point comes first: it can only be said while that car is in the picture.
    if(ShownLeft>=1. && DispatchAbilityGrid(Frame,Grid,GridCar,Room)) { GridTold|=uint8(1<<Part); return; }

    const auto Longest=[this](ECall Kind)
    {
        const int32 Cue=int32(Kind);
        const uint8 Mask=RequestedMask(Cue,ESpeech::Broadcast,INDEX_NONE);
        const uint8 Loaded=Mask && !BankClip(0,Cue,0,Mask).PCM.IsEmpty() ? Mask : 0;
        int32 N=0;
        for(int32 K=0;K<=MaxWordings;++K) N=FMath::Max(N,BankClip(0,Cue,K,Loaded).PCM.Num());
        return N;
    };
    const auto SlotLength=[this](int32 S)
    {
        const int32 I=S*2+((BroadcastMask&1)!=0 ? 1 : 0);
        return CastSlots.IsValidIndex(I) ? CastSlots[I].PCM.Num() : 0;
    };
    // Heard in the race before this one (older races have faded out of the saved counts).
    const auto HeardLast=[this](std::initializer_list<ECall> Cues)
    {
        if(!bHeardMemory) return false;
        for(const ECall C:Cues) for(int32 K=0;K<=MaxWordings;++K) if(HeardBefore.Get(int32(C),K)) return true;
        return false;
    };
    const ECall Weather=Wetness>.5f ? ECall::CastGridWet : ECall::CastGridDry;
    const ECall Format=SpokenLaps==5 ? ECall::CastGridFormat5 : SpokenLaps==8 ? ECall::CastGridFormat8 : ECall::Count;
    // Two cars next to each other in the first eight, from the hash.
    const int32 Place=1+int32(SpeechHash(0,733,VoiceSeed)%7);
    int32 First=INDEX_NONE, Next=INDEX_NONE;
    for(int32 C=0;C<FMath::Min(int32(Grid.CarCount),MaxCars);++C)
    {
        if(Grid.Status[C].run_state!=SIM_RUN_RUNNING) continue;
        if(int32(Grid.Status[C].position)==Place) First=C; else if(int32(Grid.Status[C].position)==Place+1) Next=C;
    }
    const int32 SlotA=CastPositionSlot(uint32(Place)), SlotB=CastPositionSlot(uint32(Place+1));
    // The story opens with the driver's name, which must be heard while the car is in the picture.
    const int32 Lead=Longest(ECall::CastGridBio)+Rate*12/100;
    const int32 Story=BioPresenter.IsValidIndex(GridCar) ? BioPresenter[GridCar].PCM.Num() : 0;
    const bool bLead=Story>0 && Lead+Story<=Room && double(Lead)/Rate+1.<=ShownLeft;

    using namespace RaceCommentary;
    FCandidate Cands[GridTopicCount];
    bool bHeard[GridTopicCount]={};
    int32 N=0;
    const auto Offer=[&](int32 Topic,double Score,int64 Length,bool bLast)
    {
        if(Length<=0 || Length>Room || (GridTopics&(1<<Topic))) return;
        bHeard[Topic]=bLast;
        Cands[N++]={Topic,bLast ? Score*.4 : Score};
    };
    if(HasCue(Weather,BroadcastMask)) Offer(GridWeather,Wetness>.5f ? 1.2 : .8,Longest(Weather),HeardLast({ECall::CastGridDry,ECall::CastGridWet}));
    if(Format!=ECall::Count && HasCue(Format,BroadcastMask)) Offer(GridFormat,.8,Longest(Format),HeardLast({ECall::CastGridFormat5,ECall::CastGridFormat8}));
    if(First!=INDEX_NONE && Next!=INDEX_NONE && HasCue(ECall::CastGridPair,BroadcastMask) && SlotLength(SlotA) && SlotLength(SlotB))
        Offer(GridPair,1.,int64(Longest(ECall::CastGridPair))+SlotLength(SlotA)+SlotLength(SlotB)+Rate*12/100,HeardLast({ECall::CastGridPair}));
    if(Part==1 && GridCar!=INDEX_NONE && HasCue(ECall::CastGridBio,BroadcastMask) && ShownLeft>=1.)
        Offer(GridBio,1.4,Story,HeardLast({ECall::CastGridBio}));
    // The series: which race it is, or where the leader of the standings starts, or how close the top two are.
    ECall Series=ECall::Count;
    int32 SeriesCar=INDEX_NONE, SeriesSlot=INDEX_NONE;
    if(bSeriesTalk && SeriesBefore)
    {
        const auto& S=*SeriesBefore;
        const int32 Top=S.Leader();
        ECall Options[3]; int32 Count=0;
        if(S.Races==0) Options[Count++]=ECall::CastSeriesOpen;
        else
        {
            if(S.Races==RaceSeries::Length-1) Options[Count++]=ECall::CastSeriesFinale;
            const int32 Start=Top>=0 && Top<int32(Grid.CarCount) ? int32(Grid.Status[Top].position) : 0;
            if(Start>0) Options[Count++]=Start==1 ? ECall::CastSeriesPole : ECall::CastSeriesGrid;
            int32 Second=INDEX_NONE;
            for(int32 C=0;C<MaxCars;++C) if(S.Standing(C)==2) Second=C;
            if(Second!=INDEX_NONE && S.Points(Top)-S.Points(Second)<RaceSeries::PointsFor(1,false)) Options[Count++]=ECall::CastSeriesTight;
        }
        if(Count) Series=Options[SpeechHash(0,751,VoiceSeed)%uint64(Count)];
        if(Series==ECall::CastSeriesPole || Series==ECall::CastSeriesGrid) SeriesCar=Top;
        if(Series==ECall::CastSeriesGrid) SeriesSlot=CastPositionSlot(Grid.Status[Top].position);
        if(Series!=ECall::Count && HasCue(Series,BroadcastMask) && (SeriesSlot==INDEX_NONE || SlotLength(SeriesSlot)))
            Offer(GridSeries,2.,int64(Longest(Series))+(SeriesSlot==INDEX_NONE ? 0 : SlotLength(SeriesSlot)+Rate*8/100),false);
    }
    // The first line is never about what the last race opened with, so the same two topics do not come twice running.
    if(Part==0)
    {
        int32 Kept=0;
        for(int32 I=0;I<N;++I) if(!bHeard[Cands[I].Id]) Cands[Kept++]=Cands[I];
        if(Kept) N=Kept;
    }
    while(N>0)
    {
        const int32 I=PickWeighted(Cands,N,SpeechHash(-1-Part,739+N,VoiceSeed),0.);
        const int32 Topic=Cands[I].Id;
        Cands[I]=Cands[--N];
        FParts Parts; Parts.bNoCallout=true;
        ECall Cue=Topic==GridWeather ? Weather : Topic==GridFormat ? Format : Topic==GridPair ? ECall::CastGridPair : Topic==GridSeries ? Series : ECall::CastGridBio;
        if(Topic==GridSeries) Parts.Slot=SeriesSlot;
        if(Topic==GridPair) { Parts.Slot=SlotA; Parts.Slot2=SlotB; }
        if(Topic==GridBio) { Parts.bGridBio=true; Parts.bGridLead=bLead; }
        if(!PlayComposed(Cue,1,Frame,Topic==GridBio ? GridCar : INDEX_NONE,Parts)) continue;
        GridTold|=uint8(1<<Part); GridTopics|=uint8(1<<Topic);
        const bool bTrace=!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty();
        if(bTrace)
            VoiceTrace+=FString::Printf(TEXT("voice_grid tick=%lld part=%d topic=%d cue=%d end=%lld until=%lld pa_until=%lld shown=%d shown_left=%.2f lead=%d first=%d next=%d place=%d heard=%d\n"),
                Frame,Part+1,Topic,int32(Cue),ClipEndFrame,Until,VenuePA.SpeakingUntil(),Shown+1,ShownLeft,Topic==GridBio && bLead ? 1 : 0,
                Topic==GridPair ? First+1 : 0,Topic==GridPair ? Next+1 : 0,Topic==GridPair ? Place : 0,bHeard[Topic] ? 1 : 0);
        if(Topic==GridSeries) { const RaceSeries::FRace Order=SeriesOrder(Grid); TraceSeries(Frame,Cue,SeriesCar,INDEX_NONE,&Order); }
        if(Topic==GridBio) { BioSaid|=1u<<GridCar; if(WhoSaidAt.IsValidIndex(GridCar)) WhoSaidAt[GridCar]=Frame; }
        if(Topic==GridPair && bStorylines)
            for(const int32 C:{First,Next})
            {
                // The cars picked out here are paid off like the big mover: two places up or a top three, later on.
                const int32 Pos=int32(Grid.Status[C].position);
                StoryLedger.Setup(C,EStory::Grid,Frame,Pos);
                if(bTrace) VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=2 step=1 position=%d grid=%d\n"),Frame,C+1,Pos,Pos);
            }
        return;
    }
}

FRaceAudio::FPassEvidence FRaceAudio::GatherPassEvidence(int32 Car,int32 Opp,int64 Frame) const
{
    // docs/commentary-phase456.md 2.2 and 2.3: everything is read back from the recording.
    FPassEvidence E;
    if(!Recording || !Geometry || Corners.IsEmpty() || Frame<1 || Frame>=Recording->NumPublished()) return E;
    const double L=Geometry->Length;
    const auto St=[&](int64 F,int32 C)->const SimCarStatus&{ return Recording->Get(F).Status[C]; };
    const auto Ahead=[&](int64 F)
    {
        const auto& C=St(F,Car); const auto& O=St(F,Opp);
        if(C.laps!=O.laps) return C.laps>O.laps;
        return Geometry->Delta(O.s,C.s)>0.;
    };
    const int64 Floor=FMath::Max<int64>(0,Frame-12*SimFrameHz);
    int64 Swap=-1;
    for(int64 F=Frame;F>=Floor;--F) if(!Ahead(F)) { Swap=F+1; break; }
    if(Swap<0 || Swap>Frame) return E;
    E.bValid=true; E.SwapTick=Swap; E.SwapS=St(Swap,Car).s;
    const int64 Back=FMath::Max<int64>(0,Swap-12*SimFrameHz);   // the brake and exit evidence reaches back from the swap, not from the call
    // Zone of the swap: entry [s0-150, apex], exit (apex, s1+150]; the nearer apex wins an overlap.
    const double Ss=E.SwapS; int32 Best=INDEX_NONE; double BestD=1.e9;
    for(int32 K=0;K<Corners.Num();++K)
    {
        const auto& C=Corners[K];
        const double Da=Geometry->Delta(C.Apex,Ss);          // + after the apex
        const double Ds0=Geometry->Delta(C.S0-RaceCorners::ApproachM,Ss);
        const double De=Geometry->Delta(C.S1+RaceCorners::ExitM,Ss);
        const bool bEntry=Da<=0. && Ds0>=0., bExit=Da>0. && De<=0.;
        if((bEntry || bExit) && FMath::Abs(Da)<BestD) { BestD=FMath::Abs(Da); Best=K; E.Part=bEntry ? 1 : 2; }
    }
    if(Best!=INDEX_NONE)
    {
        const auto& C=Corners[Best]; E.Corner=C.Id;
        const double D=(St(Swap,Car).t-St(Swap,Opp).t)*C.Dir;
        E.SideM=D; E.Side=D>=.8 ? 1 : (D<=-.8 ? 2 : 0);
    }
    // The corner before the swap point, for the exit and tow evidence.
    int32 Prev=INDEX_NONE; double PrevD=1.e9;
    for(int32 K=0;K<Corners.Num();++K)
    {
        const double D=Geometry->Delta(Corners[K].S1,Ss);
        if(D>=0. && D<PrevD) { PrevD=D; Prev=K; }
    }
    const auto CrossFrame=[&](int32 C,double S)->int64
    {
        for(int64 F=Swap;F>=Back;--F) if(Geometry->Delta(S,St(F,C).s)<0.) return F+1;
        return -1;
    };
    if(Prev!=INDEX_NONE && PrevD<=450.)
    {
        const int64 FC=CrossFrame(Car,Corners[Prev].S1), FO=CrossFrame(Opp,Corners[Prev].S1);
        if(FC>=0 && FO>=0 && FC<=Recording->NumPublished()-1)
        {
            E.ExitDv=St(FC,Car).speed_mps-St(FO,Opp).speed_mps;
            E.TowGap=double(FC-FO)/SimFrameHz;
        }
    }
    if(Best!=INDEX_NONE && E.Part==1)
    {
        const auto& C=Corners[Best];
        const auto FirstBrake=[&](int32 Who)->double
        {
            double At=-1.;
            for(int64 F=Swap;F>=Back;--F)
            {
                const double Ds=Geometry->Delta(C.S0-300.,St(F,Who).s);
                if(Ds<0.) break;
                if(Geometry->Delta(C.Apex,St(F,Who).s)>0.) continue;
                if(Recording->Get(F).Pedals[Who].brake>=.3) At=St(F,Who).s;
            }
            return At;
        };
        E.BrakeC=FirstBrake(Car); E.BrakeO=FirstBrake(Opp);
    }
    E.bThrottle=true;
    for(int64 F=FMath::Max<int64>(0,Swap-2*SimFrameHz);F<Swap;++F)
        if(Recording->Get(F).Pedals[Car].throttle<.95 || Recording->Get(F).Pedals[Opp].throttle<.95) { E.bThrottle=false; break; }
    const int64 Before=FMath::Max<int64>(0,Swap-SimFrameHz);
    E.bInline=FMath::Abs(St(Before,Car).t-St(Before,Opp).t)<1.2;
    if(Best!=INDEX_NONE && E.Part==1 && E.BrakeC>=0. && E.BrakeO>=0. && Geometry->Delta(E.BrakeO,E.BrakeC)>=8.) E.Why=1;   // the passing car braked 8 m or more further on
    else if(((Best!=INDEX_NONE && E.Part==2) || (Best==INDEX_NONE && Prev!=INDEX_NONE && PrevD<=400.)) && E.ExitDv>=1.5) E.Why=2;
    else if(bAoyama() && Best==INDEX_NONE && E.TowGap>=0. && E.TowGap<=.6 && E.ExitDv<1.5 && E.ExitDv>-999. && E.bThrottle && E.bInline) E.Why=3;
    return E;
}

bool FRaceAudio::PlayPass(int32 Car,int32 Opp,int64 Frame,const FSimFrame& B,double GapSeconds)
{
    // docs/commentary-phase456.md 2.2-2.4: where the pass happened, on which side and, when the recording backs it, why.
    // The evidence is gathered at the first attempt: a pass that waits for its car to show must not lose its swap to the look-back.
    if(!(EvidenceCar==Car && EvidenceOpp==Opp && EvidenceCache.bValid && Frame-EvidenceFrame<=40*SimFrameHz))
    {
        EvidenceCache=GatherPassEvidence(Car,Opp,Frame); EvidenceCar=Car; EvidenceOpp=Opp; EvidenceFrame=Frame;
    }
    const FPassEvidence E=EvidenceCache;
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_where tick=%lld car=%d opp=%d valid=%d swap_tick=%lld swap_s=%.1f corner=%d part=%d side=%d d_m=%.2f brake_c=%.1f brake_o=%.1f exit_dv=%.2f tow_gap=%.2f thr_ok=%d inline=%d why=%d\n"),
            Frame,Car+1,Opp+1,E.bValid,E.SwapTick,E.SwapS,E.Corner,E.Part,E.Side,E.SideM,E.BrakeC,E.BrakeO,E.ExitDv,E.TowGap,E.bThrottle,E.bInline,E.Why);
    if(E.bValid && E.Part!=0 && E.Corner>0 && !PassNotes.ContainsByPredicate([&](const FPassNote& N){ return N.Car==Car && N.Tick==E.SwapTick; }))
        PassNotes.Add({Car,E.Corner,E.Part,E.SwapTick});
    const ECall WhyCues[4]={ECall::Count,ECall::CastWhyBrake,ECall::CastWhyExit,ECall::CastWhyTow};
    const auto WhyFollow=[&]()->ECall{ return E.Why>0 && HasCue(WhyCues[E.Why],BroadcastMask) ? WhyCues[E.Why] : ECall::Count; };
    const uint32 Position=B.Status[Car].position;
    const ECall Front=HotOr(ECall::CastPassFrontHot,ECall::CastPassFront,GapSeconds<(RacePhase==EPhase::Closing ? .9 : .6),Frame);
    if(Position<=3 && !(Front==ECall::CastPassFront && E.bValid))
    {
        // The hot line keeps its shout; the plain front-running line gives way to the one that says where.
        FParts Hot; Hot.Follow=WhyFollow(); Hot.Car2=Opp;
        return PlayComposed(Front,2,Frame,Car,Hot);
    }
    if(E.bValid && RaceRoster::Find(Car) && HasCue(ECall::CastPassWhere,BroadcastMask))
    {
        FParts Parts; Parts.bForceCallout=true; Parts.Follow=WhyFollow();
        int32 Place=INDEX_NONE;
        if(bAoyama() && E.Part==0) Place=CastDownStraight;
        else if(bAoyama() && E.Corner>=1 && E.Corner<=10) Place=(E.Part==1 ? CastFirstTurnIn : CastFirstTurnOut)+E.Corner-1;
        const int32 Side=E.Part!=0 ? (E.Side==1 ? CastSideInside : E.Side==2 ? CastSideOutside : INDEX_NONE) : INDEX_NONE;
        if(Place!=INDEX_NONE || Side!=INDEX_NONE)
        {
            if(Side!=INDEX_NONE) { Parts.Slot=Side; Parts.Slot2=Place; }
            else Parts.Slot=Place;
            if(PlayComposed(ECall::CastPassWhere,2,Frame,Car,Parts)) return true;
            if(LastDropReason!=1) return false;
        }
    }
    // Composed form for the upper midfield: "Smith. Up into P5."
    if(Position<=10 && RaceRoster::Find(Car) && Frame-BroadcastLastName[Car]>=75*SimFrameHz &&
        (SpeechHash(Frame,Car+211,VoiceSeed)&1)==0 && HasCue(ECall::CastUpInto,BroadcastMask))
    {
        FParts Parts; Parts.Slot=CastPositionSlot(Position); Parts.Follow=WhyFollow();
        if(PlayComposed(ECall::CastUpInto,2,Frame,Car,Parts)) { TraceFact(Frame,ECall::CastUpInto,Car,Parts.Slot,Position); return true; }
        if(LastDropReason!=1) return false;
    }
    FParts Parts; Parts.Follow=WhyFollow();
    return PlayComposed(ECall::CastPass,2,Frame,Car,Parts);
}

void FRaceAudio::TakeIncidentNotes(int64 Frame,const FSimFrame& B)
{
    for(int32 N=Algo::LowerBoundBy(Notes,Frame,&FRaceIncidentNote::Frame);N<Notes.Num() && Notes[N].Frame==Frame;++N)
    {
        const FRaceIncidentNote& Note=Notes[N];
        const int32 Car=Note.Car;
        if(Car<0 || Car>=MaxCars || Car>=int32(B.CarCount)) continue;
        const uint32 Position=B.Status[Car].position;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_note tick=%lld car=%d kind=%d minor=%d dnf=%d air=%d position=%u car2=%d\n"),
                Frame,Car+1,int32(Note.Kind),Note.bMinor,int32(Note.Dnf),OnAir.Shows(Car),Position,Note.Car2+1);
        if(Note.Kind==FRaceIncidentNote::End)
        {
            if(PendingIncident.Car==Car && PendingIncident.Kind==FRaceIncidentNote::Slow) PendingIncident.bValid=false;
            if(Frame-IncidentSpokenAt[Car]<=20*SimFrameHz) BackAt[Car]=Frame;
            continue;
        }
        if(Note.Kind==FRaceIncidentNote::Turned)
        {
            if(PendingIncident.bValid && PendingIncident.Car==Car && PendingIncident.Kind==FRaceIncidentNote::Spin &&
                Frame-PendingIncident.Frame<=SimFrameHz*3/2) PendingIncident.bTurned=true;
            continue;
        }
        // Common gaps item 3: these two have calls of their own and never replace the incident above.
        if(Note.Kind==FRaceIncidentNote::Contact)
        {
            if(Note.Car2>=0 && Note.Car2<MaxCars && Note.Car2<int32(B.CarCount) && Note.Car2!=Car)
                PendingContact={true,Car,Note.Car2,Frame};
            continue;
        }
        if(Note.Kind==FRaceIncidentNote::Yellow)
        {
            if(!(YellowSaid&(1u<<Car))) PendingYellow={true,Car,INDEX_NONE,Frame};
            continue;
        }
        BackAt[Car]=-36000; // in trouble again
        // Retirement, then spin, big excursion, crawling, small excursion; the front five first within each.
        const int32 Base=Note.Kind==FRaceIncidentNote::Retired ? 5 : Note.Kind==FRaceIncidentNote::Spin ? 4
            : Note.Kind==FRaceIncidentNote::Off && !Note.bMinor ? 3 : Note.Kind==FRaceIncidentNote::Slow ? 2 : 1;
        const int32 Rank=Base*2+(Position>0 && Position<=5);
        if(PendingIncident.bValid && Rank<PendingIncident.Rank) continue;
        PendingIncident={true,Note.bMinor,false,Car,Rank,Note.Kind,Note.Dnf,Frame};
    }
}

void FRaceAudio::DispatchIncidents(int64 Frame,const FSimFrame& B)
{
    // "And they're going again", once the reported car is really back up to speed.
    for(int32 Car=0;Car<FMath::Min(int32(B.CarCount),MaxCars);++Car)
    {
        if(BackAt[Car]<0) continue;
        const auto& S=B.Status[Car];
        if(Frame-BackAt[Car]>8*SimFrameHz || S.run_state!=SIM_RUN_RUNNING) { BackAt[Car]=-36000; continue; }
        if(Frame-IncidentSpokenAt[Car]<4*SimFrameHz || !OnAir.Shows(Car) || S.pit_phase!=SIM_PIT_RACING ||
            S.speed_mps<15. || Busy(Frame)) continue;
        FParts Parts; Parts.bForceCallout=true;
        const bool bDown=S.position>=uint32(SpokenPosition[Car])+2 && CastPositionSlot(S.position)!=INDEX_NONE;
        const ECall Cue=bDown ? ECall::CastDownTo : ECall::CastBackUnderway;
        if(bDown) Parts.Slot=CastPositionSlot(S.position);
        if(PlayComposed(Cue,2,Frame,Car,Parts))
        {
            if(bDown) TraceFact(Frame,Cue,Car,Parts.Slot,S.position);
            BackAt[Car]=-36000; LastIncidentAt=Frame;
        }
        else if(LastDropReason==1) BackAt[Car]=-36000;
    }
    // Common gaps item 3: "And they've touched!" with both cars on screen, a second after the touch so that a
    // spin it causes is called instead; and the yellow flag once for each stopped car. Neither holds up the
    // incident calls: they wait 12 s after one but do not make the next one wait.
    if(PendingContact.bValid)
    {
        auto& C=PendingContact;
        const int32 Key=FMath::Min(C.Car,C.Car2)*MaxCars+FMath::Max(C.Car,C.Car2);
        const int64* Said=ContactSaid.Find(Key);
        const bool bCovered=PendingIncident.bValid && (PendingIncident.Car==C.Car || PendingIncident.Car==C.Car2);
        if(Frame-C.Frame>4*SimFrameHz || bCovered || (Said && Frame-*Said<90*SimFrameHz)
            || (Recording && Recording->PenaltyTimeline() && !PenaltyTalk.ContactAllowed(C.Car,C.Car2,B.SimTick))) C.bValid=false;
        else if(Frame-C.Frame>=SimFrameHz && OnAir.Shows(C.Car) && OnAir.Shows(C.Car2) && !Busy(Frame) &&
            Frame-LastIncidentAt>=12*SimFrameHz && Frame-IncidentSpokenAt[C.Car]>=45*SimFrameHz &&
            Frame-IncidentSpokenAt[C.Car2]>=45*SimFrameHz)
        {
            FParts Parts; Parts.bForceCallout=true; Parts.Car2=C.Car2;
            if(PlayComposed(ECall::CastContact,2,Frame,C.Car,Parts))
            {
                ContactSaid.Add(Key,Frame);C.bValid=false;
                if(Recording && Recording->PenaltyTimeline()){
                    PenaltyTalk.NoteContact(C.Car,C.Car2,B.SimTick);
                    if(!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_steward_contact tick=%lld sim_tick=%llu car=%d opp=%d replay=0\n"),Frame,B.SimTick,C.Car+1,C.Car2+1);
                }
            }
            else if(LastDropReason==1) C.bValid=false;
        }
    }
    if(PendingYellow.bValid)
    {
        auto& Y=PendingYellow;
        if(Frame-Y.Frame>20*SimFrameHz || (YellowSaid&(1u<<Y.Car))) Y.bValid=false;
        else if(!PendingIncident.bValid && !PendingContact.bValid && !Busy(Frame) && Frame-ClipEndedAt>=SimFrameHz &&
            Frame-LastIncidentAt>=12*SimFrameHz)
        {
            if(PlaySpeech(ECall::CastYellow,2,Frame,Y.Car)) { YellowSaid|=1u<<Y.Car; Y.bValid=false; }
            else if(LastDropReason==1) Y.bValid=false;
        }
    }
    auto& P=PendingIncident;
    if(!P.bValid) return;
    const auto& S=B.Status[P.Car];
    const bool bRetired=P.Kind==FRaceIncidentNote::Retired, bSpin=P.Kind==FRaceIncidentNote::Spin;
    const bool bMinor=P.Kind==FRaceIncidentNote::Off && P.bMinor;
    const int64 Age=Frame-P.Frame;
    const int64 Window=int64(bRetired ? 15 : P.Kind==FRaceIncidentNote::Slow ? 8 : bMinor ? 3 : 5)*SimFrameHz;
    if(Age>Window || (!bRetired && S.run_state!=SIM_RUN_RUNNING)) { P.bValid=false; return; }
    if(bSpin && !P.bTurned && Age<SimFrameHz*3/2) return; // wait to see whether the car comes right round
    if(!OnAir.Shows(P.Car)) return;
    if(P.Kind==FRaceIncidentNote::Slow && S.pit_phase!=SIM_PIT_RACING) { P.bValid=false; return; }
    if(Frame-LastIncidentAt<12*SimFrameHz || (!bRetired && Frame-IncidentSpokenAt[P.Car]<45*SimFrameHz)) return;
    if(bMinor && (OnAir.Car!=P.Car || Busy(Frame) || Frame-ClipEndedAt<6*SimFrameHz || Frame-LastMinorAt<90*SimFrameHz ||
        Frame-LastPassClassAt<20*SimFrameHz)) return;
    // A front-running pass already waiting goes first.
    if(PendingPass.bValid && B.Status[PendingPass.Car].position<=3) return;
    const ECall Cue=bRetired ? (P.Dnf==SIM_DNF_BEACHED ? ECall::CastRetiredGravel : ECall::CastRetired)
        : bSpin ? (P.bTurned ? ECall::CastSpin : ECall::CastMoment)
        : P.Kind==FRaceIncidentNote::Slow ? ECall::CastSlowCar
        : bMinor ? ECall::CastOffTrackMinor : ECall::CastOffTrack;
    FParts Parts; Parts.bForceCallout=true;
    if(PlayComposed(Cue,2,Frame,P.Car,Parts))
    {
        LastIncidentAt=Frame;
        if(bMinor) LastMinorAt=Frame;
        IncidentSpokenAt[P.Car]=bRetired ? -36000 : Frame;
        SpokenPosition[P.Car]=uint8(FMath::Min<uint32>(S.position,100u));
        BackAt[P.Car]=-36000;
        P.bValid=false;
    }
    else if(LastDropReason==1) P.bValid=false;
}

void FRaceAudio::SetReplay(const FBroadcastReplay::FClip* Shown,double LiveSeconds,bool bRecap,int32 Broke)
{
    const bool bOn=Shown && !bRecap;
    bRecapShown=Shown && bRecap;
    if(!bOn)
    {
        if(ReplayVoice.bActive && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_replay_end live=%.2f start=%.2f cue=%d played=%d frames=%d last_picture=%.2f v0=%.2f last_drop=%d recap=%d carried=%d broke=%d\n"),
                LiveSeconds,ReplayVoice.Start,ReplayVoice.Cue,ReplayVoice.bPlayed,ReplayVoice.Frames,ReplayVoice.LastPicture,ReplayVoice.V0,ReplayVoice.LastDrop,bRecap,ReplayVoice.bCarried,Broke);
        if(ReplayVoice.bActive && bIncidentReplay && !bRecap && ReplayVoice.LastPicture>=ReplayVoice.End-.1)
            ReplayBackAt=FMath::FloorToInt64(LiveSeconds*SimFrameHz+1.e-7);
        ReplayVoice.bActive=false;
        return;
    }
    if(!ReplayVoice.bActive || FMath::Abs(ReplayVoice.Start-Shown->Start)>1.e-6 || ReplayVoice.Car!=Shown->Pass.Car || ReplayVoice.Opp!=Shown->Pass.Opp)
    {
        ReplayVoice={};
        ReplayVoice.bActive=true; ReplayVoice.Start=Shown->Start; ReplayVoice.End=Shown->End; ReplayVoice.SwapT=Shown->Pass.SwapT;
        ReplayVoice.Car=Shown->Pass.Car; ReplayVoice.Opp=Shown->Pass.Opp; ReplayVoice.Kind=Shown->Kind;
    }
    ReplayVoice.Live=LiveSeconds;
}

int32 FRaceAudio::IncidentReplayCue(int64 Live,int32& Skip) const
{
    // What the clip shows, from the notes inside it; a note after its end only takes a claim away.
    const auto& R=ReplayVoice;
    const int64 At=FMath::RoundToInt64(R.SwapT*SimFrameHz), End=FMath::FloorToInt64(R.End*SimFrameHz);
    bool bOut=false, bLater=false, bOn=false;
    for(int32 N=Algo::LowerBoundBy(Notes,At,&FRaceIncidentNote::Frame);N<Notes.Num() && Notes[N].Frame<=Live;++N)
    {
        const auto& Note=Notes[N];
        if(Note.Car!=R.Car && (R.Opp<0 || Note.Car!=R.Opp)) continue;
        const bool bTrouble=Note.Kind==FRaceIncidentNote::Spin || Note.Kind==FRaceIncidentNote::Slow || Note.Kind==FRaceIncidentNote::Retired ||
            (Note.Kind==FRaceIncidentNote::Off && !Note.bMinor);
        if(Note.Frame>End) { bLater|=bTrouble; continue; }
        bOut|=bTrouble;
        if(Note.Kind==FRaceIncidentNote::End) bOn=true; else if(bTrouble) bOn=false;
    }
    if(bOn && Recording && End<Recording->NumPublished())
        bOn=Recording->Get(End).Status[R.Car].speed_mps>5.;
    Skip=-1;
    if(R.Kind==FReplayIncident::Contact)
    {
        if(bOut) return int32(ECall::CastReplayContactOut);
        if(bLater) Skip=2;   // "both carry on" is not the whole story
        return int32(ECall::CastReplayContact);
    }
    if(R.Kind==FReplayIncident::Off) return int32(bOn ? ECall::CastReplayOffOn : ECall::CastReplayOff);
    return int32(bOn ? ECall::CastReplaySpinOn : ECall::CastReplaySpin);
}

void FRaceAudio::DispatchReplay(const FSimRecording& Rec,int64 I,double PictureSeconds)
{
    auto& R=ReplayVoice;
    Recording=&Rec;
    ++R.Frames; R.LastPicture=PictureSeconds;
    const bool bRecordedContact=Rec.PenaltyTimeline() && R.Kind==FReplayIncident::Contact && R.Car>=0 && R.Opp>=0;
    const int64 LiveFrame=BroadcastPictureFrame(R.Live+FMath::Max(0.,PictureSeconds-R.Start),SimFrameHz,Rec.NumPublished());
    const uint64 ActualLiveTick=LiveFrame>=0?Rec.Get(LiveFrame).SimTick:0;
    if(bRecordedContact && !PenaltyTalk.ContactAllowed(R.Car,R.Opp,ActualLiveTick)) {R.bDecided=true;R.Outcome=1;return;}
    if(!R.bDecided)
    {
        R.bDecided=true;
        const int32 Car=R.Car, Opp=R.Opp;
        const bool bIncident=R.Kind!=FReplayIncident::Pass;
        FPassEvidence E;
        if(!bIncident && Car>=0 && Opp>=0 && Car<MaxCars && Opp<MaxCars && Geometry && !Corners.IsEmpty())
            E=GatherPassEvidence(Car,Opp,FMath::Clamp<int64>(int64((R.SwapT+.5)*SimFrameHz),0,Rec.NumPublished()-1));
        ECall Cue=E.Why==1 ? ECall::CastReplayBrake : E.Why==2 ? ECall::CastReplayExit : E.Why==3 ? ECall::CastReplayTow
            : (E.Part!=0 && E.Side==1) ? ECall::CastReplayInside : (E.Part!=0 && E.Side==2) ? ECall::CastReplayOutside : ECall::CastReplayPlain;
        int32 Skip=-1;
        if(bIncident) Cue=ECall(IncidentReplayCue(FMath::FloorToInt64(R.Live*SimFrameHz),Skip));
        const uint8 M=RequestedMask(int32(Cue),ESpeech::Broadcast,INDEX_NONE);
        // The first wording that fits between the swap and the end of the clip; then the plain line; else nothing.
        const auto Fit=[&](ECall C,int32& K,double& V0,bool bFresh)
        {
            const uint8 Mask=RequestedMask(int32(C),ESpeech::Broadcast,INDEX_NONE);
            const int32 First=int32(SpeechHash(int64(R.SwapT*SimFrameHz),int32(C)+7,VoiceSeed)%uint64(1+MaxWordings));
            const int32 Index=int32(C)-int32(ECall::CastReplayBrake);
            const bool bTracked=Index>=0 && Index<6;
            for(int32 N=0;N<=MaxWordings;++N)
            {
                const int32 W=(First+N)%(1+MaxWordings);
                const auto& Said=BankClip(0,int32(C),W,Mask);
                if(Said.PCM.IsEmpty() || W==Skip) continue;
                if(bIncident && bFresh && RecentReplay.Contains(int32(C)*16+W)) continue;
                if(bFresh && bTracked && (ReplayUsed[Index]&(1u<<W))) continue;   // a wording is used once per race while another fits
                const double D=double(Said.PCM.Num())/Rate;
                const double Hi=R.End-.2-D, Lo=R.Start+.4;
                if(Hi<Lo) continue;
                K=W; V0=FMath::Clamp(bIncident ? R.SwapT+.3 : R.SwapT+.8-D,Lo,Hi);   // an incident is seen first, then described
                return true;
            }
            return false;
        };
        int32 K=-1; double V0=0.;
        int32 Outcome=3;
        if(!BankClip(0,int32(Cue),0,M).PCM.IsEmpty())
        {
            if(Fit(Cue,K,V0,true) || Fit(Cue,K,V0,false)) Outcome=0;
            else if(!bIncident && Cue!=ECall::CastReplayPlain && (Fit(ECall::CastReplayPlain,K,V0,true) || Fit(ECall::CastReplayPlain,K,V0,false))) { Cue=ECall::CastReplayPlain; Outcome=0; }
            else Outcome=1;
        }
        R.Cue=int32(Cue); R.Wording=K; R.V0=V0; R.Outcome=Outcome;
        // About half of the replays open with a word, when it ends before the line begins.
        const uint64 IntroHash=SpeechHash(int64(R.SwapT*SimFrameHz),613,VoiceSeed);
        if(bIncidentReplay && Outcome==0 && (IntroHash&1))
        {
            const uint8 Mask=RequestedMask(int32(ECall::CastReplayIntro),ESpeech::Broadcast,INDEX_NONE);
            for(int32 N=0;N<4 && R.Intro<0;++N)
            {
                const int32 W=int32((IntroHash>>8)+N)&3;
                const auto& Said=BankClip(0,int32(ECall::CastReplayIntro),W,Mask);
                if(!Said.PCM.IsEmpty() && !RecentReplay.Contains(int32(ECall::CastReplayIntro)*16+W) &&
                    R.Start+.2+double(Said.PCM.Num())/Rate+.35<=V0) R.Intro=W;
            }
        }
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_replay live=%.2f start=%.2f end=%.2f swap=%.2f car=%d opp=%d valid=%d why=%d side=%d cue=%d wording=%d v0=%.2f outcome=%d kind=%d intro=%d\n"),
                R.Live,R.Start,R.End,R.SwapT,Car+1,Opp+1,E.bValid,E.Why,E.Side,R.Cue,K,V0,Outcome,int32(R.Kind),R.Intro);
    }
    const auto Used=[this](int32 C,int32 W) { RecentReplay.Add(C*16+W); if(RecentReplay.Num()>8) RecentReplay.RemoveAt(0); };
    if(R.Intro>=0 && !R.bIntroSaid && PictureSeconds>=R.Start+.2)
    {
        R.bIntroSaid=true;
        ForcedOpeningWording=R.Intro;
        FParts Word; Word.bNoCallout=true;
        if(PlayComposed(ECall::CastReplayIntro,3,I,INDEX_NONE,Word)) Used(int32(ECall::CastReplayIntro),R.Intro);
        ForcedOpeningWording=INDEX_NONE;
    }
    if(R.Outcome!=0 || R.bPlayed || PictureSeconds<R.V0) return;
    ForcedOpeningWording=R.Wording;
    FParts Parts; Parts.bNoCallout=true;
    const bool bSpoke=PlayComposed(ECall(R.Cue),3,I,INDEX_NONE,Parts);
    ForcedOpeningWording=INDEX_NONE;
    if(bSpoke) { R.bPlayed=true;
        if(bRecordedContact){
            PenaltyTalk.NoteContact(R.Car,R.Opp,ActualLiveTick);
            if(!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_steward_contact tick=%lld sim_tick=%llu car=%d opp=%d replay=1\n"),LiveFrame,ActualLiveTick,R.Car+1,R.Opp+1);
        }
        Used(R.Cue,R.Wording); const int32 Index=R.Cue-int32(ECall::CastReplayBrake); if(Index>=0 && Index<6 && R.Wording>=0) ReplayUsed[Index]|=uint8(1u<<R.Wording); } else { R.LastDrop=LastDropReason; if(LastDropReason!=2) R.Outcome=1; }
}

void FRaceAudio::DispatchWrapUp(int64 Frame,const FSimFrame& A,const FSimFrame& B)
{
    if(!bFinishHeard || !HasCastSlots()) return;
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    // Second and third are taken as they cross the line, never from the order at the flag.
    for(int32 C=0;C<Cars;++C)
    {
        if(C==WrapWinner || B.Status[C].laps<=A.Status[C].laps) continue;
        if(B.Status[C].position==2 && WrapSecond==INDEX_NONE) { WrapSecond=C; SecondTick=B.SimTick; }
        else if(B.Status[C].position==3 && WrapThird==INDEX_NONE) { WrapThird=C; ThirdTick=B.SimTick; }
    }
    if(WrapWinner==INDEX_NONE || B.SimTick<FinishTick) return;
    const int64 Since=int64(B.SimTick-FinishTick);
    // Stage 1 C: the lines of this race go into the saved memory once the race is over.
    if(Since>=115*SimFrameHz) SaveHeardMemory();
    // Ask for the car each pending wrap-up line is about. Second and third stay good for 10 s after crossing.
    const int64 Crossed=WrapStage==2 ? int64(SecondTick) : WrapStage==3 ? ThirdTick : 0;
    if(WrapStage==0 && Since<=30*SimFrameHz) Want(EWant::Winner,WrapWinner,INDEX_NONE,80,true,Frame,0,Frame+30*SimFrameHz-Since);
    else if((WrapStage==2 && WrapSecond!=INDEX_NONE) || (WrapStage==3 && WrapThird!=INDEX_NONE))
    {
        const int64 Left=Crossed+10*SimFrameHz-int64(B.SimTick);
        if(Left<0) { ++WrapStage; return; }
        Want(WrapStage==2 ? EWant::Second : EWant::Third,WrapStage==2 ? WrapSecond : WrapThird,INDEX_NONE,70,true,Frame,0,Frame+Left);
    }
    if(Busy(Frame) || Frame-ClipEndedAt<SimFrameHz*6/5) return;
    const double Margin=WrapSecond!=INDEX_NONE ? double(SecondTick-FinishTick)/SimFrameHz : -1.;
    const auto Say=[&](ECall Cue,int32 Car,const FParts& Parts)
    {
        if(PlayComposed(Cue,3,Frame,Car,Parts)) { ++WrapStage; return; }
        if(LastDropReason==1) ++WrapStage;
    };
    // Without a series its stage takes no time at all, so everything after it is said when it always was.
    if(WrapStage==4 && (!bSeriesTalk || !SeriesBefore || SeriesBefore->Complete())) ++WrapStage;
    switch(WrapStage)
    {
    case 0:
    {
        FParts Parts; Parts.bForceCallout=true;
        if(Since>30*SimFrameHz) ++WrapStage; else Say(ECall::CastWinner,WrapWinner,Parts);
        return;
    }
    case 1:
    {
        const int32 Slot=CastGapSlot(Margin);
        if(Since>40*SimFrameHz || (WrapSecond!=INDEX_NONE && Slot==INDEX_NONE)) { ++WrapStage; return; }
        if(Slot==INDEX_NONE) return;
        FParts Parts; Parts.Slot=Slot;
        const int32 Before=WrapStage;
        Say(ECall::CastMargin,INDEX_NONE,Parts);
        if(WrapStage!=Before) TraceFact(Frame,ECall::CastMargin,INDEX_NONE,Slot,Margin);
        return;
    }
    case 2: case 3:
    {
        const int32 Car=WrapStage==2 ? WrapSecond : WrapThird;
        if(Since>60*SimFrameHz) { ++WrapStage; return; }
        if(Car==INDEX_NONE) return;
        FParts Parts; Parts.TailCar=Car;
        Say(WrapStage==2 ? ECall::CastSecond : ECall::CastThird,INDEX_NONE,Parts);
        return;
    }
    case 4:
    {
        // Stage 4 S: what the race did to the standings, once the ten places that score are settled.
        if(Since>60*SimFrameHz) { ++WrapStage; return; }
        if(!SeriesNow || !bSeriesTopTen) return;
        const RaceSeries::FRace Order=*SeriesNow;
        const int32 Was=SeriesBefore->Leader(), Is=SeriesLeaderWith(*SeriesBefore,Order);
        const bool bLast=SeriesBefore->Races==RaceSeries::Length-1;
        const ECall Cue=bLast ? ECall::CastSeriesChampion : Is==WrapWinner ? ECall::CastSeriesWinLead : Is==Was ? ECall::CastSeriesSameLead : ECall::CastSeriesNewLead;
        if(!HasCue(Cue,BroadcastMask)) { ++WrapStage; return; }
        FParts Parts;
        if(bLast) { Parts.TailCar=Is; Want(EWant::Third,Is,INDEX_NONE,75,true,Frame,0,Frame+20*SimFrameHz); }
        const int32 Before=WrapStage;
        Say(Cue,INDEX_NONE,Parts);
        if(WrapStage!=Before && LastDropReason==0) TraceSeries(Frame,Cue,Is,INDEX_NONE,&Order);
        return;
    }
    case 5:
    {
        if(Since>75*SimFrameHz) { ++WrapStage; return; }
        const int32 Grid=GridPos[WrapWinner];
        FParts Parts;
        if(Margin>=0. && Margin<.5) Say(ECall::CastWrapClose,INDEX_NONE,Parts);
        else if(LedMask==1u<<WrapWinner && Grid==1) Say(ECall::CastWrapLedAll,INDEX_NONE,Parts);
        else if(Grid>0 && Grid-1>=3)
        {
            Parts.Slot=CastPositionSlot(uint32(Grid));
            const int32 Before=WrapStage;
            Say(ECall::CastWrapStarted,INDEX_NONE,Parts);
            if(WrapStage!=Before) TraceFact(Frame,ECall::CastWrapStarted,WrapWinner,Parts.Slot,Grid);
        }
        else
        {
            bool bClean=WrapSecond!=INDEX_NONE && WrapThird!=INDEX_NONE;
            for(const FRaceIncidentNote& Note:Notes)
            {
                if(Note.Frame>Frame) break;
                // A touch counts too, whichever of the two cars is on the podium (common gaps item 3).
                const bool bTouch=Note.Kind==FRaceIncidentNote::Contact;
                const auto OnPodium=[&](int32 C){ return C!=INDEX_NONE && (C==WrapWinner || C==WrapSecond || C==WrapThird); };
                if(((Note.Kind<=FRaceIncidentNote::Retired && !Note.bMinor) || bTouch) &&
                    (OnPodium(Note.Car) || (bTouch && OnPodium(Note.Car2)))) bClean=false;
            }
            if(bClean) Say(ECall::CastWrapClean,INDEX_NONE,Parts); else ++WrapStage;
        }
        return;
    }
    case 6:
    {
        // Stage 2 R: the driver of the day, the car that gained the most places from the grid (four or more), not the
        // winner, with the analyst's reason. The name follows the presenter's lead-in, as for second and third.
        if(!bPostRace || bDriverOfDaySaid || Since>110*SimFrameHz || !HasCue(ECall::CastDriverOfDay,BroadcastMask)) { ++WrapStage; return; }
        int32 Star=INDEX_NONE, Gain=3;
        for(int32 C=0;C<Cars;++C)
        {
            if(C==WrapWinner || GridPos[C]<=0 || B.Status[C].position==0 || B.Status[C].dnf_reason!=SIM_DNF_NONE) continue;
            const int32 Gn=int32(GridPos[C])-int32(B.Status[C].position);
            if(Gn>Gain) { Star=C; Gain=Gn; }
        }
        if(Star==INDEX_NONE) { ++WrapStage; return; }
        Want(EWant::Third,Star,INDEX_NONE,60,true,Frame,0,Frame+20*SimFrameHz);
        FParts Parts; Parts.TailCar=Star;
        if(HasCue(ECall::CastDriverOfDayWhy,BroadcastMask)) Parts.Follow=ECall::CastDriverOfDayWhy;
        const int32 Before=WrapStage;
        Say(ECall::CastDriverOfDay,INDEX_NONE,Parts);
        if(WrapStage!=Before)
        {
            bDriverOfDaySaid=true;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_driver_of_day tick=%lld car=%d grid=%d position=%u gain=%d\n"),
                    Frame,Star+1,int32(GridPos[Star]),B.Status[Star].position,Gain);
        }
        return;
    }
    default: SaveHeardMemory(); return;
    }
}

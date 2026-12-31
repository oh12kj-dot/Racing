// What is said about the race as it runs: gaps, battles, laps, stops and team radio.
#include "RaceAudio.h"
#include "RaceAudioCues.h"
#include "SimRecording.h"
#include "FieldFinish.h"
#include "TrackMesh.h"

#include "Algo/BinarySearch.h"
#include "Misc/ScopeExit.h"

using namespace RaceCues;

bool FRaceAudio::PlayBattle(TMap<int32,FBattleStory>& Stories,EBattleBeat Beat,ECall Cue,
    int64 Frame,int32 Car,int32 Opp,double Gap,int32 Priority)
{
    if(Car<0 || Opp<0 || Car==Opp || !FMath::IsFinite(Gap)) return false;
    auto& Story=Stories.FindOrAdd(StoryKey(Car,Opp));
    const int64 Stable=Beat==EBattleBeat::Alongside ? SimFrameHz/3 : SimFrameHz;
    // Calls are sampled every 15 frames in broadcast; jumping a sample window
    // or changing beat resets confirmation, rather than treating silence as proof.
    if(Story.Beat!=Beat || Frame-Story.Observed>SimFrameHz/2)
    { Story.Beat=Beat; Story.Since=Frame; }
    Story.Observed=Frame;
    if(Frame-Story.Since<Stable) return false;
    if(Story.Heard!=EBattleBeat::None)
    {
        // A pass and its immediate re-description are one fact. A nearby
        // closing and pressure call are likewise the same chase unless the
        // spatial gap materially changes, not just because its timer expired.
        const auto Chase=[](EBattleBeat B){ return B==EBattleBeat::Closing || B==EBattleBeat::Pressure; };
        const bool bSameChase=Chase(Story.Heard) && Chase(Beat);
        const bool bAfterPass=Story.Heard==EBattleBeat::Passed && Frame-Story.HeardAt<8*SimFrameHz;
        if(bAfterPass && Priority<=2) return false;
        if(Beat==Story.Heard || bSameChase)
        {
            if(Beat==EBattleBeat::Alongside || Beat==EBattleBeat::Clear ||
                Story.HeardGap-Gap<FMath::Max(18.,Story.HeardGap*.45)) return false;
        }
        if(Priority<=2 && Frame-Story.HeardAt<4*SimFrameHz) return false;
    }
    if(!PlaySpeech(Cue,Priority,Frame,Car,0,Opp))
    {
        // Sampled every quarter second; the request lapses as soon as the fact stops being true.
        if(Speech==ESpeech::Broadcast && bLastOffAir) Want(EWant::Battle,Car,IsPairCue(Cue) ? Opp : INDEX_NONE,58,false,Frame,15,-1);
        return false;
    }
    Story.Heard=Beat; Story.HeardGap=Gap; Story.HeardAt=Frame;
    if(Speech==ESpeech::Broadcast)
    {
        const bool bCarAhead=Beat==EBattleBeat::Clear;   // the other beats name the chaser first
        NoteIntensity(Frame,bCarAhead ? Car : Opp,bCarAhead ? Opp : Car,Beat==EBattleBeat::Alongside,Cue);
    }
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_story mode=%d tick=%lld car=%d opponent=%d beat=%d gap_m=%.2f\n"),
            int32(Speech),Frame,Car+1,Opp+1,int32(Beat),Gap);
    return true;
}

void FRaceAudio::RememberPass(TMap<int32,FBattleStory>& Stories,int64 Frame,int32 Car,int32 Opp)
{
    auto& Story=Stories.FindOrAdd(StoryKey(Car,Opp));
    Story.Heard=EBattleBeat::Passed; Story.HeardAt=Frame; Story.HeardGap=0.;
    Story.Beat=EBattleBeat::None;
}

bool FRaceAudio::CuePitComparison(const FPitComparison::FView& V,int64 Frame)
{
    if(Speech!=ESpeech::Broadcast || Frame<0 || Busy(Frame) || !SameClass(V.A,V.B)) { return false; }
    const bool bResult=V.Stage==FPitComparison::EStage::Result;
    // Strategy v2 has a stronger, recorded different-lap result predicate. Same-lap box churn
    // is not narrated as an undercut. All strategy commentary shares the six-line budget.
    if(V.bStrategy)
    {
        if(bResult && bStrategyTalk && StrategyV2Lines<6 && V.Undercut!=FPitComparison::EUndercut::None && !StrategyV2PitHeard.Contains(V.Id))
        {
            const bool bSuccess=V.Undercut==FPitComparison::EUndercut::Succeeded;
            const ECall Cue=bSuccess?ECall::CastUndercut:ECall::CastStrategyUndercutFailed;
            if(HasCue(Cue,BroadcastMask) && PlaySpeech(Cue,2,Frame,V.A,28,V.B))
            { ++StrategyV2Lines;StrategyV2PitHeard.Add(V.Id);if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_strategy_v2 tick=%lld kind=4 cue=%d car=%d event=%lld before=%.3f after=%.3f verified=1 count=%d\n"),Frame,int32(Cue),V.A+1,V.Id,V.Before,V.After,StrategyV2Lines);return true; }
        }
        return false; // unverified or already heard strategy comparisons stay visual-only
    }
    // Strategy: what the two stops did to the order. The order when the second car came back out must be the one timed
    // at the line, so a pass on the road in between is never credited to the stops.
    // Two cars in on the same lap are not a strategy: there the order changes with the work in the box.
    if(bResult && bStrategyTalk && V.bBefore && V.Apart>.5 && V.Before!=0. && V.After*V.Both>0.)
    {
        const bool bAWas=V.Before>0., bAIs=V.After>0.;
        const ECall Cue=bAWas==bAIs ? ECall::CastPitSame : bAIs ? ECall::CastUndercut : ECall::CastOvercut;
        const int32 Car=Cue==ECall::CastOvercut ? V.B : V.A, Other=Car==V.A ? V.B : V.A;
        if(HasCue(Cue,BroadcastMask) && PlaySpeech(Cue,2,Frame,Car,28,Other))
        {
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=1 cue=%d car=%d a=%d b=%d before=%.3f both_m=%.2f after=%.3f apart=%.3f\n"),
                    Frame,int32(Cue),Car+1,V.A+1,V.B+1,V.Before,V.Both,V.After,V.Apart);
            return true;
        }
    }
    return PlaySpeech(bResult ? ECall::CastPitCompareResult : ECall::CastPitCompareRejoin,2,Frame,V.A,28);
}

FRaceAudio::FCompareFact FRaceAudio::FindCompare(int32 Kind,int32 Front,int32 Back,int64 Frame) const
{
    // The clearest thing the last two laps say about these two cars that has not been said in this race.
    FCompareFact Best;
    const auto& H=Variety->Compare;
    const auto Clean=[this](int32 Car,double From,double To)
    {
        for(int32 N=Algo::LowerBoundBy(Notes,FMath::FloorToInt64(From),&FRaceIncidentNote::Frame);N<Notes.Num() && double(Notes[N].Frame)<=To;++N)
            if(Notes[N].Car==Car || Notes[N].Car2==Car || Notes[N].Kind==FRaceIncidentNote::Yellow) return false;
        return true;
    };
    for(int32 Z=0;Z<int32(H.Zones.size());++Z)
    {
        const auto& Zone=H.Zones[Z];
        if(Kind==1 ? Zone.Part==RaceCompare::Straight : Kind==2 ? Zone.Part!=RaceCompare::Straight : Zone.Part!=RaceCompare::Entry) continue;
        FCompareFact F;
        if(!RaceCompare::LastTwo(H,Front,Back,Z,double(Frame),SimFrameHz,Clean,F.Laps)) continue;
        F.Value=Kind==1 ? RaceCompare::TimeLost(F.Laps,SimFrameHz) : Kind==2 ? RaceCompare::TopSpeed(F.Laps,SimFrameHz) : RaceCompare::BrakesLater(F.Laps);
        if(F.Value==0. || (Kind==3 && F.Value<0.)) continue;   // only the car behind braking later is a line
        F.bValid=true; F.Kind=Kind; F.Zone=Z; F.Sign=F.Value>0. ? 1 : -1;
        if(Facts.LastAt(CompareKey(Zone,Kind,F.Sign))>=0) continue;
        if(!Best.bValid || FMath::Abs(F.Value)>FMath::Abs(Best.Value)) Best=F;
    }
    return Best;
}

FRaceAudio::FLapNews FRaceAudio::TrackFrame(const FSimFrame& A,const FSimFrame& B,int64 Frame)
{
    FLapNews News;
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    // The order on the grid, read on the frame before the start (ideas 3 and 4 compare results with it).
    if(A.SimTick<A.GreenTick && B.SimTick>=B.GreenTick)
        for(int32 C=0;C<Cars;++C) GridPos[C]=int8(FMath::Clamp<uint32>(A.Status[C].position,0u,100u));
    const uint32 Grid=FFieldFinish::GridLineCrossings;
    for(int32 C=0;C<Cars;++C)
    {
        const auto& S=B.Status[C];
        if(B.SimTick>=B.GreenTick)
            Variety->Compare.Step(C,double(Frame),A.Status[C].s,S.s,S.speed_mps,B.Pedals[C].brake,B.Pedals[C].throttle,
                S.run_state==SIM_RUN_RUNNING && S.pit_phase==SIM_PIT_RACING);
        if(S.position==1 && S.run_state==SIM_RUN_RUNNING && B.SimTick>=B.GreenTick &&
            B.SimTick-B.GreenTick>=uint64(10*SimFrameHz)) LedMask|=1u<<C;
        if(S.laps<=A.Status[C].laps || S.laps<=Grid) continue; // exclude the grid-to-line crossing
        LineCross[C][2]=LineCross[C][1]; LineCross[C][1]=LineCross[C][0]; LineCross[C][0]={uint32(S.laps),uint64(B.SimTick)};
        const double L=S.last_lap_s;
        if(!FMath::IsFinite(L) || L<10.) continue;
        PrevLap[C]=LastLap[C]; LastLap[C]=L;
        if(PersonalBest[C]<=0. || L<PersonalBest[C]-.005)
        {
            if(PersonalBest[C]>0.) News.Best|=1u<<C;
            PersonalBest[C]=L;
        }
        if(FastestLap<=0. || L<FastestLap-.005)
        {
            News.Fastest=C;
            FastestLap=L; FastestCar=C;
        }
    }
    return News;
}

void FRaceAudio::ScanHistory(const FSimRecording& Rec,int64 To)
{
    if(!bHistoryKnown || HistoryTo>To)
    {
        // Rebuilt from the start of the recording after every seek, so a call never depends on where viewing began.
        FMemory::Memzero(GridPos); FMemory::Memzero(PersonalBest);
        FMemory::Memzero(LastLap); FMemory::Memzero(PrevLap);
        for(auto& Car:LineCross) for(auto& C:Car) C={};
        Variety->Compare.Clear();
        LedMask=0;
        FastestLap=0.; FastestCar=INDEX_NONE; HistoryTo=0; bHistoryKnown=true;
    }
    for(int64 I=HistoryTo+1;I<=To;++I) TrackFrame(Rec.Get(I-1),Rec.Get(I),I);
    HistoryTo=FMath::Max(HistoryTo,To);
}

double FRaceAudio::GapFact(int32 Ahead,int32 Behind,uint64 Now) const
{
    if(Ahead<0 || Behind<0 || Ahead>=MaxCars || Behind>=MaxCars || Ahead==Behind) return -1.;
    const FLineCross& Last=LineCross[Behind][0];
    // Stale after thirty seconds: the order or the gap may have moved on.
    if(!Last.Laps || Now<Last.Tick || Now-Last.Tick>uint64(30*SimFrameHz)) return -1.;
    for(const FLineCross& C:LineCross[Ahead])
        if(C.Laps==Last.Laps) return C.Tick<=Last.Tick ? double(Last.Tick-C.Tick)/SimFrameHz : -1.;
    return -1.;
}

FRaceAudio::ECall FRaceAudio::HotOr(ECall Hot,ECall Plain,bool bHot,int64 Frame) const
{
    // Never over a playing clip: then the plain cue is used, with the rules it always had.
    if(bHot && !Busy(Frame) && Frame-LastHotAt>=HotSpacing())
    {
        const ECall Cue=Situational(Hot);
        if(!BankClip(0,int32(Cue),0,0).PCM.IsEmpty()) return Cue;
    }
    return Situational(Plain);
}

double FRaceAudio::TimeGap(int32 Front,int32 Back,int64 Frame) const
{
    if(!Recording || !Geometry || Geometry->Length<=0. || Front<0 || Back<0 || Front>=MaxCars || Back>=MaxCars || Frame<0 || Frame>=Recording->NumPublished()) return -1.;
    const double S=Recording->Get(Frame).Status[Back].s;
    double Later=Geometry->Delta(S,Recording->Get(Frame).Status[Front].s);
    if(Later<=0.) return 0.;
    for(int64 F=Frame-1;F>=FMath::Max<int64>(0,Frame-10*SimFrameHz);--F)
    {
        const double D=Geometry->Delta(S,Recording->Get(F).Status[Front].s);
        if(D<=0.) return FMath::RoundToDouble((double(Frame-F)+D/FMath::Max(1.e-9,Later-D))/SimFrameHz*1000.)/1000.;
        Later=D;
    }
    return -1.;
}

int32 FRaceAudio::IntensityTier(int64 Frame,int32 Front,int32 Back) const
{
    // An older bank has no calm and hot versions: every line stays the plain one.
    if(!bIntensity || !HasCue(ECall::CastBattleCalm,BroadcastMask) || !HasCue(ECall::CastBattleHot,BroadcastMask)) return 1;
    return Variety->Intensity.Next(Front,Back,TimeGap(Front,Back,Frame),Frame,90*SimFrameHz,false,RacePhase==EPhase::Closing).Tier;
}

FRaceAudio::ECall FRaceAudio::ByIntensity(ECall Calm,ECall Plain,ECall Hot,int64 Frame,int32 Front,int32 Back) const
{
    const int32 Tier=IntensityTier(Frame,Front,Back);
    if(Tier==2 && HasCue(Hot,BroadcastMask)) return HotOr(Hot,Plain,true,Frame);
    return Tier==0 && HasCue(Calm,BroadcastMask) ? Calm : Plain;
}

void FRaceAudio::NoteIntensity(int64 Frame,int32 Front,int32 Back,bool bEvent,ECall Cue)
{
    if(!bIntensity || !RaceCommentary::FIntensity::Valid(Front,Back)) return;
    const double Gap=TimeGap(Front,Back,Frame);
    const bool bClosing=RacePhase==EPhase::Closing;
    const auto Step=Variety->Intensity.Next(Front,Back,Gap,Frame,90*SimFrameHz,bEvent,bClosing);
    Variety->Intensity.Note(Front,Back,Step.Tier,Gap,Frame);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
    {
        const int32 Said=IsHot(Cue) ? 2 : Cue==ECall::CastBattleCalm || Cue==ECall::CastPressureCalm ? 0 : 1;
        VoiceTrace+=FString::Printf(TEXT("voice_intensity tick=%lld front=%d back=%d tier=%d reason=%d floor=%d said=%d gap=%.3f event=%d closing=%d cue=%d\n"),
            Frame,Front+1,Back+1,Step.Tier,Step.Reason,Step.bFloor ? 1 : 0,Said,Gap,bEvent ? 1 : 0,bClosing ? 1 : 0,Cue==ECall::Count ? -1 : int32(Cue));
    }
}

void FRaceAudio::TakeRadioInserts(int64 Frame,const FSimFrame& A,const FSimFrame& B,uint32 BestMask,uint32 RaceLaps)
{
    // Common gaps item 4: team radio of the car on screen, heard in the broadcast when it matters to that car:
    // a change to push or save, two laps to go and the last lap at the line, and a personal best lap.
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    const uint32 Grid=FFieldFinish::GridLineCrossings;
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    uint32 LeadLaps=0;
    for(int32 C=0;C<Cars;++C) LeadLaps=FMath::Max(LeadLaps,uint32(B.Status[C].laps));
    for(int32 C=0;C<Cars;++C)
    {
        const auto& S=B.Status[C];
        const uint32 Pace=S.pace_mode+1;
        const bool bPaceChanged=InsertPace[C]!=0 && InsertPace[C]!=Pace;
        InsertPace[C]=Pace;
        // Stage 2 L: the team's call to come in, on air for the car on screen, with the pit reporter's word after it.
        if(bRadioStrategy && C==OnAir.Car && S.run_state==SIM_RUN_RUNNING && SinceGreen>=20*SimFrameHz &&
            A.Status[C].pit_phase==SIM_PIT_RACING && S.pit_phase==SIM_PIT_BOXING && HasCue(ECall::CastRadioBox,BroadcastMask))
        { PendingRadio={ECall::Box,ECall::CastRadioBox,C,Frame}; continue; }
        if(C!=OnAir.Car || S.run_state!=SIM_RUN_RUNNING || S.pit_phase!=SIM_PIT_RACING || SinceGreen<20*SimFrameHz) continue;
        if(bPaceChanged && (S.pace_mode==SIM_PACE_PUSH || S.pace_mode==SIM_PACE_SAVE)) PaceNews={C,S.pace_mode,Frame};
        const auto Hold=[&](ECall Radio,ECall Follow){ PendingRadio={Radio,Follow,C,Frame}; };
        if(bPaceChanged && S.pace_mode==SIM_PACE_PUSH) Hold(ECall::RadioPush,ECall::CastRadioPush);
        else if(bPaceChanged && S.pace_mode==SIM_PACE_SAVE) Hold(ECall::RadioSave,ECall::CastRadioSave);
        if(S.laps<=A.Status[C].laps || S.laps<=Grid) continue;
        const int32 ToGo=int32(RaceLaps)-int32(S.laps-Grid+1)+1;
        const uint8 Bit=ToGo==2 ? 1 : ToGo==1 ? 2 : 0;
        if(Bit && uint32(S.laps)>=LeadLaps && (RaceLaps>=4 || ToGo==1) && !(InsertLapsSaid[C]&Bit))
        {
            InsertLapsSaid[C]|=Bit;
            Hold(ToGo==2 ? ECall::RadioTwoToGo : ECall::RadioLastLap,ECall::CastRadioLaps);
        }
        else if((BestMask&(1u<<C)) && FastestCar!=C) Hold(ECall::RadioPersonalBest,ECall::CastRadioBest);
    }
}

void FRaceAudio::DispatchRadioInsert(int64 Frame,const FSimFrame& B)
{
    auto& P=PendingRadio;
    if(P.Car==INDEX_NONE) return;
    const bool bPaceGone=(P.Radio==ECall::RadioPush && B.Status[P.Car].pace_mode!=SIM_PACE_PUSH) ||
        (P.Radio==ECall::RadioSave && B.Status[P.Car].pace_mode!=SIM_PACE_SAVE);
    if(Frame-P.Frame>8*SimFrameHz || P.Car>=int32(B.CarCount) || B.Status[P.Car].run_state!=SIM_RUN_RUNNING || bPaceGone ||
        Frame-LastInsertAt<60*SimFrameHz) { P={}; return; }
    if(!OnAir.Shows(P.Car) || Busy(Frame) || Frame-ClipEndedAt<6*SimFrameHz || PendingPass.bValid || PendingIncident.bValid ||
        PendingContact.bValid || PendingYellow.bValid || PendingFastest!=INDEX_NONE || PitCar!=INDEX_NONE ||
        Wants.ContainsByPredicate([Frame](const FWant& W){ return W.bUrgent && Frame<=W.Expiry && Frame<=W.Deadline; })) return;
    InsertCar=P.Car;
    FParts Parts; Parts.Follow=P.Follow;
    const bool bPlayed=PlayComposed(P.Radio,2,Frame,P.Car,Parts);
    InsertCar=INDEX_NONE;
    if(bPlayed)
    {
        LastInsertAt=Frame;
        // The change of pace was heard on the radio: it is not told again.
        if(PaceNews.Car==P.Car && (P.Radio==ECall::RadioPush || P.Radio==ECall::RadioSave)) PaceNews={};
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_insert tick=%lld car=%d radio=%d follow=%d held_s=%.2f\n"),
                Frame,P.Car+1,static_cast<int32>(P.Radio),static_cast<int32>(P.Follow),double(Frame-P.Frame)/SimFrameHz);
        P={};
    }
    else if(LastDropReason==1) P={};
}

void FRaceAudio::DispatchStopTime(int64 Frame,const FSimFrame& A,const FSimFrame& B)
{
    // Common gaps item 7: "The stop took eight seconds." as the car on screen leaves its box.
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    for(int32 C=0;C<Cars;++C)
    {
        const bool bWas=A.Status[C].pit_phase==SIM_PIT_STATIONARY, bIs=B.Status[C].pit_phase==SIM_PIT_STATIONARY;
        if(bIs && !bWas) StationarySince[C]=Frame;
        else if(!bIs && bWas && StationarySince[C]>=0)
        {
            const double Seconds=double(Frame-StationarySince[C])/SimFrameHz;
            StationarySince[C]=-1;
            if(Seconds>=2.5 && Seconds<40.5 && B.Status[C].run_state==SIM_RUN_RUNNING)
            { PendingStop={true,C,INDEX_NONE,Frame}; StopSeconds=Seconds; }
        }
    }
    auto& P=PendingStop;
    if(!P.bValid) return;
    const int32 Slot=CastSecondsSlot(FMath::RoundToInt(StopSeconds));
    if(Frame-P.Frame>6*SimFrameHz || Slot==INDEX_NONE) { P.bValid=false; return; }
    if(!OnAir.Shows(P.Car) || Busy(Frame) || Frame-ClipEndedAt<SimFrameHz || PendingPass.bValid || PendingIncident.bValid) return;
    FParts Parts; Parts.Slot=Slot;
    if(PlayComposed(ECall::CastStopTime,2,Frame,P.Car,Parts)) { TraceFact(Frame,ECall::CastStopTime,P.Car,Slot,StopSeconds); P.bValid=false; }
    else if(LastDropReason==1) P.bValid=false;
}

void FRaceAudio::DispatchStrategyV2(const FSimRecording& Rec,int64 I,const FSimFrame& A,const FSimFrame& B,uint32 RaceLaps,bool bGreen)
{
    const auto* Cur=Rec.GetStrategyFrame(I);
    if(!Cur || !bStrategyTalk || StrategyV2Lines>=6) {StrategyV2Pending={};return;}
    const auto* Prev=I>0?Rec.GetStrategyFrame(I-1):nullptr;
    const auto Valid=[&B](int32 C){return C>=0 && C<int32(B.CarCount) && C<SimMaxCars;};
    const auto Slick=[](uint32 Id){return Id==1 || (Id>=4 && Id<=8);};
    const auto OnTrack=[](const SimCarStatus& S){return S.run_state==SIM_RUN_RUNNING && S.pit_phase==SIM_PIT_RACING;};
    const auto HoldingOld=[&](int32 C){
        if(!Valid(C)) return false;
        const auto& S=B.Status[C];
        if(RaceLaps<3 || S.laps<RaceLaps+FFieldFinish::GridLineCrossings-2 || !OnTrack(S)) return false;
        if(I<SimFrameHz) return false;
        const auto& Old=Rec.Get(I-SimFrameHz);
        if(C>=int32(Old.CarCount) || Old.Status[C].position!=S.position || !OnTrack(Old.Status[C])) return false;
        for(int32 D=0;D<int32(B.CarCount);++D)
        {
            const auto& R=B.Status[D];
            if(D!=C && SameClass(C,D) && OnTrack(R) && R.laps==S.laps && R.position==S.position+1 && FMath::IsFinite(R.interval_s) && R.interval_s>0. && R.interval_s<=1. && int32(Cur->Cars[C].StintLaps)>=int32(Cur->Cars[D].StintLaps)+3) return true;
        }
        return false;
    };
    if(StrategyV2Pending.Cue!=ECall::Count && (I-StrategyV2Pending.Frame>12*SimFrameHz || I<StrategyV2Pending.Frame)) StrategyV2Pending={};
    if(bGreen && !bStrategyGridHeard)
    {
        bool bSplit=false;
        for(int32 C=0;C<int32(B.CarCount) && !bSplit;++C)
            for(int32 D=C+1;D<int32(B.CarCount);++D)
                if(SameClass(C,D) && Slick(Cur->Cars[C].Compound) && Slick(Cur->Cars[D].Compound) && Cur->Cars[C].Compound!=Cur->Cars[D].Compound) {bSplit=true;break;}
        if(bSplit) StrategyV2Pending={ECall::CastStrategyGridChoice,INDEX_NONE,0,I};
    }
    if(Prev && StrategyV2Pending.Cue==ECall::Count)
    {
        // The event suffix is bounded by this frame's committed cursor, never by the worker's newest frame.
        for(uint64 N=Prev->EventEnd;N<Cur->EventEnd;++N)
        {
            const auto* E=Rec.GetStrategyEvent(N,I);
            if(!E || E->kind!=3 || E->tick<=A.SimTick || E->tick>B.SimTick || !Valid(int32(E->car)) || StrategyV2HeardEvents.Contains(N)) continue;
            const int32 C=int32(E->car);
            if(Slick(E->compound_id) && Slick(Prev->Cars[C].Compound) && Prev->Cars[C].Compound!=E->compound_id && Cur->Cars[C].Compound==E->compound_id)
            { StrategyV2Pending={ECall::CastStrategySecondCompound,C,N,I};break; }
        }
    }
    // Near the flag, an old set is a fact only if the car is still running ahead of a close same-class car
    // with a newer set. The spoken line claims age and the held place, not a cause or a future result.
    if(StrategyV2Pending.Cue==ECall::Count && !bStrategyOldHeard && HoldingOld(OnAir.Car))
        StrategyV2Pending={ECall::CastStrategyOldTyres,OnAir.Car,0,I};
    if(StrategyV2Pending.Cue==ECall::CastStrategyOldTyres && !HoldingOld(StrategyV2Pending.Car)) StrategyV2Pending={};
    auto& P=StrategyV2Pending;
    if(P.Cue==ECall::Count || Busy(I) || (P.Car!=INDEX_NONE && (!Valid(P.Car) || B.Status[P.Car].run_state!=SIM_RUN_RUNNING || !OnAir.Shows(P.Car)))) return;
    if(!HasCue(P.Cue,BroadcastMask)) {P={};return;}
    if(PlaySpeech(P.Cue,1,I,P.Car))
    {
        ++StrategyV2Lines;
        if(P.Cue==ECall::CastStrategyGridChoice) bStrategyGridHeard=true;
        else if(P.Cue==ECall::CastStrategyOldTyres) bStrategyOldHeard=true;
        else StrategyV2HeardEvents.Add(P.Event);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_strategy_v2 tick=%lld kind=%d cue=%d car=%d event=%llu count=%d\n"),I,P.Cue==ECall::CastStrategyGridChoice?1:P.Cue==ECall::CastStrategySecondCompound?2:3,int32(P.Cue),P.Car+1,P.Event,StrategyV2Lines);
        P={};
    }
}
void FRaceAudio::DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
    uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes)
{
    Recording=&Rec;
    if(To<=From) return;
    ScanHistory(Rec,From);
    const double Length=Geometry ? Geometry->Length : 0.;
    const bool bWet=Wetness>.5f;
    const auto Gap=[Length](const SimCarStatus& Car,const SimCarStatus& Other)
    {
        double D=Other.s-Car.s;
        if(Length>0.)
        {
            if(D>Length*.5) D-=Length;
            else if(D<-Length*.5) D+=Length;
        }
        return D;
    };
    const auto OnTrack=[](const SimCarStatus& S)
    {
        return S.run_state==SIM_RUN_RUNNING && S.pit_phase==SIM_PIT_RACING;
    };
    // Seconds the car behind needs to reach the car ahead's spot (spatial, so it works mid-lap).
    const auto Behind=[&Gap](const SimCarStatus& Ahead,const SimCarStatus& Follower)
    {
        const double D=Gap(Follower,Ahead);
        return D>0. ? D/FMath::Max(1.,Follower.speed_mps) : TNumericLimits<double>::Max();
    };
    int32 PassAt=Algo::UpperBoundBy(Passes,Rec.Get(From).SimTick,[](const SimPassEvent& P){ return P.tick; });
    for(int64 I=FMath::Max<int64>(1,From+1);I<=To;++I)
    {
        const auto& A=Rec.Get(I-1);
        const auto& B=Rec.Get(I);
        OnAir=ShotAt(I);
        if(Rec.PenaltyTimeline()){PenaltyTalk.Observe(B.SimTick);TraceStewardFacts(Rec,I,B);}
        ON_SCOPE_EXIT { if(Speech==ESpeech::Broadcast){RefreshStewardCamera(I,B);ResolveRequest(I);} };
        FLapNews News;
        if(I>HistoryTo) { News=TrackFrame(A,B,I); HistoryTo=I; }
        const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
        if(B.SimTick<B.GreenTick) continue;
        const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
        const bool bGreen=A.SimTick<A.GreenTick;
        const uint32 Grid=FFieldFinish::GridLineCrossings;
        const auto Lap=[Grid](const SimCarStatus& S){return S.laps>Grid ? S.laps-Grid+1 : 1u;};
        int32 PassCar=INDEX_NONE, PassedCar=INDEX_NONE, PassN=0, PassCars[4], PassedCars[4];
        if(Busy(I)) bClipSeen=true; else if(bClipSeen) { ClipEndedAt=Speech==ESpeech::Broadcast ? ClipEndFrame : I; bClipSeen=false; }
        for(; Passes.IsValidIndex(PassAt) && Passes[PassAt].tick<=B.SimTick; ++PassAt)
        {
            const auto& P=Passes[PassAt];
            const int32 Car=int32(P.car), Opp=P.opponent;
            if(P.tick<=A.SimTick || Car<0 || Car>=Cars || Opp<0 || Opp>=Cars
                || !OnTrack(B.Status[Car]) || !OnTrack(B.Status[Opp])
                || B.Status[Car].position>=B.Status[Opp].position
                || B.Status[Car].laps!=B.Status[Opp].laps) continue;
            if((Speech==ESpeech::Radio && Car!=Cabin && Opp!=Cabin) || !SameClass(Car,Opp)) continue;
            if(PassN<4) { PassCars[PassN]=Car; PassedCars[PassN]=Opp; ++PassN; }
            // Broadcast speaks for the highest-placed pass of the frame; radio keeps the last one.
            if(Speech!=ESpeech::Broadcast || PassCar==INDEX_NONE || B.Status[Car].position<B.Status[PassCar].position)
            { PassCar=Car; PassedCar=Opp; }
        }
        if(Speech==ESpeech::Broadcast)
        {
            int32 Lead=INDEX_NONE, Second=INDEX_NONE;
            for(int32 C=0;C<Cars;++C)
            {
                const auto& S=B.Status[C];
                if(S.run_state!=SIM_RUN_RUNNING) continue;
                if(S.position==1) Lead=C; else if(S.position==2) Second=C;
            }
            if(bGreen && !PlayRaceOpening(RaceOpeningCue(SpokenLaps),I))
                PlaySpeech(bWet ? Situational(ECall::RaceGreenWet) : ECall::RaceGreen,4,I,INDEX_NONE);
            const double FinishMargin=I==Finish && Lead!=INDEX_NONE && Second!=INDEX_NONE && Length>0. ? Behind(B.Status[Lead],B.Status[Second]) : TNumericLimits<double>::Max();
            if(HandleBroadcastFinish(Rec,I,Finish,A,B,Lead,FinishMargin)) continue;
            for(int32 C=0;C<Cars;++C)
            {
                const auto& S=B.Status[C];
                if(S.run_state!=SIM_RUN_RUNNING) continue;
                if(A.Status[C].pit_phase==SIM_PIT_BOXING && S.pit_phase==SIM_PIT_IN_LANE && S.position<=5)
                { PitCar=C; PitAt=I; }
            }
            // The pit entry call waits for the car to be on air, for six seconds.
            if(PitCar!=INDEX_NONE)
            {
                if(I-PitAt>6*SimFrameHz || PitCar>=Cars || B.Status[PitCar].run_state!=SIM_RUN_RUNNING) PitCar=INDEX_NONE;
                else if(PlaySpeech(ECall::CastPitEntry,2,I,PitCar,30) || LastDropReason==1 || LastDropReason==4) PitCar=INDEX_NONE;
                else Want(EWant::Pit,PitCar,INDEX_NONE,66,true,I,0,PitAt+6*SimFrameHz);
            }
            TakeIncidentNotes(I,B);
            DispatchStopTime(I,A,B);
            DispatchStrategyV2(Rec,I,A,B,RaceLaps,bGreen);
            if(Lead==INDEX_NONE) { CandidateLeader=INDEX_NONE; continue; }
            const auto& First=B.Status[Lead];
            const uint32 LapNow=Lap(First);
            // Common gaps item 8: the race builds up. The first lap, the middle, and the last two laps.
            const int32 LeaderToGo=int32(RaceLaps)-int32(LapNow)+1;
            RacePhase=RaceLaps>1 && LeaderToGo<=2 ? EPhase::Closing : LapNow<=1 ? EPhase::Early : EPhase::Middle;
            const double HotGap=RacePhase==EPhase::Closing ? .9 : .6;
            if(CandidateLeader!=Lead) { CandidateLeader=Lead; LeaderSince=I; }
            if(I-LeaderSince>=2*SimFrameHz && StableLeader!=Lead)
            {
                if(StableLeader!=INDEX_NONE && SinceGreen>=10*SimFrameHz)
                {
                    const auto& Old=B.Status[StableLeader];
                    const bool bPits=Old.pit_phase>=SIM_PIT_IN_LANE && Old.pit_phase<=SIM_PIT_STATIONARY;
                    const bool bHot=Second!=INDEX_NONE && (Behind(First,B.Status[Second])<HotGap || LapNow>=RaceLaps);
                    const ECall Change=bPits ? ECall::CastLeadPit : HotOr(ECall::LeadChangeHot,ECall::LeadChange,bHot,I);
                    if(PlaySpeech(Change,2,I,Lead,12)) StableLeader=Lead;
                    else if(I-LeaderSince>8*SimFrameHz) StableLeader=Lead;
                    else Want(EWant::Lead,Lead,INDEX_NONE,78,true,I,0,LeaderSince+8*SimFrameHz);
                }
                else StableLeader=Lead;
            }
            if(SinceGreen>=8*SimFrameHz) DispatchIncidents(I,B);
            // A replay ran to its end: about half the time the analyst hands back, unless there is news waiting.
            if(ReplayBackAt>=0 && I>=ReplayBackAt+SimFrameHz/3)
            {
                const bool bNews=Busy(I) || PendingPass.bValid || PendingIncident.bValid || PendingContact.bValid || PassCar!=INDEX_NONE;
                if(!bNews && (SpeechHash(ReplayBackAt,617,VoiceSeed)&1) && HasCue(ECall::CastReplayBack,BroadcastMask))
                {
                    FParts Word; Word.bNoCallout=true;
                    PlayComposed(ECall::CastReplayBack,2,I,INDEX_NONE,Word);
                }
                ReplayBackAt=-1;
            }
            const bool bLog=!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty();
            const auto Deferrable=[this]{ return LastDropReason==2 || LastDropReason==3 || LastDropReason==6 || LastDropReason==7 || LastDropReason==8; };
            if(PendingPass.bValid)
            {
                // A refused pass waits for the clip/cooldown, but only while it is still true and recent.
                const auto& PC=B.Status[PendingPass.Car]; const auto& PO=B.Status[PendingPass.Opp];
                const bool bFront=PC.position<=3;
                if(I-PendingPass.EventFrame>(bFront ? 420 : 270)) DropPendingPass(I,TEXT("expired"));
                else if(!OnTrack(PC) || !OnTrack(PO) || PC.laps!=PO.laps || PC.position>=PO.position || PC.position==1)
                    DropPendingPass(I,TEXT("invalid"));
                else if(PlayPass(PendingPass.Car,PendingPass.Opp,I,B,Behind(PC,PO)))
                {
                    if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer_play tick=%lld car=%d opponent=%d age_s=%.2f pos=%u opp_pos=%u\n"),
                        I,PendingPass.Car+1,PendingPass.Opp+1,double(I-PendingPass.EventFrame)/SimFrameHz,PC.position,PO.position);
                    PendingPass.bValid=false;
                }
                else if(!Deferrable()) DropPendingPass(I,TEXT("invalid"));
            }
            if(PassCar!=INDEX_NONE && SinceGreen>=9*SimFrameHz)
            {
                // The stable lead-change call already describes a confirmed pass for P1.
                if(B.Status[PassCar].position!=1)
                {
                    const bool bFront=B.Status[PassCar].position<=3;
                    bool bTry=true;
                    if(PendingPass.bValid)
                    {
                        // Keep the more valuable pass (top three first); equal value keeps the newer one.
                        if(B.Status[PendingPass.Car].position<=3 && !bFront)
                        {
                            bTry=false;
                            if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer_drop reason=superseded tick=%lld car=%d opponent=%d age_s=0.00\n"),I,PassCar+1,PassedCar+1);
                        }
                        else DropPendingPass(I,TEXT("superseded"));
                    }
                    if(bTry && !PlayPass(PassCar,PassedCar,I,B,Behind(B.Status[PassCar],B.Status[PassedCar]))
                        && Deferrable())
                    {
                        PendingPass={true,PassCar,PassedCar,I};
                        if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer tick=%lld car=%d opponent=%d reason=%d front=%d\n"),I,PassCar+1,PassedCar+1,LastDropReason,bFront);
                    }
                }
                for(int32 N=0;N<PassN;++N)
                {
                    RememberPass(BroadcastStories,I,PassCars[N],PassedCars[N]);
                    NoteIntensity(I,PassCars[N],PassedCars[N],true,ECall::Count);
                }
            }
            if(PendingPass.bValid)
            {
                // UpInto names only the passer, but the plain and front pass lines point at both cars.
                Want(EWant::Pass,PendingPass.Car,PendingPass.Opp,75,true,I,0,
                    PendingPass.EventFrame+(B.Status[PendingPass.Car].position<=3 ? 420 : 270));
            }
            if(News.Fastest!=INDEX_NONE && News.Fastest<Cars)
            { PendingFastest=News.Fastest; PendingFastestAt=I; }
            if(PendingFastest!=INDEX_NONE && (PendingFastest!=FastestCar || I-PendingFastestAt>12*SimFrameHz))
                PendingFastest=INDEX_NONE;
            if(PendingFastest!=INDEX_NONE && !Busy(I) && I-PendingFastestAt>=SimFrameHz &&
                PlaySpeech(ECall::CastFastestLap,2,I,PendingFastest,10)) PendingFastest=INDEX_NONE;
            if(PendingFastest!=INDEX_NONE) Want(EWant::Fastest,PendingFastest,INDEX_NONE,68,true,I,0,PendingFastestAt+12*SimFrameHz);
            TakeRadioInserts(I,A,B,News.Best,RaceLaps);
            DispatchRadioInsert(I,B);
            if(I%15!=0 || SinceGreen<7*SimFrameHz) continue;
            DispatchAbilityRace(I,Rec,SinceGreen);
            if(!bMentionedFormat && !bRaceOpeningCommitted && SinceGreen<=26*SimFrameHz && SpokenLaps)
                bMentionedFormat=(RaceLineup::IsMixed() && SpokenLaps!=5 /* its pit window is one class's */) || PlaySpeech(SpokenLaps==5 ? ECall::CastFormat5 : ECall::CastFormat8,1,I,Lead);
            if(bRaceOpeningCommitted && !bLaunchNews && SinceGreen>=9*SimFrameHz &&
                SinceGreen<=32*SimFrameHz && HasCue(ECall::CastLaunchGain,BroadcastMask))
            {
                int32 Candidate=INDEX_NONE, MaxGain=1;
                for(int32 C=0;C<Cars;++C)
                {
                    const auto& S=B.Status[C];
                    if(!OnTrack(S) || S.laps!=First.laps || S.speed_mps<15. || S.position==0) continue;
                    const int32 Gain=int32(GridPos[C])-int32(S.position);
                    if(Gain>MaxGain || (Gain==MaxGain && C==LaunchNewsCar))
                    { Candidate=C; MaxGain=Gain; }
                }
                const uint32 Position=Candidate==INDEX_NONE ? 0 : B.Status[Candidate].position;
                if(Candidate!=LaunchNewsCar || Position!=LaunchNewsPosition)
                { LaunchNewsCar=Candidate; LaunchNewsPosition=Position; LaunchNewsSince=I; }
                if(Candidate!=INDEX_NONE && I-LaunchNewsSince>=2*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPass)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPassFront)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::LeadChange)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPassFrontHot)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::LeadChangeHot)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastUpInto)]>=8*SimFrameHz)
                {
                    bLaunchNews=PlaySpeech(ECall::CastLaunchGain,1,I,Candidate);
                    if(!bLaunchNews && bLastOffAir) Want(EWant::Launch,Candidate,INDEX_NONE,68,true,I,15,I+int64(32*SimFrameHz-SinceGreen));
                    if(bLaunchNews && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
                        VoiceTrace+=FString::Printf(TEXT("voice_launch tick=%lld car=%d grid=%d position=%u\n"),
                            I,Candidate+1,int32(GridPos[Candidate]),Position);
                }
            }
            if(!bMentionedFinal && RaceLaps>1 && LapNow==RaceLaps && Length>0. && First.s<Length*.35)
            {
                bool bClose=Second!=INDEX_NONE && SameClass(Lead,Second) && OnTrack(B.Status[Second]) && Behind(First,B.Status[Second])<1.2;
                const bool bNose=bClose && Behind(First,B.Status[Second])<(RacePhase==EPhase::Closing ? .8 : .5);
                // The close and hot lines speak of second place too; without it in the picture, the plain line.
                const int32 Other=bClose && Settled(I,Second) ? Second : INDEX_NONE;
                const bool bWaitPair=bClose && Other==INDEX_NONE && First.s<Length*.2;
                if(bWaitPair) Want(EWant::Final,Lead,Second,68,true,I,15,I+60*SimFrameHz);
                else
                {
                    bClose&=Other!=INDEX_NONE;
                    bMentionedFinal=PlaySpeech(HotOr(ECall::CastFinalLapHot,bClose ? ECall::CastFinalLapClose : ECall::CastFinalLap,bNose && bClose,I),2,I,Lead,0,Other);
                    if(!bMentionedFinal && bLastOffAir) Want(EWant::Final,Lead,INDEX_NONE,68,true,I,15,I+60*SimFrameHz);
                }
            }
            if(!bMentionedPitWindow && SpokenLaps==8 && LapNow==3 && Length>0. && First.s<Length*.36)
                bMentionedPitWindow=PlaySpeech(ECall::CastPitWindow,2,I,Lead);
            if(Second!=INDEX_NONE && SameClass(Lead,Second) && Length>0. && OnTrack(First) && OnTrack(B.Status[Second]) &&
                First.laps==B.Status[Second].laps && First.speed_mps>14. && B.Status[Second].speed_mps>14.)
            {
                const auto& Follower=B.Status[Second];
                const double D=Gap(Follower,First);
                if(Lead!=TrackedLeader || Second!=TrackedSecond)
                { TrackedLeader=Lead; TrackedSecond=Second; TrackedGap=PreviousTrackedGap=D; GapSince=I; }
                else if(I-GapSince>=2*SimFrameHz)
                { PreviousTrackedGap=TrackedGap; TrackedGap=D; GapSince=I; }
                if(D>3. && D<85. && PreviousTrackedGap-D>6. &&
                    Follower.speed_mps>First.speed_mps+1.)
                    PlayBattle(BroadcastStories,EBattleBeat::Closing,ECall::CastClosing,I,Second,Lead,D);
                else if(D>0. && D<28.)
                    PlayBattle(BroadcastStories,EBattleBeat::Pressure,
                        ByIntensity(ECall::CastPressureCalm,ECall::CastLeadPressure,ECall::CastPressureHot,I,Lead,Second),I,Second,Lead,D);
                else if(D>145. && SinceGreen>34*SimFrameHz)
                    PlayBattle(BroadcastStories,EBattleBeat::Clear,ECall::CastLeadClear,I,Lead,Second,D);
            }
            else TrackedLeader=TrackedSecond=INDEX_NONE;
            // Look beyond the leaders even when their unchanged gap generated no
            // narration. The broadcast explains a different verified battle.
            if(Length>0.)
            {
                int32 ByPosition[MaxCars+1];
                for(int32& Pos:ByPosition) Pos=INDEX_NONE;
                for(int32 C=0;C<Cars;++C)
                    if(B.Status[C].position>0 && B.Status[C].position<=MaxCars) ByPosition[B.Status[C].position]=C;
                // Position 2 here stands for the pair the director is showing, tried before the usual order.
                for(int32 Pos=2;Pos<=15;++Pos)
                {
                    int32 C=Pos>2 ? ByPosition[Pos] : OnAir.Car, J=Pos>2 ? ByPosition[Pos+1] : OnAir.Car2;
                    if(C<0 || J<0 || C>=Cars || J>=Cars || C==J || !SameClass(C,J)) continue;
                    if(B.Status[C].position>B.Status[J].position) Swap(C,J);
                    if(B.Status[C].position<3 || B.Status[C].position>15) continue;
                    const auto& X=B.Status[C]; const auto& Y=B.Status[J];
                    if(!OnTrack(X) || !OnTrack(Y) || X.laps!=Y.laps || FMath::Min(X.speed_mps,Y.speed_mps)<15.) continue;
                    const double D=FMath::Abs(Gap(X,Y)), T=FMath::Abs(X.t-Y.t);
                    if(D<5. && T>1.55 && T<5.4 &&
                        PlayBattle(BroadcastStories,EBattleBeat::Alongside,ECall::CastPackBattle,I,C,J,D)) break;
                }
            }
            // One context-setting exchange if the race really is quiet, not a
            // periodic substitution of the same tyre/wet/late-race advice.
            // The battle on screen (screen match revision 2): the director shows it, so talk about it.
            // With the topics scored it is one of the candidates of DispatchScored instead.
            if(!(bTopicScore && HasCastSlots()) && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:"))) &&
                OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && !Busy(I) && I-ClipEndedAt>=6*SimFrameHz &&
                I-LastOnAirBattleAt>=25*SimFrameHz && !PendingPass.bValid && !PendingIncident.bValid &&
                PendingFastest==INDEX_NONE && PitCar==INDEX_NONE &&
                !Wants.ContainsByPredicate([I](const FWant& W){ return W.bUrgent && I<=W.Expiry && I<=W.Deadline; }) &&
                Settled(I,OnAir.Car) && Settled(I,OnAir.Car2))
            {
                int32 Front=OnAir.Car, Back=OnAir.Car2;
                if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
                const auto& X=B.Status[Front]; const auto& Y=B.Status[Back];
                const double Seconds=Behind(X,Y);
                const int64* Said=OnAirBattleSaid.Find(StoryKey(Front,Back));
                // Stage 1 B: the same two cars are not talked about again within 60 s, whichever line it would be.
                const uint32 TalkKey=RaceCommentary::FactKey(RaceCommentary::EFact::PairTalk,Front,Back);
                const bool bPairRested=!bFactMemory || !bTopicScore || Facts.LastAt(TalkKey)<0 || I-Facts.LastAt(TalkKey)>=60*SimFrameHz;
                if(Y.position==X.position+1 && SameClass(Front,Back) && X.laps==Y.laps && OnTrack(X) && OnTrack(Y) && Seconds<=1.5 &&
                    (!Said || I-*Said>=40*SimFrameHz) && bPairRested)
                {
                    FParts Parts; Parts.bForceCallout=true; Parts.Car2=Front;
                    if(PlayComposed(ECall::CastOnAirBattle,1,I,Back,Parts))
                    {
                        LastOnAirBattleAt=I; OnAirBattleSaid.Add(StoryKey(Front,Back),I);
                        Facts.Note(TalkKey,0.,I);
                        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                            VoiceTrace+=FString::Printf(TEXT("voice_story mode=2 tick=%lld car=%d opponent=%d beat=6 gap_m=%.2f\n"),
                                I,Back+1,Front+1,Gap(Y,X));
                    }
                }
            }
            if(HasCastSlots()) DispatchQuiet(I,B,Lead,Second,LapNow,RaceLaps,bWet);
            else if(!bQuietAnalysis && !Busy(I) && I-LastCall>=46*SimFrameHz && SinceGreen>=55*SimFrameHz && !bMentionedFinal)
            {
                ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps
                    ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
                bQuietAnalysis=PlaySpeech(Quiet,1,I,INDEX_NONE);
            }
            continue;
        }

        if(Cabin<0 || Cabin>=Cars) continue;
        const auto& Prev=A.Status[Cabin];
        const auto& Car=B.Status[Cabin];
        if(bGreen && OnTrack(Car))
        {
            PlaySpeech(bWet ? Situational(ECall::RadioGreenWet) : ECall::RadioGreen,3,I,Cabin);
            StintSince=I; bTyresIn=bTyresCold=bTyresGood=false; HotSince=-1;
        }
        if(Prev.run_state==SIM_RUN_RUNNING && Car.run_state==SIM_RUN_RETIRED
            && (Finish<0 || I<Finish))
            PlaySpeech(Car.dnf_reason==SIM_DNF_BEACHED ? Situational(ECall::RetiredGravel) : ECall::Retired,5,I,Cabin);
        if(Car.run_state!=SIM_RUN_RUNNING) continue;
        if(Finish>=0 && I>=Finish)
        {
            if(!bRadioFinished && I-Finish<=110*SimFrameHz && Car.laps>Prev.laps && OnTrack(Car))
            {
                // Idea 3: the flag call follows the result against the grid.
                ECall Flag=ECall::RadioFlag;
                const int32 Start=GridPos[Cabin], Now=int32(Car.position);
                if(Now==1) Flag=Situational(ECall::RadioFlagWin);
                else if(Now<=3) Flag=Situational(ECall::RadioFlagPodium);
                else if(Start>0 && Now<Start) Flag=Situational(ECall::RadioFlagGained);
                else if(Start>0 && Now>Start+1) Flag=Situational(ECall::RadioFlagLost);
                bRadioFinished=PlaySpeech(Flag,4,I,Cabin);
            }
            continue;
        }
        if(Prev.pit_phase==SIM_PIT_RACING && Car.pit_phase==SIM_PIT_BOXING)
            PlaySpeech(ECall::Box,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_BOXING && Car.pit_phase==SIM_PIT_IN_LANE)
            PlaySpeech(ECall::RadioLane,3,I,Cabin,8);
        if(Prev.pit_phase==SIM_PIT_STATIONARY && Car.pit_phase==SIM_PIT_RELEASED)
            PlaySpeech(ECall::ServiceDone,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_RELEASED && Car.pit_phase==SIM_PIT_RACING)
        {
            PlaySpeech(ECall::RadioRejoin,3,I,Cabin,12);
            StintSince=I; bTyresIn=bTyresCold=bTyresGood=false; HotSince=-1;
        }
        if(PassCar==Cabin || PassedCar==Cabin)
        {
            PlaySpeech(PassCar==Cabin ? ECall::RadioPassed : ECall::RadioLost,2,I,Cabin);
            RememberPass(RadioStories[Cabin],I,PassCar,PassedCar);
        }

        // Idea 4: new moments for the engineer. Each is optional and quiet when its clip is missing.
        if(OnTrack(Car))
        {
            const uint32 Done=Car.laps>Grid ? Car.laps-Grid : 0u;
            const uint32 LapNow=Lap(Car);
            const bool bEarlyInLap=Length>0. && Car.s<Length*.3;
            if(Car.laps>Prev.laps)
            {
                if(News.Fastest==Cabin) PlaySpeech(ECall::RadioFastestLap,3,I,Cabin,60);
                else if(News.Best & (1u<<Cabin)) PlaySpeech(ECall::RadioPersonalBest,2,I,Cabin,90);
            }
            if(!bMentionedStart && Done==1 && bEarlyInLap && GridPos[Cabin]>0)
            {
                const int32 Delta=int32(GridPos[Cabin])-int32(Car.position);
                bMentionedStart=Delta>=2 ? PlaySpeech(ECall::RadioGoodStart,2,I,Cabin)
                    : Delta<=-2 ? PlaySpeech(ECall::RadioBadStart,2,I,Cabin) : true;
            }
            if(!bMentionedThreeToGo && RaceLaps>=5 && LapNow==RaceLaps-2 && bEarlyInLap)
                bMentionedThreeToGo=PlaySpeech(ECall::RadioThreeToGo,2,I,Cabin);
            if(!bMentionedHalfway && SpokenLaps==8 && LapNow==5 && bEarlyInLap)
                bMentionedHalfway=PlaySpeech(ECall::RadioHalfway,2,I,Cabin);
            // A lap fact waits for a quiet moment: against the car ahead, the car behind, or the last lap.
            if(Car.laps>Prev.laps && Done>=2 && FMath::IsFinite(Car.last_lap_s) && Car.last_lap_s>=10.)
            {
                CabinCrossAt=I;
                PendingLapFact={};
                for(int32 J=0;J<Cars && PendingLapFact.Cue==INDEX_NONE;++J)
                {
                    const auto& Other=B.Status[J];
                    if(J==Cabin || !SameClass(J,Cabin) || Other.position+1!=Car.position || !OnTrack(Other) || Other.laps!=Car.laps ||
                        !FMath::IsFinite(Other.last_lap_s) || Other.last_lap_s<10.) continue;
                    if(Car.last_lap_s<=Other.last_lap_s-.20)
                        PendingLapFact={int32(ECall::RadioQuickerThanAhead),1,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                    else if(Car.last_lap_s>=Other.last_lap_s+.30)
                        PendingLapFact={int32(ECall::RadioAheadQuicker),1,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                }
                if(PendingLapFact.Cue==INDEX_NONE && Done>=3 && PrevLap[Cabin]>0. && News.Fastest!=Cabin &&
                    !(News.Best & (1u<<Cabin)))
                {
                    const double Change=Car.last_lap_s-PrevLap[Cabin];
                    if(Change<=-.25) PendingLapFact={int32(ECall::RadioLapImproved),3,I+20*SimFrameHz,Car.last_lap_s,PrevLap[Cabin]};
                    else if(FMath::Abs(Change)<=.15) PendingLapFact={int32(ECall::RadioLapConsistent),3,I+20*SimFrameHz,Car.last_lap_s,PrevLap[Cabin]};
                }
            }
            if(I-CabinCrossAt<=15*SimFrameHz && PendingLapFact.Rule!=1 && FMath::IsFinite(Car.last_lap_s))
            {
                for(int32 J=0;J<Cars;++J)
                {
                    const auto& Other=B.Status[J];
                    if(J==Cabin || !SameClass(J,Cabin) || Other.position!=Car.position+1 || !OnTrack(Other) || Other.laps!=Car.laps ||
                        Other.laps<=A.Status[J].laps || !FMath::IsFinite(Other.last_lap_s) || Other.last_lap_s<10.) continue;
                    if(Other.last_lap_s<=Car.last_lap_s-.20)
                        PendingLapFact={int32(ECall::RadioBehindQuicker),2,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                    else if(Other.last_lap_s>=Car.last_lap_s+.30)
                        PendingLapFact={int32(ECall::RadioBehindLostTime),2,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                }
            }
            if(!bMentionedTwoToGo && RaceLaps>=4 && LapNow==RaceLaps-1 && bEarlyInLap)
                bMentionedTwoToGo=PlaySpeech(ECall::RadioTwoToGo,2,I,Cabin);
            if(!bMentionedLastLap && RaceLaps>=2 && LapNow==RaceLaps && bEarlyInLap)
                bMentionedLastLap=PlaySpeech(ECall::RadioLastLap,3,I,Cabin);
            // Tyres: cold out of the pits, then once up to temperature, once per stint.
            const double Temp=.5*(Car.tyre_temp_c[0]+Car.tyre_temp_c[1]);
            if(StintSince>=0 && FMath::IsFinite(Temp))
            {
                const double Window=TyreWindow(Car.compound_id);
                const int64 Into=I-StintSince;
                if(Temp<Window-15.) bTyresCold=true;
                if(Into>=4*SimFrameHz && Into<12*SimFrameHz && Temp<Window-25.)
                    PlaySpeech(ECall::RadioTyresCold,2,I,Cabin,90);
                else if(!bTyresIn && bTyresCold && Into>=6*SimFrameHz && Temp>=Window-15.)
                    bTyresIn=PlaySpeech(ECall::RadioTyresIn,1,I,Cabin) || Into>=150*SimFrameHz;
                if(Temp>Window+12.) { if(HotSince<0) HotSince=I; }
                else HotSince=-1;
            }
            // Push or save when the pace mode changes and holds for three seconds.
            if(SinceGreen>=20*SimFrameHz)
            {
                if(PaceShown==MAX_uint32) PaceShown=PaceCandidate=Car.pace_mode;
                if(Car.pace_mode!=PaceCandidate) { PaceCandidate=Car.pace_mode; PaceSince=I; }
                if(PaceCandidate!=PaceShown && I-PaceSince>=3*SimFrameHz)
                {
                    const bool bLate=I-PaceSince>15*SimFrameHz;
                    if(PaceCandidate==SIM_PACE_PUSH) { if(PlaySpeech(ECall::RadioPush,2,I,Cabin,45) || bLate) PaceShown=PaceCandidate; }
                    else if(PaceCandidate==SIM_PACE_SAVE) { if(PlaySpeech(ECall::RadioSave,2,I,Cabin,45) || bLate) PaceShown=PaceCandidate; }
                    else PaceShown=PaceCandidate;
                }
            }
            // Idea 6: the new position once it has held for five seconds, and a gap at some lap ends.
            if(int32(Car.position)!=CandidatePosition) { CandidatePosition=int32(Car.position); PositionSince=I; }
            if(HeardPosition==0 || SinceGreen<20*SimFrameHz) HeardPosition=CandidatePosition;
            else if(CandidatePosition!=HeardPosition && I-PositionSince>=5*SimFrameHz)
            {
                if(PlayNumber(ECall::RadioNumPosition,CastPositionSlot(uint32(CandidatePosition)),I,Cabin,25)
                    || I-PositionSince>=15*SimFrameHz) HeardPosition=CandidatePosition;
            }
        }

        int32 Near=INDEX_NONE, Side=INDEX_NONE, Ahead=INDEX_NONE;
        double Best=100., SideGap=5., AheadGap=50.;
        if(Length>200. && OnTrack(Car) && Car.speed_mps>8.)
        {
            for(int32 C=0;C<Cars;++C)
            {
                const auto& Other=B.Status[C];
                if(C==Cabin || Other.run_state==SIM_RUN_WITHDRAWN || Other.pit_phase!=SIM_PIT_RACING) continue;
                const double D=Gap(Car,Other), Lateral=FMath::Abs(Other.t-Car.t);
                if(FMath::Abs(Other.speed_mps)<1. && Lateral<=2.8 && D>=14. && D<Best)
                { Best=D; Near=C; }
                if(!OnTrack(Other) || Other.speed_mps<12.) continue;
                if(FMath::Abs(D)<SideGap && Lateral>=1.6 && Lateral<=4.9 && Car.speed_mps>12.)
                { SideGap=FMath::Abs(D); Side=C; }
                if(D>12. && D<AheadGap && Lateral<2.6 && Car.speed_mps>Other.speed_mps+2.7)
                { AheadGap=D; Ahead=C; }
            }
        }
        if(Near!=Hazard) { Hazard=Near; HazardSince=I; }
        if(Near==INDEX_NONE && I-HazardSince>=3*SimFrameHz) AnnouncedHazard=INDEX_NONE;
        if(Near!=INDEX_NONE && Near!=AnnouncedHazard && I-HazardSince>=SimFrameHz/2
            && PlaySpeech(ECall::StoppedAhead,4,I,Cabin,12))
            AnnouncedHazard=Near;
        if(Side!=Alongside)
        {
            if(Side==INDEX_NONE && bCalledAlongside) { Clearing=Alongside; ClearanceSince=I; }
            else Clearing=INDEX_NONE;
            Alongside=Side; AlongsideSince=I; bCalledAlongside=false;
        }
        if(Side!=INDEX_NONE && !bCalledAlongside && I-AlongsideSince>=SimFrameHz/3 &&
            (Near==INDEX_NONE || I-HazardSince<SimFrameHz/2))
            bCalledAlongside=PlayBattle(RadioStories[Cabin],EBattleBeat::Alongside,ECall::RadioAlongside,I,Cabin,Side,SideGap,3);
        if(Clearing!=INDEX_NONE && Side==INDEX_NONE && Near==INDEX_NONE &&
            I-ClearanceSince>=SimFrameHz/2 && I-ClearanceSince<3*SimFrameHz)
        {
            const double Clearance=FMath::Abs(Gap(Car,B.Status[Clearing]));
            if(Clearance>=7. && Car.speed_mps>8. && OnTrack(Car) && Clip<0)
            {
                if(PlayBattle(RadioStories[Cabin],EBattleBeat::Clear,ECall::RadioClear,I,Cabin,Clearing,Clearance,3)) Clearing=INDEX_NONE;
            }
        }
        if(Ahead!=ClosingOn) { ClosingOn=Ahead; ClosingSince=I; }
        if(Ahead!=INDEX_NONE && Side==INDEX_NONE && Near==INDEX_NONE && I-ClosingSince>=2*SimFrameHz)
            PlayBattle(RadioStories[Cabin],EBattleBeat::Closing,ECall::RadioClosing,I,Cabin,Ahead,AheadGap);

        // The observer can offer a measured number instead of repeating
        // "defend": same race lap progress, a verified adjacent position and
        // a stable live time estimate. A valid line interval can corroborate
        // the estimate but an older interval alone never triggers a call.
        if(I%15!=0 || SinceGreen<11*SimFrameHz || Length<=200. || !OnTrack(Car) ||
            Car.speed_mps<15. || Near!=INDEX_NONE || Side!=INDEX_NONE) continue;
        // The direction heard least recently goes first; one read-out per 45 s across both.
        const bool bBehindFirst=HeardRadioGaps[Cabin][1].At<HeardRadioGaps[Cabin][0].At;
        for(int32 Dir:{bBehindFirst ? 1 : -1, bBehindFirst ? -1 : 1})
        {
            const int64 LastRead=FMath::Max(HeardRadioGaps[Cabin][0].At,HeardRadioGaps[Cabin][1].At);
            if(LastRead>=0 && I-LastRead<45*SimFrameHz) break;
            const int32 DirectionIndex=Dir<0 ? 0 : 1;
            auto& State=RadioGaps[Cabin][DirectionIndex];
            auto& Heard=HeardRadioGaps[Cabin][DirectionIndex];
            const int32 Position=int32(Car.position)+Dir;
            for(int32 J=0;J<Cars;++J)
            {
                const auto& Other=B.Status[J];
                if(J==Cabin || !SameClass(J,Cabin) || int32(Other.position)!=Position || !OnTrack(Other) || Other.speed_mps<15.) continue;
                const double RaceGap=Other.s-Car.s+double(int64(Other.laps)-int64(Car.laps))*Length;
                const double TrackGap=Gap(Car,Other);
                if(FMath::Abs(RaceGap-TrackGap)>.02 || (Dir<0 ? TrackGap : -TrackGap)<7.) break;
                const double Live=Dir<0 ? Behind(Other,Car) : Behind(Car,Other);
                if(!FMath::IsFinite(Live) || Live<.25 || Live>3.5) break;
                if(State.Candidate!=J || I-State.LastSeen>SimFrameHz/2 || FMath::Abs(Live-State.Sample)>.34)
                { State.Candidate=J; State.Sample=Live; State.Since=I; }
                State.LastSeen=I;
                const auto* Battle=RadioStories[Cabin].Find(StoryKey(Cabin,J));
                const bool bAlreadyTalking=Battle && Battle->HeardAt>=0 && I-Battle->HeardAt<10*SimFrameHz;
                if(Clip>=0 || bAlreadyTalking || I-State.Since<2*SimFrameHz) break;

                const double Timing=Dir<0 ? Car.interval_s : Other.interval_s;
                const double Fact=Car.laps>Prev.laps && FMath::IsFinite(Timing) && FMath::Abs(Live-Timing)<.25
                    ? Timing : Live;
                const int32 Slot=GapSlot(Fact);
                // The rounded asset is what the driver actually hears. A fresh report on the same car needs a
                // different spoken number and material movement, and says which way it moved.
                if(Slot<0) break;
                const bool bSame=Heard.Opponent==J && Heard.At>=0 && I-Heard.At<=120*SimFrameHz &&
                    Heard.CarStops==Car.stops && Heard.OppStops==Other.stops;
                if(bSame && (Heard.Slot==Slot || FMath::Abs(Fact-Heard.Seconds)<FMath::Max(.40,Heard.Seconds*.25))) break;
                const ECall Plain=Dir<0 ? ECall::RadioNumGapAhead : ECall::RadioNumGapBehind;
                const int32 Trend=!bSame ? 0 : SlotSeconds(Slot)<SlotSeconds(Heard.Slot) ? -1 : 1;
                ECall Opener=Plain;
                // Stage 2 M: now and then the driver asks for the gap ahead and the engineer answers with the number.
                if(bRadioStrategy && Dir<0 && Trend==0 && (SpeechHash(I,887,VoiceSeed)%3)==0) Opener=Situational(ECall::RadioAskGapAhead);
                if(Trend<0) Opener=Situational(Dir<0 ? ECall::RadioNumGapAheadDown : ECall::RadioNumGapBehindDown);
                else if(Trend>0) Opener=Situational(Dir<0 ? ECall::RadioNumGapAheadUp : ECall::RadioNumGapBehindUp);
                // "Closing" has just been said as its own call.
                if(Dir<0 && Trend<0 && I-LastKind[static_cast<int32>(ECall::RadioClosing)]<20*SimFrameHz) break;
                if(PlayNumber(Opener,Slot,I,Cabin,0))
                {
                    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                        VoiceTrace+=FString::Printf(TEXT("voice_fact mode=1 tick=%lld car=%d opponent=%d direction=%d gap_s=%.3f trend=%d prev_gap_s=%.3f prev_tick=%lld cue=%d\n"),
                            I,Cabin+1,J+1,Dir,Fact,Opener==Plain ? 0 : Trend,bSame ? SlotSeconds(Heard.Slot) : -1.,
                            bSame ? Heard.At : int64(-1),int32(Opener));
                    Heard={J,Slot,I,Fact,Car.stops,Other.stops};
                }
                break;
            }
        }

        // Quiet-time facts. Only what the recording shows, never over traffic, and well apart.
        if(Clip>=0 || SinceGreen<25*SimFrameHz || I-LastCall<10*SimFrameHz || I-LastFillerAt<25*SimFrameHz ||
            !RadioCalm(I)) continue;
        if(PendingLapFact.Cue!=INDEX_NONE && I>PendingLapFact.Expires) PendingLapFact={};
        const double Front=Car.tyre_temp_c[0], Rear=Car.tyre_temp_c[1], Window=TyreWindow(Car.compound_id);
        const FLapFact Fact=PendingLapFact;
        int32 Said=INDEX_NONE;
        if(Fact.Cue!=INDEX_NONE && PlaySpeech(static_cast<ECall>(Fact.Cue),1,I,Cabin))
        { Said=Fact.Cue; PendingLapFact={}; }
        else if(HotSince>=0 && I-HotSince>=10*SimFrameHz && PlaySpeech(ECall::RadioTyresHot,1,I,Cabin,150))
            Said=int32(ECall::RadioTyresHot);
        else if(!bTyresGood && !bTyresIn && StintSince>=0 && I-StintSince>=60*SimFrameHz &&
            FMath::Abs(Front-Window)<=8. && FMath::Abs(Rear-Window)<=8. && PlaySpeech(ECall::RadioTyresGood,1,I,Cabin))
        { bTyresGood=true; Said=int32(ECall::RadioTyresGood); }
        else if(EncourageCount<3 && I-LastCall>=30*SimFrameHz && PlaySpeech(ECall::RadioEncourage,1,I,Cabin,100))
        { ++EncourageCount; Said=int32(ECall::RadioEncourage); }
        if(Said!=INDEX_NONE)
        {
            LastFillerAt=I;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_filler tick=%lld car=%d cue=%d pos=%u own_s=%.3f rival_s=%.3f temp_f=%.1f temp_r=%.1f window=%.0f\n"),
                    I,Cabin+1,Said,Car.position,Said==Fact.Cue ? Fact.Own : -1.,Said==Fact.Cue ? Fact.Rival : -1.,
                    Front,Rear,Window);
        }
    }
}

void FRaceAudio::SpeakStewardFlag(int64 I)
{
    // The recorded flag is not the winner; an old bank without the neutral line stays quiet.
    if(HasCue(ECall::CastFinishPending,BroadcastMask)) PlaySpeech(ECall::CastFinishPending,5,I,INDEX_NONE);
}

void FRaceAudio::DispatchStewardFinish(const FSimRecording& Rec,int64 I,const FSimFrame& B)
{
    if(!Busy(I) && I-ClipEndedAt>=SimFrameHz*6/5){
        const auto C=StewardCandidate(I,B);
        if(C.Id) SpeakSteward(C,I,B);
        else SpeakOfficialWinner(Rec,I,B,false);
    }
}

void FRaceAudio::ClearFinishPending(int64 I)
{
    DropPendingPass(I,TEXT("finish"));
    PendingIncident.bValid=false; PitCar=INDEX_NONE; PendingFastest=INDEX_NONE;
    PendingContact.bValid=PendingYellow.bValid=PendingStop.bValid=false; PendingRadio={};
}

bool FRaceAudio::HandleBroadcastFinish(const FSimRecording& Rec,int64 I,int64 Finish,const FSimFrame& A,const FSimFrame& B,int32 Lead,double Margin)
{
    const bool bStewardRace=Rec.PenaltyTimeline()!=nullptr;
    if(I==Finish && bStewardRace) SpeakStewardFlag(I);
    else if(I==Finish)
    {
        // Idea 3: a close finish when the second car is within a second of the line.
        const ECall Plain=Margin<1. ? Situational(ECall::RaceFinishClose) : ECall::RaceFinish;
        if(PlaySpeech(HotOr(ECall::RaceFinishHot,Plain,Margin<.3,I),5,I,INDEX_NONE,0,Lead))
        { bFinishHeard=true; WrapWinner=Lead; FinishTick=B.SimTick; }
    }
    if(Finish>=0 && I>=Finish)
    {
        ClearFinishPending(I);
        if(I>Finish && !bStewardRace) DispatchWrapUp(I,A,B);
        else if(bStewardRace) DispatchStewardFinish(Rec,I,B);
        return true;
    }
    return false;
}

bool FRaceAudio::SpeakOfficialWinner(const FSimRecording& Rec,int64 I,const FSimFrame& B,bool bTerminal)
{
    if(OfficialWinner.Said || ReplayVoice.bActive) return false;
    const auto* Timeline=Rec.PenaltyTimeline();const auto* Cursor=Rec.GetPenaltyCursor(I);
    const auto* State=Timeline&&Cursor?Timeline->Read(*Cursor,B.SimTick):nullptr;
    if(!RacePenalty::CanSealOfficial(State,Rec.IsOfficialSealed(),I,Rec.NumPublished()) || !State->CarCount ||
       State->OfficialRows[0].checker_tick==RacePenalty::Missing) return false;
    const int32 Winner=int32(State->OfficialRows[0].car);
    FParts Parts;Parts.bForceCallout=true;
    Parts.bTerminalOfficial=bTerminal && I==LastFrame &&
        OfficialWinner.PresentationReady(true,Speech==ESpeech::Broadcast,OnAir.Shows(Winner),Clip<0 && !QueuedVoice);
    if(!OnAir.Shows(Winner)||!PlayComposed(ECall::CastWinner,3,I,Winner,Parts))return false;
    OfficialWinner.Said=true;
    if(!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()){
        VoiceTrace+=FString::Printf(TEXT("voice_steward_seal tick=%lld sim_tick=%llu car=%d\n"),I,B.SimTick,Winner+1);
        VoiceTrace+=FString::Printf(TEXT("voice_steward_result tick=%lld sim_tick=%llu car=%d sealed=1 terminal=%d wait_ms=%d\n"),
            I,B.SimTick,Winner+1,int32(bTerminal),bTerminal?1200:0);
    }
    return true;
}

void FRaceAudio::RetryOfficialWinner(const FSimRecording& Rec,int64 I,double Dt,bool bLive)
{
    const auto* Timeline=Rec.PenaltyTimeline();
    if(!Timeline || OfficialWinner.Said) return;
    const auto& B=Rec.Get(I);const auto* Cursor=Rec.GetPenaltyCursor(I);
    const auto* State=Cursor?Timeline->Read(*Cursor,B.SimTick):nullptr;
    const bool bSealed=RacePenalty::CanSealOfficial(State,Rec.IsOfficialSealed(),I,Rec.NumPublished()) &&
        State->CarCount && State->OfficialRows[0].checker_tick!=RacePenalty::Missing;
    const bool bVisible=bSealed && OnAir.Shows(int32(State->OfficialRows[0].car));
    const bool bHadOfficialShot=OfficialShotFrame==I && OfficialShotCar!=INDEX_NONE;
    OfficialShotFrame=-1;OfficialShotCar=INDEX_NONE;
    if(bSealed && bLive && !bVisible &&
       Clip<0 && !QueuedVoice && HasCue(ECall::CastWinner,BroadcastMask)){
        OfficialShotFrame=I;OfficialShotCar=int32(State->OfficialRows[0].car);
        if(!bHadOfficialShot && (!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_steward_seal tick=%lld sim_tick=%llu car=%d\n"),I,B.SimTick,OfficialShotCar+1);
    }
    if(!OfficialWinner.Ready(bSealed,bLive,bVisible,Clip<0 && !QueuedVoice,Dt))return;
    // The sim clock is stopped. Only a completed physical mixer and elapsed quiet time
    // release its stale recording-clock end; never advance the displayed evidence tick.
    ClipEndFrame=FMath::Min(ClipEndFrame,I);
    SpeakOfficialWinner(Rec,I,B,true);
}

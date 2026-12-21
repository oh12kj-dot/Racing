from pathlib import Path

def change(p, pairs):
 p=Path(p); t=p.read_text(encoding='utf-8')
 for a,b in pairs:
  assert t.count(a)==1,(p,a,t.count(a))
  t=t.replace(a,b)
 p.write_text(t,encoding='utf-8',newline='\n')
d='ue/Source/RaceSpectator/'
change(d+'RaceAudio.h',[
 ('struct FTrackGeometry;','struct FTrackGeometry;\nstruct SimPassEvent;'),
 ('int64 FinishFrame,bool bBroadcast);','int64 FinishFrame,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes);'),
 ('    enum class ECall : uint8 { Box, ServiceDone, StoppedAhead, Retired, RaceGreen, LeadChange, RaceFinish, Count };','''    enum class ECall : uint8
    {
        Box, ServiceDone, StoppedAhead, Retired, RaceGreen, LeadChange, RaceFinish,
        RadioGreen, RadioAlongside, RadioClear, RadioLane, RadioRejoin, RadioPassed, RadioLost, RadioFlag,
        CastFormat5, CastFormat8, CastPitWindow, CastPitEntry, CastPass, CastLeadPressure, CastPackBattle,
        CastLeadClear, CastFinalLap, CastLeadPit, CastClosing, RadioClosing, Count
    };'''),
 ('    void PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car);\n    void DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin);','''    bool PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec=0);
    void DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
        uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes);'''),
 ('    int64 LeaderSince=0, HazardSince=0, LastCall=-3600;','''    int64 LeaderSince=0, HazardSince=0, LastCall=-3600;
    int64 LastKind[static_cast<int32>(ECall::Count)]={};
    int32 Alongside=INDEX_NONE, Clearing=INDEX_NONE, ClosingOn=INDEX_NONE;
    int64 AlongsideSince=0, ClearanceSince=0, ClosingSince=0;
    int32 TrackedLeader=INDEX_NONE, TrackedSecond=INDEX_NONE;
    double TrackedGap=0.;
    int64 GapSince=0;
    bool bCalledAlongside=false, bMentionedFormat=false, bMentionedPitWindow=false, bMentionedFinal=false, bRadioFinished=false;''')])
change(d+'RaceSpectatorGameMode.cpp',[
 ('bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty());',
  'bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty(), TotalLaps, PassCache);')])
change(d+'RaceAudio.cpp',[
 ('#include "SimRecording.h"','#include "SimRecording.h"\n#include "FieldFinish.h"\n#include "Algo/BinarySearch.h"'),
 ('int64 Finish,bool bBroadcast)','int64 Finish,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes)'),
 ('DispatchSpeech(Rec,LastFrame,I,Finish,Cabin);','DispatchSpeech(Rec,LastFrame,I,Finish,Cabin,RaceLaps,Passes);')])
p=Path(d+'RaceAudio.cpp')
t=p.read_text(encoding='utf-8')
start=t.index('void FRaceAudio::ResetSpeech()')
end=t.index('void FRaceAudio::ToggleRadio()',start)
t=t[:start]+'''void FRaceAudio::ResetSpeech()
{
    Clip=INDEX_NONE; ClipIndex=0; ClipPriority=0; SpeechDuck=0.f;
    StableLeader=CandidateLeader=Hazard=AnnouncedHazard=INDEX_NONE;
    LeaderSince=HazardSince=0; LastCall=-3600;
    for(auto& N:LastKind) N=-600*SimFrameHz;
    Alongside=Clearing=ClosingOn=INDEX_NONE;
    AlongsideSince=ClearanceSince=ClosingSince=0;
    TrackedLeader=TrackedSecond=INDEX_NONE; TrackedGap=0.; GapSince=0;
    bCalledAlongside=bMentionedFormat=bMentionedPitWindow=bMentionedFinal=bRadioFinished=false;
}

bool FRaceAudio::PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec)
{
    const int32 Next=static_cast<int32>(Kind);
    const int32 Cooldown=Speech==ESpeech::Broadcast ? 9 : 6;
    if(Clips[Next].IsEmpty() || (Clip>=0 && Priority<=ClipPriority)
        || (Priority<=2 && Frame-LastCall<Cooldown*SimFrameHz)
        || Frame-LastKind[Next]<RepeatSec*SimFrameHz) return false;
    Clip=Next; ClipIndex=0; ClipPriority=Priority; LastCall=LastKind[Next]=Frame;
    if(!CapturePath.IsEmpty())
        Trace+=FString::Printf(TEXT("speech kind=%d tick=%lld car=%d audio_s=%.4f\\n"),
            Next,Frame,Car+1,Capture.Num()/2./Rate);
    return true;
}

void FRaceAudio::DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
    uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes)
{
    if(To<=From) return;
    const double Length=Geometry ? Geometry->Length : 0.;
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
    int32 PassAt=Algo::UpperBoundBy(Passes,Rec.Get(From).SimTick,[](const SimPassEvent& P){ return P.tick; });
    for(int64 I=FMath::Max<int64>(1,From+1);I<=To;++I)
    {
        const auto& A=Rec.Get(I-1);
        const auto& B=Rec.Get(I);
        const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
        if(B.SimTick<B.GreenTick) continue;
        const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
        const bool bGreen=A.SimTick<A.GreenTick;
        const uint32 Grid=FFieldFinish::GridLineCrossings;
        const auto Lap=[Grid](const SimCarStatus& S){return S.laps>Grid ? S.laps-Grid+1 : 1u;};
        int32 PassCar=INDEX_NONE, PassedCar=INDEX_NONE;
        for(; Passes.IsValidIndex(PassAt) && Passes[PassAt].tick<=B.SimTick; ++PassAt)
        {
            const auto& P=Passes[PassAt];
            const int32 Car=int32(P.car), Opp=P.opponent;
            if(P.tick<=A.SimTick || Car<0 || Car>=Cars || Opp<0 || Opp>=Cars
                || !OnTrack(B.Status[Car]) || !OnTrack(B.Status[Opp])
                || B.Status[Car].position>=B.Status[Opp].position
                || B.Status[Car].laps!=B.Status[Opp].laps) continue;
            if(Speech==ESpeech::Radio && Car!=Cabin && Opp!=Cabin) continue;
            PassCar=Car; PassedCar=Opp;
        }
        if(Speech==ESpeech::Broadcast)
        {
            if(bGreen) PlaySpeech(ECall::RaceGreen,4,I,INDEX_NONE);
            if(I==Finish) PlaySpeech(ECall::RaceFinish,5,I,INDEX_NONE);
            if(Finish>=0 && I>=Finish) continue;
            int32 Lead=INDEX_NONE, Second=INDEX_NONE;
            for(int32 C=0;C<Cars;++C)
            {
                const auto& S=B.Status[C];
                if(S.run_state!=SIM_RUN_RUNNING) continue;
                if(S.position==1) Lead=C; else if(S.position==2) Second=C;
                if(A.Status[C].pit_phase==SIM_PIT_BOXING && S.pit_phase==SIM_PIT_IN_LANE && S.position<=5)
                    PlaySpeech(ECall::CastPitEntry,2,I,C,30);
            }
            if(Lead==INDEX_NONE) { CandidateLeader=INDEX_NONE; continue; }
            const auto& First=B.Status[Lead];
            const uint32 LapNow=Lap(First);
            if(CandidateLeader!=Lead) { CandidateLeader=Lead; LeaderSince=I; }
            if(I-LeaderSince>=2*SimFrameHz && StableLeader!=Lead)
            {
                if(StableLeader!=INDEX_NONE && SinceGreen>=10*SimFrameHz)
                {
                    const auto& Old=B.Status[StableLeader];
                    const bool bPits=Old.pit_phase>=SIM_PIT_IN_LANE && Old.pit_phase<=SIM_PIT_STATIONARY;
                    if(PlaySpeech(bPits ? ECall::CastLeadPit : ECall::LeadChange,2,I,Lead,12)) StableLeader=Lead;
                    else if(I-LeaderSince>8*SimFrameHz) StableLeader=Lead;
                }
                else StableLeader=Lead;
            }
            if(PassCar!=INDEX_NONE && SinceGreen>=9*SimFrameHz)
                PlaySpeech(ECall::CastPass,2,I,PassCar,23);
            if(I%15!=0 || SinceGreen<7*SimFrameHz) continue;
            if(!bMentionedFormat && SinceGreen<=26*SimFrameHz && (RaceLaps==5 || RaceLaps==8))
                bMentionedFormat=PlaySpeech(RaceLaps==5 ? ECall::CastFormat5 : ECall::CastFormat8,1,I,Lead);
            if(!bMentionedFinal && RaceLaps>1 && LapNow==RaceLaps && First.race_dummy_unused_placeholder)
                bMentionedFinal=PlaySpeech(ECall::CastFinalLap,2,I,Lead);
            if(!bMentionedPitWindow && RaceLaps==8 && LapNow==3 && Length>0. && First.s<Length*.36)
                bMentionedPitWindow=PlaySpeech(ECall::CastPitWindow,2,I,Lead);
            if(Second!=INDEX_NONE && Length>0. && OnTrack(First) && OnTrack(B.Status[Second]) &&
                First.laps==B.Status[Second].laps && First.speed_mps>14. && B.Status[Second].speed_mps>14.)
            {
                const auto& Follower=B.Status[Second];
                const double D=Gap(Follower,First);
                if(Lead!=TrackedLeader || Second!=TrackedSecond || I-GapSince>4*SimFrameHz)
                { TrackedLeader=Lead; TrackedSecond=Second; TrackedGap=D; GapSince=I; }
                if(D>3. && D<85. && I-GapSince>=2*SimFrameHz &&
                    TrackedGap-D>5. && Follower.speed_mps>First.speed_mps+1.)
                    PlaySpeech(ECall::CastClosing,1,I,Second,40);
                else if(D>0. && D<28. && I-GapSince>=SimFrameHz)
                    PlaySpeech(ECall::CastLeadPressure,1,I,Second,42);
                else if(D>120. && I-GapSince>=2*SimFrameHz && SinceGreen>34*SimFrameHz)
                    PlaySpeech(ECall::CastLeadClear,1,I,Lead,72);
            }
            else TrackedLeader=TrackedSecond=INDEX_NONE;
            if(Length>0. && Clip<0 && I-LastCall>=13*SimFrameHz)
            {
                for(int32 C=0; C<Cars; ++C)
                {
                    const auto& X=B.Status[C];
                    if(!OnTrack(X) || X.position<3 || X.position>15 || X.speed_mps<15.) continue;
                    for(int32 J=0; J<Cars; ++J)
                    {
                        const auto& Y=B.Status[J];
                        if(C==J || !OnTrack(Y) || Y.position!=X.position+1 || X.laps!=Y.laps || Y.speed_mps<15.) continue;
                        const double D=FMath::Abs(Gap(X,Y)), T=FMath::Abs(X.t-Y.t);
                        if(D<4.5 && T>1.6 && T<5.4 && PlaySpeech(ECall::CastPackBattle,1,I,C,37)) break;
                    }
                    if(Clip>=0) break;
                }
            }
            continue;
        }

        if(Cabin<0 || Cabin>=Cars) continue;
        const auto& Prev=A.Status[Cabin];
        const auto& Car=B.Status[Cabin];
        if(bGreen && OnTrack(Car)) PlaySpeech(ECall::RadioGreen,3,I,Cabin);
        if(Prev.run_state==SIM_RUN_RUNNING && Car.run_state==SIM_RUN_RETIRED
            && (Finish<0 || I<Finish))
            PlaySpeech(ECall::Retired,5,I,Cabin);
        if(Car.run_state!=SIM_RUN_RUNNING) continue;
        if(Finish>=0 && I>=Finish)
        {
            if(!bRadioFinished && I-Finish<=110*SimFrameHz && Car.laps>Prev.laps && OnTrack(Car))
                bRadioFinished=PlaySpeech(ECall::RadioFlag,4,I,Cabin);
            continue;
        }
        if(Prev.pit_phase==SIM_PIT_RACING && Car.pit_phase==SIM_PIT_BOXING)
            PlaySpeech(ECall::Box,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_BOXING && Car.pit_phase==SIM_PIT_IN_LANE)
            PlaySpeech(ECall::RadioLane,3,I,Cabin,8);
        if(Prev.pit_phase==SIM_PIT_STATIONARY && Car.pit_phase==SIM_PIT_RELEASED)
            PlaySpeech(ECall::ServiceDone,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_RELEASED && Car.pit_phase==SIM_PIT_RACING)
            PlaySpeech(ECall::RadioRejoin,3,I,Cabin,12);
        if(PassCar==Cabin) PlaySpeech(ECall::RadioPassed,2,I,Cabin,18);
        else if(PassedCar==Cabin) PlaySpeech(ECall::RadioLost,2,I,Cabin,18);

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
        if(Side!=INDEX_NONE && !bCalledAlongside && I-AlongsideSince>=SimFrameHz/3 && I-LastCall>=5*SimFrameHz)
            bCalledAlongside=PlaySpeech(ECall::RadioAlongside,2,I,Cabin,14);
        if(Clearing!=INDEX_NONE && I-ClearanceSince>=SimFrameHz/2 && I-ClearanceSince<3*SimFrameHz)
        {
            const double Clearance=FMath::Abs(Gap(Car,B.Status[Clearing]));
            if(Clearance>=7. && Car.speed_mps>8. && OnTrack(Car) && Clip<0)
            {
                if(PlaySpeech(ECall::RadioClear,3,I,Cabin,10)) Clearing=INDEX_NONE;
            }
        }
        if(Ahead!=ClosingOn) { ClosingOn=Ahead; ClosingSince=I; }
        if(Ahead!=INDEX_NONE && Side==INDEX_NONE && Near==INDEX_NONE && I-ClosingSince>=2*SimFrameHz)
            PlaySpeech(ECall::RadioClosing,1,I,Cabin,36);
    }
}

''' +t[end:]
t=t.replace('First.race_dummy_unused_placeholder','Length>0. && First.s<Length*.23')
p.write_text(t,encoding='utf-8',newline='\n')


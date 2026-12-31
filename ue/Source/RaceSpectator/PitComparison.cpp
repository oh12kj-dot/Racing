#include "PitComparison.h"
#include "Algo/BinarySearch.h"

namespace
{
    constexpr int64 Stride=6; // 0.1 s, with interpolation across timing lines
    constexpr int64 MaxSteps=240; // capped after skip; never scan a whole race in one render
    constexpr double CheckpointSpacing=100.;
    constexpr FPitComparison::EUndercut Outcome(bool bTrailing,bool bEarlierLap,double Gap,uint32 PosA,uint32 PosB)
    {
        using E=FPitComparison::EUndercut;
        if(!bTrailing || !bEarlierLap || !PosA || !PosB) return E::None;
        if(Gap>.049 && PosA<PosB) return E::Succeeded;
        if(Gap<-.049 && PosA>PosB) return E::Failed;
        return E::None;
    }
    // Same-lap pit queue, timing ties and inconsistent observed classifications
    // must not be reported as a successful or failed undercut.
    static_assert(Outcome(true,true,.3,2,3)==FPitComparison::EUndercut::Succeeded);
    static_assert(Outcome(true,true,-.3,3,2)==FPitComparison::EUndercut::Failed);
    static_assert(Outcome(true,false,.3,2,3)==FPitComparison::EUndercut::None);
    static_assert(Outcome(false,true,.3,2,3)==FPitComparison::EUndercut::None);
    static_assert(Outcome(true,true,.3,3,2)==FPitComparison::EUndercut::None);
    static_assert(Outcome(true,true,.01,2,3)==FPitComparison::EUndercut::None);
    bool Running(const SimCarStatus& S)
    {
        return S.run_state==SIM_RUN_RUNNING && S.position>0 && FMath::IsFinite(S.s);
    }
    bool Track(const SimCarStatus& S)
    {
        return Running(S) && (S.pit_phase==SIM_PIT_RACING || S.pit_phase==SIM_PIT_BOXING);
    }
    bool Lane(const SimCarStatus& S)
    {
        return Running(S) && (S.pit_phase==SIM_PIT_IN_LANE || S.pit_phase==SIM_PIT_STATIONARY ||
            S.pit_phase==SIM_PIT_RELEASED);
    }
    double Dist(const SimCarStatus& S,double L) { return double(S.laps)*L+S.s; }

    double Cross(const SimCarStatus& P, const SimCarStatus& C, int64 At,double Q,double L)
    {
        if(!Track(P) || !Track(C)) { return -1.; }
        const auto A=Dist(P,L),B=Dist(C,L);
        if(A<Q && B>=Q && B-A<18. && C.speed_mps>1.)
            return (double(At-Stride)+Stride*(Q-A)/(B-A))/SimFrameHz;
        return -1.;
    }

    // The result frame's immutable incident cursor is authoritative. A
    // contact/incident involving either participant (not merely the pair)
    // contaminates a causal comparison. Keep any pre-existing interval if
    // it was still open at the before checkpoint; no future data is used.
    bool CleanIncidentWindow(const FSimRecording& Rec,int64 Result,uint64 From,uint64 To,int32 A,int32 B)
    {
        const auto* Timeline=Rec.PenaltyTimeline();
        const auto* Cursor=Rec.GetPenaltyCursor(Result);
        if(!Timeline || !Cursor || !Timeline->Read(*Cursor,To)) return false;
        TSet<uint64> OpenBefore;
        for(uint64 J=0;J<Cursor->Views;++J)
        {
            const auto* Timed=Timeline->ReadView(*Cursor,size_t(J),To);
            if(!Timed) return false;
            const auto& V=Timed->Value;
            const auto& E=V.event;
            if(E.car!=A && E.car!=B && E.opponent!=A && E.opponent!=B) continue;
            if(V.observed_tick>=From || E.start_tick>=From) return false;
            if(V.phase==RacePenalty::Open) OpenBefore.Add(E.incident_id);
            else if(V.phase==RacePenalty::Closed || V.phase==RacePenalty::Complete)
                OpenBefore.Remove(E.incident_id);
        }
        return OpenBefore.IsEmpty();
    }

    double LookBack(const FSimRecording& Rec,int32 Car,int64 I,double Q,double L)
    {
        // Only look back through a short, uninterrupted on-track window.
        const int64 Floor=FMath::Max(Stride,I-18*SimFrameHz);
        for(;I>=Floor;I-=Stride)
        {
            const auto& Prev=Rec.Get(I-Stride).Status[Car];
            const auto& Curr=Rec.Get(I).Status[Car];
            if(!Track(Prev) || !Track(Curr)) { return -1.; }
            const double T=Cross(Prev,Curr,I,Q,L);
            if(T>=0.) { return T; }
        }
        return -1.;
    }
}

void FPitComparison::Reset()
{
    Story=FStory{};
    Next=Stride;
}

FPitComparison::FView FPitComparison::Update(const FSimRecording& Rec,int64 Now,double L,TConstArrayView<SimPassEvent> Passes,bool bPassesKnown)
{
    if(L<1000. || Now<0 || Now>=Rec.NumPublished()) { return {}; }
    if(Now<Next-Stride) { Reset(); }
    for(int64 N=0;Next<=Now && N<MaxSteps;++N,Next+=Stride) { Step(Rec,Next,L); }
    if(Next<=Now || Story.A<0) { return {}; }
    FView V;
    V.A=Story.A; V.B=Story.B; V.Id=Story.Entry;
    V.bStrategy=Story.bStrategy;
    V.bBefore=Story.bBefore; V.Before=Story.Before; V.Rejoin=Story.RejoinMetres; V.Both=Story.BothMetres; V.Apart=Story.Apart;
    if(Story.Result>=0 && Now-Story.Result<=14*SimFrameHz)
    {
        V.Stage=EStage::Result;
        V.After=Story.CrossB-Story.CrossA;
        if(Story.bStrategy && bPassesKnown && Story.Outcome!=EUndercut::None && !Story.bEvidenceChecked)
        {
            const uint64 From=Rec.Get(Story.BeforeFrom).SimTick, To=Rec.Get(Story.Result).SimTick;
            const auto* Proof=Rec.GetStrategyFrame(Story.Result);
            if(Proof && Proof->PassThroughTick==To && Proof->PassEnd<=uint32(Passes.Num()))
            {
                // Only the authoritative published prefix through the verdict
                // frame: neither a delayed cache nor lookahead proves absence.
                Story.bEvidenceChecked=true;
                const TConstArrayView<SimPassEvent> Prefix(Passes.GetData(),int32(Proof->PassEnd));
                bool bTrackPass=false;
                for(int32 PIndex=Algo::LowerBoundBy(Prefix,From,[](const SimPassEvent& P){return P.tick;});
                    Prefix.IsValidIndex(PIndex);++PIndex)
                {
                    const SimPassEvent& P=Prefix[PIndex];
                    if(P.tick>To) break;
                    if((int32(P.car)==Story.A && (P.opponent==Story.B || P.opponent<0)) ||
                        (int32(P.car)==Story.B && (P.opponent==Story.A || P.opponent<0)))
                    { bTrackPass=true; break; }
                }
                if(!bTrackPass && Proof->bIncidentCoverage && CleanIncidentWindow(Rec,Story.Result,From,To,Story.A,Story.B))
                    Story.VerifiedOutcome=Story.Outcome;
            }
        }
        V.Undercut=Story.VerifiedOutcome;
    }
    else if(Story.Rejoin>=0 && Now-Story.Rejoin<=12*SimFrameHz) { V.Stage=EStage::Rejoin; }
    else if(Story.Rejoin<0 && Now-Story.Entry<=15*SimFrameHz) { V.Stage=EStage::Entry; }
    return V;
}

void FPitComparison::Step(const FSimRecording& Rec,int64 I,double L)
{
    const auto& Curr=Rec.Get(I);
    const auto& Prev=Rec.Get(I-Stride);
    if(Curr.CarCount!=Prev.CarCount || Curr.SimTick<Curr.GreenTick) { return; }
    if(Story.A>=0)
    {
        const int32 A=Story.A, B=Story.B;
        if(A>=int32(Curr.CarCount) || B>=int32(Curr.CarCount) || !Running(Curr.Status[A]) || !Running(Curr.Status[B]) ||
            (Story.Result>=0 && I-Story.Result>14*SimFrameHz) ||
            I-Story.Entry>(Story.bStrategy ? 600 : 180)*SimFrameHz)
        { Story=FStory{}; }
        else
        {
            const auto& CA=Curr.Status[A]; const auto& CB=Curr.Status[B];
            const auto& PA=Prev.Status[A]; const auto& PB=Prev.Status[B];
            if(Story.bStrategy && ((Story.Rejoin>=0 && Lane(CA)) ||
                (Story.bRivalRejoined && Lane(CB)) || CA.stops>Story.StopsA+1 || CB.stops>Story.StopsB+1))
            { Story=FStory{}; return; } // do not attribute a later stop to this comparison
            if(Lane(CB) && !Story.bRivalEntered)
            {
                Story.bRivalEntered=true; Story.Apart=(Dist(CB,L)-Story.EntryDist)/L;
                Story.bEarlierLap=PB.laps>Story.EntryLapA;
            }
            if(Story.bRivalEntered && Lane(PB) && Track(CB) && CB.stops>Story.StopsB)
                Story.bRivalRejoined=true;
            if(Story.Rejoin<0 && Lane(PA) && Track(CA) && CA.stops>Story.StopsA)
            {
                Story.Rejoin=I;
                Story.RejoinMetres=Dist(CA,L)-Dist(CB,L);
            }
            if(Story.Rejoin>=0 && Story.bRivalRejoined && !Story.bBoth)
            {
                Story.bBoth=true;
                Story.BothMetres=Dist(CA,L)-Dist(CB,L);
            }
            if(Story.Rejoin>=0 && Story.bRivalRejoined && Story.Line<0. && Track(CA) && Track(CB))
            {
                const auto Lead=FMath::Max(Dist(CA,L),Dist(CB,L));
                // OFF retains the original immediate checkpoint. ON needs at
                // least two whole laps of post-return driving by BOTH cars:
                // use a common timing line beyond the leading car +2L.
                const double Earliest=Lead+60.+(Story.bStrategy?2.*L:0.);
                Story.Line=CheckpointSpacing*(1.+FMath::FloorToDouble(Earliest/CheckpointSpacing));
            }
            if(Story.Line>=0. && Story.Result<0)
            {
                if(Story.CrossA<0.) { Story.CrossA=Cross(PA,CA,I,Story.Line,L); }
                if(Story.CrossB<0.) { Story.CrossB=Cross(PB,CB,I,Story.Line,L); }
                if(Story.CrossA>=0. && Story.CrossB>=0.)
                {
                    Story.Result=I;
                    // The originally trailing earlier-stopper must actually cross ahead
                    // and be classified ahead. Conversely failure means still behind.
                    // Ties, conflicting order, and entry on the same lap stay unclassified.
                    if(Story.bStrategy && Story.bOriginallyTrailing && Story.bEarlierLap)
                    {
                        Story.Outcome=Outcome(Story.bOriginallyTrailing,Story.bEarlierLap,
                            Story.CrossB-Story.CrossA,CA.position,CB.position);
                    }
                }
            }
            return;
        }
    }

    const bool bStrategy=Rec.GetStrategyFrame(I)!=nullptr;
    double Best=1.e12;
    for(int32 A=0; A<int32(Curr.CarCount); ++A)
    {
        const auto& PA=Prev.Status[A]; const auto& CA=Curr.Status[A];
        if(!Track(PA) || !Lane(CA) || (!bStrategy && PA.stops>0) || PA.position>12) { continue; }
        for(int32 B=0; B<int32(Curr.CarCount); ++B)
        {
            const auto& PB=Prev.Status[B]; const auto& CB=Curr.Status[B];
            if(A==B || RaceLineup::ClassOf(A,ERaceClass::GT3)!=RaceLineup::ClassOf(B,ERaceClass::GT3) || !Track(PB) || !Track(CB) || (!bStrategy && CB.stops>0) ||
                (bStrategy && (PA.position<=PB.position || PA.laps!=PB.laps || PA.stops!=PB.stops)) ||
                FMath::Abs(int32(PB.position)-int32(PA.position))>3) { continue; }
            const double M=FMath::Abs(Dist(PA,L)-Dist(PB,L));
            if(M>115. || M>=Best) { continue; }
            const double Trail=FMath::Min(Dist(PA,L),Dist(PB,L));
            const double Q=CheckpointSpacing*FMath::FloorToDouble((Trail-4.)/CheckpointSpacing);
            const double T1=LookBack(Rec,A,I-Stride,Q,L),T2=LookBack(Rec,B,I-Stride,Q,L);
            if(T1<0. || T2<0. || (bStrategy && T2-T1>=-.049)) { continue; } // actual trailing gap required for strategy pair
            Best=M;
            Story=FStory{};
            Story.A=A; Story.B=B; Story.Entry=I;
            Story.EntryDist=Dist(CA,L);
            Story.bStrategy=bStrategy;
            Story.bOriginallyTrailing=bStrategy && PA.position>PB.position && T2-T1<-.049;
            Story.StopsA=bStrategy ? PA.stops : 0;
            Story.StopsB=bStrategy ? PB.stops : 0;
            Story.EntryLapA=PA.laps;
            // Baseline starts at the actual preceding common-line passage,
            // not just the later frame on which the first car enters pit lane.
            Story.BeforeFrom=FMath::Max<int64>(0,FMath::FloorToInt64(FMath::Min(T1,T2)*SimFrameHz)-Stride);
            Story.bBefore=true;
            Story.Before=T2-T1;
        }
    }
}

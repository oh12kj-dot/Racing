#include "PitComparison.h"

namespace
{
    constexpr int64 Stride=6; // 0.1 s, with interpolation across timing lines
    constexpr int64 MaxSteps=240; // capped after skip; never scan a whole race in one render
    constexpr double CheckpointSpacing=100.;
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

FPitComparison::FView FPitComparison::Update(const FSimRecording& Rec,int64 Now,double L)
{
    if(L<1000. || Now<0 || Now>=Rec.NumPublished()) { return {}; }
    if(Now<Next-Stride) { Reset(); }
    for(int64 N=0;Next<=Now && N<MaxSteps;++N,Next+=Stride) { Step(Rec,Next,L); }
    if(Next<=Now || Story.A<0) { return {}; }
    FView V;
    V.A=Story.A; V.B=Story.B; V.Id=Story.Entry;
    V.bBefore=Story.bBefore; V.Before=Story.Before; V.Rejoin=Story.RejoinMetres; V.Both=Story.BothMetres; V.Apart=Story.Apart;
    if(Story.Result>=0 && Now-Story.Result<=14*SimFrameHz)
    {
        V.Stage=EStage::Result;
        V.After=Story.CrossB-Story.CrossA;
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
            I-Story.Entry>180*SimFrameHz)
        { Story=FStory{}; }
        else
        {
            const auto& CA=Curr.Status[A]; const auto& CB=Curr.Status[B];
            const auto& PA=Prev.Status[A]; const auto& PB=Prev.Status[B];
            if(Lane(CB) && !Story.bRivalEntered) { Story.bRivalEntered=true; Story.Apart=(Dist(CB,L)-Story.EntryDist)/L; }
            if(Story.bRivalEntered && Lane(PB) && Track(CB) && CB.stops>0)
                Story.bRivalRejoined=true;
            if(Story.Rejoin<0 && Lane(PA) && Track(CA) && CA.stops>0)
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
                Story.Line=CheckpointSpacing*(1.+FMath::FloorToDouble((Lead+60.)/CheckpointSpacing));
            }
            if(Story.Line>=0. && Story.Result<0)
            {
                if(Story.CrossA<0.) { Story.CrossA=Cross(PA,CA,I,Story.Line,L); }
                if(Story.CrossB<0.) { Story.CrossB=Cross(PB,CB,I,Story.Line,L); }
                if(Story.CrossA>=0. && Story.CrossB>=0.) { Story.Result=I; }
            }
            return;
        }
    }

    double Best=1.e12;
    for(int32 A=0; A<int32(Curr.CarCount); ++A)
    {
        const auto& PA=Prev.Status[A]; const auto& CA=Curr.Status[A];
        if(!Track(PA) || !Lane(CA) || PA.stops>0 || PA.position>12) { continue; }
        for(int32 B=0; B<int32(Curr.CarCount); ++B)
        {
            const auto& PB=Prev.Status[B]; const auto& CB=Curr.Status[B];
            if(A==B || RaceLineup::ClassOf(A,ERaceClass::GT3)!=RaceLineup::ClassOf(B,ERaceClass::GT3) || !Track(PB) || !Track(CB) || CB.stops>0 ||
                FMath::Abs(int32(PB.position)-int32(PA.position))>3) { continue; }
            const double M=FMath::Abs(Dist(PA,L)-Dist(PB,L));
            if(M>115. || M>=Best) { continue; }
            const double Trail=FMath::Min(Dist(PA,L),Dist(PB,L));
            const double Q=CheckpointSpacing*FMath::FloorToDouble((Trail-4.)/CheckpointSpacing);
            const double T1=LookBack(Rec,A,I-Stride,Q,L),T2=LookBack(Rec,B,I-Stride,Q,L);
            if(T1<0. || T2<0.) { continue; } // no fabricated gap from metres/speed
            Best=M;
            Story=FStory{};
            Story.A=A; Story.B=B; Story.Entry=I;
            Story.EntryDist=Dist(CA,L);
            Story.bBefore=true;
            Story.Before=T2-T1;
        }
    }
}

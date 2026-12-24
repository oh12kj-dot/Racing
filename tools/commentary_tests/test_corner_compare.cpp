// Builds and checks ue/Source/RaceSpectator/CornerCompare.h without the engine:
//   cl /std:c++17 /EHsc /W4 /WX /I ue\Source\RaceSpectator tools\commentary_tests\test_corner_compare.cpp
#include "CornerCompare.h"
#include <cstdio>
using namespace RaceCompare;
static int Failures=0;
#define EXPECT(c) do { if(!(c)) { std::printf("FAIL %s:%d %s\n",__FILE__,__LINE__,#c); ++Failures; } } while(0)

namespace
{
    constexpr double Hz=60., Length=2000.;
    // Two corners, 400-500 (apex 440) and 1000-1100 (apex 1050); the longest stretch, 1300 m, runs over the line.
    std::vector<FBend> Bends() { return {{400.,500.,440.},{1000.,1100.,1050.}}; }
    // A car that drives at 50 m/s, slower by Slow from 260 to 440 m, and is at Top on the straight.
    struct FCar { double S=0., Dist=0., Slow=0., Top=60., BrakeAt=330.; bool bDab=false; };
    double SpeedAt(const FCar& C)
    {
        if(C.S>=260. && C.S<440.) return 50.-C.Slow;
        if(C.S>=1400. && C.S<1900.) return C.Top;
        return 50.;
    }
    // Drives both cars for Laps, the second one Gap metres behind.
    double Drive(FHistory& H,FCar A,FCar B,double Gap,double Laps,bool bPitB=false)
    {
        A.S=1200.; B.S=1200.-Gap;
        double Tick=0.;
        while(A.Dist<Laps*Length)
        {
            ++Tick;
            int I=0;
            for(FCar* C:{&A,&B})
            {
                const double V=SpeedAt(*C), S0=C->S, S1=S0+V/Hz;
                // On the brakes from BrakeAt to the apex, losing speed; a dab is 0.1 s of brake at 280 m with the throttle on.
                C->S=std::fmod(S1,Length); C->Dist+=V/Hz;
                const bool bOn=C->S>=C->BrakeAt && C->S<440., bDab=C->bDab && C->S>=280. && C->S<285.;
                H.Step(I,Tick,S0,C->S,V-(bOn ? (C->S-C->BrakeAt)*.1 : 0.),bOn ? .15 : bDab ? .3 : 0.,bOn ? 0. : .7,!(I==1 && bPitB && C->Dist>Laps*Length-1500. && C->Dist<Laps*Length-1400.));
                ++I;
            }
        }
        return Tick;
    }
    int ZoneOf(const FHistory& H,int Corner,int Part)
    {
        for(size_t Z=0;Z<H.Zones.size();++Z) if(H.Zones[Z].Corner==Corner && H.Zones[Z].Part==Part) return int(Z);
        return -1;
    }
    bool Near(double A,double B,double E) { return std::fabs(A-B)<=E; }
}

int main()
{
    const auto Clean=[](int32_t,double,double){ return true; };
    FHistory H; H.Build(Bends(),Length);
    EXPECT(H.Zones.size()==5);
    const int In1=ZoneOf(H,1,Entry), Out1=ZoneOf(H,1,Exit), Line=ZoneOf(H,0,Straight);
    EXPECT(Near(H.Zones[size_t(In1)].From,250.,1e-9) && Near(H.Zones[size_t(In1)].Length,190.,1e-9));
    EXPECT(Near(H.Zones[size_t(Line)].From,1100.,1e-9) && Near(H.Zones[size_t(Line)].Length,1300.,1e-9)); // over the line

    // The car behind is 5 m/s slower into corner 1: 180 m at 45 instead of 50 m/s, 0.4 s, every lap.
    FCar Front, Slow; Slow.Slow=5.;
    double Now=Drive(H,Front,Slow,60.,3.4);
    FPairLaps P;
    EXPECT(LastTwo(H,0,1,In1,Now,Hz,Clean,P) && Near(TimeLost(P,Hz),.4,.02));
    EXPECT(LastTwo(H,0,1,Out1,Now,Hz,Clean,P) && TimeLost(P,Hz)==0.);
    // The other way round there is no pair: the slower car never leaves a zone first.
    EXPECT(!LastTwo(H,1,0,In1,Now,Hz,Clean,P));
    // A note about either car on one of the laps, or a pit visit, leaves the laps out.
    EXPECT(!LastTwo(H,0,1,In1,Now,Hz,[](int32_t Car,double,double){ return Car!=0; },P));
    EXPECT(!LastTwo(H,0,1,In1,Now,Hz,[](int32_t Car,double,double){ return Car!=1; },P));
    H.Clear(); Now=Drive(H,Front,Slow,60.,3.4,true);
    EXPECT(!LastTwo(H,0,1,In1,Now,Hz,Clean,P));
    // Too few laps, and laps that are too old.
    H.Clear(); Now=Drive(H,Front,Slow,60.,1.8);
    EXPECT(!LastTwo(H,0,1,In1,Now,Hz,Clean,P));
    H.Clear(); Now=Drive(H,Front,Slow,60.,3.4);
    EXPECT(!LastTwo(H,0,1,In1,Now+61.*Hz,Hz,Clean,P));

    // Faster into the corner: below zero. Twice() needs both laps, the same way.
    FCar Quick; Quick.Slow=-5.;
    H.Clear(); Now=Drive(H,Front,Quick,120.,3.4);
    EXPECT(LastTwo(H,0,1,In1,Now,Hz,Clean,P) && TimeLost(P,Hz)<-.10);
    EXPECT(Twice(.2,-.2,.1)==0. && Twice(.2,.09,.1)==0. && Twice(-.2,-.3,.1)==-.2);

    // Top speed: 5 m/s = 18 km/h more, but only with 0.8 s between them.
    FCar Fast; Fast.Top=65.;
    H.Clear(); Now=Drive(H,Front,Fast,150.,4.4);
    EXPECT(LastTwo(H,0,1,Line,Now,Hz,Clean,P) && Near(TopSpeed(P,Hz),18.,.01));
    H.Clear(); Now=Drive(H,Front,Front,30.,4.4);
    EXPECT(LastTwo(H,0,1,Line,Now,Hz,Clean,P));
    P.Back[0].Top=P.Back[1].Top=70.;
    EXPECT(TopSpeed(P,Hz)==0.);

    // Braking 12 m later into corner 1, measured to the frame (under a metre a frame here).
    FCar Late; Late.BrakeAt=342.;
    H.Clear(); Now=Drive(H,Front,Late,60.,3.4);
    EXPECT(LastTwo(H,0,1,In1,Now,Hz,Clean,P) && Near(BrakesLater(P),12.,1.));
    // Already on the brakes at the start of the zone: no braking point, nothing to compare.
    FCar Early; Early.BrakeAt=240.;
    H.Clear(); Now=Drive(H,Early,Late,60.,3.4);
    EXPECT(LastTwo(H,0,1,In1,Now,Hz,Clean,P) && P.Front[0].Brake==-2. && BrakesLater(P)==0.);

    // A dab at the brake with the throttle still on is not the braking point: the real one is 12 m earlier here.
    FCar Dab; Dab.BrakeAt=342.; Dab.bDab=true;
    H.Clear(); Now=Drive(H,Dab,Front,60.,3.4);
    EXPECT(LastTwo(H,0,1,In1,Now,Hz,Clean,P) && Near(P.Front[0].Brake,92.,1.) && Near(BrakesLater(P),-12.,1.));

    // The same drive gives the same numbers after a rebuild (a seek).
    FHistory A, B; A.Build(Bends(),Length); B.Build(Bends(),Length);
    Drive(A,Front,Slow,60.,2.); A.Clear(); Drive(A,Front,Slow,60.,3.4); Drive(B,Front,Slow,60.,3.4);
    EXPECT(A.Trip(1,In1,0).In==B.Trip(1,In1,0).In && A.Trip(1,In1,1).Out==B.Trip(1,In1,1).Out);
    // No corners, no zones: nothing happens.
    FHistory None; None.Build({},Length); None.Step(0,1.,0.,1.,50.,0.,0.,true);
    EXPECT(None.Zones.empty());

    std::printf(Failures ? "corner compare: %d FAILED\n" : "corner compare: OK\n",Failures);
    return Failures!=0;
}

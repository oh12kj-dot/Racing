#pragma once
#include <algorithm>
#include <cmath>
#include <cstddef>

// Road replay choreography, entirely display-only. Gear state is observed; the
// precise clutch and hand actions are estimates (no actuator channel exists).
// Inputs never inspect a future frame. A fresh seek evaluates the same pose.
namespace RoadShiftV2
{
    struct FGate { double X=0.,Y=0.; }; // vehicle +X front, +Y right, cm
    struct FPose { FGate Gate{};double Reach=0.,Clutch=0.; FGate Guide{}; bool RearColumnGrip=false; };
    struct FEvent { int From=0,To=0;double Tick=0.; };
    constexpr double Duration=29.;
    constexpr bool Forward(int Gear,int Gears){return Gear>=1 && Gear<=Gears;}
    inline double Ease(double A,double B,double T){const double X=std::clamp((T-A)/(B-A),0.,1.);return X*X*(3.-2.*X);}
    inline double Mix(double A,double B,double T){return A+(B-A)*T;}
    inline FGate Gate(int Gear,int Gears,double Throw=2.7,double Row=2.05)
    {
        if(!Forward(Gear,Gears))return {};
        const double Col=(Gear-1)/2,Middle=(Gears/2-1)*.5;
        return {(Gear&1)?Throw:-Throw,(Col-Middle)*2.*Row};
    }
    // Starts at the previous actual display pose, then leaves the gear, crosses
    // neutral and enters the target. No lateral/fore-aft diagonal through gate.
    inline FPose Advance(FPose Start,int To,int Gears,double Age,double Throw,double Row)
    {
        const FGate Target=Gate(To,Gears,Throw,Row);
        const double ReachIn=Ease(0.,8.,Age),ReachOut=1.-Ease(21.,Duration,Age);
        const double ClutchIn=Ease(0.,5.,Age),ClutchOut=1.-Ease(18.,26.,Age);
        FPose P;P.RearColumnGrip=Start.RearColumnGrip;P.Reach=Mix(Start.Reach,1.,ReachIn)*ReachOut;
        P.Clutch=Mix(Start.Clutch,1.,ClutchIn)*ClutchOut;
        P.Gate.X=Age<13.?Mix(Start.Gate.X,0.,Ease(8.,13.,Age)):Target.X*Ease(16.,21.,Age);
        P.Gate.Y=Mix(Start.Gate.Y,Target.Y,Ease(13.,16.,Age));
        // Guidance direction is observed gate phase, never predicted gear.
        // Blend direction continuously through the neutral crossing. Palm
        // supports the knob opposite the movement (push/pull, not fist).
        const double Across=Ease(11.,14.,Age)*(1.-Ease(15.,18.,Age));
        const double Forward=Ease(14.,18.,Age);
        const double GuideIn=Ease(0.,4.,Age);
        P.Guide={Mix(Start.Guide.X,Mix(-Start.Gate.X,Target.X,Forward)*(1.-Across),GuideIn),Mix(Start.Guide.Y,(Target.Y-Start.Gate.Y)*Across,GuideIn)};
        return P;
    }
    // M2: choose the proven rear grasp for shifts touching that column,
    // except the exact rejected distant forward corner. The choice remains
    // fixed while the shift hand is away from the rim.
    inline bool RearGraspEvent(int From,int To,int Gears,double Throw=2.7,double Row=2.05)
    {
        const auto A=Gate(From,Gears,Throw,Row),B=Gate(To,Gears,Throw,Row);
        const auto DistantForward=[&](FGate G){return G.X>0.&&G.Y>Row;};
        return (A.Y< -Row||B.Y< -Row)&&!DistantForward(A)&&!DistantForward(B);
    }
    inline FPose BeginEvent(FPose Start,int From,int To,int Gears,double Throw=2.7,double Row=2.05)
    {if(Start.Reach==0.)Start.RearColumnGrip=RearGraspEvent(From,To,Gears,Throw,Row);return Start;}
    // Up to a bounded history window, observed events are given oldest first.
    // On consecutive shifts, use the previous trajectory at the event instant
    // as the next start; a driver doesn't teleport the hand back to the rim.
    inline FPose Pose(int Current,int Gears,double Now,const FEvent* Events,std::size_t N,double Throw=2.7,double Row=2.05)
    {
        if(!Forward(Current,Gears))return {};
        FPose P{Gate(Current,Gears,Throw,Row)};
        bool Active=false;double At=0.;int To=Current;
        for(std::size_t I=0;I<N;++I)
        {
            const auto& E=Events[I];
            if(E.Tick>Now || E.From==E.To || !Forward(E.From,Gears) || !Forward(E.To,Gears))continue;
            if(Active)P=Advance(P,To,Gears,E.Tick-At,Throw,Row);
            else P={Gate(E.From,Gears,Throw,Row)};
            // Select only before the hand starts moving. Consecutive events
            // retain the grasp until the hand has returned to the wheel.
            P=BeginEvent(P,E.From,E.To,Gears,Throw,Row);
            At=E.Tick;To=E.To;Active=true;
        }
        return Active?Advance(P,To,Gears,Now-At,Throw,Row):P;
    }
}

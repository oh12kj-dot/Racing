#pragma once

// The animation and boundary checks consume exactly the same timeline.
namespace RoadPitTimeline
{
    constexpr double UpBegin=1.52, UpEnd=1.97, DownBegin=7.01, DownEnd=7.53;
    constexpr double DeployBegin=.66, DeployEnd=1.42, StowBegin=DownEnd, StowEnd=8.16;
    constexpr double Clamp01(double X) { return X<0. ? 0. : X>1. ? 1. : X; }
    constexpr double Ease(double A,double B,double Time)
    {
        const double T=Clamp01((Time-A)/(B-A));
        return T*T*(3.-2.*T);
    }
    struct FSupport
    {
        double Deploy,Lift;
        constexpr bool CanRemove() const { return Deploy>=.999 && Lift>=.999; }
    };
    constexpr FSupport Evaluate(double Age,bool Parked,bool Safe)
    {
        return Parked && Safe ? FSupport{
            Ease(DeployBegin,DeployEnd,Age)*(1.-Ease(StowBegin,StowEnd,Age)),
            Ease(UpBegin,UpEnd,Age)*(1.-Ease(DownBegin,DownEnd,Age))}
            : FSupport{0.,0.};
    }
    static_assert(Evaluate(0.,false,true).Deploy==0. && Evaluate(0.,false,true).Lift==0.);
    static_assert(Evaluate(1.10,true,true).Deploy>0. && !Evaluate(1.10,true,true).CanRemove());
    static_assert(Evaluate(1.70,true,true).Deploy==1. && !Evaluate(1.70,true,true).CanRemove());
    static_assert(Evaluate(2.18,true,true).CanRemove() && Evaluate(6.40,true,true).CanRemove());
    static_assert(!Evaluate(7.35,true,true).CanRemove());
    static_assert(Evaluate(7.80,true,true).Lift==0. && Evaluate(7.80,true,true).Deploy>0.);
    static_assert(Evaluate(8.16,true,true).Lift==0. && Evaluate(8.16,true,true).Deploy==0.);
    static_assert(!Evaluate(3.,true,false).CanRemove() && !Evaluate(3.,false,true).CanRemove());
}

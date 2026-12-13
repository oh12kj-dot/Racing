#pragma once

#include <cmath>

// Presentation at a recorded tick; no mutable spring, world timer or physics feedback.
// Helpers shared by the UE animation and native motion regression tests.
namespace RaceCrewMotion
{
    inline double Ease(double A, double B, double T)
    {
        const double U = (T-A)/(B-A);
        return U<=0. ? 0. : U>=1. ? 1. : U*U*(3.-2.*U);
    }

    // Harness and side bolsters: initial compliance, progressive restraint, no
    // flat 1.2 g plateau. Input is acceleration in m/s^2, output cm of travel.
    inline double Restraint(double Demand, double NegativeLimit, double PositiveLimit)
    {
        const double Limit = Demand<0. ? -NegativeLimit : PositiveLimit;
        return Limit*std::tanh(Demand/Limit);
    }

    // A 100 ms trailing window at 60 Hz. Previous attention cues fade out
    // rather than snapping the helmet forward as a car leaves the mirror zone.
    template<typename Sample>
    inline double Gaze(Sample AtAge)
    {
        return (AtAge(0)+2.*AtAge(1)+3.*AtAge(2)+4.*AtAge(3)+
                3.*AtAge(4)+2.*AtAge(5)+AtAge(6))/16.;
    }

    inline double ReadyWeight(double Metres, int Role)
    {
        return 1.-Ease(2.+Role*.42,14.+Role*.8,Metres);
    }

    // Two finite tool impulses on either side of each wheel exchange.
    // Ages are in animation units, not seconds. No oscillation while carrying.
    inline double GunPulse(double Age)
    {
        const double Start = Age<10.4 ? 5.85 : 11.53;
        const double T = Age-Start;
        return Ease(-.72,-.55,T)*(1.-Ease(-.48,-.10,T))
              +Ease(2.20,2.34,T)*(1.-Ease(2.40,2.64,T));
    }
}

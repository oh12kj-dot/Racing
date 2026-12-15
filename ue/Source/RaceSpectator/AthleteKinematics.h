#pragma once

#include <cmath>
#include "RaceCrewMotion.h"

// Centimetres. These functions are shared verbatim by the renderer and the
// standalone pose sweep. They have no world clock, last-frame or solver state.
namespace RaceAnatomy
{
    template<class Point> struct TLimb
    {
        Point Root, Joint, Tip;
    };

    // Bend towards a pole, not towards the nearest Euler angle. At the end of
    // reach the scapula travels to close the chain; neither sleeve stretches.
    template<class Point>
    TLimb<Point> Arm(Point Shoulder, Point Wrist, Point Pole, double Humerus, double Forearm)
    {
        const Point Delta=Wrist-Shoulder;
        const double Span=Delta.Size();
        const Point Axis=Span>1.e-6 ? Delta/Span : Point(1.,0.,0.);
        const double Long=Humerus+Forearm-.15, Short=std::abs(Humerus-Forearm)+.15;
        const double D=Span>Long ? Long : Span<Short ? Short : Span;
        Shoulder=Wrist-Axis*D;
        const double Centre=.5*(D+(Humerus*Humerus-Forearm*Forearm)/D);
        const double Bow=std::sqrt(Humerus*Humerus-Centre*Centre);
        Point Bend=Pole-Axis*Axis.Dot(Pole);
        if(Bend.Size()<1.e-6)
        {
            const Point Cross=std::abs(Axis.Z)<.8 ? Point(0.,0.,-1.) : Point(0.,1.,0.);
            Bend=Cross-Axis*Axis.Dot(Cross);
        }
        return {Shoulder,Shoulder+Axis*Centre+Bend*(Bow/Bend.Size()),Wrist};
    }

    struct FStride
    {
        double Reach, Lift, Toe, Transfer, Rise;
    };

    // Travel on a grounded half-cycle exactly cancels the runner's movement.
    // During recovery a cubic matches both stance velocities; no sine-wave
    // skating, airborne crossover at the leg exchange or foot through floor.
    inline FStride Footstep(double Distance, int Foot, double Effort)
    {
        constexpr double Cycle=124.;
        const double Turns=Distance/Cycle+.5*Foot;
        const double Phase=Turns-std::floor(Turns);
        const double Air=Phase>.5 ? (Phase-.5)*2. : 0.;
        const double Lift=16.*Air*Air*(1.-Air)*(1.-Air);
        const double Offset=.25-Phase+RaceCrewMotion::Ease(0.,1.,Air);
        const double PhaseAngle=6.283185307179586*Phase;
        return {Cycle*Offset*Effort,13.5*Lift*Effort,
                (-22.+37.*Air)*Lift*Effort,2.7*std::sin(PhaseAngle)*Effort,
                -2.6*std::cos(2.*PhaseAngle)*Effort};
    }

    // A finger may release and re-engage in consecutive shifts. A hand on a
    // manual selector stays near the gate across a rapid downshift sequence.
    struct FShift
    {
        int Side=-1;
        double Curl=0., Pull=0.;
    };
    inline FShift Paddle(int From,int To,double Age)
    {
        if(From==To || From<1 || To<1 || From>9 || To>9 || Age<0. || Age>10.) return {};
        using RaceCrewMotion::Ease;
        return {To>From ? 1 : 0, Ease(-.35,1.25,Age)*(1.-Ease(3.1,9.30,Age)),
                Ease(-.1,2.05,Age)*(1.-Ease(2.65,7.15,Age))};
    }

    inline double Selector(double Ticks)
    {
        using RaceCrewMotion::Ease;
        return Ease(0.,10.,Ticks)*(1.-Ease(15.,27.,Ticks));
    }
}

#pragma once
#include "CoreMinimal.h"
#include "DriverPlayback.h"

// GT3 display-only motion contract; future classes get their own measured
// restraints, not a change to driver AI or vehicle inputs.
namespace HumanDriverMotion
{
    struct FProfile
    {
        double SteeringInputToRoadRad=.50,SteeringRatio=8.4,WheelLimitDeg=53.;
        double LookSecondsSlow=1.5,LookSecondsFast=2.5;
        double SpineForwardLimit=4.5,SpineRearLimit=.30,SpineRollLimit=4.8;
        double NeckPitchLimit=5.0,NeckRollLimit=4.0;
        double ForeGain=.23,LateralGain=.21,HeaveGain=.06;
    };
    inline constexpr FProfile GT3{};

    inline double UnclampedInputDeg(double Input)
    {
        return FMath::RadiansToDegrees(FMath::Clamp(Input,-1.,1.)*GT3.SteeringInputToRoadRad)*GT3.SteeringRatio;
    }
    inline double WheelDegrees(const FSimFrame& F,int32 C,double RoadFallback)
    {
        // Exact current recorded input if available; missing export is not zero.
        return FMath::Clamp(F.bSteeringValid?UnclampedInputDeg(F.Steering[C]):
            FMath::RadiansToDegrees(RoadFallback)*GT3.SteeringRatio,-GT3.WheelLimitDeg,GT3.WheelLimitDeg);
    }
    // Causal critically damped second-order impulse response, discretized
    // at 3-tick intervals, normalized. Constant load remains constant; no
    // mutable spring state, seek and paused results are exact.
    template<typename Sample>
    inline FVector Spring(Sample At)
    {
        constexpr double Weights[]={.1175,.2413,.2241,.1610,.1031,.0618,.0353,.0196,.0106};
        FVector V=FVector::ZeroVector;double Sum=0.;
        for(int32 K=0;K<UE_ARRAY_COUNT(Weights);++K){V+=At(K*3)*Weights[K];Sum+=Weights[K];}
        return V/Sum;
    }
    inline FVector LoadedAcceleration(const FSimRecording& R,int64 Frame,int32 C)
    {
        return Spring([&](int32 Age){return RaceDriver::Acceleration(R,FMath::Max<int64>(0,Frame-Age),C);});
    }
    inline double SurfaceFeel(const FSimFrame& F,int32 C,double TrackLength)
    {
        if(!F.bWheelAudio)return 0.;
        double Weight=0.;
        for(int32 W=0;W<4;++W)
        {
            const uint16 Code=F.WheelAudio[C][W];const uint16 Kind=Code&7u;
            const double Load=((Code>>3)&63u)/63.;
            if(Kind==2 || Kind==3 || Kind==4)Weight+=Load*(Kind==2?1.:.65);
        }
        // Phase tied to public track progress and car number (metres), never
        // wall time/rng. Wheel/hand relative contact remains exact.
        return FMath::Min(1.,Weight*.5)*RaceCrewMotion::Ease(2.,16.,F.Status[C].speed_mps)*
            FMath::Sin((F.Status[C].s+F.Status[C].laps*TrackLength)*2.*PI/.42+C*.713);
    }
    inline FRotator SpineLean(double Fore,double Side)
    {
        // Driver's pelvis remains supported. Braking flexes forward against
        // harness; positive acceleration is physically restrained by backrest.
        return FRotator(-FMath::Clamp(Fore*(Fore>=0.?1.45:.115),-GT3.SpineRearLimit,GT3.SpineForwardLimit),
            0.,-FMath::Clamp(Side*1.42,-GT3.SpineRollLimit,GT3.SpineRollLimit));
    }
    inline FQuat NeckFlex(double Fore,double Side,double Heave,double Surface)
    {
        return FRotator(FMath::Clamp(-Fore*1.30+Heave*.6+Surface*.55,-GT3.NeckPitchLimit,GT3.NeckPitchLimit),
            0.,FMath::Clamp(-Side*.75+Surface*.35,-GT3.NeckRollLimit,GT3.NeckRollLimit)).Quaternion();
    }
}

#pragma once
#include "TrackMesh.h"

namespace VenueRubber
{
#include "VenueLineT.inl"
constexpr int32 LineCount=UE_ARRAY_COUNT(LeftWheelRubber);
static_assert(LineCount==UE_ARRAY_COUNT(RightWheelRubber));

// The wheel table was fitted to clean samples from the real spectator grid.
// Its midpoint is for visual wear only, never a control target.
inline double WheelOffset(double S,bool bLeft)
{
    const auto& Data=bLeft ? LeftWheelRubber : RightWheelRubber;
    double U=FMath::Fmod(S,LineLengthM)*LineCount/LineLengthM;
    if (U<0.) U+=LineCount;
    const int32 I=FMath::FloorToInt(U)%LineCount;
    return FMath::Lerp(static_cast<double>(Data[I]),static_cast<double>(Data[(I+1)%LineCount]),
                      U-FMath::FloorToDouble(U));
}

inline double Deposit(const FTrackGeometry& Track,double S)
{
    double K=0.;
    for (double D=-18.; D<=96.; D+=6.)
    {
        const double W = D<=0. ? FMath::Lerp(.62,1.,(D+18.)/18.) : FMath::Lerp(1.,.65,D/96.);
        K=FMath::Max(K,W*FMath::Abs(Track.At(FMath::Fmod(S+D+Track.Length,Track.Length)).Curvature));
    }
    const double U=FMath::Clamp((K-.0020)/.0055,0.,1.);
    // Two periodic wavelengths make certain braking zones darker than others, without a seam.
    const double Phase=2.*UE_PI*S/Track.Length;
    const double Patch=.79+.14*FMath::Sin(17.*Phase+1.4)+.07*FMath::Sin(31.*Phase+2.2);
    return (.045 + .55*U*U*(3.-2.*U))*Patch;
}
}

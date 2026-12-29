#pragma once

#include "CoreMinimal.h"
#include "SimAppOptions.h"

// Look of the circuit against reference photographs (docs/course-vfx/design-contract.md). Drawing only.
// Every group has a switch that brings the former picture back.
namespace CourseLook
{
    // As good as constants while a race runs: nothing here depends on time or on the previous frame.
    // The name of the sun, as in -SimAppSunPath= (empty: the usual light). Set by RaceClearSky::Light.
    inline FString Sun;
    inline bool bDaySun=true;
    inline void SetSun(const FString& Name)
    {
        Sun=Name;
        bDaySun=Sun.IsEmpty() || Sun.Equals(TEXT("noon"),ESearchCase::IgnoreCase) || Sun.Equals(TEXT("default"),ESearchCase::IgnoreCase);
    }
    // Daytime sun only: morning and sunset keep their own light and grading.
    inline bool DayLight() { return bDaySun && !FSimAppOptions::Get().bLegacyDayLight; }
    inline bool RoadFinish() { return !FSimAppOptions::Get().bLegacyRoadFinish; }
    inline bool GroundTone() { return !FSimAppOptions::Get().bLegacyGroundTone; }
    inline bool ClassTyreMarks() { return !FSimAppOptions::Get().bNoClassTyreMarks; }

    inline bool Haze() { return !FSimAppOptions::Get().bLegacyHaze; }
    inline bool CanopyTone() { return !FSimAppOptions::Get().bLegacyCanopyTone; }
    inline bool HeatShimmer() { return !FSimAppOptions::Get().bNoHeatShimmer; }

    // Rain on windscreens: road cars as well as GT3, and seen from outside as well as from the seat.
    inline bool WetGlass() { return !FSimAppOptions::Get().bLegacyWetGlass; }
    // From the seat: refracting drops on the pane itself instead of outlined cards.
    inline bool ScreenWater() { return WetGlass() && !FSimAppOptions::Get().bLegacyScreenWater; }

    // Stage 3: smoke, dust and sparks. Off means the former effect, except wheelspin, which had none.
    inline bool LockSmoke() { return !FSimAppOptions::Get().bLegacyLockSmoke; }
    inline bool WheelspinSmoke() { return !FSimAppOptions::Get().bNoWheelspinSmoke; }
    inline bool Dust() { return !FSimAppOptions::Get().bLegacyDust && !FSimAppOptions::Get().bNoDust; }
    inline bool Sparks() { return !FSimAppOptions::Get().bLegacySparks; }

    // Stage 4: rain. Off means the former picture.
    inline bool RoosterTail() { return !FSimAppOptions::Get().bNoRoosterTail && !FSimAppOptions::Get().bNoTireSpray; }
    inline bool WetRoad() { return !FSimAppOptions::Get().bLegacyWetRoad; }
    inline bool RainSky() { return !FSimAppOptions::Get().bLegacyRainSky; }
    inline bool RainTrailFix() { return !FSimAppOptions::Get().bLegacyRainTrail; }
    // The seams between ground layers and the flicker of light in the rain (docs/course-ground/2026-12-29).
    inline bool GroundSeams() { return FSimAppOptions::Get().GroundSeams.Get(FString()).Equals(TEXT("v2"),ESearchCase::IgnoreCase); }
    inline bool LensDrops() { return !FSimAppOptions::Get().bNoLensDrops; }
    // Set once by RaceRain::Configure, before the venue is built.
    inline bool bWetGround=false;

    // Stage 5: heat of the cars.
    inline bool ClassBrakeGlow() { return !FSimAppOptions::Get().bNoClassBrakeGlow; }
    inline bool ClassExhaust() { return !FSimAppOptions::Get().bNoClassExhaust; }

    // Autumn turf: the measured trackside grass was greener than in the photographs.
    inline FLinearColor Turf(const FLinearColor& C)
    {
        if (!GroundTone()) { return C; }
        // Straw and bare soil are already warm: only the green part turns.
        const float Green=FMath::Clamp((C.G-C.R)/FMath::Max(C.G,.001f)*2.2f,0.f,1.f);
        const FLinearColor Warm(C.R*1.52f,C.G*.90f,C.B*.98f,C.A);
        return FMath::Lerp(C,Warm,Green);
    }
}

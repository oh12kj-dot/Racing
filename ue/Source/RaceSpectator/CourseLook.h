#pragma once

#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Look of the circuit against reference photographs (docs/course-vfx/design-contract.md). Drawing only.
// Every group has a switch that brings the former picture back.
namespace CourseLook
{
    // Values as good as constants: read once, nothing here depends on time or on the previous frame.
    inline bool Off(const TCHAR* Name) { return FParse::Param(FCommandLine::Get(),Name); }
    // Daytime sun only: -SimAppSunPath=morning and sunset keep their own light and grading.
    inline bool DayLight()
    {
        static const bool b=[]
        {
            FString Sun;
            FParse::Value(FCommandLine::Get(),TEXT("SimAppSunPath="),Sun);
            return !Off(TEXT("SimAppLegacyDayLight")) && (Sun.IsEmpty() || Sun.Equals(TEXT("noon"),ESearchCase::IgnoreCase)
                || Sun.Equals(TEXT("default"),ESearchCase::IgnoreCase));
        }();
        return b;
    }
    inline bool RoadFinish() { static const bool b=!Off(TEXT("SimAppLegacyRoadFinish")); return b; }
    inline bool GroundTone() { static const bool b=!Off(TEXT("SimAppLegacyGroundTone")); return b; }
    inline bool ClassTyreMarks() { static const bool b=!Off(TEXT("SimAppNoClassTyreMarks")); return b; }

    inline bool Haze() { static const bool b=!Off(TEXT("SimAppLegacyHaze")); return b; }
    inline bool CanopyTone() { static const bool b=!Off(TEXT("SimAppLegacyCanopyTone")); return b; }
    inline bool HeatShimmer() { static const bool b=!Off(TEXT("SimAppNoHeatShimmer")); return b; }

    // Rain on windscreens: road cars as well as GT3, and seen from outside as well as from the seat.
    inline bool WetGlass() { static const bool b=!Off(TEXT("SimAppLegacyWetGlass")); return b; }
    // From the seat: refracting drops on the pane itself instead of outlined cards.
    inline bool ScreenWater() { static const bool b=WetGlass() && !Off(TEXT("SimAppLegacyScreenWater")); return b; }

    // Stage 3: smoke, dust and sparks. Off means the former effect, except wheelspin, which had none.
    inline bool LockSmoke() { static const bool b=!Off(TEXT("SimAppLegacyLockSmoke")); return b; }
    inline bool WheelspinSmoke() { static const bool b=!Off(TEXT("SimAppNoWheelspinSmoke")); return b; }
    inline bool Dust() { static const bool b=!Off(TEXT("SimAppLegacyDust")) && !Off(TEXT("SimAppNoDust")); return b; }
    inline bool Sparks() { static const bool b=!Off(TEXT("SimAppLegacySparks")); return b; }

    // Stage 4: rain. Off means the former picture.
    inline bool RoosterTail() { static const bool b=!Off(TEXT("SimAppNoRoosterTail")) && !Off(TEXT("SimAppNoTireSpray")); return b; }
    inline bool WetRoad() { static const bool b=!Off(TEXT("SimAppLegacyWetRoad")); return b; }
    inline bool RainSky() { static const bool b=!Off(TEXT("SimAppLegacyRainSky")); return b; }
    inline bool RainTrailFix() { static const bool b=!Off(TEXT("SimAppLegacyRainTrail")); return b; }
    inline bool LensDrops() { static const bool b=!Off(TEXT("SimAppNoLensDrops")); return b; }
    // Set once by RaceRain::Configure, before the venue is built.
    inline bool bWetGround=false;

    // Stage 5: heat of the cars.
    inline bool ClassBrakeGlow() { static const bool b=!Off(TEXT("SimAppNoClassBrakeGlow")); return b; }
    inline bool ClassExhaust() { static const bool b=!Off(TEXT("SimAppNoClassExhaust")); return b; }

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

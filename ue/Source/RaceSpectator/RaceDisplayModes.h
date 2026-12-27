#pragma once
#include "CoreMinimal.h"
#include "GenericPlatform/GenericWindow.h"
#include "SceneViewExtension.h"

class UGameUserSettings;

/** Hidden Shipping verification only: observe the renderer's view family, not just the console variable. */
class FRaceDisplayProbe final : public FSceneViewExtensionBase
{
public:
    FRaceDisplayProbe(const FAutoRegister& Register) : FSceneViewExtensionBase(Register) {}
    void BeginRenderViewFamily(FSceneViewFamily& Family) override;
    FIntPoint ViewSize=FIntPoint::ZeroValue;
    float PrimaryFraction=0.f;
    float SecondaryFraction=0.f;
};

/** What the monitor and the window allow. Hidden runs get fixed extents and never change a real monitor mode. */
namespace RaceDisplayModes
{
    struct FDisplayExtents
    {
        FIntPoint Desktop;
        FIntPoint Work;
    };

    FDisplayExtents GetDisplayExtents(const UGameUserSettings& Settings);
    FIntPoint FitDisplayWindow(FIntPoint Target,FIntPoint Limit);
    FIntPoint SelectOutputMode(FIntPoint Preset,EWindowMode::Type Mode,const FDisplayExtents& Extents);
    /** The highest HDR luminance the OS reports for an HDR display, the one under the window first; 0 when unknown. */
    float HdrOsMaxLuminance();
}

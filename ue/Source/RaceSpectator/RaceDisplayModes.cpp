#include "RaceDisplayModes.h"

#include "DynamicResolutionState.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "GameFramework/GameUserSettings.h"
#include "GenericPlatform/GenericApplication.h"
#include "HDRHelper.h"
#include "RHI.h"
#include "SceneView.h"
#include "SimAppOptions.h"
#include "Widgets/SWindow.h"

void FRaceDisplayProbe::BeginRenderViewFamily(FSceneViewFamily& Family)
{
    if(Family.Views.Num()==0 || !Family.GetScreenPercentageInterface()) return;
    const float Primary=Family.GetScreenPercentageInterface()->GetResolutionFractionsUpperBound()[GDynamicPrimaryResolutionFraction];
    const FIntPoint Pixels=Family.Views[0]->UnscaledViewRect.Size();
    PrimaryFraction=Primary;
    SecondaryFraction=Family.SecondaryViewFraction;
    ViewSize=Pixels;
}

namespace RaceDisplayModes
{
namespace
{
bool IsDisplayOffscreen()
{
    return FSimAppOptions::Get().bRenderOffscreen;
}
}

FDisplayExtents GetDisplayExtents(const UGameUserSettings& Settings)
{
    if(IsDisplayOffscreen())
    {
        // Deterministic extents for hidden runs; never change a real monitor mode.
        const FIntPoint Virtual=FSimAppOptions::Get().bResolutionTestDesktop
            ? FIntPoint(3840,2160) : FIntPoint(1920,1080);
        return {Virtual,Virtual};
    }
    FIntPoint Desktop=Settings.GetDesktopResolution();
    FIntPoint Work=Desktop;
    if(FSlateApplication::IsInitialized() && GEngine && GEngine->GameViewport)
    {
        const TSharedPtr<SWindow> Window=GEngine->GameViewport->GetWindow();
        if(Window.IsValid())
        {
            FDisplayMetrics Metrics;
            FDisplayMetrics::RebuildDisplayMetrics(Metrics);
            const FVector2D Center=Window->GetPositionInScreen()+Window->GetSizeInScreen()*.5f;
            for(const FMonitorInfo& Monitor:Metrics.MonitorInfo)
            {
                const FPlatformRect& Rect=Monitor.DisplayRect;
                if(Center.X>=Rect.Left && Center.X<Rect.Right && Center.Y>=Rect.Top && Center.Y<Rect.Bottom)
                {
                    Desktop={Rect.Right-Rect.Left,Rect.Bottom-Rect.Top};
                    const FPlatformRect& Area=Monitor.WorkArea;
                    Work={Area.Right-Area.Left,Area.Bottom-Area.Top};
                    break;
                }
            }
        }
    }
    if(Desktop.X<640 || Desktop.Y<360) Desktop={1920,1080};
    if(Work.X<640 || Work.Y<360) Work=Desktop;
    return {Desktop,Work};
}

FIntPoint FitDisplayWindow(FIntPoint Target,FIntPoint Limit)
{
    const float F=FMath::Min3(1.f,float(Limit.X)/Target.X,float(Limit.Y)/Target.Y);
    return {FMath::Max(2,FMath::FloorToInt(Target.X*F*.5f)*2),FMath::Max(2,FMath::FloorToInt(Target.Y*F*.5f)*2)};
}

FIntPoint SelectOutputMode(FIntPoint Preset,EWindowMode::Type Mode,const FDisplayExtents& Extents)
{
    if(Mode==EWindowMode::WindowedFullscreen) return Extents.Desktop;
    if(Mode==EWindowMode::Windowed)
    {
        // Leave room for frame/title bar and preserve the requested aspect ratio.
        const FIntPoint Limit(FMath::Max(640,Extents.Work.X-32),FMath::Max(360,Extents.Work.Y-72));
        return FitDisplayWindow(Preset,Limit);
    }
    if(Preset==Extents.Desktop || Preset.X>Extents.Desktop.X || Preset.Y>Extents.Desktop.Y)
        return Extents.Desktop;
    if(IsDisplayOffscreen()) return Preset;
    FScreenResolutionArray Modes;
    if(RHIGetAvailableResolutions(Modes,true) && Modes.ContainsByPredicate([Preset](const FScreenResolutionRHI& M) {
        return int32(M.Width)==Preset.X && int32(M.Height)==Preset.Y;
    })) return Preset;
    return Extents.Desktop;
}

// Best-effort answer to "what is the highest HDR luminance the OS reports for an
// HDR-capable display?" Prefers the display under the game window; falls back to the
// best HDR display. Returns 0 when nothing is known (headless, no HDR display).
float HdrOsMaxLuminance()
{
    TArray<FDisplayInformation> Displays;
    RHIGetDisplaysInformation(Displays);
    float Best = 0.f, WindowBest = 0.f;
    bool bAnyHdr = false;
    FIntRect WindowRect;
    bool bHaveWindow = false;
    if (FSlateApplication::IsInitialized() && GEngine && GEngine->GameViewport)
    {
        if (const TSharedPtr<SWindow> Window = GEngine->GameViewport->GetWindow(); Window.IsValid())
        {
            const FVector2D Pos = Window->GetPositionInScreen();
            const FVector2D Size = Window->GetSizeInScreen();
            WindowRect = FIntRect(FMath::FloorToInt(Pos.X), FMath::FloorToInt(Pos.Y),
                FMath::FloorToInt(Pos.X + Size.X), FMath::FloorToInt(Pos.Y + Size.Y));
            bHaveWindow = true;
        }
    }
    for (const FDisplayInformation& Info : Displays)
    {
        if (!Info.bHDRSupported || !FMath::IsFinite(Info.MaximumLuminanceInNits) || Info.MaximumLuminanceInNits <= 0.f)
        {
            continue;
        }
        bAnyHdr = true;
        Best = FMath::Max(Best, Info.MaximumLuminanceInNits);
        if (bHaveWindow)
        {
            const FIntRect& R = Info.DesktopCoordinates;
            const int32 L = FMath::Max(WindowRect.Min.X, R.Min.X), T = FMath::Max(WindowRect.Min.Y, R.Min.Y);
            const int32 Rr = FMath::Min(WindowRect.Max.X, R.Max.X), B = FMath::Min(WindowRect.Max.Y, R.Max.Y);
            if (Rr > L && B > T)
            {
                WindowBest = FMath::Max(WindowBest, Info.MaximumLuminanceInNits);
            }
        }
    }
    if (bHaveWindow && WindowBest > 0.f) return WindowBest;
    return bAnyHdr ? Best : 0.f;
}
}

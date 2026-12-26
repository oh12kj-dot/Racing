#include "RaceSpectatorGameMode.h"
#include "SimAppOptions.h"
#include "VenueCrowdAnimation.h"
#include "RoadSportRoster.h"
#include "GT3Roster.h"
#include "CoreGlobals.h"
#include "RaceBroadcastIntro.h"
#include "RaceDisplayPresets.h"
#include "ClearSkyAppearance.h"
#include "RoadHotParts.h"
#include "CourseLook.h"
#include "RaceRainAppearance.h"
#include "RaceStartMenu.h"
#include "RaceSettings.h"
#include "VenueRoadDetail.h"
#include "RaceRoster.h"

#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "Misc/App.h"
#include "Misc/MessageDialog.h"

#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include <limits>
#include "Engine/GameViewportClient.h"
#include "Engine/LocalPlayer.h"
#include "Kismet/GameplayStatics.h"
#include "GameFramework/GameUserSettings.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Framework/Application/SlateApplication.h"
#include "Components/InputComponent.h"
#include "Components/StaticMeshComponent.h"
#include "InputCoreTypes.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "HAL/FileManager.h"
#include "UnrealClient.h"
#include "Slate/SceneViewport.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/PlayerInput.h"
#include "GameFramework/SpectatorPawn.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/ConfigCacheIni.h"
#include "GenericPlatform/GenericApplication.h"
#include "Widgets/SWindow.h"
#include "SceneViewExtension.h"
#include "SceneView.h"
#include "DynamicResolutionState.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "RenderCore.h"
#include "RHI.h"
#include "HDRHelper.h"
#include "RaceScreenshot.h"
#include "RaceHdrOutput.h"
#include "RaceHudAutoHide.h"
#include "Components/PointLightComponent.h"
#include "Components/LightComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/SkyLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "ProceduralMeshComponent.h"
#include "Components/MeshComponent.h"
#include "SpectatorBodyMesh.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"


/** Hidden Shipping verification only: observe the renderer's view family, not just the console variable. */
class FRaceDisplayProbe final : public FSceneViewExtensionBase
{
public:
    FRaceDisplayProbe(const FAutoRegister& Register) : FSceneViewExtensionBase(Register) {}
    void BeginRenderViewFamily(FSceneViewFamily& Family) override
    {
        if(Family.Views.Num()==0 || !Family.GetScreenPercentageInterface()) return;
        const float Primary=Family.GetScreenPercentageInterface()->GetResolutionFractionsUpperBound()[GDynamicPrimaryResolutionFraction];
        const FIntPoint Pixels=Family.Views[0]->UnscaledViewRect.Size();
        PrimaryFraction=Primary;
        SecondaryFraction=Family.SecondaryViewFraction;
        ViewSize=Pixels;
    }
    FIntPoint ViewSize=FIntPoint::ZeroValue;
    float PrimaryFraction=0.f;
    float SecondaryFraction=0.f;
};

namespace
{
    constexpr TCHAR DisplayPresetSection[]=TEXT("RaceSpectator.Display");

    bool IsDisplayOffscreen()
    {
        return FSimAppOptions::Get().bRenderOffscreen;
    }

    struct FDisplayExtents
    {
        FIntPoint Desktop;
        FIntPoint Work;
    };

    FDisplayExtents GetDisplayExtents(const UGameUserSettings& Settings)
    {
        if(IsDisplayOffscreen())
        {
            // Deterministic extents for hidden runs; never change a real monitor mode.
            const FIntPoint Virtual=FParse::Param(FCommandLine::Get(),TEXT("SimAppResolutionTestDesktop"))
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

	constexpr uint32 RaceArm = SIM_ARM_ALL; // accepted race wiring (same as G0)
	// The app's race (PLAN APP1, user decisions 2026-12-08/09): Pb2Config::app — pb2_current + following-gap fix
	// (both), real 8 m grid, two-wide start lanes (S10b), incident flags; 5 laps.
	constexpr uint32 DefaultPreset = SIM_PRESET_APP;
	constexpr uint32 DefaultLaps = 5;
	// Recording cap when running without -SimAppSeconds: 15 min of race (~0.5 GB, PLAN APP1 §1-3).
	constexpr double MaxRaceSeconds = 15.0 * 60.0;
	// -SimAppLaps= is clamped to this (the recording grows with the race length).
	constexpr uint32 MaxLaps = 50;
	// The grid is behind the start/finish line, so the launch crosses it once and the sim's `laps`
	// counts that crossing (sim-session GRID_LINE_CROSSINGS). A race of N laps ends at N + 1
	// crossings; laps shown to the viewer are completed racing laps (`laps` - 1).
	constexpr uint32 GridLineCrossings = FFieldFinish::GridLineCrossings;
	uint32 RacingLaps(uint32 Laps) { return Laps > GridLineCrossings ? Laps - GridLineCrossings : 0; }
	// Fixed long-lens camera: frame about this many metres of track width at the target.
	constexpr double CameraFrameWidthM = 30.0;
	// Follow only cars within this range: from the 40 m rig, cars farther away put the view at a
	// grazing angle where the placeholder road renders washed out (M1 run, 2026-12-08).
	constexpr double CameraFollowRangeCm = 20000.0;
	// "Next pass" lands this long before the pass tick (PLAN APP1 §3 M3).
	constexpr double PassLeadSeconds = 4.0;
	constexpr float Speeds[] = {0.5f, 1.f, 2.f, 4.f, 8.f};

	FString Clock(double Seconds)
	{
		Seconds = FMath::Max(0.0, Seconds);
		const int32 Min = static_cast<int32>(Seconds / 60.0);
		return FString::Printf(TEXT("%02d:%04.1f"), Min, Seconds - Min * 60.0);
	}

	const SimCarStatus* FindStatus(const FSimFrame& F, uint32 Car)
	{
		if (Car < F.CarCount && F.Status[Car].car == Car)
		{
			return &F.Status[Car];
		}
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			if (F.Status[I].car == Car) { return &F.Status[I]; }
		}
		return nullptr;
	}

	// Whole laps a car is behind another: the (laps, s) distance divided by a lap, floored.
	int32 LapsDown(const SimCarStatus& Ahead, const SimCarStatus& Car)
	{
		return static_cast<int32>(Ahead.laps) - static_cast<int32>(Car.laps) - (Car.s > Ahead.s ? 1 : 0);
	}

	// (laps, s) lexicographic order: the same order the classification uses.
	bool AtOrPast(const SimCarStatus& A, const SimCarStatus& B)
	{
		return A.laps != B.laps ? A.laps > B.laps : A.s >= B.s;
	}

	FString GapText(double Seconds, int32 Down)
	{
		if (Down >= 1)
		{
			return FString::Printf(TEXT("+%d LAP%s"), Down, Down > 1 ? TEXT("S") : TEXT(""));
		}
		return FMath::IsFinite(Seconds) ? FString::Printf(TEXT("+%.3f"), Seconds) : FString(TEXT("-"));
	}

	// Lap-time text: "1:23.456" (minutes when present), "-" when unknown.
	FString LapClock(double Seconds)
	{
		if (!FMath::IsFinite(Seconds) || Seconds <= 0.0)
		{
			return TEXT("-");
		}
		const int32 Min = static_cast<int32>(Seconds / 60.0);
		const double Rest = Seconds - Min * 60.0;
		return Min > 0 ? FString::Printf(TEXT("%d:%05.3f"), Min, Rest) : FString::Printf(TEXT("%.3f"), Rest);
	}

	// Array index of a car's status entry (the arrays are spawn-ordered; never assume id == index).
	int32 FindCarIndex(const FSimFrame& F, uint32 Car)
	{
		if (Car < F.CarCount && F.Status[Car].car == Car)
		{
			return static_cast<int32>(Car);
		}
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			if (F.Status[I].car == Car) { return static_cast<int32>(I); }
		}
		return INDEX_NONE;
	}

	// Sim inputs (track, vehicle, pit, frames, cameras). A packaged build carries them in
	// <project>/SimAssets (copied by package_app.ps1); a source checkout reads <repo>/assets.
	FString SimAssetsDir()
	{
		const FString Packaged = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("SimAssets")));
		if (FPaths::DirectoryExists(Packaged))
		{
			return Packaged;
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../assets")));
	}

	// Where script screenshots go: -SimAppOut=<dir>, else <repo>/target/app1.
	FString SimOutDir()
	{
		FString Dir;
		if (FParse::Value(FCommandLine::Get(), TEXT("SimAppOut="), Dir))
		{
			return FPaths::ConvertRelativePathToFull(Dir);
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../target/app1")));
	}
	bool LoadUtf8(const FString& Path, std::string& Out)
	{
		FString S;
		if (!FFileHelper::LoadFileToString(S, *Path))
		{
			return false;
		}
		FTCHARToUTF8 Conv(*S);
		Out.assign(Conv.Get(), Conv.Length());
		return true;
	}

	float Percentile(TArray<float> V, double P)
	{
		if (V.Num() == 0)
		{
			return 0.f;
		}
		V.Sort();
		const int32 Idx = FMath::Clamp(static_cast<int32>(FMath::CeilToDouble(P * V.Num())) - 1, 0, V.Num() - 1);
		return V[Idx];
	}

	FString Stats(const TCHAR* Name, const TArray<float>& V)
	{
		float Max = 0.f;
		for (float X : V) { Max = FMath::Max(Max, X); }
		return FString::Printf(TEXT("%s_ms p50=%.2f p95=%.2f max=%.2f n=%d"), Name,
			Percentile(V, 0.50), Percentile(V, 0.95), Max, V.Num());
	}

	FTransform CarTransform(const SimPose& P, double CgHeightM)
	{
		const FQuat Rot = SimCoords::ToUeRotation(P.orientation);
		const FVector Loc = SimCoords::ToUeLocation(P.position) + Rot.RotateVector(FVector(0.0, 0.0, -CgHeightM * 100.0));
		return FTransform(Rot, Loc);
	}

	constexpr int32 WheelsPerCar = 4;
	const TCHAR* const WheelSuffixes[WheelsPerCar] = {TEXT("fl"), TEXT("fr"), TEXT("rl"), TEXT("rr")};
	enum class EWheelPart : uint8 { Tyre, Rim, Disc, Caliper };
	const TCHAR* const WheelPrefixes[] = {TEXT("tyre"), TEXT("wheel"), TEXT("brake_disc"), TEXT("brake_caliper")};

	struct FWheelPartBinding
	{
		int32 Corner;
		EWheelPart Part;
		FVector Pivot;
		double TyreRadiusCm;
	};

	struct FRenderPartBinding
	{
		TWeakObjectPtr<AActor> Actor;
		TWeakObjectPtr<UStaticMeshComponent> Visual;
		TOptional<FWheelPartBinding> Wheel;
	};

	struct FWheelPlayback
	{
		TMap<TWeakObjectPtr<AActor>, FWheelPartBinding> Parts;
		TArray<FRenderPartBinding> RenderParts[SimMaxCars];
		int64 LastFrame = -1, LastNext = -1;
		double LastAlpha = -1.0;
        struct FModel
        {
            double Wheelbase=2.75, CgHeight=.42, Distribution=.45, Limiter=7600.;
        };
        FModel Style[RoadSportRoster::FamilyCount];
        int32 CarStyle[SimMaxCars]={};
        bool bModelledGT3=false;
        double HubOffsetCm = 0.0;
	};

	// Keep each PIE world independent. All access is on the game thread.
	TMap<TWeakObjectPtr<ARaceSpectatorGameMode>, FWheelPlayback> WheelPlaybackByGameMode;

	void BindWheelParts(const TArray<TWeakObjectPtr<AActor>>& Actors, FWheelPlayback& Playback)
	{
		TOptional<FVector> Pivots[WheelsPerCar];
		double TyreRadiiCm[WheelsPerCar] = {};
		TMap<TWeakObjectPtr<AActor>, FWheelPartBinding> Parts;
		for (const TWeakObjectPtr<AActor>& Weak : Actors)
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			const UStaticMesh* Mesh = Actor ? Actor->GetStaticMeshComponent()->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const FString Name = Mesh->GetName();
			for (int32 Corner = 0; Corner < WheelsPerCar; ++Corner)
			{
				const FString Suffix = FString(TEXT("_")) + WheelSuffixes[Corner];
				if (!Name.EndsWith(Suffix))
				{
					continue;
				}
				const FString Prefix = Name.LeftChop(Suffix.Len());
				for (int32 Part = 0; Part < UE_ARRAY_COUNT(WheelPrefixes); ++Part)
				{
					if (Prefix.Equals(WheelPrefixes[Part]))
					{
						const EWheelPart Kind = static_cast<EWheelPart>(Part);
						Parts.Add(Weak, {Corner, Kind, FVector::ZeroVector, 0.0});
						if (Kind == EWheelPart::Tyre)
						{
							Pivots[Corner] = Mesh->GetBounds().Origin;
							TyreRadiiCm[Corner] = Mesh->GetBounds().BoxExtent.Z;
						}
						break;
					}
				}
				break;
			}
		}
		// All four meshes contain vertices in car space. The tyre bounds locate the common hub.
		for (const auto& Entry : Parts)
		{
			FWheelPartBinding Binding = Entry.Value;
			if (Pivots[Binding.Corner].IsSet())
			{
				Binding.Pivot = Pivots[Binding.Corner].GetValue();
				Binding.TyreRadiusCm = TyreRadiiCm[Binding.Corner];
				Playback.Parts.Add(Entry.Key, Binding);
			}
		}
	}

	FQuat CaliperRotation(const FQuat& Body, const FQuat& Wheel)
	{
		// Wheel = body * steer about up * spin about the axle. Spin leaves the axle invariant.
		const FVector AxleInBody = Body.UnrotateVector(Wheel.GetRightVector());
		const double Steer = FMath::Atan2(-AxleInBody.X, AxleInBody.Y);
		return Body * FQuat(FVector::UpVector, Steer);
	}

	FQuat WheelRotation(const FQuat& Caliper, const FQuat& SpinA, const FQuat& SpinB,
		double Alpha, double SpeedMps, double TyreRadiusCm)
	{
		const FQuat Delta = SpinA.Inverse() * SpinB;
		// The right axis is unchanged by spin. This formula gives the same angle for q and -q.
		double Angle = FMath::Atan2(2.0 * Delta.Y * Delta.W, FMath::Square(Delta.W) - FMath::Square(Delta.Y));
		if (TyreRadiusCm > 0.0 && FMath::IsFinite(SpeedMps))
		{
			// At 60 Hz an unloaded or fast wheel can turn more than half a revolution per sample.
			// Use rolling speed to resolve opposite signs. A stopped or slow wheel can skid at speed.
			const double Expected = SpeedMps * 100.0 / (TyreRadiusCm * SimFrameHz);
			if (!FMath::IsNearlyZero(Angle) && Angle * Expected < 0.0)
			{
				const double OtherArc = Angle + FMath::Sign(Expected) * UE_DOUBLE_TWO_PI;
				if (FMath::Abs(OtherArc - Expected) < FMath::Abs(Angle - Expected))
				{
					Angle = OtherArc;
				}
			}
		}
		return (Caliper * SpinA * FQuat(FVector::RightVector, Alpha * Angle)).GetNormalized();
	}
}

ARaceSpectatorGameMode::ARaceSpectatorGameMode()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;
	DefaultPawnClass = ASpectatorPawn::StaticClass();
}

void ARaceSpectatorGameMode::BeginPlay()
{
	Super::BeginPlay();
	RaceClearSky::Apply(GetWorld());
	RaceClearSky::FreezeCloudWind(GetWorld());
	ReadDisplayPreset();
    RaceAudio.LoadSettings();
    if(GConfig) GConfig->GetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),CabinMotionStrength,GGameUserSettingsIni);
    {
        bool bPip=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),bPip,GGameUserSettingsIni);
        BattlePip.SetEnabled(bPip);
        bool bBarAuto=true;
        if(GConfig) GConfig->GetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bBarAuto,GGameUserSettingsIni);
        bControlsAutoHide=bBarAuto;
    }
    CabinMotionStrength=FMath::IsFinite(CabinMotionStrength)?FMath::Clamp(CabinMotionStrength,0.f,1.f):.65f;
    { double Parsed=ExposureBias; if(FParse::Value(FCommandLine::Get(),TEXT("SimAppExposureBias="),Parsed)&&FMath::IsFinite(Parsed)) ExposureBias=FMath::Clamp(float(Parsed),-8.f,8.f); }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP exposure_bias=%.2f"),ExposureBias);
    {
        const auto* HdrSettings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const float PaperWhite=HdrSettings ? HdrSettings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr available=%d enabled=%d nits=%d paper_white=%.0f"),
            IsHdrAvailable()?1:0,IsHdrEnabled()?1:0,HdrPeakNits(),PaperWhite);
    }

	const TCHAR* Cmd = FCommandLine::Get();
    bRoadPhotoIsolate=FParse::Param(Cmd,TEXT("SimAppRoadPhotoIsolate"));
	// The circuit's walls, run-off and scenery are the product, so they are on unless
	// -SimAppNoVenueWalls asks for the bare track. -SimAppVenueWalls is still accepted
	// (desktop shortcuts and older scripts pass it) but no longer does anything.
	bCmdVenueWalls = !FParse::Param(Cmd, TEXT("SimAppNoVenueWalls"));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue_walls=%d"), bCmdVenueWalls ? 1 : 0);
	bCmdRaceReport = FParse::Param(Cmd, TEXT("SimAppRaceReport"));
	bCmdSeconds = FParse::Value(Cmd, TEXT("SimAppSeconds="), CmdSecondsValue);
	FParse::Value(Cmd, TEXT("SimAppRaceReport="), CmdRaceReportPath);
	FParse::Value(Cmd, TEXT("SimAppGT3Report="), CmdGT3ReportPath);
	bCmdGarageMenuTest = FParse::Param(Cmd, TEXT("SimAppGarageMenuTest"));
	bCmdDriveInput = FParse::Value(Cmd, TEXT("SimAppDriveInput="), CmdDriveInput);
	bCmdDriveLog = FParse::Param(Cmd, TEXT("SimAppDriveLog"));
	bCmdRenderOffscreen = FParse::Param(Cmd, TEXT("RenderOffscreen"));
	if (FParse::Param(Cmd, TEXT("SimAppDisplayPresetTest")))
	{
		const bool bPass = RaceDisplayPresets::SelfTest();
		FString Report;
		if (FParse::Value(Cmd, TEXT("SimAppResolutionReport="), Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	if (FParse::Param(Cmd, TEXT("SimAppHdrTest")))
	{
		const bool bPass = RaceHdrOutput::SelfTest();
		FString Report;
		if (FParse::Value(Cmd, TEXT("SimAppHdrReport="), Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP hdr_test=%s"), bPass ? TEXT("pass") : TEXT("fail"));
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	if (FParse::Param(Cmd, TEXT("SimAppHudAutoHideTest")))
	{
		const bool bPass = RaceHudAutoHide::SelfTest();
		FString Report;
		if (FParse::Value(Cmd, TEXT("SimAppHudAutoHideReport="), Report))
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP hud_autohide_test=%s"), bPass ? TEXT("pass") : TEXT("fail"));
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	bForceBroadcastIntro = FParse::Param(Cmd, TEXT("SimAppEnableBroadcastIntro"));
	FParse::Value(Cmd, TEXT("SimAppBroadcastIntroCapture="), BroadcastIntroCapturePath);
	FParse::Value(Cmd, TEXT("SimAppBroadcastIntroReport="), BroadcastIntroReportPath);
    FParse::Value(Cmd,TEXT("SimAppSettingsTest="),SettingsTest);
    FParse::Value(Cmd,TEXT("SimAppSettingsReport="),SettingsTestReport);
    FParse::Value(Cmd,TEXT("SimAppSettingsCapture="),SettingsTestCapture);
	FString TestChoice;
	if (FParse::Value(Cmd, TEXT("SimAppRaceMenuTest="), TestChoice))
	{
		if (TestChoice == TEXT("5-key") || TestChoice == TEXT("5-click")) StartMenuTestLaps = 5;
		if (TestChoice == TEXT("8-key") || TestChoice == TEXT("8-click")) StartMenuTestLaps = 8;
		if (TestChoice == TEXT("formula8-click") || TestChoice == TEXT("formula8-key"))
        {
            StartMenuTestLaps = 8;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("formula-click") || TestChoice == TEXT("formula-key"))
        {
            StartMenuTestLaps = 5;
            bStartMenuTestFormula = true;
        }
        if (TestChoice == TEXT("road-click") || TestChoice == TEXT("road-key") ||
            TestChoice == TEXT("road8-click") || TestChoice == TEXT("road8-key"))
        {
            StartMenuTestLaps = TestChoice.StartsWith(TEXT("road8-")) ? 8 : 5;
            bStartMenuTestRoad = true;
        }
        if (!StartMenuTestLaps)
        {
			Fail(TEXT("Race menu test expects 5, 8, formula, formula8, road or road8 followed by -key or -click"), 4);
			return;
		}
		bStartMenuTestMouse = TestChoice.EndsWith(TEXT("-click"));
		bStartMenuTestRain = FParse::Param(Cmd, TEXT("SimAppRaceMenuTestRain"));
		bStartMenuTestDamage = FParse::Param(Cmd, TEXT("SimAppRaceMenuTestDamage"));
		FParse::Value(Cmd, TEXT("SimAppRaceMenuReport="), StartMenuReportPath);
		FParse::Value(Cmd, TEXT("SimAppRaceHudCapture="), StartMenuHudCapturePath);
	}
    if(FParse::Value(Cmd,TEXT("SimAppMenuRoundTrip="),StartMenuReportPath))
    {
        bMenuRoundTripFirst=!UGameplayStatics::HasOption(OptionsString,TEXT("SpectatorMenuReturned"));
        StartMenuTestLaps=bMenuRoundTripFirst?8:5;
        bStartMenuTestRain=bMenuRoundTripFirst;
        bStartMenuTestDamage=false;
        bStartMenuTestMouse=bMenuRoundTripFirst;
    }
	FParse::Value(Cmd, TEXT("SimAppRaceMenuCapture="), StartMenuCapturePath);

	// A plain start (double click or the desktop shortcut) shows the start menu. Explicit
	// playback and headless tools must still start the race directly without needing interactive input.
	{
		// Back from a test drive, or into one: the garage and the drive are entered by level reload.
		const FString GarageOpt = UGameplayStatics::ParseOption(OptionsString, TEXT("SpectatorGarage"));
		if (!GarageOpt.IsEmpty())
		{
			bGarage = true;
			bRoadRace = GarageOpt.Equals(TEXT("road"), ESearchCase::IgnoreCase);
			bFormulaRace = GarageOpt.Equals(TEXT("formula"), ESearchCase::IgnoreCase);
			GarageStartIndex = FCString::Atoi(*UGameplayStatics::ParseOption(OptionsString, TEXT("GarageCar")));
			bTestDrive = UGameplayStatics::HasOption(OptionsString, TEXT("TestDrive"));
			PendingMenuLaps = 5;
		}
	}
	uint32 ExplicitLaps = 0;
	double ExplicitSeconds = CmdSecondsValue;
	FString ScriptArg;
	const bool bAutomation = FParse::Param(Cmd, TEXT("SimAppFormula")) || FParse::Param(Cmd,TEXT("SimAppRoad")) || FParse::Value(Cmd, TEXT("SimAppLaps="), ExplicitLaps)
		|| (bCmdSeconds && ExplicitSeconds > 0.)
		|| FParse::Value(Cmd, TEXT("SimAppScript="), ScriptArg)
		|| FParse::Param(Cmd, TEXT("SimAppNoHud")) || FParse::Param(Cmd, TEXT("RenderOffscreen"))
		|| FParse::Param(Cmd, TEXT("nullrhi")) || FParse::Param(Cmd, TEXT("unattended"))
		|| bCmdRaceReport || FParse::Param(Cmd, TEXT("SimAppStopAtFinish"))
		|| FParse::Param(Cmd, TEXT("SimAppDirectorTest")) || FParse::Param(Cmd, TEXT("SimAppVenueSightTest"))
		|| FParse::Param(Cmd, TEXT("SimAppFacilityTest")) || FParse::Param(Cmd, TEXT("SimAppRoadDetailTest"))
		|| FParse::Param(Cmd, TEXT("SimAppFieldFinishTest")) || FParse::Param(Cmd, TEXT("SimAppInstantReplayTest")) || FParse::Param(Cmd, TEXT("SimAppLiveCameraTest"));
	bWaitingForRaceChoice = UGameplayStatics::HasOption(OptionsString,TEXT("SpectatorMenuReturned")) ||
        !SettingsTest.IsEmpty() || StartMenuTestLaps > 0 ||
		(bCmdVenueWalls && !bAutomation && !IsRunningDedicatedServer() && !FSimAppOptions::Get().Garage.IsSet());
	if (!bWaitingForRaceChoice) StartRace();
}

void ARaceSpectatorGameMode::FocusStartMenu()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC || !StartMenu) return;
	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetWidgetToFocus(StartMenu);
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
	if (FSlateApplication::IsInitialized())
	{
		FSlateApplication::Get().SetKeyboardFocus(StartMenu, EFocusCause::SetDirectly);
	}
}

void ARaceSpectatorGameMode::FocusSettings()
{
    auto* PC=GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if(!SettingsPanel || !PC) return;
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(SettingsPanel);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized()) FSlateApplication::Get().SetKeyboardFocus(SettingsPanel,EFocusCause::SetDirectly);
}

void ARaceSpectatorGameMode::ToggleSettings()
{
    if(SettingsPanel) { CloseSettings(); return; }
    auto* World=GetWorld();
    auto* Viewport=World ? World->GetGameViewport() : nullptr;
    auto* PC=World ? World->GetFirstPlayerController() : nullptr;
    if(!PC || !Viewport) return;
    bSettingsPriorPaused=bPaused;
    bSettingsPriorCapture=bCockpitMouseCaptured;
    bSettingsPriorCursor=PC->bShowMouseCursor;
    if(bSettingsPriorCapture) SetCockpitMouseCapture(false);
    bPaused=true;

    FRaceSettingsActions Actions;
    Actions.Resolution=[this]() { return RaceDisplayPresets::Find(DisplayPreset,bDisplayUpscaled); };
    Actions.SetResolution=[this](int32 I)
    {
        if(I>=0 && I<RaceDisplayPresets::Count)
        {
            const auto& P=RaceDisplayPresets::Table[I];
            SetDisplayResolution(P.Output,P.bUpscaled);
        }
        FocusSettings();
    };
    Actions.Window=[]()
    {
        const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        if(!GS) return 0;
        const auto Mode=GS->GetFullscreenMode();
        return Mode==EWindowMode::Windowed?0:Mode==EWindowMode::WindowedFullscreen?1:2;
    };
    Actions.SetWindow=[this](int32 I)
    {
        static const EWindowMode::Type Modes[]={EWindowMode::Windowed,EWindowMode::WindowedFullscreen,EWindowMode::Fullscreen};
        if(I>=0 && I<UE_ARRAY_COUNT(Modes)) SetDisplayWindowMode(Modes[I]);
        FocusSettings();
    };
    Actions.DisplayStatus=[this]()
    {
        const auto* ViewportClient=GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
        const FIntPoint ViewSize=ViewportClient && ViewportClient->Viewport ? ViewportClient->Viewport->GetSizeXY() : FIntPoint::ZeroValue;
        return FText::FromString(FString::Printf(TEXT("出力 %d × %d  /  3D 描画 %d × %d"),
            ViewSize.X,ViewSize.Y,DisplayRenderSize.X,DisplayRenderSize.Y));
    };
    Actions.HdrAvailable=[this](){return IsHdrAvailable();};
    Actions.HdrEnabled=[this](){return IsHdrEnabled();};
    Actions.ToggleHdr=[this](){ToggleHdr(); FocusSettings();};
    Actions.HdrPaperWhite=[this](){return HdrPaperWhiteIndex();};
    Actions.SetHdrPaperWhite=[this](int32 I){SetHdrPaperWhite(I); FocusSettings();};
    Actions.Enabled=[this](int32 I){return I<3 ? (I==0?!RaceAudio.IsMuted():I==1?RaceAudio.IsRadioEnabled():RaceAudio.IsCommentaryEnabled())
        : I==5 ? BattlePip.IsEnabled() : I==6 ? RaceAudio.IsSurround() : I==7 ? bControlsAutoHide
        : RaceAudio.SubtitleEnabled(static_cast<ERaceSubtitle>(I-3));};
    Actions.Toggle=[this](int32 I){
        if(I==0) ToggleRaceAudio(); else if(I==1) ToggleTeamRadio(); else if(I==2) ToggleCommentary();
        else if(I==5)
        {
            BattlePip.SetEnabled(!BattlePip.IsEnabled());
            if(GConfig) GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("BattlePip"),BattlePip.IsEnabled(),GGameUserSettingsIni);
        }
        else if(I==6) RaceAudio.SetSurround(!RaceAudio.IsSurround());
        else if(I==7) SetControlsAutoHide(!bControlsAutoHide);
        else RaceAudio.ToggleSubtitle(static_cast<ERaceSubtitle>(I-3));
    };
    Actions.Volume=[this](int32 I){return I==4?CabinMotionStrength:RaceAudio.GetVolume(static_cast<ERaceAudioBus>(I));};
    Actions.SetVolume=[this](int32 I,float G){if(I==4) SetCabinMotion(G); else RaceAudio.SetVolume(static_cast<ERaceAudioBus>(I),G);};
    Actions.Flush=[this](){RaceAudio.SaveSettings();};
    Actions.Close=[this](){CloseSettings();};
    SAssignNew(SettingsPanel,SRaceSettings,MoveTemp(Actions));
    Viewport->AddViewportWidgetContent(SettingsPanel.ToSharedRef(),90);
    FocusSettings();
}

void ARaceSpectatorGameMode::CloseSettings(bool bRestore)
{
    if(!SettingsPanel) return;
    RaceAudio.SaveSettings();
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(SettingsPanel.ToSharedRef());
    SettingsPanel.Reset();
    if(!bRestore || !GetWorld()) return;
    bPaused=bSettingsPriorPaused;
    if(StartMenu) { FocusStartMenu(); return; }
    if(bCockpit && bSettingsPriorCapture) { SetCockpitMouseCapture(true); return; }
    if(auto* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=bSettingsPriorCursor;
        FInputModeGameAndUI Mode;
        Mode.SetHideCursorDuringCapture(false);
        Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
        PC->SetInputMode(Mode);
        if(FSlateApplication::IsInitialized()) FSlateApplication::Get().SetAllUserFocusToGameViewport(EFocusCause::SetDirectly);
    }
}

FString ARaceSpectatorGameMode::SettingsReport() const
{
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return FString::Printf(TEXT("open=%d\npause=%d\ncapture=%d\nresolution=%dx%d\nupscaled=%d\nwindow=%d\nmaster=%d\nradio=%d\ncommentary=%d\nsubtitles_en=%d\nsubtitles_ja=%d\nvolumes=%.2f,%.2f,%.2f,%.2f\nhdr_available=%d\nhdr=%d\nhdr_nits=%d\nhdr_paper_white=%.0f\n"),
        SettingsPanel.IsValid(),bPaused,bCockpitMouseCaptured,DisplayPreset.X,DisplayPreset.Y,bDisplayUpscaled,
        GS?int32(GS->GetFullscreenMode()):-1,!RaceAudio.IsMuted(),RaceAudio.IsRadioEnabled(),RaceAudio.IsCommentaryEnabled(),
        RaceAudio.SubtitleEnabled(ERaceSubtitle::English),RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese),
        RaceAudio.GetVolume(ERaceAudioBus::Radio),RaceAudio.GetVolume(ERaceAudioBus::Commentary),
        RaceAudio.GetVolume(ERaceAudioBus::Cabin),RaceAudio.GetVolume(ERaceAudioBus::Live),
        IsHdrAvailable()?1:0,IsHdrEnabled()?1:0,HdrPeakNits(),GS?GS->GetHDRPaperWhiteNits():0.f);
}

void ARaceSpectatorGameMode::TickSettingsTest(double MenuAge)
{
    if(SettingsTestFinishedAt>0.)
    {
        if(MenuAge>SettingsTestFinishedAt+.55) FPlatformMisc::RequestExitWithStatus(false,uint8(SettingsTestExit));
        return;
    }
    if(!SettingsPanel && MenuAge>.30)
    {
        const FKeyEvent Event(EKeys::F8,FModifierKeysState(),0,false,0,0);
        StartMenu->OnKeyDown(StartMenu->GetCachedGeometry(),Event);
        SettingsTestOpenedAt=MenuAge;
    }
    if(!SettingsPanel || MenuAge<SettingsTestOpenedAt+.90) return;
    const bool bWrite=SettingsTest==TEXT("write");
    const bool bWritten=!bWrite || SettingsPanel->RunWriteCheck();
    const auto* GS=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    bool bPass=bWritten && GS && GS->GetFullscreenMode()==EWindowMode::Windowed &&
        RaceDisplayPresets::Find(DisplayPreset,bDisplayUpscaled)==RaceDisplayPresets::Wqhd &&
        RaceAudio.IsMuted() && !RaceAudio.IsRadioEnabled() && !RaceAudio.IsCommentaryEnabled() &&
        RaceAudio.SubtitleEnabled(ERaceSubtitle::English) && RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
    for(int32 I=0;I<4;++I)
    {
        const float Expected=I==3?FRaceAudio::MaxUserVolume:FRaceAudio::MaxUserVolume*(.45f+float(I)*.15f);
        bPass &= FMath::IsNearlyEqual(RaceAudio.GetVolume(static_cast<ERaceAudioBus>(I)),Expected,.075f);
    }
    const FString Report=FString::Printf(TEXT("settings=%s\n"),bPass?TEXT("pass"):TEXT("fail"))+SettingsReport();
    if(!SettingsTestReport.IsEmpty()) FFileHelper::SaveStringToFile(Report,*SettingsTestReport);
    if(!SettingsTestCapture.IsEmpty()) FScreenshotRequest::RequestScreenshot(SettingsTestCapture,true,false);
    SettingsTestExit=bPass?0:7;
    SettingsTestFinishedAt=MenuAge;
}

void ARaceSpectatorGameMode::TickStartMenu()
{
	if (PendingMenuLaps)
	{
		const uint32 Laps = PendingMenuLaps;
		if (bGarage)
		{
			// The race build below blocks for seconds: put the loading card on screen first.
			if (!LoadingOverlay.IsValid()) { ShowLoading(bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; return; }
			if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return; }
		}
		bWaitingForRaceChoice = false;
		RemoveStartMenu();
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().SetAllUserFocusToGameViewport();
		if (bGarage || !QueueBroadcastIntro(Laps)) StartRace(Laps);
		return;
	}
	if (!StartMenu)
	{
		UGameViewportClient* Viewport = GetWorld()->GetGameViewport();
		if (!Viewport || !GetWorld()->GetFirstPlayerController()) return;
		FRaceStartActions Actions;
		Actions.Formula = [this](uint32 Laps)
        {
            if (PendingMenuLaps) return;
            bFormulaRace = true; bRoadRace = false;
            PendingMenuLaps = Laps;
        };
        Actions.Road = [this](uint32 Laps)
        {
            if (PendingMenuLaps) return;
            bFormulaRace = false; bRoadRace = true;
            PendingMenuLaps = Laps;
        };
        Actions.Garage = [this](int32 ClassIndex)
        {
            if (PendingMenuLaps) return;
            bGarage = true;
            bFormulaRace = ClassIndex==1; bRoadRace = ClassIndex==2;
            PendingMenuLaps = 5;
        };
        Actions.Start = [this](uint32 Laps)
        {
            if (PendingMenuLaps) return;
            bFormulaRace = bRoadRace = false;
            PendingMenuLaps = Laps;
        };
		Actions.Weather = [this](bool bRain) { if (!PendingMenuLaps) bRaceRain = bRain; };
        Actions.ContactDamage = [this](bool bEnable) { if (!PendingMenuLaps) bRaceContactDamage = bEnable; };
		Actions.Exit = []() { FPlatformMisc::RequestExitWithStatus(false, 0); };
        Actions.Settings=[this](){ToggleSettings();};
        Actions.Series = [this](bool bOn) { if (!PendingMenuLaps) ChooseSeries(bOn); };
        Actions.NewSeries = [this]() { if (!PendingMenuLaps) RestartSeries(); };
        Actions.SeriesProgress = [this](FString& Text) { return SeriesProgress(Text); };
        Actions.bSeries = SeriesChosen();
		Actions.CycleResolution = [this]() { CycleDisplayResolution(); bRefocusStartMenu = true; };
		Actions.CycleWindowMode = [this]() { ToggleDisplayFullscreen(); bRefocusStartMenu = true; };
		Actions.SelectResolution = [this](FIntPoint Size, bool bUpscale) { SetDisplayResolution(Size, bUpscale); bRefocusStartMenu = true; };
		Actions.SelectWindowMode = [this](EWindowMode::Type Mode) { SetDisplayWindowMode(Mode); bRefocusStartMenu = true; };
		Actions.DisplayStatus = [this]()
		{
			const auto* Settings = GEngine ? GEngine->GetGameUserSettings() : nullptr;
			const EWindowMode::Type Mode = Settings ? Settings->GetFullscreenMode() : EWindowMode::Windowed;
			const TCHAR* ModeText = Mode == EWindowMode::Fullscreen ? TEXT("Fullscreen") :
				Mode == EWindowMode::WindowedFullscreen ? TEXT("Borderless") : TEXT("Windowed");
			return FText::FromString(FString::Printf(TEXT("DISPLAY   /   %d x %d%s   /   %s"),
				DisplayPreset.X, DisplayPreset.Y, bDisplayUpscaled ? TEXT(" upscaled") : TEXT(""), ModeText));
		};
		SAssignNew(StartMenu, SRaceStartMenu, MoveTemp(Actions));
		Viewport->AddViewportWidgetContent(StartMenu.ToSharedRef(), 20);
		StartMenuShownAt = FPlatformTime::Seconds();
		bRefocusStartMenu = true;
	}
	if (bRefocusStartMenu)
	{
		if(!SettingsPanel) FocusStartMenu();
		bRefocusStartMenu = false;
	}
	const double MenuAge = FPlatformTime::Seconds() - StartMenuShownAt;
    if(!SettingsTest.IsEmpty()) { TickSettingsTest(MenuAge); return; }
	if (!bStartMenuCaptureRequested && !StartMenuCapturePath.IsEmpty() && MenuAge >= .25)
	{
		FScreenshotRequest::RequestScreenshot(StartMenuCapturePath, true, false);
		bStartMenuCaptureRequested = true;
	}
	// Verification: press the menu's own Garage key (V), as a user would.
	if (bCmdGarageMenuTest && !bStartMenuTestInputSent && MenuAge >= 1.)
	{
		bStartMenuTestInputSent = true;
		const FKeyEvent Event(EKeys::V, FModifierKeysState(), 0, false, 0, 0);
		StartMenu->OnKeyDown(StartMenu->GetCachedGeometry(), Event);
	}
	if (StartMenuTestLaps && !bStartMenuTestInputSent && MenuAge >= 1.)
	{
		bStartMenuTestInputSent = true;
		if (Worker || Recording || PendingMenuLaps ||
			!StartMenu->RunInputCheck(StartMenuTestLaps, bStartMenuTestMouse, bStartMenuTestRain, bStartMenuTestDamage, bStartMenuTestFormula, bStartMenuTestRoad)
            || bRoadRace != bStartMenuTestRoad || bFormulaRace != bStartMenuTestFormula || PendingMenuLaps != StartMenuTestLaps || bRaceRain != bStartMenuTestRain || bRaceContactDamage != bStartMenuTestDamage)
		{
			Fail(TEXT("Race menu input did not select the expected format before the worker started"), 4);
		}
	}
}

void ARaceSpectatorGameMode::BuildGarageSlots()
{
    GarageSlots.Reset();
    if (bRoadRace)
    {
        // One entry per model: the first slot the simulation grid gives it.
        for (int32 Family=0; Family<RoadSportRoster::FamilyCount; ++Family)
            for (int32 Slot=0; Slot<SimMaxCars; ++Slot)
                if (RoadSportRoster::FamilyBySlot(Slot)==Family) { GarageSlots.Add(Slot); break; }
    }
    else
    {
        for (int32 Slot=0; Slot<SimMaxCars; ++Slot) GarageSlots.Add(Slot);
    }
}

// Frame zero is recorded before the first physics step: every spring is still
// unloaded and the wheels hang about 5 cm too low. Show the last frame within
// the first 1.2 s in which the whole grid is still standing.
double ARaceSpectatorGameMode::GarageRestSeconds(int64 Published) const
{
    if (!Recording) return 0.;
    const int64 Last = FMath::Min<int64>(Published - 1, static_cast<int64>(1.2 * SimFrameHz));
    int64 Rest = 0;
    for (int64 F = 1; F <= Last; ++F)
    {
        const FSimFrame& Frame = Recording->Get(F);
        for (uint32 C = 0; C < Frame.CarCount; ++C)
            if (FMath::Abs(Frame.Status[C].speed_mps) > .05) return Rest / static_cast<double>(SimFrameHz);
        Rest = F;
    }
    return Rest / static_cast<double>(SimFrameHz);
}

void ARaceSpectatorGameMode::GarageBegin()
{
    BuildGarageSlots();
    GarageIndex = GarageSlots.IsValidIndex(GarageStartIndex) ? GarageStartIndex : 0;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage begin class=%s entries=%d"), bRoadRace ? TEXT("road") : bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageSlots.Num());
    GarageDist = bFormulaRace ? 720. : 820.;
    // Explicit QA capture options only; absent options leave the normal viewer untouched.
    const TCHAR* GarageCmd = FCommandLine::Get();
    bool bQaPose = false;
    auto QaValue = [&](const TCHAR* Key, double Min, double Max, double& Out) {
        double Value = 0.;
        if (!FParse::Value(GarageCmd, Key, Value)) return false;
        if (!FMath::IsFinite(Value)) {
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP garage QA invalid %s"), Key);
            return false;
        }
        Out = FMath::Clamp(Value, Min, Max);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage QA %s%.4f"), Key, Out);
        return true;
    };
    bQaPose |= QaValue(TEXT("SimAppGarageYaw="), -360., 360., GarageYaw);
    bGarageQaPitch = QaValue(TEXT("SimAppGaragePitch="), -45., 75., GaragePitch);
    bGarageQaDistance = QaValue(TEXT("SimAppGarageDistance="), 330., 10000., GarageDist);
    bQaPose |= bGarageQaPitch || bGarageQaDistance;
    bGarageQaFocus = QaValue(TEXT("SimAppGarageFocus="), -100., 300., GarageQaFocus);
    bGarageQaFocal = QaValue(TEXT("SimAppGarageFocal="), 10., 1200., GarageQaFocal);
    if (bQaPose || bGarageQaFocus || bGarageQaFocal) bGarageAuto = false;
    // Paused at the stationary grid; the viewer never advances the race.
    bPaused = !bTestDrive;
    bShowRaceHud = false;
    bShowRaceInfo = false;
    if (bTestDrive)
    {
        GarageIndex = GarageSlots.IndexOfByKey(DriveSlot) != INDEX_NONE ? GarageSlots.IndexOfByKey(DriveSlot) : 0;
        GarageYaw = 0.; GaragePitch = 12.; GarageDist = bFormulaRace ? 600. : 700.;
        bGarageAuto = false;
        if (Director) Director->SetManual(DriveSlot, ECamKind::Chase, 0.);
    }
    if (auto* World=GetWorld(); World && World->GetGameViewport() && !GarageOverlay && !GaragePhotoCamera.bEnabled)
    {
        SAssignNew(GarageOverlay, SRaceGarageOverlay,
            TFunction<FText()>([this]() { return GarageTitle(); }),
            TFunction<FText()>([this]() { return GarageDetail(); }),
            bTestDrive
                ? FString(TEXT("W / S  throttle, brake        A / D  steer        E / Q  shift        M  auto / manual        I  view        R  restart        Esc  garage"))
                : FString(TEXT("Left / Right  or  A / D   car        C  paint        Drag  rotate        Wheel  zoom        I  seat view        L  studio        Enter  test drive        Space  auto-rotate        F12  photo        Esc  menu")));
        World->GetGameViewport()->AddViewportWidgetContent(GarageOverlay.ToSharedRef(), 30);
    }
    GarageSubject();
}

FText ARaceSpectatorGameMode::GarageTitle() const
{
    if (!GarageSlots.IsValidIndex(GarageIndex)) return FText::GetEmpty();
    const int32 Slot = GarageSlots[GarageIndex];
    if (bRoadRace)
    {
        const int32 Family = RoadSportRoster::FamilyBySlot(Slot);
        return FText::FromString(RoadSportRoster::IsFamily(Family) ? RoadSportRoster::DisplayNames[Family] : TEXT("Road Sport"));
    }
    return FText::FromString(FString::Printf(TEXT("%s  /  CAR %d"), bFormulaRace ? TEXT("Formula AX-26") : GT3Roster::DisplayName(GT3Cockpit.BodyStyle(Slot)), Slot+1));
}

FText ARaceSpectatorGameMode::GarageDetail() const
{
    if (bTestDrive)
    {
        const int64 N = Recording ? Recording->NumPublished() : 0;
        if (N <= 0) return FText::GetEmpty();
        const FSimFrame& F = Recording->Get(N-1);
        const bool bGreen = F.SimTick >= F.GreenTick;
        return FText::FromString(FString::Printf(TEXT("%3.0f km/h     gear %s     %4.0f rpm     %s     %s"),
            F.Status[DriveSlot].speed_mps*3.6, F.Gear[DriveSlot]<0 ? TEXT("R") : *FString::FromInt(F.Gear[DriveSlot]),
            F.EngineRpm[DriveSlot], bDriveAuto ? TEXT("auto") : TEXT("manual"), bGreen ? TEXT("GO") : TEXT("wait for the start")));
    }
    const TCHAR* PaintNames[]={TEXT("original"),TEXT("red"),TEXT("blue"),TEXT("white"),TEXT("black"),TEXT("yellow")};
    const int32 PaintChoice=GaragePaintChoices.FindRef(GarageSlots.IsValidIndex(GarageIndex) ? GarageSlots[GarageIndex] : -1);
    return FText::FromString(FString::Printf(TEXT("%d / %d     paint: %s     %s     %s     %s"), GarageIndex+1, GarageSlots.Num(), PaintNames[PaintChoice],
        bRoadRace ? TEXT("Road Sport") : bFormulaRace ? TEXT("Open-wheel single-seater") : TEXT("Purpose-built GT race car"),
        bGarageStudio ? TEXT("studio") : TEXT("track"),
        GarageView==0 ? (bGarageAuto ? TEXT("orbit / auto-rotate on") : TEXT("orbit / auto-rotate off"))
            : GarageView==1 ? TEXT("driver's seat") : TEXT("passenger's seat")));
}

void ARaceSpectatorGameMode::GarageSubject()
{
    if (!GarageSlots.IsValidIndex(GarageIndex)) return;
    const int32 Slot = GarageSlots[GarageIndex];
    if (bRoadRace) RoadGrid.SetPhotoSubject(Slot);
    else if (bFormulaRace) FormulaGrid.SetSubject(Slot);
    // GT3 parts are hidden by ApplyPlayback; force one more pass over the cached frame.
    if (FWheelPlayback* Playback = WheelPlaybackByGameMode.Find(this)) Playback->LastFrame = -1;
    GaragePlaceStudio();
}

void ARaceSpectatorGameMode::GarageCyclePaint()
{
    if (!bGarage || bTestDrive || SettingsPanel || !GarageSlots.IsValidIndex(GarageIndex)) return;
    const int32 Slot=GarageSlots[GarageIndex];
    int32& Choice=GaragePaintChoices.FindOrAdd(Slot);
    Choice=(Choice+1)%6;
    const FLinearColor Colors[]={FLinearColor::White, FLinearColor(.75f,.025f,.025f), FLinearColor(.025f,.12f,.75f), FLinearColor(.8f,.8f,.8f), FLinearColor(.015f,.015f,.015f), FLinearColor(.85f,.55f,.015f)};
    const FLinearColor* Color=Choice ? &Colors[Choice] : nullptr;
    if (bRoadRace) RoadGrid.SetGaragePaint(Slot,Color);
    else if (bFormulaRace) FormulaGrid.SetGaragePaint(Slot,Color);
    else if (CarActors.IsValidIndex(Slot))
    {
        for (const TWeakObjectPtr<AActor>& Weak : CarActors[Slot])
        {
            const auto* Actor=Cast<AStaticMeshActor>(Weak.Get());
            auto* Comp=Actor ? Actor->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* Mesh=Comp ? Comp->GetStaticMesh() : nullptr;
            if (!Mesh) continue;
            const auto& Slots=Mesh->GetStaticMaterials();
            for (int32 I=0; I<Slots.Num(); ++I)
            {
                if (Slots[I].MaterialSlotName != TEXT("M_Body")) continue;
                UMaterialInterface* Base=Comp->GetMaterial(I);
                if (!Base) continue;
                auto* Mat=Cast<UMaterialInstanceDynamic>(Base);
                if (!Mat)
                {
                    Mat=UMaterialInstanceDynamic::Create(Base,Comp);
                    if (!Mat) continue;
                    Comp->SetMaterial(I,Mat);
                }
                if (!GarageOriginalPaint.Contains(Mat))
                {
                    FLinearColor Original;
                    if (!Mat->GetVectorParameterValue(FMaterialParameterInfo(TEXT("BaseColorFactor")),Original)) continue;
                    GarageOriginalPaint.Add(Mat,Original);
                }
                Mat->SetVectorParameterValue(TEXT("BaseColorFactor"), Color ? *Color : GarageOriginalPaint.FindChecked(Mat));
            }
        }
    }
}

void ARaceSpectatorGameMode::GarageStep(int32 Delta)
{
    if (!bGarage || bTestDrive || SettingsPanel || GarageSlots.IsEmpty() || GaragePhotoCamera.bEnabled) return;
    const int32 Count = GarageSlots.Num();
    GarageIndex = ((GarageIndex + Delta) % Count + Count) % Count;
    GarageSubject();
}

void ARaceSpectatorGameMode::GarageResetView()
{
    if (!bGarage || SettingsPanel) return;
    GarageYaw = 35.; GaragePitch = 12.; GarageDist = bFormulaRace ? 720. : 820.;
    bGarageQaFocus = bGarageQaFocal = bGarageQaPitch = bGarageQaDistance = false;
    GarageView = 0; GarageSeatYaw = GarageSeatPitch = 0.;
    bGarageAuto = true; GarageIdleUntil = 0.;
}

void ARaceSpectatorGameMode::GarageToggleAuto()
{
    if (!bGarage || SettingsPanel) return;
    bGarageAuto = !bGarageAuto;
}

void ARaceSpectatorGameMode::GarageLook(FVector2D Delta)
{
    if (!FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    if (GarageView != 0)
    {
        // Seat views: drag looks around from the seat (right = look right, up = look up).
        GarageSeatYaw = FMath::Clamp(GarageSeatYaw + Delta.X*.20, -140., 140.);
        GarageSeatPitch = FMath::Clamp(GarageSeatPitch + Delta.Y*.20, -60., 60.);
        return;
    }
    GarageYaw = FMath::Fmod(GarageYaw - Delta.X*.30, 360.);
    GaragePitch = FMath::Clamp(GaragePitch - Delta.Y*.25, bGarageQaPitch ? -45. : 1., 75.);
    GarageIdleUntil = FPlatformTime::Seconds() + 3.;
}

void ARaceSpectatorGameMode::GarageZoom(float Notches)
{
    if (!FMath::IsFinite(Notches) || Notches==0.f) return;
    if (GarageView != 0) return;
    GarageDist = FMath::Clamp(GarageDist * FMath::Pow(1.12, -static_cast<double>(Notches)), 330., bGarageQaDistance ? 10000. : (bGarageStudio ? 1250. : 1500.));
}

void ARaceSpectatorGameMode::ShowLoading(const TCHAR* Subtitle)
{
    if (LoadingOverlay.IsValid()) return;
    auto* World = GetWorld();
    if (!World || !World->GetGameViewport()) return;
    SAssignNew(LoadingOverlay, SRaceLoadingOverlay, FString(Subtitle));
    World->GetGameViewport()->AddViewportWidgetContent(LoadingOverlay.ToSharedRef(), 100);
    LoadingShownFrames = 0;
}

void ARaceSpectatorGameMode::HideLoading()
{
    if (!LoadingOverlay.IsValid()) return;
    if (GEngine && GEngine->GameViewport) GEngine->GameViewport->RemoveViewportWidgetContent(LoadingOverlay.ToSharedRef());
    LoadingOverlay.Reset();
}

void ARaceSpectatorGameMode::GarageReload(bool bDrive)
{
    if (!bGarage || !GarageSlots.IsValidIndex(GarageIndex) || !GarageReloadOptions.IsEmpty() || SettingsPanel) return;
    GarageReloadOptions = FString::Printf(TEXT("SpectatorMenuReturned=1?SpectatorGarage=%s?GarageCar=%d%s"),
        bRoadRace ? TEXT("road") : bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageIndex, bDrive ? TEXT("?TestDrive=1") : TEXT(""));
}

void ARaceSpectatorGameMode::TickDrive(float DeltaSeconds)
{
    auto* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
    if (!Worker || !PC || !PC->PlayerInput) return;
    const auto Key = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K) > .5f; };
    const auto Axis = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K); };
    double Steer = (Key(EKeys::D) || Key(EKeys::Right) ? 1. : 0.) - (Key(EKeys::A) || Key(EKeys::Left) ? 1. : 0.);
    double Throttle = (Key(EKeys::W) || Key(EKeys::Up)) ? 1. : 0.;
    double Brake = (Key(EKeys::S) || Key(EKeys::Down)) ? 1. : 0.;
    uint32 Flags = (bDriveAuto ? 1u : 0u);
    const bool bKeyboardSteer = Steer != 0.;
    bool bKeyboardPedal = Throttle > 0. || Brake > 0.;
    const double Stick = Axis(EKeys::Gamepad_LeftX);
    if (FMath::Abs(Stick) > .08) { Steer = FMath::Clamp((FMath::Abs(Stick)-.08)/.92, 0., 1.) * FMath::Sign(Stick); }
    else if (bKeyboardSteer) Flags |= 2u;
    const double Rt = Axis(EKeys::Gamepad_RightTriggerAxis), Lt = Axis(EKeys::Gamepad_LeftTriggerAxis);
    if (Rt > .03 || Lt > .03) { Throttle = FMath::Max(Throttle, Rt); Brake = FMath::Max(Brake, Lt); bKeyboardPedal = false; }
    if (bKeyboardPedal) Flags |= 4u;
    // Verification: -SimAppDriveInput=throttle_brake_steer (for example 1_0_-0.2) overrides the keys.
    if (bCmdDriveInput)
    {
        TArray<FString> F; CmdDriveInput.ParseIntoArray(F, TEXT("_"));
        if (F.Num() == 3) { Throttle = FCString::Atod(*F[0]); Brake = FCString::Atod(*F[1]); Steer = FCString::Atod(*F[2]); Flags = (bDriveAuto ? 1u : 0u) | 4u; }
    }
    DriveInput.steer = Steer; DriveInput.throttle = Throttle; DriveInput.brake = Brake; DriveInput.flags = Flags;
    Worker->SetPlayerInput(DriveInput);
    static double LastLog = 0.;
    const double Now = FPlatformTime::Seconds();
    if (bCmdDriveLog && Now - LastLog > 1.0 && Recording && Recording->NumPublished() > 0)
    {
        LastLog = Now;
        const FSimFrame& F = Recording->Get(Recording->NumPublished()-1);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP drive tick=%llu v=%.1f gear=%d rpm=%.0f in=%.2f/%.2f/%.2f published=%lld"),
            F.SimTick, F.Status[DriveSlot].speed_mps, F.Gear[DriveSlot], F.EngineRpm[DriveSlot], Throttle, Brake, Steer, Recording->NumPublished());
    }
}

void ARaceSpectatorGameMode::GarageCycleView()
{
    if (!bGarage || SettingsPanel) return;
    // GT3 and Formula cars have a driver's seat only.
    GarageView = (GarageView + 1) % (bRoadRace ? 3 : 2);
    GarageSeatYaw = GarageSeatPitch = 0.;
}

/** The studio looks at one car from close by: with the race values the edge of a shadow on the paint is a row of
 *  steps. Finer shadow pages and a larger normal bias while it is on; the race values come back afterwards. */
static void StudioShadows(bool bOn)
{
    static const TPair<const TCHAR*, float> Fine[] = { {TEXT("r.Shadow.Virtual.NormalBias"), 4.f},
        {TEXT("r.Shadow.Virtual.ResolutionLodBiasLocal"), -1.f}, {TEXT("r.Shadow.Virtual.MaxPhysicalPages"), 4096.f} };
    static float Race[UE_ARRAY_COUNT(Fine)];
    static bool bNow = false;
    if (bNow == bOn) return;
    bNow = bOn;
    for (int32 I = 0; I < UE_ARRAY_COUNT(Fine); ++I)
        if (IConsoleVariable* C = IConsoleManager::Get().FindConsoleVariable(Fine[I].Key))
        {
            if (bOn) Race[I] = C->GetFloat();
            C->Set(bOn ? Fine[I].Value : Race[I], ECVF_SetByConsole);
        }
}

void ARaceSpectatorGameMode::GarageSetStudio(bool bOn)
{
    if (!bGarage || SettingsPanel || bGarageStudio==bOn) return;
    auto* World = GetWorld();
    if (!World) return;
    bGarageStudio = bOn;
    StudioShadows(bOn);
    if (bOn)
    {
        // Daylight off: the room is lit only by its own lamps.
        const auto Mute = [this](USceneComponent* C)
        {
            if (C && C->IsVisible()) { C->SetVisibility(false); StudioMuted.Add(C); }
        };
        for (TActorIterator<ADirectionalLight> It(World); It; ++It) Mute(It->GetLightComponent());
        for (TActorIterator<ASkyLight> It(World); It; ++It) Mute(It->GetLightComponent());
        for (TActorIterator<AExponentialHeightFog> It(World); It; ++It) Mute(It->FindComponentByClass<UExponentialHeightFogComponent>());
        // Hide the circuit (track, walls, stands) so nothing stands inside the room. The shown car's
        // own parts are small and next to it; everything big or far from it goes.
        if (GarageSlots.IsValidIndex(GarageIndex) && CarTransforms.IsValidIndex(GarageSlots[GarageIndex]))
        {
            const FVector CarAt = CarTransforms[GarageSlots[GarageIndex]].GetLocation();
            for (TActorIterator<AActor> It(World); It; ++It)
            {
                AActor* A = *It;
                if (A == this || A->IsHidden() || A->IsA<ACineCameraActor>() || A->IsA<APawn>() || A->IsA<AController>()) continue;
                if (!A->FindComponentByClass<UMeshComponent>()) continue;
                // Keep the actor when one of its own meshes is small and beside the car (the car's body,
                // wheels and cabin parts); venue actors are made of large or distant meshes.
                bool bCarPart = false;
                TArray<UMeshComponent*> Meshes;
                A->GetComponents<UMeshComponent>(Meshes);
                for (const UMeshComponent* M : Meshes)
                    if (M->IsVisible() && M->Bounds.SphereRadius < 700. && FVector::Dist(M->Bounds.Origin, CarAt) < 700.) { bCarPart = true; break; }
                if (bCarPart) continue;
                A->SetActorHiddenInGame(true);
                StudioHiddenScenery.Add(A);
            }
        }
        auto* Room = World->SpawnActor<AActor>();
        auto* Root = NewObject<USceneComponent>(Room);
        Room->SetRootComponent(Root);
        Root->SetMobility(EComponentMobility::Movable);
        Root->RegisterComponent();
        // Local frame: +X car forward, +Y right, +Z up, origin on the floor under the car.
        using namespace SpectatorBody;
        FMesh Shell;
        const double HX = 1700., HY = 1500., H = 780.;
        const auto Quad = [&Shell](FVector A, FVector B, FVector C, FVector D, FVector N, FColor Col)
        {
            const int32 F = Shell.P.Num();
            for (const FVector& V : {A, B, C, D}) Shell.Vertex(V, N, Col);
            Shell.Tri(F, F+1, F+2); Shell.Tri(F, F+2, F+3);
        };
        const bool bPhoto = GaragePhotoCamera.bEnabled;
        const FColor Floor = bPhoto ? FColor(184,184,184,74) : FColor(150,152,156,74);
        const FColor Wall = bPhoto ? Floor : FColor(96,99,104,74);
        const FColor Ceil = bPhoto ? Floor : FColor(118,120,124,74);
        const FColor Band = bPhoto ? Floor : FColor(38,40,44,74);
        Quad({-HX,-HY,0},{HX,-HY,0},{HX,HY,0},{-HX,HY,0},FVector::UpVector,Floor);
        Quad({-HX,-HY,H},{-HX,HY,H},{HX,HY,H},{HX,-HY,H},-FVector::UpVector,Ceil);
        Quad({HX,-HY,0},{HX,-HY,H},{HX,HY,H},{HX,HY,0},-FVector::ForwardVector,Wall);
        Quad({-HX,-HY,0},{-HX,HY,0},{-HX,HY,H},{-HX,-HY,H},FVector::ForwardVector,Wall);
        Quad({-HX,HY,0},{HX,HY,0},{HX,HY,H},{-HX,HY,H},-FVector::RightVector,Wall);
        Quad({-HX,-HY,0},{-HX,-HY,H},{HX,-HY,H},{HX,-HY,0},FVector::RightVector,Wall);
        // Dark skirting band and a turntable disc under the car.
        Quad({HX-1,-HY,0},{HX-1,-HY,60},{HX-1,HY,60},{HX-1,HY,0},-FVector::ForwardVector,Band);
        Quad({-HX+1,-HY,0},{-HX+1,HY,0},{-HX+1,HY,60},{-HX+1,-HY,60},FVector::ForwardVector,Band);
        Quad({-HX,HY-1,0},{HX,HY-1,0},{HX,HY-1,60},{-HX,HY-1,60},-FVector::RightVector,Band);
        Quad({-HX,-HY+1,0},{-HX,-HY+1,60},{HX,-HY+1,60},{HX,-HY+1,0},FVector::RightVector,Band);
        if (!bPhoto)
        {
            const int32 C0 = Shell.P.Num();
            Shell.Vertex({0,0,1.2},FVector::UpVector,FColor(60,62,66,74));
            for (int32 K=0;K<48;++K)
            {
                const double A = 2.*PI*K/48.;
                Shell.Vertex({620.*FMath::Cos(A),620.*FMath::Sin(A),1.2},FVector::UpVector,FColor(60,62,66,74));
            }
            for (int32 K=0;K<48;++K) Shell.Tri(C0, C0+1+K, C0+1+(K+1)%48);
        }
        if (auto* Material = LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable")))
        {
            if (auto* Mesh = Shell.Install(Room, Material))
            {
                Mesh->SetCastShadow(true);
                if (bPhoto) Mesh->SetVisibleInRayTracing(false);
            }
        }
        if (bPhoto)
        {
            // Keep a neutral backdrop inside the fixed camera's depth range.
            const FVector Front = GaragePhotoCamera.Eye.GetSafeNormal2D();
            const FVector Across = FVector::CrossProduct(FVector::UpVector, Front)*1350.;
            const FVector Up(0.,0.,1100.);
            const FVector Center = -470.*Front + FVector(0.,0.,70.);
            FMesh Backdrop;
            for (const FVector& V : {Center-Across-Up,Center+Across-Up,Center+Across+Up,Center-Across+Up})
                Backdrop.Vertex(V,Front,FColor::White);
            Backdrop.Tri(0,1,2);
            Backdrop.Tri(0,2,3);
            if (auto* Material = LoadObject<UMaterialInterface>(nullptr,
                TEXT("/Engine/EngineMaterials/EmissiveMeshMaterial.EmissiveMeshMaterial")))
            {
                auto* Neutral = UMaterialInstanceDynamic::Create(Material, Room);
                Neutral->SetVectorParameterValue(TEXT("Color"), FLinearColor(.38f,.38f,.38f,1.f));
                if (auto* Mesh = Backdrop.Install(Room, Neutral))
                {
                    Mesh->SetCastShadow(false);
                    Mesh->SetVisibleInRayTracing(false);
                    Mesh->SetAffectDistanceFieldLighting(false);
                }
            }
        }
        float StudioCd = bPhoto ? 5.f : 300.f;
        FParse::Value(FCommandLine::Get(), TEXT("SimAppStudioCd="), StudioCd);
        const FVector Lamps[] = {{-700,-650,H-40},{700,-650,H-40},{-700,650,H-40},{700,650,H-40},{0,0,H-40}};
        const auto AddLamp = [&](const FVector& At, float Intensity, float Radius, bool bShadow)
        {
            auto* L = NewObject<UPointLightComponent>(Room);
            L->SetupAttachment(Root);
            L->SetMobility(EComponentMobility::Movable);
            L->SetRelativeLocation(At);
            L->SetIntensityUnits(ELightUnits::Candelas);
            L->SetIntensity(Intensity);
            L->SetAttenuationRadius(3600.f);
            L->SetSourceRadius(Radius);
            L->SetLightColor(bPhoto ? FLinearColor::White : FLinearColor(1.f,.97f,.92f));
            L->SetCastShadows(bShadow);
            if (bPhoto) L->SetSpecularScale(.35f);
            Room->AddInstanceComponent(L);
            L->RegisterComponent();
        };
        for (const FVector& At : Lamps)
            AddLamp(At, StudioCd * (At.X==0. ? 1.5f : 1.f), bPhoto ? 175.f : 60.f, true);
        if (bPhoto)
        {
            // Keep the grille, rocker and diffuser readable from each fixed view.
            for (double S : {-1., 1.})
            {
                AddLamp({S*470.,0.,195.}, StudioCd*2.5f, 155.f, false);
                AddLamp({0.,S*480.,220.}, StudioCd*2.5f, 170.f, false);
            }
            auto* Fill = NewObject<UDirectionalLightComponent>(Room);
            Fill->SetupAttachment(Root);
            Fill->SetMobility(EComponentMobility::Movable);
            Fill->SetRelativeRotation(FRotator(-24.f, (-GaragePhotoCamera.Eye).Rotation().Yaw + 4.f, 0.f));
            Fill->SetIntensity(2.5f);
            Fill->SetCastShadows(false);
            Fill->SetSpecularScale(.35f);
            Room->AddInstanceComponent(Fill);
            Fill->RegisterComponent();
        }
        StudioRoom = Room;
        GaragePlaceStudio();
    }
    else
    {
        if (auto* Room = StudioRoom.Get()) Room->Destroy();
        StudioRoom.Reset();
        for (const auto& A : StudioHiddenScenery) if (auto* P = A.Get()) P->SetActorHiddenInGame(false);
        StudioHiddenScenery.Reset();
        for (const auto& C : StudioMuted) if (auto* P = C.Get()) P->SetVisibility(true);
        StudioMuted.Reset();
    }
}

void ARaceSpectatorGameMode::GaragePlaceStudio()
{
    auto* Room = StudioRoom.Get();
    if (!Room || !GarageSlots.IsValidIndex(GarageIndex) || !CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = CarTransforms[GarageSlots[GarageIndex]];
    const double Yaw = Body.GetRotation().Rotator().Yaw;
    // The body origin sits at the axle line near the ground, the same height the tyres touch.
    Room->SetActorLocationAndRotation(FVector(Body.GetLocation().X, Body.GetLocation().Y, Body.GetLocation().Z + 1.), FRotator(0., Yaw, 0.));
}

void ARaceSpectatorGameMode::GarageAim(float DeltaSeconds)
{
    if (!GarageSlots.IsValidIndex(GarageIndex) || !CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = CarTransforms[GarageSlots[GarageIndex]];
    if (GaragePhotoCamera.bEnabled)
    {
        CamLoc = Body.TransformPositionNoScale(GaragePhotoCamera.Eye);
        CamRot = Body.TransformRotation(GaragePhotoCamera.Rotation.Quaternion()).Rotator();
        CamFocal = GaragePhotoCamera.bOrtho ? 35.f :
            36.f * GaragePhotoCamera.FocalPx / GaragePhotoCamera.Width;
        return;
    }
    if (bGarageAuto && FPlatformTime::Seconds() >= GarageIdleUntil)
        GarageYaw = FMath::Fmod(GarageYaw + DeltaSeconds*16., 360.);
    if (GarageView != 0)
    {
        FVector SeatEye, SeatTarget;
        const int32 Slot = GarageSlots[GarageIndex];
        const bool bOk = bRoadRace ? FRoadCarGrid::View(Slot, GarageView==2, SeatEye, SeatTarget)
            : bFormulaRace ? FFormulaGrid::View(SeatEye, SeatTarget) : GT3Cockpit.View(Slot, SeatEye, SeatTarget);
        if (bOk)
        {
            FRotator Look = (SeatTarget - SeatEye).Rotation();
            Look.Yaw = FMath::UnwindDegrees(Look.Yaw + GarageSeatYaw);
            // QA-only fixed seat-look offset (degrees); mouse drag adds to it.
            static const double QaSeatPitch=[]{ double V=0.; FParse::Value(FCommandLine::Get(),TEXT("SimAppGarageSeatPitch="),V); return FMath::Clamp(V,-40.,40.); }();
            Look.Pitch = FMath::Clamp(Look.Pitch + GarageSeatPitch + QaSeatPitch, -68., 63.);
            CamLoc = Body.TransformPosition(SeatEye);
            CamRot = Body.TransformRotation(Look.Quaternion()).Rotator();
            CamFocal = 15.4f;
            return;
        }
        GarageView = 0;
    }
    if (bTestDrive)
    {
        // Chase view: behind the car, following its heading with a lag; drag looks around.
        const FVector Fwd = Body.GetRotation().GetForwardVector();
        const FVector Flat = FVector(Fwd.X, Fwd.Y, 0.).GetSafeNormal();
        if (!bChaseInit) { ChaseFlat = Flat; bChaseInit = true; }
        ChaseFlat = (ChaseFlat + (Flat - ChaseFlat) * FMath::Min(1., DeltaSeconds * 4.5)).GetSafeNormal();
        const FVector Back = FRotator(0., GarageYaw, 0.).RotateVector(-ChaseFlat);
        const FVector Focus = Body.GetLocation() + FVector(0., 0., bFormulaRace ? 55. : 85.);
        const double Pitch = FMath::DegreesToRadians(GaragePitch);
        CamLoc = Focus + Back * (GarageDist * FMath::Cos(Pitch)) + FVector(0., 0., GarageDist * FMath::Sin(Pitch));
        CamRot = (Focus + ChaseFlat * 250. - CamLoc).Rotation();
        CamFocal = 32.f;
        return;
    }
    // The body's local frame (+X forward, +Y right, +Z up); yaw 0 looks at the nose.
    const FVector Target(bFormulaRace ? 10. : 0., 0., bGarageQaFocus ? GarageQaFocus : (bFormulaRace ? 48. : 62.));
    const double Yaw = FMath::DegreesToRadians(GarageYaw), Pitch = FMath::DegreesToRadians(GaragePitch);
    const FVector Eye = Target + GarageDist*FVector(FMath::Cos(Pitch)*FMath::Cos(Yaw), FMath::Cos(Pitch)*FMath::Sin(Yaw), FMath::Sin(Pitch));
    CamLoc = Body.TransformPositionNoScale(Eye);
    CamRot = (Body.TransformPositionNoScale(Target) - CamLoc).Rotation();
    CamFocal = bGarageQaFocal ? static_cast<float>(GarageQaFocal) : 35.f;
}

void ARaceSpectatorGameMode::RemoveStartMenu()
{
	if (StartMenu && GetWorld() && GetWorld()->GetGameViewport())
	{
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(StartMenu.ToSharedRef());
	}
	StartMenu.Reset();
}

bool ARaceSpectatorGameMode::QueueBroadcastIntro(uint32 Laps)
{
	// Normal menu starts get the card. Existing unattended menu regressions stay
	// fast and unchanged unless explicitly probing this presentation.
	const TCHAR* Cmd = FCommandLine::Get();
	if (!bForceBroadcastIntro && (StartMenuTestLaps || FApp::IsUnattended() ||
		FParse::Param(Cmd, TEXT("RenderOffscreen")) || FParse::Param(Cmd, TEXT("NullRHI")))) return false;
	auto* Viewport = GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
	if (!Viewport || !FSlateApplication::IsInitialized()) return false;

	SAssignNew(BroadcastIntro, SRaceBroadcastIntro, Laps, bRaceRain, bFormulaRace, bRoadRace)
		.Visibility(EVisibility::HitTestInvisible);
	Viewport->AddViewportWidgetContent(BroadcastIntro.ToSharedRef(), 30);
	BroadcastIntroPendingLaps = Laps;
	BroadcastIntroQueuedFrame = GFrameCounter;
	TraceBroadcastIntro(TEXT("card"));
	return true;
}

void ARaceSpectatorGameMode::TraceBroadcastIntro(const TCHAR* Stage, int64 Published, int64 Target)
{
	if (BroadcastIntroReportPath.IsEmpty()) return;
	const FRaceSubtitleText IntroSubtitle = RaceAudio.CurrentSubtitle();
	FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s frame=%llu painted=%d published=%lld target=%lld live_s=%.3f subtitle=%d\n"),
		Stage, static_cast<unsigned long long>(GFrameCounter), BroadcastIntro && BroadcastIntro->HasPainted(),
		static_cast<long long>(Published), static_cast<long long>(Target), PlaySeconds,
			!IntroSubtitle.English.IsEmpty() || !IntroSubtitle.Japanese.IsEmpty()),
		*BroadcastIntroReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

void ARaceSpectatorGameMode::RemoveBroadcastIntro()
{
	BroadcastIntroPendingLaps = 0;
	if (BroadcastIntro && GetWorld() && GetWorld()->GetGameViewport())
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(BroadcastIntro.ToSharedRef());
	BroadcastIntro.Reset();
}

void ARaceSpectatorGameMode::ReportStartMenuTest()
{
	const FString Expected = FString::Printf(TEXT("LAP 1 / %u"), StartMenuTestLaps);
    uint32 CompoundCount = 0;
    if (Recording && Recording->NumPublished() > 0)
    {
        const FSimFrame& Frame = Recording->Get(0);
        const uint32 ExpectedTyre = bRoadRace ? 3u : bStartMenuTestRain ? RaceRain::WetTyreId : RaceRain::SlickTyreId;
        for (const SimCarStatus& C : Frame.Status) CompoundCount += (C.compound_id == ExpectedTyre);
    }
    uint32 RoadMask=0;
    int32 Zr1Count=0;
    FString RoadOrder;
    if(bRoadRace)
    {
        for(int32 C=0;C<SimMaxCars;++C)
        {
            const int32 Family=RoadSportRoster::FamilyBySlot(C);
            if(Family>=0 && Family<RoadSportRoster::FamilyCount) RoadMask|=1u<<Family;
            Zr1Count += Family==RoadSportRoster::Zr1;
            if(C>0) RoadOrder+=TEXT(",");
            RoadOrder += FString::FromInt(Family);
        }
    }
    const bool bPass = TotalLaps == StartMenuTestLaps && Hud && !StartMenu && Worker && Recording
        && bFormulaRace == bStartMenuTestFormula && (!bFormulaRace || FormulaGrid.Num() == SimMaxCars)
        && bRoadRace == bStartMenuTestRoad && (!bRoadRace || (RoadGrid.Num() == SimMaxCars && RoadMask==((1u<<RoadSportRoster::FamilyCount)-1)
            && Zr1Count==1 && RoadSportRoster::FamilyBySlot(SimMaxCars-1)==RoadSportRoster::Zr1))
        && HudModel->Header == Expected && Recording->NumPublished() > 0
        && bRaceRain == bStartMenuTestRain && bRaceContactDamage == bStartMenuTestDamage && CompoundCount == SimMaxCars;
	FString Message = FString::Printf(TEXT("menu=%s input=%s requested=%u setup_laps=%u hud=%s weather=%s matching_tyres=%u damage=%s"),
		bPass ? TEXT("pass") : TEXT("fail"), bStartMenuTestMouse ? TEXT("click") : TEXT("key"),
		StartMenuTestLaps, TotalLaps, *HudModel->Header, bRaceRain ? TEXT("wet") : TEXT("dry"), CompoundCount, bRaceContactDamage ? TEXT("on") : TEXT("off"));
    if (bRoadRace) Message += FString::Printf(TEXT(" road=ROAD-SPORT models=%d grid=%d family_order=%s"),RoadSportRoster::FamilyCount,RoadGrid.Num(),*RoadOrder);
    if (bFormulaRace) Message += FString::Printf(TEXT(" formula=AX-26 grid=%d"),FormulaGrid.Num());
    if(bMenuRoundTripFirst)
    {
        if(!bPass || !HudActions->OpenStartMenu)
        {
            Fail(TEXT("First leg of menu round trip did not start correctly"),4);
            return;
        }
        const FString First=StartMenuReportPath+TEXT(".first");
        if(!FFileHelper::SaveStringToFile(Message,*First))
        {
            Fail(TEXT("Could not write first leg of menu round trip"),4);
            return;
        }
        const bool bWasPaused=bPaused;
        HandleEscape();
        if(!StartMenuPrompt || !bPaused)
        {
            Fail(TEXT("Escape did not show and pause the return prompt"),4);
            return;
        }
        FKeyEvent Cancel(EKeys::Escape,FModifierKeysState(),0,false,0,0);
        StartMenuPrompt->OnKeyDown(StartMenuPrompt->GetCachedGeometry(),Cancel);
        if(StartMenuPrompt || bPaused!=bWasPaused || bReturnToStartPending)
        {
            Fail(TEXT("Cancel did not restore playback"),4);
            return;
        }
        HudActions->OpenStartMenu();
        if(!StartMenuPrompt)
        {
            Fail(TEXT("Bottom menu action did not show the prompt"),4);
            return;
        }
        FKeyEvent Confirm(EKeys::Enter,FModifierKeysState(),0,false,0,0);
        StartMenuPrompt->OnKeyDown(StartMenuPrompt->GetCachedGeometry(),Confirm);
        if(!bReturnToStartPending)
        {
            Fail(TEXT("Confirm did not queue a return to the start menu"),4);
            return;
        }
        StartMenuTestLaps=0;
        return;
    }
	const bool bWritten = StartMenuReportPath.IsEmpty() || FFileHelper::SaveStringToFile(Message, *StartMenuReportPath);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Message);
	RaceAudio.Save();
	StartMenuTestLaps = 0;
	Phase = EPhase::Done;
	ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, bPass && bWritten ? 0 : 4);
}

void ARaceSpectatorGameMode::StartRace(uint32 MenuLaps)
{
	if (bCmdSeconds) { RunSeconds = CmdSecondsValue; }
	FParse::Value(FCommandLine::Get(), TEXT("SimAppPreroll="), PrerollSeconds);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppSeed="), Seed);
	if (Seed == 0)
	{
		// Not given: a different race at every launch (wall clock mixed with the cycle counter;
		// the seed only picks the race, the sim itself stays deterministic for a given seed).
		Seed = static_cast<uint64>(FDateTime::UtcNow().GetTicks()) ^ (FPlatformTime::Cycles64() * 0x9E3779B97F4A7C15ull);
		Seed = (Seed & 0x7FFFFFFFFFFFFFFFull) | 1ull;
	}
	const bool bExpandedGrid = GetWorld()->GetMapName().EndsWith(TEXT("L_Expanded"));
    uint32 Preset = DefaultPreset, Mixed = bExpandedGrid ? 3 : 2, FollowGap = 1, Laps = DefaultLaps;
	FParse::Value(FCommandLine::Get(), TEXT("SimAppPreset="), Preset);
	if(!FParse::Value(FCommandLine::Get(), TEXT("SimAppMixed="), Mixed) && Preset!=SIM_PRESET_APP) Mixed=1;
	FParse::Value(FCommandLine::Get(), TEXT("SimAppFollowGap="), FollowGap);
    if (!MenuLaps)
    {
        bRaceRain = FParse::Param(FCommandLine::Get(), TEXT("SimAppLightRain"));
        bRaceContactDamage = FParse::Param(FCommandLine::Get(),TEXT("SimAppContactDamage"));
    }
    if (!MenuLaps)
    {
        bRoadRace=FParse::Param(FCommandLine::Get(),TEXT("SimAppRoad"));
        bFormulaRace=!bRoadRace && FParse::Param(FCommandLine::Get(),TEXT("SimAppFormula"));
        if(const auto& GarageClass=FSimAppOptions::Get().Garage)
        {
            bGarage=true;
            bTestDrive=FParse::Param(FCommandLine::Get(),TEXT("SimAppTestDrive"));
            bRoadRace=GarageClass->Equals(TEXT("road"),ESearchCase::IgnoreCase);
            bFormulaRace=GarageClass->Equals(TEXT("formula"),ESearchCase::IgnoreCase);
            FParse::Value(FCommandLine::Get(),TEXT("SimAppGarageCar="),GarageStartIndex);
        }
    }
    if (bRoadRace)
    {
        Mixed=SIM_APP_FIELD_ROAD;
        Preset=SIM_PRESET_APP;
        FollowGap=1;
    }
    if (bFormulaRace)
    {
        Mixed = 0;
        Preset = SIM_PRESET_APP;
        FollowGap = 1;
    }
    RaceAudio.SetWetness(bRaceRain ? 1.f : 0.f);
    const bool bSupportedRaceConditions = Preset == SIM_PRESET_APP && (bFormulaRace || bRoadRace || Mixed == 2 || Mixed == 3);
    if (bRaceRain && !bSupportedRaceConditions)
    {
        Fail(TEXT("Light rain requires a GT3, Formula AX-26 or Road Sport race"), 3);
        return;
    }
    RaceRain::SetTrailFix(bRaceRain);
    if (bRaceRain) RainStreaks = RaceRain::Configure(this);
    if (MenuLaps) Laps = MenuLaps;
	else FParse::Value(FCommandLine::Get(), TEXT("SimAppLaps="), Laps);
    if ((bRoadRace || bFormulaRace) && Laps != 8) Laps = 5;
	PrerollSeconds = FMath::Max(0.0, PrerollSeconds);
    // The display car needs recorded frames in which its springs carry it.
    if (bGarage && !bTestDrive) PrerollSeconds = FMath::Max(PrerollSeconds, 1.5);
	bNoHud = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoHud"));
	FString ScriptText;
	if (FParse::Value(FCommandLine::Get(), TEXT("SimAppScript="), ScriptText, false))
	{
		ScriptText.ParseIntoArray(Script, TEXT(";"), true);
		bScripted = Script.Num() > 0;
	}
    GaragePhotoCamera = FGaragePhotoCamera{};
    if (const auto& PhotoArgs = FSimAppOptions::Get().GaragePhoto)
    {
        if (!bGarage || !bRoadRace || bTestDrive || !RoadSportRoster::IsFamily(GarageStartIndex) || !bScripted
            || !GaragePhotoCamera.Parse(*PhotoArgs))
        {
            Fail(TEXT("SimAppGaragePhoto requires a valid scripted Road Sport garage capture"), 3);
            return;
        }
        bNoHud = true;
    }

    FString DisplayProbeReport;
    if(bScripted && FParse::Value(FCommandLine::Get(),TEXT("SimAppResolutionReport="),DisplayProbeReport))
        DisplayProbe=FSceneViewExtensions::NewExtension<FRaceDisplayProbe>();
	FParse::Value(FCommandLine::Get(), TEXT("SimAppTimingReport="), TimingReportPath);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppLiveCameraReport="), LiveCameraReportPath);
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppLiveCameraTest")))
	{
		const bool bPass = RaceCameraStabilizer::SelfTest();
		if (!LiveCameraReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *LiveCameraReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	if (!LiveCameraReportPath.IsEmpty()) LiveCameraReportRows.Reserve(262144);
	const bool bReplayProbe = FParse::Param(FCommandLine::Get(), TEXT("SimAppEnableInstantReplay"));
	bInstantReplayEnabled = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoInstantReplay"))
		&& ((!bScripted && RunSeconds <= 0.0) || bReplayProbe);
	bIncidentReplay = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoIncidentReplay"));
	bReplayHold = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoReplayHold"));
	FParse::Value(FCommandLine::Get(), TEXT("SimAppInstantReplayReport="), InstantReplayReportPath);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppFinishReviewReport="), FinishReviewReport);
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppInstantReplayTest")))
	{
		const bool bPass = RunBroadcastReplaySelfTest();
		if (!InstantReplayReportPath.IsEmpty()) FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *InstantReplayReportPath);
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	FParse::Value(FCommandLine::Get(), TEXT("SimAppBroadcastReport="), BroadcastReportPath);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppSightReport="), SightReportPath);
	bRigSight = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoRigSight"));
	bCollectFrameStats = bScripted || RunSeconds > 0.0 || !TimingReportPath.IsEmpty()
		|| bCmdRaceReport;
	if (!TimingReportPath.IsEmpty()) { PlaybackTiming.Reserve(16384); }
	if (bCollectFrameStats)
	{
		FrameMs.Reserve(16384); GameMs.Reserve(16384); RenderMs.Reserve(16384); GpuMs.Reserve(16384);
	}

	// The editor exe lives in the engine directory, so delay-load would not find the DLL that
	// RuntimeDependencies copied next to the module. Load it explicitly by full path.
	const FString DllPath = FPaths::ConvertRelativePathToFull(
		FPaths::Combine(FPaths::ProjectDir(), TEXT("Binaries/Win64/sim_ffi.dll")));
    // Process lifetime: the import table and native thread cleanup can still
    // refer to this module across world travel and after each worker returns.
    static void* ProcessFfiDll=nullptr;
    if(!ProcessFfiDll) ProcessFfiDll=FPlatformProcess::GetDllHandle(*DllPath);
    FfiDllHandle=ProcessFfiDll;
	if (!FfiDllHandle)
	{
		Fail(FString::Printf(TEXT("cannot load %s"), *DllPath), 3);
		return;
	}

	const FString Assets = SimAssetsDir();
	FSimRaceInputs Inputs;
    if(!FSimAppOptions::Get().bNoSurfaceWear)
    {
        Inputs.ReadSurfaces=reinterpret_cast<decltype(Inputs.ReadSurfaces)>(
            FPlatformProcess::GetDllExport(FfiDllHandle,TEXT("sim_race_surfaces")));
        Inputs.ReadBrakeSlip=reinterpret_cast<decltype(Inputs.ReadBrakeSlip)>(
            FPlatformProcess::GetDllExport(FfiDllHandle,TEXT("sim_race_wheel_brake_slip")));
    }
	Inputs.Setup.preset = Preset;
	Inputs.Setup.mixed = Mixed;
	Inputs.Setup.follow_gap_dr = FollowGap;
	Inputs.Setup.follow_gap_geom = FollowGap;
	Inputs.Setup.seed = Seed;
	Inputs.Setup.arm = bRoadRace ? SIM_ARM_NONE : RaceArm;
    Inputs.Setup.total_laps = Laps;
    if (bGarage && bTestDrive)
    {
        BuildGarageSlots();
        DriveSlot = GarageSlots.IsValidIndex(GarageStartIndex) ? GarageSlots[GarageStartIndex] : 0;
        // Keep the garage road test drive at its existing five laps; the others may run without a finish.
        Inputs.Setup.total_laps = bRoadRace ? 5u : SIM_LAPS_UNLIMITED;
        Inputs.bPlayerDrive = true;
        Inputs.PlayerCar = static_cast<uint32>(DriveSlot);
        PrerollSeconds = 0.0; // the start sequence is part of the drive
    }
    if (bRaceRain)
    {
        Inputs.CreateWetRace = reinterpret_cast<decltype(Inputs.CreateWetRace)>(
            FPlatformProcess::GetDllExport(FfiDllHandle, TEXT("sim_race_create_with_weather")));
        if (!Inputs.CreateWetRace)
        {
            Fail(TEXT("This simulator build does not include wet weather"), 3);
            return;
        }
    }
    if (bRaceContactDamage)
    {
        if (!bSupportedRaceConditions)
        {
            Fail(TEXT("Optional contact damage requires a GT3, Formula AX-26 or Road Sport race"), 3);
            return;
        }
        Inputs.EnableContactDamage = reinterpret_cast<decltype(Inputs.EnableContactDamage)>(
            FPlatformProcess::GetDllExport(FfiDllHandle, TEXT("sim_race_enable_contact_consequence")));
    }
    if (bRaceContactDamage && !Inputs.EnableContactDamage)
    {
        Fail(TEXT("This simulator build does not include optional contact damage"),3);
        return;
    }
    Inputs.bStopAtFieldFinish = (RunSeconds <= 0.0 && !bScripted) ||
		FParse::Param(FCommandLine::Get(), TEXT("SimAppStopAtFinish"));
	if (Laps < 1 || Laps > MaxLaps)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP setup laps=%u out of range, clamped to [1, %u]"), Laps, MaxLaps);
		Laps = FMath::Clamp<uint32>(Laps, 1, MaxLaps);
		Inputs.Setup.total_laps = Laps;
	}
	TotalLaps = Laps;
    if (bCmdVenueWalls &&
        !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.venue.json"), Inputs.VenueJson))
    {
        Fail(TEXT("Cannot read venue wall data"), 2);
        return;
    }
	if (!LoadUtf8(Assets / TEXT("tracks/aoyama_ring.track.json"), Inputs.TrackJson)
		|| !LoadUtf8(Assets / (bRoadRace ? TEXT("vehicles/road_supra.spec.json") :
            bFormulaRace ? TEXT("vehicles/formula_x.spec.json") : TEXT("vehicles/gt_proto_a.spec.json")), Inputs.SpecJson)
		|| !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.pit.json"), Inputs.PitJson))
	{
		Fail(FString::Printf(TEXT("cannot read assets under %s"), *Assets), 3);
		return;
	}

	FWheelPlayback& WheelPlayback = WheelPlaybackByGameMode.FindOrAdd(this);
	{
		TSharedPtr<FJsonObject> Spec;
		const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(UTF8_TO_TCHAR(Inputs.SpecJson.c_str()));
		const TSharedPtr<FJsonObject>* Mass = nullptr;
		if (FJsonSerializer::Deserialize(Reader, Spec) && Spec.IsValid() && Spec->TryGetObjectField(TEXT("mass"), Mass))
		{
			(*Mass)->TryGetNumberField(TEXT("cg_height"), CgHeightM);
			const TSharedPtr<FJsonObject>* Dimensions = nullptr;
			double WheelbaseM = 0.0;
			double FrontDistribution = 0.5;
			if (Spec->TryGetObjectField(TEXT("dimensions"), Dimensions)
				&& (*Dimensions)->TryGetNumberField(TEXT("wheelbase"), WheelbaseM)
				&& (*Mass)->TryGetNumberField(TEXT("distribution_front"), FrontDistribution))
			{
				// Sim hubs are measured from the CG. The meshes put the axles at +/- half the wheelbase.
				WheelPlayback.HubOffsetCm = (FrontDistribution - 0.5) * WheelbaseM * 100.0;
			}
		}
	}

	FindCarActors();
    // The cooked level contains one GT3 group per grid slot. Suppress all of
    // those meshes before painting and binding any articulated Formula parts.
    if (bFormulaRace || bRoadRace)
    {
        for (auto& Group : CarActors)
        {
            for (auto& Weak : Group) if (auto* Old=Weak.Get()) Old->SetActorHiddenInGame(true);
            Group.Reset();
        }
    }
	for (const auto& Group : CarActors)
	{
		BindWheelParts(Group, WheelPlayback);
	}
	ApplyLiveries();
	if (bFormulaRace)
    {
        if (!FormulaGrid.Bind(GetWorld(), HudModel->CarColors))
        {
            Fail(TEXT("Could not assemble Formula grid"),3);
            return;
        }
    }
    else if (bRoadRace)
    {
        uint32 RoadFamiliesInField=0;
        for(int32 Slot=0;Slot<SimMaxCars;++Slot)
        {
            const int32 Family=RoadSportRoster::FamilyBySlot(Slot);
            if(!RoadSportRoster::IsFamily(Family))
            { Fail(TEXT("Road Sport grid contains an unknown vehicle family"),3); return; }
            RoadFamiliesInField|=1u<<Family;
        }
        if(RoadFamiliesInField!=((1u<<RoadSportRoster::FamilyCount)-1))
        { Fail(TEXT("Road Sport roster does not match the installed simulation"),3); return; }
        if (!RoadGrid.Bind(GetWorld(),HudModel->CarColors,bRaceRain))
        {
            Fail(TEXT("Could not assemble the Road Sport grid"),3);
            return;
        }
    }
    else GT3Effects.Bind(GetWorld(),CarActors,&Track);
    if ((bFormulaRace || bRoadRace) && CourseLook::ClassTyreMarks())
    {
        // Wide slicks at the back of a Formula car; narrower treaded tyres, and no marbles, on road cars.
        FTyreMarkStyle Marks;
        if (bFormulaRace) { Marks.FrontM=.29f; Marks.RearM=.38f; }
        else { Marks.FrontM=.24f; Marks.RearM=.28f; Marks.bMarbles=false; }
        ClassMarks.Bind(GetWorld(),{},&Track,Marks);
    }
    {
        const ECourseCar Kind=bFormulaRace ? ECourseCar::Formula : bRoadRace ? ECourseCar::Road : ECourseCar::GT3;
        CourseSmoke.Bind(GetWorld(),Kind,bCmdVenueWalls,bRaceRain,VenueMotion::WindDirection(Seed));
        ImpactFx.SetClass(Kind);
    }
    if (!bRaceRain && (!CourseSmoke.IsBound() || !CourseLook::LockSmoke())) BrakeLockSmoke.Bind(this);
	if (!CourseSmoke.IsBound() || !CourseLook::Dust()) { RaceDust.Bind(GetWorld(), bCmdVenueWalls); }
	YellowFlags.Bind(GetWorld(),Track);
	{
		TArray<FRaceImpactFx::FWheelDisc> Hot;
		TArray<FGT3Effects::FPipe> Pipes;
		if (bFormulaRace) { HotParts::Formula(FormulaGrid, Hot, Pipes); }
		else if (bRoadRace) { HotParts::Road(RoadGrid, Hot, Pipes); }
		ImpactFx.Bind(this, CarActors, Hot);
		if (!Pipes.IsEmpty() && CourseLook::ClassExhaust()) { GT3Effects.BindPipes(Pipes); }
	}
	LensDrops.Bind(this, bRaceRain);
    if (!bFormulaRace && !bRoadRace) GT3Cockpit.Bind(GetWorld(),CarActors,Track);
    if (bRaceRain) WetVisuals.Bind(this,CarActors,!bFormulaRace && !bRoadRace,bRoadRace?&RoadGrid:nullptr);
    if(Mixed==2 || Mixed==3 || bRoadRace)
    {
        static constexpr const TCHAR* Files[]={TEXT("crest"),TEXT("flare"),TEXT("ridge"),TEXT("mesa"),TEXT("ion")};
        static_assert(RoadSportRoster::FamilyCount<=UE_ARRAY_COUNT(WheelPlayback.Style));
        const int32 ProfileCount=bRoadRace ? RoadSportRoster::FamilyCount : Mixed==3 ? 5 : 3;
        for(int32 S=0;S<ProfileCount;++S)
        {
            FString Json;
            TSharedPtr<FJsonObject> Model;
            const TSharedPtr<FJsonObject>* D=nullptr;
            const TSharedPtr<FJsonObject>* M=nullptr;
            const TSharedPtr<FJsonObject>* E=nullptr;
            auto& P=WheelPlayback.Style[S];
            if(!FFileHelper::LoadFileToString(Json,*(Assets/(bRoadRace ? FString::Printf(TEXT("vehicles/%s.spec.json"),RoadSportRoster::SpecNames[S]) :
                    FString::Printf(TEXT("vehicles/gt3_%s.spec.json"),Files[S])))) ||
                !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Model) || !Model.IsValid() ||
                !Model->TryGetObjectField(TEXT("dimensions"),D) || !Model->TryGetObjectField(TEXT("mass"),M) ||
                !Model->TryGetObjectField(TEXT("engine"),E) ||
                !(*D)->TryGetNumberField(TEXT("wheelbase"),P.Wheelbase) || P.Wheelbase<2.4 || P.Wheelbase>3.0 ||
                !(*M)->TryGetNumberField(TEXT("cg_height"),P.CgHeight) ||
                !(*M)->TryGetNumberField(TEXT("distribution_front"),P.Distribution) ||
                !(*E)->TryGetNumberField(TEXT("limiter_rpm"),P.Limiter))
            { Fail(TEXT("Missing or invalid vehicle body / physics profile"),3); return; }
        }
        for(int32 C=0;C<SimMaxCars;++C)
        {
            const int32 S=bRoadRace ? RoadSportRoster::FamilyBySlot(C) : GT3Cockpit.BodyStyle(C);
            static constexpr int32 Expanded[]={0,1,2,3,4,2};
            if(!bRoadRace && (S!=(Mixed==3 ? Expanded[C%6] : C%3) || !CarActors.IsValidIndex(C)))
            { Fail(TEXT("Cooked GT3 body order does not match simulation field"),3); return; }
            WheelPlayback.CarStyle[C]=S;
            const auto& P=WheelPlayback.Style[S];
            if(bRoadRace) continue;
            GT3Cockpit.SetTachLimit(C,P.Limiter);
            for(const auto& Weak:CarActors[C])
                if(AActor* Part=Weak.Get(); Part && !WheelPlayback.Parts.Contains(Weak))
                {
                    FVector Scale=Part->GetActorScale3D();
                    Scale.X*=P.Wheelbase/2.75;
                    Part->SetActorScale3D(Scale);
                }
        }
        WheelPlayback.bModelledGT3=!bRoadRace;
    }
	{
		// SimCar actors only display frames recorded by the solver. Moving their
		// decorative meshes through Unreal's collision and overlap path duplicates
		// work and can block the game thread on physics. Bind once and retain the
		// original wheel pivot, so no map lookup is needed while playing.
		for (int32 C = 0; C < CarActors.Num(); ++C)
		{
			auto& RenderParts = WheelPlayback.RenderParts[C];
			RenderParts.Reserve(CarActors[C].Num());
			for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
			{
				FRenderPartBinding& Binding = RenderParts.AddDefaulted_GetRef();
				Binding.Actor = Weak;
				if (const auto* Wheel = WheelPlayback.Parts.Find(Weak)) { Binding.Wheel = *Wheel; }
				auto* Actor = Cast<AStaticMeshActor>(Weak.Get());
				auto* Visual = Actor ? Actor->GetStaticMeshComponent() : nullptr;
				if (Visual && Actor->GetRootComponent() == Visual && !Visual->GetAttachParent()
					&& Visual->GetMobility() == EComponentMobility::Movable && !Visual->IsSimulatingPhysics())
				{
					Binding.Visual = Visual;
					Visual->SetGenerateOverlapEvents(false);
					Visual->SetCanEverAffectNavigation(false);
					Visual->SetCollisionEnabled(ECollisionEnabled::NoCollision);
				}
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wheel parts=%d hub_offset_cm=%.2f"),
		WheelPlayback.Parts.Num(), WheelPlayback.HubOffsetCm);
	FlagFrame.Init(-1, SimMaxCars);
	FlagLaps.Init(0, SimMaxCars);
	LapsAtFinish.Init(0, SimMaxCars);
	// Lap/sector scan state (rebuilt from the recording by ScanLaps).
	LapScanFrame = 0;
	for (int32 C = 0; C < SimMaxCars; ++C)
	{
		LapHist[C].Empty();
		SectorEvents[C].Empty();
		PrevLastLap[C] = 0.f;
		bPrevLapInit[C] = false;
		SecU[C] = SecPrevRaw[C] = SecNextBoundU[C] = 0.0;
		SecNextIdx[C] = SecCur[C] = 0;
		SecBoundFrame[C] = -1;
		SecInit[C] = false;
		SecHonest[C] = false;
	}
	LapSectorBounds.Reset();
	LapSectorSfIdx = INDEX_NONE;
	LapSectorCount = 0;
	bFreeCam = false;
	bPipEnabled = FParse::Param(FCommandLine::Get(), TEXT("SimAppPip"));
	PipLastFrame = -1;
	PipLastCar = INDEX_NONE;
	HeliPhase = 0.0;
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Camera = *It;
		break;
	}
	bUseDirector = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoDirector"));
	{
		Director = MakeUnique<FRaceDirectorV1>();
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_version=v1"));
	}
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppDirectorTest")))
	{
		int32 Failed = 0;
		FString Result;
		for (const TPair<FString, bool>& T : RunDirectorSelfTest())
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test name=%s pass=%d"), *T.Key, T.Value ? 1 : 0);
			Failed += T.Value ? 0 : 1;
			if (!BroadcastReportPath.IsEmpty()) Result += FString::Printf(TEXT("%s=%d\n"), *T.Key, int32(T.Value));
		}
		if (!BroadcastReportPath.IsEmpty()) FFileHelper::SaveStringToFile(Result, *BroadcastReportPath);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test failed=%d"), Failed);
		FPlatformMisc::RequestExitWithStatus(false, Failed == 0 ? 0 : 4);
		return;
	}
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueSightTest")))
    {
        const bool bPassed = FVenueScene::RunSightTest();
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP scenery sight test pass=%d"), bPassed ? 1 : 0);
        FPlatformMisc::RequestExitWithStatus(false, bPassed ? 0 : 4);
        return;
    }
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppFacilityTest")))
    {
        FPlatformMisc::RequestExitWithStatus(false, FVenueFacilities::RunSelfTest() ? 0 : 4);
        return;
    }
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppRoadDetailTest")))
    {
        FPlatformMisc::RequestExitWithStatus(false, RunVenueRoadDetailTest() ? 0 : 4);
        return;
    }
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppFieldFinishTest")))
	{
		FString Report;
		const bool bPass=FFieldFinish::SelfTest();
		if (!(Report = CmdRaceReportPath).IsEmpty())
		{
			FFileHelper::SaveStringToFile(bPass ? TEXT("pass") : TEXT("fail"), *Report);
		}
		FPlatformMisc::RequestExitWithStatus(false, bPass ? 0 : 4);
		return;
	}
	OffRun.Init(0, SimMaxCars);
	LastIncident.Init(INDEX_NONE, SimMaxCars);
	IncidentOpen.Init(false, SimMaxCars);
	IncidentNoted.Init(0, SimMaxCars);
	IncidentNotes.Reset();
	ReplayIncidents.Reset();
	ReplayNoteAt = 0;
	ContactNoted.Reset();
	YellowNoted = 0;
	LastRunState.Init(SIM_RUN_RUNNING, SimMaxCars);
	SlowRun.Init(0, SimMaxCars);
	RefLastBin.Init(INDEX_NONE, SimMaxCars);
	AirByCar.Init(0.0, SimMaxCars);
	if (bUseDirector && !SetupTrackAndRigs())
	{
		return; // Fail() already called
	}
	if (bUseDirector) { HeatShimmer.Bind(GetWorld(), Track, bRaceRain); }

    TArray<int32> SoundStyles;
    for(int32 C=0;C<SimMaxCars;++C)
        SoundStyles.Add(bRoadRace ? RoadSportRoster::FamilyBySlot(C) : bFormulaRace ? (C/2)%5 : GT3Cockpit.BodyStyle(C));
    // This race's drivers are drawn from the common-name pool by the race seed (display only;
    // the sim never sees them). Set before the audio cast (surname callouts) and the HUD draw.
    // In a series they are drawn once for all its races.
    RaceRoster::SetSeed(BeginSeriesRace(MenuLaps!=0));
    RaceAudio.Init(this,Track,Assets,SoundStyles,Seed,bFormulaRace,bRoadRace);
    PitComparison.Reset();
    PitCompareView={};
    LastPitCompareKey=LastPitSpokenKey=-1;
    FParse::Value(FCommandLine::Get(),TEXT("SimAppPitCompareReport="),PitCompareReport);

	// A whole race must fit: about 70-85 s a lap here, so 120 s a lap plus 5 minutes for the field
	// to finish. Chunks are allocated as they fill, so a large capacity costs nothing until used.
	const double RaceSeconds = FMath::Max(MaxRaceSeconds, 120.0 * (TotalLaps + GridLineCrossings) + 300.0);
	const double RecordSeconds = RunSeconds > 0.0 ? RunSeconds + PrerollSeconds + 5.0 : RaceSeconds;
	Recording = MakeUnique<FSimRecording>(static_cast<int64>(RecordSeconds * SimFrameHz) + 1);
	Worker = MakeUnique<FSimWorker>(MoveTemp(Inputs), *Recording);
	if (!Worker->Start())
	{
		Fail(TEXT("cannot start the sim worker thread"), 3);
		return;
	}
    // Shipping discards the ordinary UE log. Keep only the latest normal race's
    // local replay key so a problem report can reconstruct the same random grid.
    // Test and scripted playback launches never replace the user's last run.
    if (!bScripted && !StartMenuTestLaps)
    {
        const FString SaveDir = FPaths::ProjectSavedDir();
        IFileManager& Files = IFileManager::Get();
        Files.MakeDirectory(*SaveDir, true);
        const FString Record = FPaths::Combine(SaveDir, TEXT("LastRaceSetup.txt"));
        const FString Draft = FString::Printf(TEXT("%s.%u.tmp"), *Record, FPlatformProcess::GetCurrentProcessId());
        FString Reproduction = FString::Printf(
            TEXT("seed=%llu\nlaps=%u\npreset=%u\nmixed=%u\nfollow_gap=%u\narm=%u\nvenue_walls=%u\n"),
            Seed, Laps, Preset, Mixed, FollowGap, bRoadRace ? SIM_ARM_NONE : RaceArm,
            bCmdVenueWalls ? 1u : 0u);
        if (bFormulaRace) Reproduction += TEXT("formula=AX-26\n");
        if (bRoadRace) Reproduction += TEXT("road=ROAD-SPORT\n");
        if (FFileHelper::SaveStringToFile(Reproduction, *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
        {
            if (!Files.Move(*Record, *Draft, true, true)) Files.Delete(*Draft, false, false, true);
        }
    }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset=%u mixed=%u follow_gap=%u laps=%u seed=%llu arm=%u run_s=%.1f preroll_s=%.1f max_frames=%lld frame_bytes=%d cg_height_m=%.3f car_actor_groups=%d camera=%s"),
		Preset, Mixed, FollowGap, Laps, Seed, bRoadRace ? SIM_ARM_NONE : RaceArm, RunSeconds, PrerollSeconds, Recording->MaxFrames(), static_cast<int32>(sizeof(FSimFrame)),
		CgHeightM, NumCarGroups, Camera ? *Camera->GetName() : TEXT("none"));
}

void ARaceSpectatorGameMode::FindCarActors()
{
	CarActors.SetNum(SimMaxCars);
	CarTransforms.SetNum(SimMaxCars);
	for (TActorIterator<AActor> It(GetWorld()); It; ++It)
	{
		for (const FName& Tag : It->Tags)
		{
			const FString S = Tag.ToString();
			if (S.StartsWith(TEXT("SimCar_")))
			{
				const int32 Idx = FCString::Atoi(*S.Mid(7));
				if (Idx >= 0 && Idx < SimMaxCars)
				{
					CarActors[Idx].Add(*It);
				}
				break;
			}
		}
	}
	NumCarGroups = 0;
	for (const auto& G : CarActors) { NumCarGroups += G.Num() > 0 ? 1 : 0; }
}

namespace
{
	// Per-car liveries now live in RaceRoster.h (shared with the helmets and the tower).
	using RaceRoster::FLivery;
	using RaceRoster::Liveries;
	constexpr TCHAR LiveryParam[] = TEXT("BaseColorFactor"); // glTF-imported material instances

	void CopyPaintScalar(UMaterialInterface& Base, UMaterialInstanceDynamic& MID, FName Name, float Default)
	{
		Base.GetScalarParameterValue(FMaterialParameterInfo(Name), Default);
		MID.SetScalarParameterValue(Name, Default);
	}
}

void ARaceSpectatorGameMode::ApplyLiveries()
{
	if (bRaceRain)
	{
		// Beaded water on the exterior of every canopy. The material reads RainWet; a dry race
		// keeps the shared asset untouched. Cockpit glass drops and wipers are a separate layer.
		int32 Wetted = 0;
		for (const TArray<TWeakObjectPtr<AActor>>& Parts : CarActors)
		{
			for (const TWeakObjectPtr<AActor>& Weak : Parts)
			{
				const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
				UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
				const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
				if (!Mesh || Mesh->GetFName() != TEXT("glass"))
				{
					continue;
				}
				const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
				for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
				{
					UMaterialInterface* Glass = Slots[Slot].MaterialSlotName == TEXT("M_Glass") ? Comp->GetMaterial(Slot) : nullptr;
					if (!Glass)
					{
						continue;
					}
					UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(Glass, Comp);
					Mid->SetScalarParameterValue(TEXT("RainWet"), 1.f);
					Comp->SetMaterial(Slot, Mid);
					++Wetted;
				}
			}
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wet glass slots=%d"), Wetted);
	}
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppNoLivery")))
	{
		return;
	}
	HudModel->CarColors.Init(FLinearColor::Transparent, SimMaxCars);
	UMaterialInterface* NumberPaint = nullptr;
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumberV2.M_RaceNumberV2"), nullptr, LOAD_NoWarn);
	}
	if (!NumberPaint)
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumber.M_RaceNumber"), nullptr, LOAD_NoWarn);
	}
	UE_LOG(LogTemp, Display, TEXT("[Livery] registration panel material: %s"), *GetNameSafe(NumberPaint));
	int32 Painted = 0;
	int32 Numbered = 0;
	for (int32 Car = 0; Car < CarActors.Num(); ++Car)
	{
		const FLivery& L = Liveries[Car % UE_ARRAY_COUNT(Liveries)];
		const FLinearColor Body = FLinearColor::FromSRGBColor(L.Body);
		const FLinearColor Accent = FLinearColor::FromSRGBColor(L.Accent);
		HudModel->CarColors[Car] = Body;
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[Car])
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
			const bool bNumberBody = NumberPaint && Mesh->GetFName() == TEXT("body")
				&& Slots.ContainsByPredicate([](const FStaticMaterial& Slot)
				{
					return Slot.MaterialSlotName == TEXT("M_GridAccent");
				});
			for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
			{
				const FName Name = Slots[Slot].MaterialSlotName;
				const bool bBody = Name == TEXT("M_Body");
				if (!bBody && Name != TEXT("M_GridAccent"))
				{
					continue;
				}
				UMaterialInterface* Base = Comp->GetMaterial(Slot);
				if (!Base)
				{
					continue;
				}
				UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(bNumberBody ? NumberPaint : Base, Comp);
				Mid->SetVectorParameterValue(LiveryParam, bBody ? Body : Accent);
				// Suppress the grazing-angle Fresnel term on paint too: the
				// long-lens trackside camera blew out to white at distance
				// (docs/vehicle-visual-upgrade.md 3.1). No-op if the parent
				// glTF material has no SpecularFactor parameter.
				Mid->SetScalarParameterValue(TEXT("SpecularFactor"), 0.05f);
				if (bNumberBody)
				{
					CopyPaintScalar(*Base, *Mid, TEXT("MetallicFactor"), bBody ? 0.30f : 0.0f);
					CopyPaintScalar(*Base, *Mid, TEXT("RoughnessFactor"), bBody ? 0.29f : 0.31f);
					CopyPaintScalar(*Base, *Mid, TEXT("ClearCoatFactor"), bBody ? 0.45f : 0.40f);
					// Keep the paint glossy without reflecting road edges as stepped white stripes.
                    Mid->SetScalarParameterValue(TEXT("ClearCoatRoughnessFactor"), 0.18f);
					Mid->SetScalarParameterValue(TEXT("LiveryNumber"), Car + 1);
					Mid->SetVectorParameterValue(TEXT("LiveryTrim"), Accent);
					Mid->SetScalarParameterValue(TEXT("RainWet"), bRaceRain ? 1.f : 0.f);
					Numbered += bBody ? 1 : 0;
				}
				Comp->SetMaterial(Slot, Mid);
				++Painted;
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP liveries slots=%d numbered=%d"), Painted, Numbered);
}

void ARaceSpectatorGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
    if (bGarage && !GaragePhotoCamera.bEnabled)
    {
        if (!LoadingOverlay.IsValid() && LoadingShownFrames == 0 && !GarageOverlay.IsValid()) { ShowLoading(bTestDrive ? TEXT("Test drive") : TEXT("Garage")); LoadingHoldFrames = 3; }
        if (LoadingOverlay.IsValid() && GarageOverlay.IsValid() && GarageReloadOptions.IsEmpty()
            && Recording && Recording->NumPublished() > 0 && ++LoadingShownFrames > 20)
        {
            HideLoading();
            LoadingShownFrames = -1; // done: never show again in this world
        }
    }
    if(!GarageReloadOptions.IsEmpty())
    {
        // Draw the loading card first: the level load below blocks, and the last drawn frame stays up.
        if (!LoadingOverlay.IsValid())
        {
            ShowLoading(bTestDrive || GarageReloadOptions.Contains(TEXT("TestDrive=1")) ? TEXT("Test drive") : TEXT("Garage"));
            LoadingHoldFrames = 3;
            return;
        }
        if (LoadingHoldFrames > 0) { --LoadingHoldFrames; return; }
        const FString Options=MoveTemp(GarageReloadOptions);
        GarageReloadOptions.Reset();
        const FString Map=UGameplayStatics::GetCurrentLevelName(this,true);
        if(!Map.IsEmpty())
        {
            RaceAudio.SaveSettings();
            UGameplayStatics::OpenLevel(this,FName(*Map),true,Options);
        }
        return;
    }
    if(bReturnToStartPending)
    {
        bReturnToStartPending=false;
        const FString Map=UGameplayStatics::GetCurrentLevelName(this,true);
        if(Map.IsEmpty())
        {
            CloseStartMenuPrompt(true);
            return;
        }
        RaceAudio.SaveSettings();
        // Non-seamless travel gives the next race a new world, worker, replay and widget tree.
        // EndPlay releases the current recording, render actors and input before the new menu.
        UGameplayStatics::OpenLevel(this,FName(*Map),true,TEXT("SpectatorMenuReturned=1"));
        return;
    }
	RefreshDisplayRenderScale();
	if (bWaitingForRaceChoice)
	{
		TickStartMenu();
		return;
	}
	if (BroadcastIntroPendingLaps)
	{
		// Give Slate a render opportunity before synchronous map preparation. A
		// minimized or unattached window must not wait indefinitely for a paint.
		if (!BroadcastIntro->HasPainted() && GFrameCounter <= BroadcastIntroQueuedFrame) return;
		const uint32 Laps = BroadcastIntroPendingLaps;
		BroadcastIntroPendingLaps = 0;
		TraceBroadcastIntro(TEXT("setup"));
		StartRace(Laps);
		if (BroadcastIntro && Worker) TraceBroadcastIntro(TEXT("worker"));
	}
	if (Phase == EPhase::Done || !Worker)
	{
		return;
	}
	if (Worker->HasFailed())
	{
		Fail(FString::Printf(TEXT("worker: %s"), *Worker->GetError()), 3);
		return;
	}

	if (!bViewTargetSet && Camera)
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			PC->SetViewTarget(bUseDirector && AppCam ? AppCam.Get() : Camera.Get());
			CameraRot = CameraHomeRot = Camera->GetActorRotation();
			if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
			{
				CameraHomeFocal = Cine->CurrentFocalLength;
				Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
			}
			bViewTargetSet = true;
		}
	}
	if (!Hud && !bNoHud && !BroadcastIntro)
	{
		CreateHud();
		BindKeys();
	}
	if (Hud) TickControlsAutoHide();

    if(bCockpitMouseCaptured && !bCmdRenderOffscreen &&
        FPlatformTime::Seconds()-CaptureStartedAt>.25)
    {
        const auto* VP=GetWorld()->GetGameViewport();
        if(!VP || !VP->Viewport || !VP->Viewport->HasMouseCapture() ||
            !FSlateApplication::Get().IsActive())
            SetCockpitMouseCapture(false);
    }

	if (StartMenuTestLaps && StartMenuHudCaptureAt > 0. && FPlatformTime::Seconds() - StartMenuHudCaptureAt > .5)
	{
		ReportStartMenuTest();
		return;
	}

	const int64 Published = Recording->NumPublished();
	if (Phase == EPhase::Preroll)
	{
		const int64 Needed = static_cast<int64>(PrerollSeconds * SimFrameHz) + 1;
		const int64 Target = FMath::Min(Needed, Recording->MaxFrames());
		if (BroadcastIntro)
		{
			// Loading only prepares the card. The first Playing tick owns the grid call.
			BroadcastIntro->SetPrerollProgress(Published, Target);
			if (Published > 0)
			{
				const auto& Grid = Recording->Get(0);
				if (!bGridPreviewShown && Grid.ClassCount >= 5)
				{
					FString Line = FString::Printf(TEXT("FRONT ROW   #%u / #%u      WATCH   #%u  (P5)"),
						Grid.Classification[0]+1, Grid.Classification[1]+1, Grid.Classification[4]+1);
					if (RaceRoster::Enabled())
					{
						// Grid introduction (immersion idea 6): the first five on the grid by name, team and nation.
						for (int32 P = 0; P < 5; ++P)
							Line += FString::Printf(TEXT("\nP%d   %s"), P + 1, *RaceRoster::Introduce(int32(Grid.Classification[P])));
					}
					BroadcastIntro->SetGridLine(MoveTemp(Line));
					bGridPreviewShown = true;
					TraceBroadcastIntro(TEXT("grid_preview"), Published, Target);
					if (!BroadcastIntroCapturePath.IsEmpty())
						FScreenshotRequest::RequestScreenshot(BroadcastIntroCapturePath, true, false);
				}
			}
		}
		if (Published >= Target || (Worker->IsFinished() && Published > 0))
		{
			Phase = EPhase::Playing;
			PlaySeconds = 0.0;
			PlayWallStart = LastFrameWall = FPlatformTime::Seconds();
			FIntPoint Size(0, 0);
			if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
			{
				Size = GEngine->GameViewport->Viewport->GetSizeXY();
			}
			static const IConsoleVariable* ScreenPct = IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"));
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback start recorded_frames=%lld viewport=%dx%d screen_pct=%.1f"),
				Published, Size.X, Size.Y, ScreenPct ? ScreenPct->GetFloat() : -1.f);
			if (bGarage) GarageBegin();
            if (bGarage && !bTestDrive) PlaySeconds = GarageRestSeconds(Published);
			ApplyPlayback(0.0);
            // The subject transform is first populated by the recorded grid pose.
            if (GaragePhotoCamera.bEnabled) GarageSetStudio(true);
			if (WantsGridShow()) { BeginGridShow(); UpdateGridCamera(); }
			if (BroadcastIntro)
			{
				// Cut from the graphic to the actual stationary grid at frame zero,
				// never to an uninitialized view or to an already-running race.
				if (bUseDirector && Director && AppCam && GridShow >= 0.0) UpdateDirector(0.f);
				if (!Hud && !bNoHud) { CreateHud(); BindKeys(); }
				TraceBroadcastIntro(TEXT("live"), Published, Target);
				RemoveBroadcastIntro();
			}
			if (StartMenuTestLaps)
			{
				if (bFormulaRace && bUseDirector && Director && AppCam) UpdateDirector(0.f);
				UpdateHud();
				if (StartMenuHudCapturePath.IsEmpty()) ReportStartMenuTest();
				else
				{
					FScreenshotRequest::RequestScreenshot(StartMenuHudCapturePath, true, false);
					StartMenuHudCaptureAt = FPlatformTime::Seconds();
				}
			}
		}
		return;
	}

	// Playing: the shown time follows the frame delta and never passes the computed edge (LIVE).
	const double Now = FPlatformTime::Seconds();
	const float WallMs = static_cast<float>((Now - LastFrameWall) * 1000.0);
	LastFrameWall = Now;
	if (bCollectFrameStats)
	{
		FrameMs.Add(WallMs);
		GameMs.Add(FPlatformTime::ToMilliseconds(GGameThreadTime));
		RenderMs.Add(FPlatformTime::ToMilliseconds(GRenderThreadTime));
		GpuMs.Add(FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles(0)));
	}
	FPlaybackTiming* Perf = !TimingReportPath.IsEmpty() && PlaybackTiming.Num() < 180000
		? &PlaybackTiming.AddDefaulted_GetRef() : nullptr;
	if (Perf)
	{
		Perf->Wall = WallMs; Perf->Game = GameMs.Last(); Perf->Render = RenderMs.Last(); Perf->GPU = GpuMs.Last();
	}
	double StageStart = Now;
	const auto Measure = [&StageStart](float& Into)
	{
		const double T = FPlatformTime::Seconds();
		Into = static_cast<float>((T - StageStart) * 1000.0);
		StageStart = T;
	};

	bWaiting = false;
	if (!bPaused)
	{
		PlaySeconds += (GridShow < 0.0 ? AdvanceGridShow(DeltaSeconds) : double(DeltaSeconds)) * Speed;
	}
	const double LiveEdge = LiveEdgeSeconds();
	if (PlaySeconds > LiveEdge)
	{
		PlaySeconds = LiveEdge;
		if (!Worker->IsFinished() && !bPaused)
		{
			++StarvedFrames;
			bWaiting = true;
		}
	}
	if (bTestDrive)
	{
		// Real-time drive: show the newest finished tick one tick late, interpolated, never "buffering".
		PlaySeconds = FMath::Max(0.0, LiveEdge - 1.0 / SimFrameHz);
		bWaiting = false;
		TickDrive(DeltaSeconds);
	}
	RefreshPasses();
	ScanFlags();
	ScanLaps();
	if (bUseDirector)
	{
		ScanIncidents();
	}
	if (Perf)
	{
		Measure(Perf->Scan);
		Perf->RaceT = PlaySeconds; Perf->Frame = static_cast<int32>(ShownFrame());
		Perf->Published = static_cast<int32>(Recording->NumPublished());
		Perf->bWaiting = bWaiting; Perf->bPaused = bPaused;
	}
    PitCompareView = TotalLaps==8 ? PitComparison.Update(*Recording,ShownFrame(),Track.Length)
        : FPitComparison::FView{};
	bLiveCameraCut = false;
	const bool bWasReplay = InstantReplay.OnAir().IsSet();
	if (bInstantReplayEnabled) UpdateInstantReplay(DeltaSeconds);
	const auto& Insert = InstantReplay.OnAir();
	const bool bReplay = Insert.IsSet();
	if (bReplay != bWasReplay)
	{
		MarkReplayCameraCut();
		bLiveCameraCut = true;
		RaceAudio.ReplayCut(PlaySeconds);
		if (!bReplay) bHasAppliedShot = false;
	}
	const double PictureSeconds = bReplay ? Insert->Video : PlaySeconds;
	// What moves by itself (venue, rain, haze) runs through the time before the race on the show's clock.
	const double MotionSeconds = GridShow < 0.0 ? GridShow : PictureSeconds;
	ApplyPlayback(PictureSeconds);
	if (Perf) { Measure(Perf->Parts); }
	const bool bPriorShot = bHasAppliedShot;
	const double PriorShotTime = AppliedShot.StartT;
	const int32 PriorRig = AppliedShot.Cam, PriorCar = AppliedShot.Car;
	const ECamKind PriorKind = AppliedShot.Kind;
	if (bFreeCam)
	{
		DirectorStepped = -1;
		BattlePip.Hide();
		UpdateFreeCamera(DeltaSeconds);
	}
	else if (GridShow < 0.0)
	{
		if (VenueOverview.IsEmpty()) { UpdateGridCamera(); }
	}
	else if (bUseDirector)
	{
		UpdateDirector(DeltaSeconds, bReplay);
		if (bReplay) AimInstantReplay(DeltaSeconds, !bWasReplay);
	}
	else
	{
		UpdateCamera(DeltaSeconds);
	}
	UpdatePipPicture();
	if (!LiveCameraReportPath.IsEmpty() && AppCam && LiveCameraSamples < 54000)
	{
		++LiveCameraSamples;
		const FVector P = AppCam->GetActorLocation();
		const FRotator R = AppCam->GetActorRotation();
		const auto* Lens = AppCam->GetCineCameraComponent();
		LiveCameraReportRows += FString::Printf(
			TEXT("%.6f,%.6f,%.6f,%d,%d,%d,%d,%d,%d,%d,%.4f,%.4f,%.4f,%.6f,%.6f,%.6f,%.5f\n"),
			PlaySeconds, MotionSeconds, DeltaSeconds, int32(bLiveCameraCut), int32(bReplay), int32(bWaiting),
			int32(bPaused), int32(AppliedShot.Kind), AppliedShot.Cam, AppliedShot.Car,
			P.X, P.Y, P.Z, R.Pitch, R.Yaw, R.Roll, Lens ? Lens->CurrentFocalLength : 0.);
	}
	if (Perf)
	{
		Measure(Perf->Director);
		if (bUseDirector && bHasAppliedShot)
		{
			Perf->Camera = static_cast<int32>(AppliedShot.Kind); Perf->Rig = AppliedShot.Cam; Perf->Car = AppliedShot.Car;
			Perf->bCut = !bPriorShot || PriorShotTime != AppliedShot.StartT || PriorRig != AppliedShot.Cam
				|| PriorCar != AppliedShot.Car || PriorKind != AppliedShot.Kind;
		}
	}
    // Every picture effect samples the same frame and camera, including while
    // a broadcast insert runs behind the live HUD clock.
    const int64 PictureFrame = BroadcastPictureFrame(PictureSeconds, SimFrameHz, Recording->NumPublished());
    const auto* PictureView = bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
    if (PictureView && PictureFrame >= 0)
    {
        const FVector Eye = PictureView->GetActorLocation();
        if ((!bFormulaRace && !bRoadRace) || CourseLook::ClassExhaust()) GT3Effects.UpdateHeat(*Recording, PictureFrame, MotionSeconds, CarTransforms, Eye);
        RaceDust.Update(*Recording, PictureFrame, Track, Eye);
        CourseSmoke.Update(*Recording, PictureFrame, Track, Eye);
        HeatShimmer.Update(MotionSeconds, CamFocal, bCockpit || bInspect || bFreeCam
            || (VenueOverview.IsEmpty() && bHasAppliedShot && (AppliedShot.Kind == ECamKind::Onboard || AppliedShot.Kind == ECamKind::Chase)));
        if (bRaceRain)
        {
            const bool bTrackside = !bCockpit && !bInspect && !bFreeCam && GridShow >= 0.0 && VenueOverview.IsEmpty()
                && bUseDirector && bHasAppliedShot && AppliedShot.Kind == ECamKind::Trackside;
            if (const auto* Cine = Cast<ACineCameraActor>(PictureView)) LensDrops.Update(Cine->GetCineCameraComponent(), MotionSeconds, AppliedShot.Cam, bTrackside);
            for (const auto& Weak : WetPavingMaterials())
                if (auto* Paving = Weak.Get()) Paving->SetScalarParameterValue(TEXT("RainTime"), float(FMath::Fmod(MotionSeconds + 600.0, 600.0)));
        }
        if (bRaceRain && RainStreaks.IsValid())
        {
            const int32 Cabin = bCockpit && !bInspect && VenueOverview.IsEmpty() ? LastCabinCameraCar : INDEX_NONE;
            if (!WetVisuals.HasCabinGlass(Cabin) && !WetVisuals.HasAirRain())
                RaceRain::Draw(*RainStreaks.Get(), PictureView->GetActorTransform(), MotionSeconds);
            else
                RainStreaks->Flush();
            WetVisuals.Draw(*Recording, PictureFrame, MotionSeconds, PictureView->GetActorTransform(), Cabin);
        }
        if (!bRaceRain && BrakeLockSmoke.IsBound())
            BrakeLockSmoke.Update(*Recording, PictureFrame, Eye);
        YellowFlags.Update(*Recording, PictureFrame, LeaderFinishFrame, PictureSeconds);
        ImpactFx.Update(*Recording, PictureFrame, Eye);
    }
    UpdateVenueScreens(PictureSeconds);
    if (Perf) { Measure(Perf->Effects); }
    const auto* Ear = PictureView;
    if(Ear && Recording)
    {
        const int32 CabinCar=bCockpit && !bInspect && Director && VenueOverview.IsEmpty() ? Director->Shot().Car : INDEX_NONE;
		// Replay pictures and engine position share one clock; the live HUD uses PlaySeconds.
        const bool bOnAir=!bReplay && IsLiveBroadcastView();
        const bool bShown=bOnAir && bHasAppliedShot;
        RaceAudio.SetBroadcastContext(bShown ? TConstArrayView<FRaceAudioOnAir>(OnAirRing,OnAirRingSize) : TConstArrayView<FRaceAudioOnAir>(),
            bShown ? NewestOnAir : -1,IncidentNotes);
        UpdateSeries();
        RaceAudio.SetReplay(bReplay ? &*Insert : nullptr,PlaySeconds,bFinishReviewClip,InstantReplayBroke);
        RaceAudio.Update(*Recording,PictureSeconds,DeltaSeconds,Speed,!bPaused && !bWaiting,
            Ear->GetActorTransform(),CabinCar,bReplay ? -1 : LeaderFinishFrame,
            bOnAir, TotalLaps, PassCache, bGridPreviewShown && PictureSeconds<.75 && GridShow>=0.0);
        if(GridShow<0.0)
        {
            double Since=0., Left=0.;
            const int32 Shown=GridShownCar(Since,Left);
            RaceAudio.UpdateGridShow(GridShow,GridShowLength(),Recording->Get(0),TotalLaps,Shown,Since,Left);
        }
        // Screen match measurement: while a clip about a car plays, is that car in the picture?
        FRaceAudio::FSpeakingSubject Said;
        if(bOnAir && bHasAppliedShot && GridShow>=0.0 && RaceAudio.HasVoiceReport() && RaceAudio.SpeakingSubject(Said))
        {
            const auto Seen=[this](int32 Car)
            {
                return Car!=INDEX_NONE && (IsOnScreen(Car) || (AppliedShot.Kind==ECamKind::Onboard && AppliedShot.Car==Car));
            };
            RaceAudio.TraceVisibility(PictureFrame,DeltaSeconds,Said,Seen(Said.Car),Seen(Said.Car2),
                AppliedShot.Car,AppliedShot.Car2,int32(AppliedShot.Kind));
        }
    }
	if (Perf) { Measure(Perf->Audio); }
    if (PitCompareView.Stage!=FPitComparison::EStage::Off)
    {
        const auto& V=PitCompareView;
        const auto K=V.Id*4+int64(V.Stage);
        if (!PitCompareReport.IsEmpty() && K!=LastPitCompareKey)
        {
            const FString Line=FString::Printf(TEXT("frame=%lld stage=%d a=%d b=%d before=%+.3f rejoin_m=%+.3f after=%+.3f both_m=%+.3f\n"),
                ShownFrame(),int32(V.Stage),V.A+1,V.B+1,V.Before,V.Rejoin,V.After,V.Both);
            FFileHelper::SaveStringToFile(Line,*PitCompareReport,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
                &IFileManager::Get(),FILEWRITE_Append);
            LastPitCompareKey=K;
        }
        // No calls from an inspection or a skim through clips; the RaceAudio
        // commentary setting and cast still own the cadence and voice.
        if(K!=LastPitSpokenKey && !bReplay && !bPaused && !bWaiting && FMath::Abs(Speed-1.)<.05 &&
            IsLiveBroadcastView() &&
            V.Stage!=FPitComparison::EStage::Entry && AppliedShot.BroadcastFocus!=EBroadcastFocus::SideBySide &&
            // The result may be about the car that stopped later; the audio names only a car in the picture.
            (AppliedShot.Car==V.A || AppliedShot.Car2==V.A ||
                (V.Stage==FPitComparison::EStage::Result && (AppliedShot.Car==V.B || AppliedShot.Car2==V.B))) &&
            RaceAudio.CuePitComparison(V,ShownFrame()))
        { LastPitSpokenKey=K; }
    }
	UpdateHud();
	if (Perf) { Measure(Perf->HUD); }

	if (bScripted)
	{
		RunScript(DeltaSeconds);
	}
	else if (RunSeconds > 0.0 && PlaySeconds >= RunSeconds - 1e-9)
	{
		FinishRun();
	}
}

double ARaceSpectatorGameMode::LiveEdgeSeconds() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	return Published > 0 ? static_cast<double>(Published - 1) / SimFrameHz : 0.0;
}

int64 ARaceSpectatorGameMode::ShownFrame() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (Published == 0)
	{
		return -1;
	}
	// The frame at or just before the shown time (the HUD shows recorded values, not interpolated ones).
	return FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(PlaySeconds * SimFrameHz + 1e-6)), 0, Published - 1);
}

void ARaceSpectatorGameMode::TogglePause()
{
	bPaused = !bPaused;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op %s play_s=%.3f"), bPaused ? TEXT("pause") : TEXT("play"), PlaySeconds);
}

void ARaceSpectatorGameMode::SetSpeed(float NewSpeed)
{
	Speed = FMath::Clamp(NewSpeed, 0.5f, 8.f);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op speed=%.1f play_s=%.3f"), Speed, PlaySeconds);
}

void ARaceSpectatorGameMode::StepSpeed(int32 Dir)
{
	int32 Idx = 1;
	for (int32 I = 0; I < static_cast<int32>(UE_ARRAY_COUNT(Speeds)); ++I)
	{
		if (FMath::IsNearlyEqual(Speeds[I], Speed)) { Idx = I; }
	}
	SetSpeed(Speeds[FMath::Clamp(Idx + Dir, 0, static_cast<int32>(UE_ARRAY_COUNT(Speeds)) - 1)]);
}

void ARaceSpectatorGameMode::SeekSeconds(double Seconds)
{
	if (Phase != EPhase::Playing)
	{
		return;
	}
	// Before the race every jump goes to its start.
	if (GridShow < 0.0) { EndGridShow(); return; }
	PlaySeconds = FMath::Clamp(Seconds, 0.0, LiveEdgeSeconds());
	bJumpedSinceDirector = true;
	if (InstantReplay.OnAir().IsSet()) { MarkReplayCameraCut(); bHasAppliedShot = false; }
	InstantReplay.Step(PlaySeconds, 0., 0., {}, false, false, true);
	bFinishReviewClip = false;
	FinishReviewTime = 0.;
    RaceAudio.Discontinuity();
    bCabinCameraCutPending|=bCockpit;
	ApplyPlayback(PlaySeconds);
	UpdateHud();
}

void ARaceSpectatorGameMode::SkipSeconds(double Delta)
{
	SeekSeconds(PlaySeconds + Delta);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op skip=%+.0f play_s=%.3f"), Delta, PlaySeconds);
}

void ARaceSpectatorGameMode::GoLive()
{
	SeekSeconds(LiveEdgeSeconds());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op live play_s=%.3f"), PlaySeconds);
}

void ARaceSpectatorGameMode::NextPass()
{
	if (Phase != EPhase::Playing || Recording->NumPublished() == 0)
	{
		return;
	}
	RefreshPasses();
	const uint64 Tick0 = Recording->Get(0).SimTick;
	for (const SimPassEvent& P : PassCache)
	{
		const double PassSeconds = static_cast<double>(P.tick - Tick0) / SimFrameHz;
		if (PassSeconds > LiveEdgeSeconds())
		{
			break;
		}
		const int64 SwapFrame = OvertakeFrame(P);
		const double Target = FMath::Max(0.0, static_cast<double>(SwapFrame) / SimFrameHz - PassLeadSeconds);
		// Strictly after the shown time, so pressing again moves on to the following pass.
		// A pass is only listed once the frame of its tick is published, so it is always reachable.
		if (Target > PlaySeconds + 0.5)
		{
			FocusCar = static_cast<int32>(P.car);
			if (Director->IsManual())
			{
				Director->SetManual(FocusCar, Director->Shot().Kind, Target);
			}
			BannerText = P.opponent >= 0
				? FString::Printf(TEXT("PASS   %s  ON  %s"), *RaceRoster::Label(int32(P.car)), *RaceRoster::Label(P.opponent))
				: FString::Printf(TEXT("PASS   %s"), *RaceRoster::Label(int32(P.car)));
			BannerUntilTick = P.tick + 3 * SimFrameHz;
			SeekSeconds(Target);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass tick=%llu car=%u opp=%d swap_frame=%lld play_s=%.3f"), P.tick, P.car, P.opponent, SwapFrame, PlaySeconds);
			return;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass none play_s=%.3f passes=%d"), PlaySeconds, PassCache.Num());
}

int64 ARaceSpectatorGameMode::OvertakeFrame(const SimPassEvent& P) const
{
	// The event is logged when the engagement is resolved, after the cars have swapped places.
	// The overtake on screen is the first frame of the last stretch in which the passing car is
	// ahead of the opponent (by (laps, s), the classification order), looking back up to 60 s.
	const int64 PassFrame = FMath::Clamp<int64>(static_cast<int64>(P.tick - Recording->Get(0).SimTick), 0, Recording->NumPublished() - 1);
	if (P.opponent < 0)
	{
		return PassFrame;
	}
	auto Ahead = [this, &P](int64 I)
	{
		const FSimFrame& F = Recording->Get(I);
		const SimCarStatus* Car = FindStatus(F, P.car);
		const SimCarStatus* Opp = FindStatus(F, static_cast<uint32>(P.opponent));
		return Car && Opp && AtOrPast(*Car, *Opp);
	};
	if (!Ahead(PassFrame))
	{
		return PassFrame;
	}
	const int64 Floor = FMath::Max<int64>(0, PassFrame - 60 * SimFrameHz);
	int64 I = PassFrame;
	while (I > Floor && Ahead(I - 1))
	{
		--I;
	}
	return I;
}

void ARaceSpectatorGameMode::RefreshPasses()
{
	if (Worker)
	{
		TArray<SimPassEvent> New;
		Worker->CopyPasses(PassCache.Num(), New);
		PassCache.Append(New);
		// Director view of each new pass: actual swap and the sim's completion, in race seconds.
		const uint64 Tick0 = Recording->NumPublished() > 0 ? Recording->Get(0).SimTick : 0;
		for (const SimPassEvent& P : New)
		{
			FDirectorPass D;
			D.SwapT = static_cast<double>(OvertakeFrame(P)) / SimFrameHz;
			D.DoneT = static_cast<double>(P.tick - Tick0) / SimFrameHz;
			D.Car = static_cast<int32>(P.car);
			D.Opp = P.opponent;
			DirPasses.Add(D);
			PassSeen.Add(0);
		}
	}
}

void ARaceSpectatorGameMode::ScanFlags()
{
	// Incremental and from the recording only: the result is a fact about the race; the HUD then
	// shows the part of it that has happened by the shown frame, so rewinding shows the same thing.
	const int64 Published = Recording->NumPublished();
	if (TotalLaps == 0)
	{
		ScannedFrames = Published;
		return;
	}
	for (; ScannedFrames < Published; ++ScannedFrames)
	{
		const FSimFrame& F = Recording->Get(ScannedFrames);
		if (LeaderFinishFrame >= 0)
		{
			// After the leader's finish every running car takes the flag at its next line crossing.
			for (uint32 I = 0; I < F.CarCount; ++I)
			{
				const SimCarStatus& S = F.Status[I];
				if (S.car < static_cast<uint32>(SimMaxCars) && FlagFrame[S.car] < 0
					&& S.run_state == SIM_RUN_RUNNING && S.laps > LapsAtFinish[S.car])
				{
					FlagFrame[S.car] = ScannedFrames;
					FlagLaps[S.car] = S.laps;
				}
			}
			continue;
		}
		bool bFinished = false;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			bFinished |= F.Status[I].laps >= TotalLaps + GridLineCrossings;
		}
		if (!bFinished)
		{
			continue;
		}
		LeaderFinishFrame = ScannedFrames;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars)) { continue; }
			LapsAtFinish[S.car] = S.laps;
			if (S.laps >= TotalLaps + GridLineCrossings)
			{
				FlagFrame[S.car] = ScannedFrames;
				FlagLaps[S.car] = S.laps;
			}
		}
	}
}

void ARaceSpectatorGameMode::CreateHud()
{
	if (!GEngine || !GEngine->GameViewport)
	{
		return;
	}
	HudActions->TogglePause = [this]() { TogglePause(); };
	HudActions->SetSpeed = [this](float S) { SetSpeed(S); };
	HudActions->Skip = [this](double D) { SkipSeconds(D); };
	HudActions->SeekFraction = [this](float V) { SeekSeconds(static_cast<double>(V) * LiveEdgeSeconds()); };
	HudActions->GoLive = [this]() { GoLive(); };
	HudActions->NextPass = [this]() { NextPass(); };
	HudActions->SelectCar = [this](int32 Car) { SelectCar(Car); };
	HudActions->ToggleHelp = [this]() { ToggleHelp(); };
	HudActions->ToggleBoard = [this]() { ToggleBoard(); };
	HudActions->ToggleTower = [this]() { ToggleTower(); };
    HudActions->ToggleSettings = [this]() { ToggleSettings(); };
    HudActions->OpenStartMenu = [this]() { OpenStartMenuPrompt(); };
	HudActions->DisplayResolution = [this](FIntPoint Size, bool bUpscaled) { SetDisplayResolution(Size,bUpscaled); };
	HudActions->DisplayWindowMode = [this](EWindowMode::Type Mode) { SetDisplayWindowMode(Mode); };
	SAssignNew(Hud, SRaceHud, HudModel, HudActions).Visibility(EVisibility::Visible);
	GEngine->GameViewport->AddViewportWidgetContent(Hud.ToSharedRef(), 10);
	// Playback bar auto-hide. Scripted verification runs keep the bar (their screenshots predate the
	// feature); -SimAppBarAutoHide / -SimAppNoBarAutoHide force it either way, -SimAppBarIdle= sets the time.
	const TCHAR* Cmd = FCommandLine::Get();
	if (bScripted) bControlsAutoHide = false;
	if (FParse::Param(Cmd, TEXT("SimAppBarAutoHide"))) bControlsAutoHide = true;
	if (FParse::Param(Cmd, TEXT("SimAppNoBarAutoHide"))) bControlsAutoHide = false;
	double IdleOverride = 0.0;
	if (FParse::Value(Cmd, TEXT("SimAppBarIdle="), IdleOverride) && FMath::IsFinite(IdleOverride))
		ControlsIdleSeconds = FMath::Clamp(IdleOverride, 0.5, 600.0);
	FParse::Value(Cmd, TEXT("SimAppBarLog="), ControlsLogPath);
	HudActivity->Touch();
	HudModel->ControlsOpacity = 1.f;
	if (FSlateApplication::IsInitialized() && !HudActivityWatcher.IsValid())
	{
		HudActivityWatcher = MakeShared<FHudActivityWatcher>(HudActivity);
		FSlateApplication::Get().RegisterInputPreProcessor(HudActivityWatcher);
	}
	UpdateHud();
}

void ARaceSpectatorGameMode::KeyScreenshot()
{
	const auto* GS = GEngine ? GEngine->GetGameUserSettings() : nullptr;
	RaceScreenshot::Take(RaceScreenshot::NextPath(), GS ? GS->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits);
}

void ARaceSpectatorGameMode::BindKeys()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC)
	{
		return;
	}
	EnableInput(PC);
	if (!InputComponent)
	{
		return;
	}
	InputComponent->BindKey(EKeys::F12, IE_Pressed, this, &ARaceSpectatorGameMode::KeyScreenshot);
	if (bGarage)
	{
		// Only the viewer's own keys: none of the race, camera or replay controls apply here.
		if (bTestDrive)
		{
			InputComponent->BindKey(EKeys::E, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveUp);
			InputComponent->BindKey(EKeys::Q, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveDown);
			InputComponent->BindKey(EKeys::Gamepad_RightShoulder, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveUp);
			InputComponent->BindKey(EKeys::Gamepad_LeftShoulder, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveDown);
			InputComponent->BindKey(EKeys::M, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveAuto);
			InputComponent->BindKey(EKeys::R, IE_Pressed, this, &ARaceSpectatorGameMode::KeyDriveRestart);
			InputComponent->BindKey(EKeys::I, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageView);
			InputComponent->BindKey(EKeys::Escape, IE_Pressed, this, &ARaceSpectatorGameMode::HandleEscape);
			InputComponent->BindAxisKey(EKeys::MouseX, this, &ARaceSpectatorGameMode::CabinMouseX);
			InputComponent->BindAxisKey(EKeys::MouseY, this, &ARaceSpectatorGameMode::CabinMouseY);
			InputComponent->BindAxisKey(EKeys::MouseWheelAxis, this, &ARaceSpectatorGameMode::FreeMouseWheel);
			return;
		}
		InputComponent->BindKey(EKeys::Enter, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageDrive);
		InputComponent->BindKey(EKeys::Left, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGaragePrev);
		InputComponent->BindKey(EKeys::A, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGaragePrev);
		InputComponent->BindKey(EKeys::Right, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageNext);
		InputComponent->BindKey(EKeys::D, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageNext);
		InputComponent->BindKey(EKeys::C, IE_Pressed, this, &ARaceSpectatorGameMode::GarageCyclePaint);
		InputComponent->BindKey(EKeys::SpaceBar, IE_Pressed, this, &ARaceSpectatorGameMode::GarageToggleAuto);
		InputComponent->BindKey(EKeys::R, IE_Pressed, this, &ARaceSpectatorGameMode::GarageResetView);
		InputComponent->BindKey(EKeys::I, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageView);
		InputComponent->BindKey(EKeys::L, IE_Pressed, this, &ARaceSpectatorGameMode::KeyGarageStudio);
		InputComponent->BindKey(EKeys::F8, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleSettings);
		InputComponent->BindKey(EKeys::Escape, IE_Pressed, this, &ARaceSpectatorGameMode::HandleEscape);
		InputComponent->BindAxisKey(EKeys::MouseX, this, &ARaceSpectatorGameMode::CabinMouseX);
		InputComponent->BindAxisKey(EKeys::MouseY, this, &ARaceSpectatorGameMode::CabinMouseY);
		InputComponent->BindAxisKey(EKeys::MouseWheelAxis, this, &ARaceSpectatorGameMode::FreeMouseWheel);
		return;
	}
	InputComponent->BindKey(EKeys::SpaceBar, IE_Pressed, this, &ARaceSpectatorGameMode::TogglePause);
	InputComponent->BindKey(FInputChord(EKeys::Left, false, false, false, false), IE_Pressed, this, &ARaceSpectatorGameMode::KeyBack10);
	InputComponent->BindKey(FInputChord(EKeys::Left, true, false, false, false), IE_Pressed, this, &ARaceSpectatorGameMode::KeyBack60);
	InputComponent->BindKey(EKeys::Right, IE_Pressed, this, &ARaceSpectatorGameMode::KeyFwd10);
	InputComponent->BindKey(EKeys::Up, IE_Pressed, this, &ARaceSpectatorGameMode::KeyFaster);
	InputComponent->BindKey(EKeys::Down, IE_Pressed, this, &ARaceSpectatorGameMode::KeySlower);
	InputComponent->BindKey(EKeys::Home, IE_Pressed, this, &ARaceSpectatorGameMode::KeyStart);
	InputComponent->BindKey(EKeys::L, IE_Pressed, this, &ARaceSpectatorGameMode::GoLive);
	InputComponent->BindKey(EKeys::N, IE_Pressed, this, &ARaceSpectatorGameMode::NextPass);
    InputComponent->BindKey(EKeys::F8, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleSettings);
    InputComponent->BindKey(EKeys::M, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleRaceAudio);
    InputComponent->BindKey(EKeys::J, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleTeamRadio);
    InputComponent->BindKey(EKeys::K, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleCommentary);
	InputComponent->BindKey(EKeys::Escape, IE_Pressed, this, &ARaceSpectatorGameMode::HandleEscape);
	InputComponent->BindKey(EKeys::C, IE_Pressed, this, &ARaceSpectatorGameMode::KeyCamera);
	InputComponent->BindKey(EKeys::V, IE_Pressed, this, &ARaceSpectatorGameMode::KeyInspect);
	InputComponent->BindKey(EKeys::I, IE_Pressed, this, &ARaceSpectatorGameMode::KeyCockpit);
    InputComponent->BindKey(EKeys::R, IE_Pressed, this, &ARaceSpectatorGameMode::ResetCockpitLook);
    InputComponent->BindKey(EKeys::Tab, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleRaceHud);
    InputComponent->BindAxisKey(EKeys::MouseX, this, &ARaceSpectatorGameMode::CabinMouseX);
    InputComponent->BindAxisKey(EKeys::MouseY, this, &ARaceSpectatorGameMode::CabinMouseY);
    InputComponent->BindAxisKey(EKeys::MouseWheelAxis, this, &ARaceSpectatorGameMode::FreeMouseWheel);
	InputComponent->BindKey(EKeys::A, IE_Pressed, this, &ARaceSpectatorGameMode::KeyAuto);
	InputComponent->BindKey(EKeys::X, IE_Pressed, this, &ARaceSpectatorGameMode::KeyFreeCam);
	InputComponent->BindKey(EKeys::P, IE_Pressed, this, &ARaceSpectatorGameMode::TogglePip);
	InputComponent->BindKey(EKeys::F9, IE_Pressed, this, &ARaceSpectatorGameMode::CycleDisplayResolution);
	InputComponent->BindKey(EKeys::F10, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleDisplayFullscreen);
	InputComponent->BindKey(EKeys::H, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleHelp);
	InputComponent->BindKey(EKeys::B, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleBoard);
	InputComponent->BindKey(EKeys::T, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleTower);
	InputComponent->BindKey(EKeys::Zero, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD0);
	InputComponent->BindKey(EKeys::One, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD1);
	InputComponent->BindKey(EKeys::Two, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD2);
	InputComponent->BindKey(EKeys::Three, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD3);
	InputComponent->BindKey(EKeys::Four, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD4);
	InputComponent->BindKey(EKeys::Five, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD5);
	InputComponent->BindKey(EKeys::Six, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD6);
	InputComponent->BindKey(EKeys::Seven, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD7);
	InputComponent->BindKey(EKeys::Eight, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD8);
	InputComponent->BindKey(EKeys::Nine, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD9);

	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
}

// The running order (or the final result) of a recorded frame: header, rows, gaps. The timing tower and the
// spectators' screens both show this. Returns the number of rows.
int32 ARaceSpectatorGameMode::FillTower(int64 FrameIdx, FHudModel& M) const
{
	const FSimFrame& F = Recording->Get(FrameIdx);
	const SimCarStatus* Leader = F.ClassCount > 0 ? FindStatus(F, F.Classification[0]) : nullptr;
	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	int32 Row = 0;
	if (!bFinal)
	{
		// Running order is the recorded classification, shown as is.
		const uint32 LeaderLap = Leader ? RacingLaps(Leader->laps) + 1 : 1;
		M.Header = TotalLaps > 0
			? FString::Printf(TEXT("LAP %u / %u"), FMath::Min(LeaderLap, TotalLaps), TotalLaps)
			: FString::Printf(TEXT("LAP %u"), LeaderLap);
		for (uint32 I = 0; I < F.ClassCount && Row < FHudModel::MaxRows; ++I)
		{
			const SimCarStatus* S = FindStatus(F, F.Classification[I]);
			if (!S)
			{
				continue;
			}
			FTowerRow& R = M.Rows[Row++];
			const bool bOut = S->run_state != SIM_RUN_RUNNING;
			const SimCarStatus* Ahead = I > 0 ? FindStatus(F, F.Classification[I - 1]) : nullptr;
			R.Pos = FString::Printf(TEXT("%u"), I + 1);
			R.Num = FString::Printf(TEXT("#%u"), S->car + 1);
			R.Gap = !bTimingAvailable || bOut ? FString() : I == 0 ? FString(TEXT("LEADER"))
				: GapText(TimeBehind(FrameIdx, F.Classification[0], *S), Leader ? LapsDown(*Leader, *S) : 0);
			R.Interval = !bTimingAvailable || I == 0 || bOut ? FString()
				: GapText(TimeBehind(FrameIdx, F.Classification[I - 1], *S), Ahead ? LapsDown(*Ahead, *S) : 0);
			R.State = bOut ? FString(TEXT("DNF"))
				: (S->pit_phase == SIM_PIT_IN_LANE || S->pit_phase == SIM_PIT_STATIONARY || S->pit_phase == SIM_PIT_RELEASED) ? FString(TEXT("PIT"))
				: FString();
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(S->laps));
			R.Car = static_cast<int32>(S->car);
			R.bFocus = static_cast<int32>(S->car) == FocusCar;
		}
	}
	else
	{
		// Final result: cars that have taken the flag by the shown frame, by laps then flag time;
		// then the cars still on their last lap in running order; then the retirements.
		M.Header = TEXT("FINAL RESULT");
		uint32 LeaderLaps = 0;
		TArray<uint32> Flagged = FinishOrderAt(FrameIdx), Running, Out;
		for (uint32 I = 0; I < F.ClassCount; ++I)
		{
			const uint32 Car = F.Classification[I];
			const SimCarStatus* S = FindStatus(F, Car);
			if (!S || Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx) { LeaderLaps = FMath::Max(LeaderLaps, FlagLaps[Car]); }
			else if (S->run_state == SIM_RUN_RUNNING) { Running.Add(Car); }
			else { Out.Add(Car); }
		}
		int32 Pos = 0;
		uint32 Prev = 0;
		for (uint32 Car : Flagged)
		{
			if (Row >= FHudModel::MaxRows) { break; }
			FTowerRow& R = M.Rows[Row++];
			const int32 Down = static_cast<int32>(LeaderLaps) - static_cast<int32>(FlagLaps[Car]);
			R.Pos = FString::Printf(TEXT("%d"), ++Pos);
			R.Num = FString::Printf(TEXT("#%u"), Car + 1);
			R.Gap = Pos == 1 ? FString(TEXT("WINNER")) : GapText(static_cast<double>(FlagFrame[Car] - LeaderFinishFrame) / SimFrameHz, Down);
			R.Interval = Pos == 1 ? FString()
				: GapText(static_cast<double>(FlagFrame[Car] - FlagFrame[Prev]) / SimFrameHz, static_cast<int32>(FlagLaps[Prev]) - static_cast<int32>(FlagLaps[Car]));
			R.State = TEXT("FIN");
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(FlagLaps[Car]));
			R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			Prev = Car;
		}
		for (const TArray<uint32>* List : {&Running, &Out})
		{
			for (uint32 Car : *List)
			{
				if (Row >= FHudModel::MaxRows) { break; }
				const SimCarStatus* S = FindStatus(F, Car);
				FTowerRow& R = M.Rows[Row++];
				R.Pos = FString::Printf(TEXT("%d"), ++Pos);
				R.Num = FString::Printf(TEXT("#%u"), Car + 1);
				R.Gap = FString();
				R.Interval = FString();
				R.State = List == &Out ? FString(TEXT("DNF")) : FString();
				R.Lap = FString::Printf(TEXT("%u"), S ? RacingLaps(S->laps) : 0u);
				R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			}
		}
	}
	return Row;
}

void ARaceSpectatorGameMode::UpdateVenueScreens(double PictureSeconds)
{
	const AActor* View = bUseDirector && AppCam ? static_cast<AActor*>(AppCam.Get()) : static_cast<AActor*>(Camera.Get());
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (!View || Published == 0) { return; }
	// One picture a second, from the first recorded frame of the shown second.
	const int64 Second = FMath::Max<int64>(0, FMath::FloorToInt64(PictureSeconds + 1.0e-6));
	double HalfAngle = UE_PI / 4.0;
	if (const auto* Lens = AppCam && View == AppCam.Get() ? AppCam->GetCineCameraComponent() : nullptr)
	{
		HalfAngle = 1.2 * FMath::Atan2(0.5 * Lens->Filmback.SensorWidth, FMath::Max(1.f, Lens->CurrentFocalLength));
	}
	if (!VenueScreens.WantsPicture(Second, View->GetActorLocation(), View->GetActorForwardVector(), HalfAngle)) { return; }
	const int64 FrameIdx = FMath::Clamp<int64>(Second * SimFrameHz, 0, Published - 1);
	const FSimFrame& F = Recording->Get(FrameIdx);
	FHudModel Tower;
	const int32 Rows = FillTower(FrameIdx, Tower);
	const bool bGreen = F.GreenTick != TNumericLimits<uint64>::Max() && F.SimTick >= F.GreenTick;
	FVenueScreenModel Picture;
	Picture.Header = bGreen ? Tower.Header : FString(TEXT("STARTING GRID"));
	for (int32 I = 0; I < Rows && I < FVenueScreenModel::MaxRows; ++I)
	{
		const FTowerRow& R = Tower.Rows[I];
		FVenueScreenRow& Line = Picture.Rows.AddDefaulted_GetRef();
		Line.Position = I + 1;
		Line.Car = R.Car;
		Line.Number = R.Num;
		Line.Name = RaceRoster::Surname(R.Car);
		Line.Gap = R.Gap;
		Line.State = R.State;
		Line.Colour = FLinearColor(RaceRoster::LiveryOf(R.Car).Body);
	}
	VenueScreens.Draw(Second, Picture);
	static const FString TracePath = []
	{
		FString Path;
		FParse::Value(FCommandLine::Get(), TEXT("SimAppVenueScreenTrace="), Path);
		return Path;
	}();
	if (TracePath.IsEmpty()) { return; }
	// Beside what was drawn, the raw recorded state of all cars, so a separate tool can work the picture out again.
	FString Out;
	for (const FVenueScreenRow& Line : Picture.Rows)
	{
		Out += FString::Printf(TEXT("shown,%lld,%lld,%s,%d,%d,%s,%s,%s\n"), Second, FrameIdx, *Picture.Header, Line.Position, Line.Car,
			*Line.Name, *Line.Gap, *Line.State);
	}
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const SimCarStatus& C = F.Status[I];
		Out += FString::Printf(TEXT("raw,%lld,%lld,%u,%u,%u,%.4f,%.4f,%d,%d,%d\n"), Second, FrameIdx, C.car, C.position, C.laps, C.s, C.speed_mps,
			int32(C.run_state), int32(C.pit_phase), bGreen ? 1 : 0);
	}
	static bool bFresh = true;
	FFileHelper::SaveStringToFile(Out, *TracePath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(),
		bFresh ? FILEWRITE_None : FILEWRITE_Append);
	bFresh = false;
}

void ARaceSpectatorGameMode::UpdateHud()
{
	FHudModel& M = *HudModel;
    M.bShowRaceHud = bShowRaceHud;
    M.Subtitle = bPaused ? FRaceSubtitleText{} : RaceAudio.CurrentSubtitle();
    M.bShowBoard = (bShowRaceHud ? bShowRaceInfo : bShowRaceInfoDuringCleanView);
    M.bShowControls = ControlsShown();
    M.bFreeCam = bFreeCam;
    M.bLightRain = bRaceRain;
    M.RacePhase.Reset();
    M.RedLights = 0;
    M.StoryLabel.Reset();
    M.StoryDrivers.Reset();
    M.StoryMetric.Reset();
    M.bRaceMuted=RaceAudio.IsMuted();
    M.bRadioEnabled=RaceAudio.IsRadioEnabled();
    M.bCommentaryEnabled=RaceAudio.IsCommentaryEnabled();
    if(GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
        M.DisplaySize=GEngine->GameViewport->Viewport->GetSizeXY();
    if(M.bShowHelp)
        if(const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr)
        {
            M.DisplayMode=Settings->GetFullscreenMode();
            M.DisplayPreset=DisplayPreset;
            M.DisplayRenderSize=DisplayRenderSize;
            M.bUpscaled4K=bDisplayUpscaled;
        }
	const double Edge = LiveEdgeSeconds();
	M.Speed = Speed;
	M.bPaused = bPaused;
	M.bAtLive = Phase == EPhase::Playing && PlaySeconds >= Edge - 0.5;
	M.SeekFraction = Edge > 0.0 ? static_cast<float>(PlaySeconds / Edge) : 0.f;
	M.TimeText = FString::Printf(TEXT("%s / %s"), *Clock(PlaySeconds), *Clock(Edge));
	M.StateText = Phase == EPhase::Preroll ? FString(TEXT("LOADING"))
		: bPaused ? FString(TEXT("PAUSED"))
		: bWaiting ? FString(TEXT("WAITING"))
		: M.bAtLive ? FString(TEXT("LIVE"))
		: FString::Printf(TEXT("x%g"), Speed);

	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0)
	{
		M.NumRows = 0;
		M.Header = TEXT("RACE");
		M.Banner.Reset();
		M.bPanelVisible = false;
		M.TickerText.Reset();
		M.bMapVisible = false;
		M.Yellow.Reset();
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIdx);
	M.Banner = F.SimTick <= BannerUntilTick ? BannerText : FString();
	if (InstantReplay.OnAir().IsSet())
	{
		const auto& C = *InstantReplay.OnAir();
		if (C.Kind != FReplayIncident::Pass)
		{
			const FString Name = RaceRoster::Label(C.Pass.Car);
			const FString What = C.Kind == FReplayIncident::Contact ? FString::Printf(TEXT("%s and %s touch"), *Name, *RaceRoster::Label(C.Pass.Opp))
				: Name + (C.Kind == FReplayIncident::Spin ? TEXT(" spins") : TEXT(" goes off"));
			M.Banner = FString::Printf(TEXT("REPLAY  |  %s  |  LIVE %s"), *What, *Clock(PlaySeconds));
		}
		else M.Banner = FString::Printf(TEXT("%s  |  %s passes %s  |  %s %s"),
			bFinishReviewClip ? TEXT("RACE RECAP") : TEXT("REPLAY"), *RaceRoster::Label(C.Pass.Car), *RaceRoster::Label(C.Pass.Opp),
			bFinishReviewClip ? TEXT("RACE CLOCK") : TEXT("LIVE"), *Clock(PlaySeconds));
	}

	const SimCarStatus* Leader = F.ClassCount > 0 ? FindStatus(F, F.Classification[0]) : nullptr;
	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
    M.Yellow = bFinal ? FString() : YellowFlags.HudText(*Recording, FrameIdx, LeaderFinishFrame);
	if (GridShow < 0.0)
	{
		M.RedLights = 0;
		M.bAtLive = false;
		if (!bPaused) { M.StateText = TEXT("GRID"); }
		if (GridShow < -GridShowLength() + 6.0) { M.Banner = TEXT("ANY KEY: START THE RACE"); }
	}
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	UpdateSeriesHud(M);
	const int32 Row = FillTower(FrameIdx, M);
	if (bFinal && M.Banner.IsEmpty() && FrameIdx < LeaderFinishFrame + 5 * SimFrameHz)
	{
		M.Banner = TEXT("CHEQUERED FLAG");
	}
	// Use the shown recording frame, not the live worker or the car being filmed.
	// This also supplies the speed for finished cars still on their cooling lap.
	for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		R.SpeedKmh = S && S->run_state != SIM_RUN_WITHDRAWN && FMath::IsFinite(S->speed_mps)
			? FString::Printf(TEXT("%.0f"), 3.6 * FMath::Max(0.0, S->speed_mps))
			: FString(TEXT("-"));
		R.LapTime = LapClock(LastLapAt(R.Car, FrameIdx));
	}
	M.NumRows = Row;

	// Places won or lost and close intervals, from the shown frame and the one five seconds before.
	const FSimFrame& Earlier = Recording->Get(FMath::Max<int64>(0, FrameIdx - 5 * SimFrameHz));
	for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		R.PosDelta = 0;
		R.bClose = false;
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		if (bFinal || !bTimingAvailable || !S || S->run_state != SIM_RUN_RUNNING) { continue; }
		for (uint32 J = 0; J < Earlier.ClassCount; ++J)
		{
			if (Earlier.Classification[J] == static_cast<uint32>(R.Car)) { R.PosDelta = static_cast<int32>(J) - I; break; }
		}
		const SimCarStatus* Ahead = I > 0 ? FindStatus(F, static_cast<uint32>(M.Rows[I - 1].Car)) : nullptr;
		R.bClose = Ahead && LapsDown(*Ahead, *S) == 0
			&& TimeBehind(FrameIdx, static_cast<uint32>(M.Rows[I - 1].Car), *S) < 1.0;
	}

	// Focus-car panel, incident ticker and track map: facts of the shown frame only,
	// so seeking back shows the same values (scan histories are absolute-frame marks).
	M.bPanelVisible = false;
	M.TickerText.Reset();
	M.bMapVisible = bMapReady;
	M.MapFocusCar = INDEX_NONE;
	if (M.bMapVisible)
	{
		if (M.MapLine.Num() != MapLinePts.Num()) { M.MapLine = MapLinePts; }
		if (M.MapCars.Num() != SimMaxCars) { M.MapCars.SetNum(SimMaxCars); }
		for (int32 C = 0; C < SimMaxCars; ++C) { M.MapCars[C] = FVector2D(-1.f, -1.f); }
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars) || S.run_state == SIM_RUN_WITHDRAWN) { continue; }
			const double X = F.Body[I].position[0], Z = F.Body[I].position[2];
			if (!FMath::IsFinite(X) || !FMath::IsFinite(Z)) { continue; }
			M.MapCars[S.car] = FVector2D((X - MapMinX) * MapInvX, (Z - MapMinZ) * MapInvZ);
		}
	}
	{
		FString Parts[2];
		int32 Found = 0;
		for (int32 I = Incidents.Num() - 1; I >= 0 && Found < 2; --I)
		{
			const FDirectorIncident& E = Incidents[I];
			if (E.StartT > PlaySeconds || PlaySeconds - E.StartT > 10.0) { continue; }
			if (E.Kind == 0 && E.bMinor) { continue; }
			const TCHAR* What = E.Kind == 1 ? TEXT("SPIN") : E.Kind == 2 ? TEXT("SLOW") : E.Kind == 3 ? TEXT("DNF") : TEXT("OFF TRACK");
			Parts[Found++] = FString::Printf(TEXT("#%d %s"), E.Car + 1, What);
		}
		if (Found == 2) { M.TickerText = Parts[1] + TEXT("   |   ") + Parts[0]; }
		else if (Found == 1) { M.TickerText = Parts[0]; }
	}
	{
		int32 PanelCar = FocusCar;
		if (PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0)
		{
			PanelCar = bHasAppliedShot ? AppliedShot.Car : INDEX_NONE;
		}
		if ((PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0) && F.ClassCount > 0)
		{
			PanelCar = static_cast<int32>(F.Classification[0]);
		}
		const int32 Idx = PanelCar >= 0 ? FindCarIndex(F, static_cast<uint32>(PanelCar)) : INDEX_NONE;
		if (Idx >= 0)
		{
			const SimCarStatus& S = F.Status[Idx];
			M.bPanelVisible = true;
			M.MapFocusCar = PanelCar;
			const uint32 CurLap = RacingLaps(S.laps) + 1;
			M.PanelTitle = TotalLaps > 0
				? FString::Printf(TEXT("#%d  P%u  LAP %u/%u"), PanelCar + 1, S.position, FMath::Min(CurLap, TotalLaps), TotalLaps)
				: FString::Printf(TEXT("#%d  P%u  LAP %u"), PanelCar + 1, S.position, CurLap);
			double CurLapS = NAN;
			if (LapSectorCount > 0 && LapSectorSfIdx != INDEX_NONE)
			{
				const int32 LastSector = (LapSectorSfIdx + LapSectorCount - 1) % LapSectorCount;
				for (int32 I = SectorEvents[PanelCar].Num() - 1; I >= 0; --I)
				{
					const FSectorEvent& E = SectorEvents[PanelCar][I];
					if (E.Frame > FrameIdx || E.Completed != LastSector) { continue; }
					CurLapS = static_cast<double>(FrameIdx - E.Frame) / SimFrameHz;
					break;
				}
			}
			M.PanelLapText = FString::Printf(TEXT("LAST %s  BEST %s  CUR %s"),
				*LapClock(LastLapAt(PanelCar, FrameIdx)), *LapClock(BestLapAt(PanelCar, FrameIdx)), *LapClock(CurLapS));
			if (LapSectorCount > 0)
			{
				FString Sec;
				for (int32 I = 0; I < LapSectorCount; ++I)
				{
					Sec += FString::Printf(TEXT("%sS%d %s"), I > 0 ? TEXT("  ") : TEXT(""), I + 1,
						*LapClock(BestSectorAt(PanelCar, FrameIdx, I)));
				}
				M.PanelSectorText = Sec;
			}
			else
			{
				M.PanelSectorText = TEXT("SECTORS --");
			}
			const FString Compound = S.compound_id == 1 ? TEXT("MEDIUM") : S.compound_id == 2 ? TEXT("RAIN")
				: S.compound_id == 3 ? TEXT("ROAD") : FString::Printf(TEXT("C%u"), S.compound_id);
			auto TempText = [](double T) { return FMath::IsFinite(T) ? FString::Printf(TEXT("%.0fC"), T) : FString(TEXT("--C")); };
			M.PanelTyreText = FString::Printf(TEXT("TYRE %s  STINT %u  F %s  R %s"),
				*Compound, S.stint_laps, *TempText(S.tyre_temp_c[0]), *TempText(S.tyre_temp_c[1]));
			M.PanelFuelText = FMath::IsFinite(S.fuel_kg)
				? FString::Printf(TEXT("FUEL %.1f KG  STOPS %u"), S.fuel_kg, S.stops)
				: FString::Printf(TEXT("FUEL --  STOPS %u"), S.stops);
			const int32 Gear = F.Gear[Idx];
			const FString GearText = Gear > 0 ? FString::Printf(TEXT("%d"), Gear) : Gear == 0 ? TEXT("N") : TEXT("R");
			const double Kmh = FMath::IsFinite(S.speed_mps) ? 3.6 * FMath::Max(0.0, S.speed_mps) : 0.0;
			M.PanelTeleText = FString::Printf(TEXT("%.0f KM/H  G%s  %.0f RPM"), Kmh, *GearText,
				FMath::IsFinite(F.EngineRpm[Idx]) ? F.EngineRpm[Idx] : 0.0);
			M.PanelThrottle = FMath::IsFinite(F.Pedals[Idx].throttle) ? FMath::Clamp(static_cast<float>(F.Pedals[Idx].throttle), 0.f, 1.f) : 0.f;
			M.PanelBrake = FMath::IsFinite(F.Pedals[Idx].brake) ? FMath::Clamp(static_cast<float>(F.Pedals[Idx].brake), 0.f, 1.f) : 0.f;
		}
	}
	M.ShownRow = INDEX_NONE;
	for (int32 I = 0; I < M.NumRows; ++I)
	{
		if (M.Rows[I].Car == M.MapFocusCar) { M.ShownRow = I; break; }
	}
}

void ARaceSpectatorGameMode::UpdateBroadcastHud(FHudModel& M, int64 Frame, const FSimFrame& F, bool bFinal)
{
    if (Phase != EPhase::Playing) { return; }
    const bool bGreenKnown = F.GreenTick != TNumericLimits<uint64>::Max();
    if ((!bGreenKnown || F.SimTick < F.GreenTick) && F.CarCount > 0)
    {
        M.RacePhase = FString::Printf(TEXT("STARTING GRID  |  %u CARS"), F.CarCount);
        M.RedLights = FVenueFacilities::RedCount(F.SimTick, F.GreenTick);
        return;
    }
    if (bGreenKnown && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick < SimFrameHz * 3 / 2)
    {
        M.RacePhase = TEXT("GREEN FLAG");
        return;
    }
    if (bFinal)
    {
        int32 Flagged = 0, Racing = 0;
        for (uint32 I=0; I<F.CarCount; ++I)
        {
            const SimCarStatus& S = F.Status[I];
            if (!FlagFrame.IsValidIndex(static_cast<int32>(S.car))) { continue; }
            if (FlagFrame[S.car] >= 0 && FlagFrame[S.car] <= Frame) { ++Flagged; }
            else if (S.run_state == SIM_RUN_RUNNING) { ++Racing; }
        }
        const int32 Subject = bHasAppliedShot ? AppliedShot.Car : FocusCar;
        const bool bSubjectChecked = FlagFrame.IsValidIndex(Subject)
            && FlagFrame[Subject] >= 0 && FlagFrame[Subject] <= Frame;
        const auto* S = bSubjectChecked ? FindStatus(F, static_cast<uint32>(Subject)) : nullptr;
        const bool bCooldown = S && S->run_state == SIM_RUN_RUNNING && S->speed_mps > 1.0;
        if (FinishReviewTime > 0. && !bJumpedSinceDirector && Racing == 0)
        {
            M.StoryLabel = bFinishReviewClip ? TEXT("RACE RECAP  |  KEY PASS") : TEXT("RACE RECAP  |  FINAL CLASSIFICATION");
            M.StoryDrivers = FinishReviewWinner;
            M.StoryMetric = bFinishReviewClip ? FinishReviewMove : FinishReviewMover;
        }
        if (bFinishReviewClip) M.RacePhase = TEXT("FINAL RESULT");
        else if (bCooldown && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  %d STILL RACING"), *RaceRoster::Label(Subject), Racing);
        else if (Racing > 0)
            M.RacePhase = FString::Printf(TEXT("CHEQUERED  |  %d FINISHED  |  %d STILL RACING"), Flagged, Racing);
        else if (bCooldown)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  FINAL RESULT"), *RaceRoster::Label(Subject));
        else
            M.RacePhase = TEXT("FINAL RESULT");
        return;
    }

    if (!IsLiveBroadcastView() || bJumpedSinceDirector || !bHasAppliedShot || Track.Length <= 0.0) { return; }
    const FShot& Shot = AppliedShot;
    const EBroadcastFocus Focus = Shot.BroadcastFocus;
    const bool bBattle = Focus == EBroadcastFocus::Closing || Focus == EBroadcastFocus::SideBySide
        || Focus == EBroadcastFocus::Settling;
    const bool bPit = Focus == EBroadcastFocus::PitRejoin;
    const auto& PC=PitCompareView;
    if(!InstantReplay.OnAir().IsSet() && PC.Stage!=FPitComparison::EStage::Off && Focus!=EBroadcastFocus::SideBySide
        && (Shot.Car==PC.A || Shot.Car==PC.B))
    {
        const auto LeadText=[](int32 A,int32 B,double Gap,const TCHAR* Unit)
        {
            if(FMath::Abs(Gap)<.049) { return FString(TEXT("level")); }
            return FString::Printf(TEXT("#%d +%.1f%s"),(Gap>0.?A:B)+1,FMath::Abs(Gap),Unit);
        };
        M.StoryDrivers=FString::Printf(TEXT("%s FIRST IN   /   %s RIVAL"),*RaceRoster::Label(PC.A),*RaceRoster::Label(PC.B));
        const FString Before=LeadText(PC.A,PC.B,PC.Before,TEXT("s"));
        if(PC.Stage==FPitComparison::EStage::Entry)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | FIRST IN");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   RIVAL YET TO STOP");
        }
        else if(PC.Stage==FPitComparison::EStage::Rejoin)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | ON REJOIN");
            const FString Road=LeadText(PC.A,PC.B,PC.Rejoin,TEXT("m"));
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   ON ROAD: ")+Road;
        }
        else
        {
            M.StoryLabel=TEXT("PIT STRATEGY | BOTH STOPS COMPLETE");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   AFTER: ")+LeadText(PC.A,PC.B,PC.After,TEXT("s"));
        }
        return;
    }
    if ((!bBattle && !bPit) || Shot.FocusCar < 0 || Shot.FocusRival < 0
        || Shot.FocusCar == Shot.FocusRival) { return; }
    const auto* A = FindStatus(F, static_cast<uint32>(Shot.FocusCar));
    const auto* B = FindStatus(F, static_cast<uint32>(Shot.FocusRival));
    if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING) { return; }
    if (!FMath::IsFinite(A->s) || !FMath::IsFinite(B->s) || !A->position || !B->position) { return; }
    double D = (static_cast<double>(A->laps) - static_cast<double>(B->laps)) * Track.Length + A->s - B->s;
    if (bPit)
    {
        if (A->pit_phase != SIM_PIT_RELEASED && A->pit_phase != SIM_PIT_RACING) { return; }
        if (B->pit_phase != SIM_PIT_RACING) { return; }
        // Pit geometry can cross the start/finish coordinate ahead of the race surface.
        D = FMath::Fmod(D, Track.Length);
        if (D > Track.Length * 0.5) { D -= Track.Length; }
        if (D < -Track.Length * 0.5) { D += Track.Length; }
        if (FMath::Abs(D) > 75.0) { return; }
        M.StoryLabel = TEXT("PIT REJOIN");
    }
    else
    {
        if (A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
            || FMath::Abs(D) > 65.0 || A->speed_mps < 5.0 || B->speed_mps < 5.0) { return; }
        const double Across = FMath::Abs(A->t - B->t);
        const bool bAlongside = Focus == EBroadcastFocus::SideBySide && FMath::Abs(D) <= 6.0
            && Across >= 1.4 && Across <= 6.5;
        M.StoryLabel = bAlongside ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");
    }
    M.StoryDrivers = FString::Printf(TEXT("P%u  %s   /   P%u  %s"), A->position, *RaceRoster::Label(int32(A->car)), B->position, *RaceRoster::Label(int32(B->car)));
    const double Metres = FMath::Abs(D);
    // A pit-lane arc separation is not a timing-loop gap. Close, overlapping cars need no false tenth.
    const auto* Ahead = D >= 0.0 ? A : B;
    const auto* Behind = D >= 0.0 ? B : A;
    const auto* GridAhead = !bPit && Metres >= 5.0 ? FindStatus(Recording->Get(0), Ahead->car) : nullptr;
    // Exclude TimeBehind's legacy estimate when the leading car started past this point.
    const double Gap = GridAhead && !AtOrPast(*GridAhead, *Behind)
        ? TimeBehind(Frame, Ahead->car, *Behind) : -1.0;
    M.StoryMetric = FMath::IsFinite(Gap) && Gap >= 0.0
        ? FString::Printf(TEXT("%.1f s TIMING GAP  |  %.0f m ALONG TRACK"), Gap, Metres)
        : FString::Printf(TEXT("%.0f m ALONG TRACK"), Metres);
}

double ARaceSpectatorGameMode::TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const
{
	// Timing-loop gap from the recording: how long ago the car ahead was where this car is now
	// (first recorded frame in which its (laps, s) reached this car's). Display only.
	auto Reached = [this, AheadCar, &Car](int64 I)
	{
		const SimCarStatus* A = FindStatus(Recording->Get(I), AheadCar);
		return A && AtOrPast(*A, Car);
	};
	if (!Reached(FrameIdx))
	{
		return std::numeric_limits<double>::quiet_NaN();
	}
	if (Reached(0))
	{
		// From the grid the car ahead started past this point: no crossing to time yet, so use
		// the distance between them over this car's speed (first lap only).
		const SimCarStatus* A = FindStatus(Recording->Get(FrameIdx), AheadCar);
		if (!A || Track.Length <= 0.0)
		{
			return std::numeric_limits<double>::quiet_NaN();
		}
		const double D = (static_cast<double>(A->laps) - static_cast<double>(Car.laps)) * Track.Length + (A->s - Car.s);
		return D / FMath::Max(Car.speed_mps, 5.0);
	}
	int64 Lo = 0, Hi = FrameIdx; // Reached(Lo) false, Reached(Hi) true
	while (Hi - Lo > 1)
	{
		const int64 Mid = Lo + (Hi - Lo) / 2;
		(Reached(Mid) ? Hi : Lo) = Mid;
	}
	return static_cast<double>(FrameIdx - Hi) / SimFrameHz;
}

uint64 ARaceSpectatorGameMode::PoseHash() const
{
	// FNV-1a 64 over the applied car transforms (location then rotation, as doubles).
	uint64 H = 0xcbf29ce484222325ull;
	auto Mix = [&H](double V)
	{
		const uint8* B = reinterpret_cast<const uint8*>(&V);
		for (int32 I = 0; I < 8; ++I) { H ^= B[I]; H *= 0x100000001b3ull; }
	};
	for (const FTransform& T : CarTransforms)
	{
		const FVector L = T.GetLocation();
		const FQuat Q = T.GetRotation();
		Mix(L.X); Mix(L.Y); Mix(L.Z); Mix(Q.X); Mix(Q.Y); Mix(Q.Z); Mix(Q.W);
	}
	return H;
}

static void ConfigureGaragePhotoLens(UCineCameraComponent& Cine, const FGaragePhotoCamera& Photo)
{
    Cine.SetConstraintAspectRatio(true);
    Cine.Filmback.SensorWidth = 36.f;
    Cine.Filmback.SensorHeight = 36.f * Photo.Height / Photo.Width;
    Cine.Filmback.SensorHorizontalOffset = 36.f * (0.5 - Photo.PrincipalPx.X / Photo.Width);
    Cine.Filmback.SensorVerticalOffset = Cine.Filmback.SensorHeight *
        (Photo.PrincipalPx.Y / Photo.Height - 0.5);
    Cine.LensSettings.MinFocalLength = 8.f;
    Cine.LensSettings.MaxFocalLength = 1800.f;
    Cine.SetProjectionMode(Photo.bOrtho ? ECameraProjectionMode::Orthographic : ECameraProjectionMode::Perspective);
    if (Photo.bOrtho)
    {
        Cine.SetAutoCalculateOrthoPlanes(false);
        Cine.SetUpdateOrthoPlanes(false);
        Cine.SetOrthoWidth(Photo.OrthoWidthCm);
        Cine.SetOrthoNearClipPlane(1.f);
        Cine.SetOrthoFarClipPlane(6000.f);
    }
}

void ARaceSpectatorGameMode::RunScript(float DeltaSeconds)
{
	// Operations, one per frame, separated by ';':
	//   wait:S (wall seconds)  waitframes:N (until N frames are computed)  pause  play  speed:X
	//   skip:S  seek:S  live  nextpass  shot:NAME  pose:LABEL  key:NAME[+shift]  quit
	const double Now = FPlatformTime::Seconds();
	if (Now < ScriptWaitUntil || Phase != EPhase::Playing)
	{
		return;
	}
	if (PendingRelease.IsValid())
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			if (PendingRelease.IsValid()) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(PendingRelease, IE_Released, 0.f)); }
			if (bShiftHeld) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Released, 0.f)); }
		}
		PendingRelease = FKey();
		bShiftHeld = false;
		return;
	}
	if (ScriptPos >= Script.Num())
	{
		Quit();
		return;
	}
	FString Op, Arg;
	if (!Script[ScriptPos].Split(TEXT(":"), &Op, &Arg))
	{
		Op = Script[ScriptPos];
	}
	Op.TrimStartAndEndInline();
	Arg.TrimStartAndEndInline();
	if (Op == TEXT("waitframes"))
	{
		if (Recording->NumPublished() < FCString::Atoi64(*Arg) && !Worker->IsFinished())
		{
			return;
		}
	}
	else if (Op == TEXT("waitplay"))
	{
		if (PlaySeconds < FCString::Atod(*Arg) && !(Worker->IsFinished() && PlaySeconds >= LiveEdgeSeconds()))
		{
			return;
		}
	}
	else if (Op == TEXT("wait")) { ScriptWaitUntil = Now + FCString::Atod(*Arg); }
	else if (Op == TEXT("pause")) { if (!bPaused) { TogglePause(); } }
	else if (Op == TEXT("play")) { if (bPaused) { TogglePause(); } }
	else if (Op == TEXT("speed")) { SetSpeed(FCString::Atof(*Arg)); }
	else if (Op == TEXT("skip")) { SkipSeconds(FCString::Atod(*Arg)); }
    else if(Op==TEXT("pitseek"))
    {
        int64 Begin=0;
        int32 Car=INDEX_NONE;
        FString Ord, Offset=Arg;
        int32 Ordinal=0;
        if(Arg.Split(TEXT(","),&Ord,&Offset)) Ordinal=FMath::Clamp(FCString::Atoi(*Ord)-1,0,23);
        if(PitCrew.FindService(*Recording,Ordinal,Begin,Car))
        {
            SelectCar(Car);
            VenueOverview=TEXT("pitwork");
            SeekSeconds(Begin/double(SimFrameHz)+FCString::Atod(*Offset));
        }
        else
        {
            // Script-only probe waits for an actual complete stop to be
            // published, not an invented animation or a hard-coded time.
            return;
        }
    }
    else if(Op==TEXT("pitcrewstate"))
    {
        FString CrewReport;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppPitCrewReport="),CrewReport))
            PitCrew.WriteReport(CrewReport+TEXT(".")+Arg);
    }
	else if (Op == TEXT("seek")) { SeekSeconds(FCString::Atod(*Arg)); UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seek play_s=%.3f"), PlaySeconds); }
	else if (Op == TEXT("seekfinish"))
	{
		// Relative to the leader's chequered flag (needs the frames to be computed already).
		if (LeaderFinishFrame >= 0) { SeekSeconds(static_cast<double>(LeaderFinishFrame) / SimFrameHz + FCString::Atod(*Arg)); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seekfinish play_s=%.3f finish_frame=%lld"), PlaySeconds, LeaderFinishFrame);
	}
	else if (Op == TEXT("live")) { GoLive(); }
	else if (Op == TEXT("waitgrid")) { if (GridShow < FCString::Atod(*Arg)) { return; } }
	else if (Op == TEXT("seekgrid")) { if (GridShow < 0.0) { GridShow = FMath::Clamp(FCString::Atod(*Arg), -GridShowLength(), -0.001); } }
	else if (Op == TEXT("select")) { SelectCar(FCString::Atoi(*Arg) - 1); }
	else if (Op == TEXT("nextpass")) { NextPass(); }
    else if (Op == TEXT("garagephoto") && GaragePhotoCamera.bEnabled)
    {
        FGaragePhotoCamera Next;
        if (!Next.Parse(Arg) || Next.Width != GaragePhotoCamera.Width || Next.Height != GaragePhotoCamera.Height)
        {
            Fail(TEXT("Garage photo script requires a valid camera with the same viewport size"), 3);
            return;
        }
        UCineCameraComponent* Cine = AppCam ? AppCam->GetCineCameraComponent() : nullptr;
        if (!Cine)
        {
            Fail(TEXT("Garage photo script camera is unavailable"), 3);
            return;
        }
        GarageSetStudio(false);
        GaragePhotoCamera = Next;
        ConfigureGaragePhotoLens(*Cine, GaragePhotoCamera);
        GarageSetStudio(true);
    }
	else if (Op == TEXT("garagepose") && bGarage)
	{
		// QA-only: "yaw,pitch,distance,focal[,focus]" so one launch can capture
		// calibrated reference views of a car (exterior view, auto-rotate off).
		TArray<FString> V;
		Arg.ParseIntoArray(V, TEXT(","));
		if (V.Num() >= 4)
		{
			GarageYaw = FCString::Atod(*V[0]);
			GaragePitch = FMath::Clamp(FCString::Atod(*V[1]), -45., 89.);
			GarageDist = FMath::Max(330., FCString::Atod(*V[2]));
			GarageQaFocal = FMath::Clamp(FCString::Atod(*V[3]), 10., 1200.);
			bGarageQaFocal = true;
			if (V.Num() >= 5) { GarageQaFocus = FCString::Atod(*V[4]); bGarageQaFocus = true; }
			bGarageAuto = false;
			GarageView = 0;
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op garagepose %s"), *Arg);
		}
	}
	else if (Op == TEXT("key"))
	{
		// Through the player controller's input stack, so the key bindings themselves are exercised.
		const bool bShift = Arg.EndsWith(TEXT("+shift"));
		const FKey Key(*Arg.Replace(TEXT("+shift"), TEXT("")));
		NoteHudActivity(); // a scripted key stands for a real key press (the input watcher only sees Slate input)
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			// Shift goes down a frame before the key and everything is released at the next step,
			// as with a real keyboard (a chord reads the modifier state when the key is processed).
			if (bShift && !bShiftHeld)
			{
				PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Pressed, 1.f));
				bShiftHeld = true;
				return; // same step again next frame
			}
			PC->InputKey(FInputKeyEventArgs::CreateSimulated(Key, IE_Pressed, 1.f));
			PendingRelease = Key;
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op key=%s"), *Arg);
		ScriptWaitUntil = Now + 0.3; // let the player input run before the next operation
	}
    else if(Op==TEXT("settingspanel")) { ToggleSettings(); }
    else if(Op==TEXT("hudsettings"))
    {
        if (Hud && PlaybackBarVisible() && !bCockpitMouseCaptured && HudActions->ToggleSettings)
            HudActions->ToggleSettings();
    }
    else if(Op==TEXT("settingsstate"))
    {
        FString Path;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppSettingsReport="),Path))
            FFileHelper::SaveStringToFile(SettingsReport(),*(Path+TEXT(".")+Arg));
    }
    else if(Op==TEXT("hudpoke")) { NoteHudActivity(); }
    else if(Op==TEXT("barstate"))
    {
        // Playback bar auto-hide state (and the bar's on-screen rectangle) for verification.
        FString Out;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppBarReport="),Out))
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s\tplay_s=%.2f\t%s\n"),*Arg,PlaySeconds,*BarAutoHideReport()),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
    }
    else if(Op==TEXT("perfreset"))
    {
        FrameMs.Reset(); GameMs.Reset(); RenderMs.Reset(); GpuMs.Reset(); PlaybackTiming.Reset();
    }
    else if(Op==TEXT("resolution"))
    {
        for(const auto& P : RaceDisplayPresets::Table)
            if(Arg==P.Command) { SetDisplayResolution(P.Output,P.bUpscaled); break; }
    }
    else if(Op==TEXT("displaymode"))
    {
        if(Arg==TEXT("window")) SetDisplayWindowMode(EWindowMode::Windowed);
        else if(Arg==TEXT("borderless")) SetDisplayWindowMode(EWindowMode::WindowedFullscreen);
        else if(Arg==TEXT("full")) SetDisplayWindowMode(EWindowMode::Fullscreen);
    }
    else if(Op==TEXT("resstate"))
    {
        const FIntPoint V=GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport
            ? GEngine->GameViewport->Viewport->GetSizeXY() : FIntPoint::ZeroValue;
        const auto* S=GEngine ? GEngine->GetGameUserSettings() : nullptr;
        const FIntPoint P=S ? S->GetScreenResolution() : FIntPoint::ZeroValue;
        FString Out;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppResolutionReport="),Out))
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s viewport=%dx%d chosen=%dx%d mode=%d scale=%.2f preset=%dx%d render=%dx%d upscale=%d view=%dx%d primary=%.4f secondary=%.4f desktop=%dx%d\n"),
                *Arg,V.X,V.Y,P.X,P.Y,S ? int32(S->GetFullscreenMode()) : -1,IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"))->GetFloat(),
                DisplayPreset.X,DisplayPreset.Y,DisplayRenderSize.X,DisplayRenderSize.Y,bDisplayUpscaled?1:0,
                DisplayProbe?DisplayProbe->ViewSize.X:0,DisplayProbe?DisplayProbe->ViewSize.Y:0,
                DisplayProbe?DisplayProbe->PrimaryFraction:0.f,DisplayProbe?DisplayProbe->SecondaryFraction:0.f,
                S?GetDisplayExtents(*S).Desktop.X:0,S?GetDisplayExtents(*S).Desktop.Y:0),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
    }
    else if(Op==TEXT("cabinmouse"))
    {
        // Rehearse relative axes without a mouse button, through PlayerInput's real bindings.
        FString X,Y;
        if(APlayerController* PC=GetWorld()->GetFirstPlayerController(); PC && Arg.Split(TEXT(","),&X,&Y))
        {
            PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::MouseX,IE_Axis,FCString::Atof(*X),1));
            PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::MouseY,IE_Axis,-FCString::Atof(*Y),1));
        }
        ScriptWaitUntil=Now+.2;
    }
    else if(Op==TEXT("cabmotion"))
    {
        SetCabinMotion(FCString::Atof(*Arg));
        RaceAudio.SaveSettings();
    }
    else if(Op==TEXT("cabinstate"))
    {
        FString Out;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppCockpitMouseReport="),Out))
        {
            const auto* PC=GetWorld()->GetFirstPlayerController();
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("%s mode=%d capture=%d cursor=%d yaw=%.4f pitch=%.4f\n"),
                *Arg,bCockpit,bCockpitMouseCaptured,PC && PC->bShowMouseCursor,CabinYaw,CabinPitch)+
                FString::Printf(TEXT(" frame=%lld travel=%s angle=%s strength=%.2f "),ShownFrame(),
                    *CabinMotionNow.ToString(),*CabinMotionAngle.ToString(),CabinMotionStrength)+GT3RearView.Report()+TEXT("\n"),
                *Out,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
    }
    else if (Op == TEXT("broadcaststate"))
    {
        FString Out;
        if (FParse::Value(FCommandLine::Get(), TEXT("SimAppBroadcastHudReport="), Out))
        {
            UpdateHud();
            const FHudModel& M = *HudModel;
            FString Line = FString::Printf(
                TEXT("%s	frame=%lld	hud=%d	board=%d	controls=%d	paused=%d	reds=%d	phase=%s	story=%s	pair=%s	metric=%s\n"),
                *Arg, ShownFrame(), M.bShowRaceHud, M.bShowBoard, M.bShowControls, M.bPaused, M.RedLights,
                *M.RacePhase, *M.StoryLabel, *M.StoryDrivers, *M.StoryMetric);
            const APlayerController* PC = GetWorld()->GetFirstPlayerController();
            Line.RemoveFromEnd(TEXT("\n"));
            Line+=FString::Printf(TEXT("\tsub_en=%s\tsub_ja=%s"),*M.Subtitle.English,*M.Subtitle.Japanese);
            if(Hud) Line+=TEXT("\t")+Hud->RightRailReport();
            Line += FString::Printf(TEXT("\tcapture=%d\tcursor=%d\tsettings=%d\n"),
                bCockpitMouseCaptured, PC && PC->bShowMouseCursor, SettingsPanel.IsValid());
            FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
        }
    }
	else if (Op == TEXT("boardstate"))
	{
		FString Out;
		if (FParse::Value(FCommandLine::Get(), TEXT("SimAppBoardReport="), Out))
		{
			UpdateHud();
			const int64 I = ShownFrame();
			FString Line = FString::Printf(TEXT("%s shown=%d rows=%d frame=%lld expanded=%d"), *Arg, HudModel->bShowBoard, HudModel->NumRows, I, HudModel->bTowerExpanded);
			for (int32 R = 0; R < HudModel->NumRows; ++R)
			{
				const FTowerRow& Row = HudModel->Rows[R];
				Line += FString::Printf(TEXT(" row%d=%d,%d,%d,%s,%d"), R + 1, Row.Car + 1, HudModel->RowVisible(R), Row.PosDelta, *Row.State, Row.bClose);
			}
			for (int32 R = 0; R < HudModel->NumRows && I >= 0; ++R)
			{
				const FTowerRow& Row = HudModel->Rows[R];
				const auto* S = FindStatus(Recording->Get(I), static_cast<uint32>(Row.Car));
				Line += FString::Printf(TEXT(" %d:%s:%.5f"), Row.Car + 1, *Row.SpeedKmh, S ? S->speed_mps : -1.0);
			}
			Line += TEXT("\n");
			FFileHelper::SaveStringToFile(Line, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(), FILEWRITE_Append);
		}
	}
	else if (Op == TEXT("venueview")) { VenueOverview = Arg; }
    else if (Op == TEXT("gt3fire"))
    {
        // Inspection only. Seek relative to the first actual recorded burst, never synthesize a flame.
        int32 Car=INDEX_NONE;
        int64 Start=INDEX_NONE;
        int32 Events=0;
        for(int64 I=0; I<Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Recording->Get(I);
            for(int32 C=0; C<int32(F.CarCount); ++C)
            {
                if(F.AfterfireAge[C]!=1) { continue; }
                ++Events;
                if(Start==INDEX_NONE) { Start=I; Car=C; }
            }
        }
        if(Start!=INDEX_NONE)
        {
            VenueOverview=FString::Printf(TEXT("gt3rear%d"),Car+1);
            const int64 SeekFrame=FMath::Clamp<int64>(Start+FMath::Clamp(FCString::Atoi(*Arg),-60,60),0,Recording->NumPublished()-1);
            SeekSeconds(double(SeekFrame)/SimFrameHz);
            FString ReportPath;
            if(!(ReportPath = CmdGT3ReportPath).IsEmpty())
            {
                const FSimFrame& On=Recording->Get(Start);
                const FSimFrame& Sample=Recording->Get(SeekFrame);
                TArray<FString> Traces;
                for(int64 I=FMath::Max<int64>(0,Start-24); I<=Start; ++I)
                    Traces.Add(FString::Printf(TEXT("%.2f"),Recording->Get(I).Pedals[Car].throttle));
                FFileHelper::SaveStringToFile(FString::Printf(TEXT(
                    "events=%d car=%d start=%lld frame=%lld age=%d sample_rpm=%.1f trigger_rpm=%.1f trigger_speed=%.2f trigger_brake=%.3f throttle_trace=%s\n"),
                    Events,Car+1,Start,SeekFrame,Sample.AfterfireAge[Car],Sample.EngineRpm[Car],On.EngineRpm[Car],
                    On.Status[Car].speed_mps,On.Pedals[Car].brake,*FString::Join(Traces,TEXT(","))),
                    *(ReportPath+TEXT(".fire")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
            }
        }
    }
    else if (Op == TEXT("gt3brake"))
    {
        // Test-only: jump to the first sustained moving brake application of the selected model.
        const int32 Car=FMath::Clamp(FCString::Atoi(*Arg)-1,0,SimMaxCars-1);
        int64 Target=INDEX_NONE;
        double Peak=0.0;
        for(int64 I=243; I+3<Recording->NumPublished(); ++I)
        {
            const FSimFrame& F=Recording->Get(I);
            if(F.Status[Car].speed_mps<=10.0 || F.Pedals[Car].brake<=Peak) { continue; }
            bool bHeld=true;
            for(int32 Offset=-3; Offset<=3; ++Offset)
                bHeld &= GT3Effects.IsBrake(*Recording,I+Offset,Car);
            if(bHeld) { Target=I; Peak=F.Pedals[Car].brake; }
        }
        if(Target!=INDEX_NONE) { SeekSeconds(double(Target)/SimFrameHz); }
        FString SamplePath;
        if(!(SamplePath = CmdGT3ReportPath).IsEmpty())
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("frame=%lld\ncar=%d\npedal=%.6f\n"),Target,Car+1,
                Target==INDEX_NONE ? -1.0 : Recording->Get(Target).Pedals[Car].brake),
                *(SamplePath+TEXT(".sample")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
    }
	else if (Op == TEXT("shot"))
	{
		const FString Path = FPaths::ConvertRelativePathToFull(
			FPaths::Combine(SimOutDir(), FString::Printf(TEXT("m3_%s.png"), *Arg)));
        if (GaragePhotoCamera.bEnabled)
        {
            const APlayerController* PC = GetWorld()->GetFirstPlayerController();
            const ULocalPlayer* Player = PC ? PC->GetLocalPlayer() : nullptr;
            const UGameViewportClient* ViewportClient = GetWorld()->GetGameViewport();
            const int32 Slot = GarageSlots.IsValidIndex(GarageIndex) ? GarageSlots[GarageIndex] : INDEX_NONE;
            FSceneViewProjectionData Projection;
            if (!Player || !ViewportClient || !ViewportClient->Viewport || !CarTransforms.IsValidIndex(Slot)
                || !Player->GetProjectionData(ViewportClient->Viewport, Projection))
            {
                Fail(TEXT("Road Sport garage photo projection is not available"), 3);
                return;
            }
            const FIntRect Rect = Projection.GetConstrainedViewRect();
            const FMatrix Matrix = Projection.ComputeViewProjectionMatrix();
            // Vehicle-local witness points verify the actual rendered projection without moving the subject.
            const FVector Witnesses[] = {FVector(0,0,70), FVector(100,-65,40),
                FVector(-120,70,35), FVector(5,-45,125)};
            FString Measured = FString::Printf(TEXT("view_rect=%d,%d,%d,%d\n"),
                Rect.Min.X, Rect.Min.Y, Rect.Max.X, Rect.Max.Y);
            for (const FVector& Point : Witnesses)
            {
                const FVector World = CarTransforms[Slot].TransformPositionNoScale(Point);
                FVector2D Pixel;
                if (!FSceneView::ProjectWorldToScreen(World, Rect, Matrix, Pixel, true))
                {
                    Fail(TEXT("Road Sport garage photo witness is behind the camera"), 3);
                    return;
                }
                Measured += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.6f,%.6f\n"),
                    Point.X, -Point.Y, Point.Z, Pixel.X, Pixel.Y);
            }
            if (!FFileHelper::SaveStringToFile(Measured, *(Path + TEXT(".projection.txt")),
                FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))
            {
                Fail(TEXT("Could not write Road Sport garage photo projection report"), 3);
                return;
            }
        }
		FScreenshotRequest::RequestScreenshot(Path, true, false);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op shot=%s play_s=%.3f frame=%lld"), *Path, PlaySeconds, ShownFrame());
		ScriptWaitUntil = Now + 0.5; // the request is served at the end of a later frame
	}
	else if (Op == TEXT("f12"))
	{
		KeyScreenshot();
		ScriptWaitUntil = Now + 0.5;
	}
	else if (Op == TEXT("pose"))
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pose label=%s play_s=%.6f frame=%lld hash=0x%016llx"), *Arg, PlaySeconds, ShownFrame(), PoseHash());
	}
	else if (Op == TEXT("quit")) { Quit(); return; }
	else
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP script unknown op '%s'"), *Script[ScriptPos]);
	}
	++ScriptPos;
}

void ARaceSpectatorGameMode::Quit()
{
	if (Phase == EPhase::Playing)
	{
		FinishRun();
	}
}


void ARaceSpectatorGameMode::ApplyPlayback(double Seconds)
{
	const int64 Published = Recording->NumPublished();
	if (Published == 0)
	{
		return;
	}
	const double FramePos = Seconds * SimFrameHz;
	const int64 F0 = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(FramePos)), 0, Published - 1);
	const int64 F1 = FMath::Min<int64>(F0 + 1, Published - 1);
	const double Alpha = FMath::Clamp(FramePos - static_cast<double>(F0), 0.0, 1.0);
	const FSimFrame& A = Recording->Get(F0);
	const FSimFrame& B = Recording->Get(F1);
	const double VenueSeconds = GridShow < 0.0 ? GridShow : Seconds;
	VenueFacilities.UpdateCrowd(VenueSeconds,FVenueCrowdStimulus::FromRecording(*Recording,FVenueCrowdStimulus::PoseSeconds(Seconds)));
	// The start lights stay dark until the race's own countdown begins.
	if (GridShow < 0.0) { VenueFacilities.UpdateStartLights(0,0); }
	else { VenueFacilities.UpdateStartLights(A.SimTick,A.GreenTick); }
	VenueWind.Update(VenueSeconds);
	const int64 EffectFrame=FMath::Clamp<int64>(FMath::FloorToInt64(FramePos+1.0e-6),0,Published-1);
	if (!bFormulaRace && !bRoadRace) GT3Effects.ApplyLamps(*Recording,EffectFrame);
	else if (CourseLook::ClassTyreMarks()) ClassMarks.Apply(*Recording,EffectFrame);
	FWheelPlayback* WheelPlayback = WheelPlaybackByGameMode.Find(this);
	const bool bOptimized = WheelPlayback != nullptr;
    // Fixture-only visibility, evaluated even on a paused, cached replay frame.
    if(bRoadRace && bScripted && bRoadPhotoIsolate && Director)
        RoadGrid.SetPhotoSubject(VenueOverview.StartsWith(TEXT("road")) ? Director->Shot().Car : INDEX_NONE);
	if (bOptimized)
	{
		if (F0 == WheelPlayback->LastFrame && F1 == WheelPlayback->LastNext && Alpha == WheelPlayback->LastAlpha)
		{
			return;
		}
		WheelPlayback->LastFrame = F0;
		WheelPlayback->LastNext = F1;
		WheelPlayback->LastAlpha = Alpha;
	}

    PitCrew.Apply(*Recording,F0,F1,Alpha);
	const int32 Cars = FMath::Min<int32>(static_cast<int32>(A.CarCount), CarActors.Num());
	for (int32 C = 0; C < Cars; ++C)
	{
        const auto* Model=WheelPlayback && (WheelPlayback->bModelledGT3 || bRoadRace) ? &WheelPlayback->Style[WheelPlayback->CarStyle[C]] : nullptr;
        FTransform TA = CarTransform(A.Body[C], Model ? Model->CgHeight : CgHeightM);
        FTransform TB = CarTransform(B.Body[C], Model ? Model->CgHeight : CgHeightM);
        if(Model || (bFormulaRace && WheelPlayback))
        {
            // Real hub positions are already CG-relative. Translate body origin to
            // the axle midpoint so the original shell can scale around the right point.
            const double Cm=Model ? (Model->Distribution-.5)*Model->Wheelbase*100. : WheelPlayback->HubOffsetCm;
            TA.AddToTranslation(-TA.GetRotation().GetForwardVector()*Cm);
            TB.AddToTranslation(-TB.GetRotation().GetForwardVector()*Cm);
        }
		const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha)+
            FVector(0,0,PitCrew.BodyLiftCm(C));
        const FQuat PhysicsRot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
        // Small visible compression at loaded kerbs only. The solvers' four hub
        // poses remain exact; only the shell settles by at most ~3 mm at a sill.
        const auto KerbRoll=[C](const FSimFrame& F)
        {
            if (!F.bWheelAudio || F.Status[C].speed_mps < 5.) return 0.;
            double Side[2]={0.,0.};
            for (int32 W=0; W<4; ++W)
            {
                const uint16 Q=F.WheelAudio[C][W];
                if ((Q&7)==2) Side[W&1]=FMath::Max(Side[W&1],FMath::Clamp(((Q>>3)&63)/63.-.26,0.,.74));
            }
            return (Side[0]-Side[1])*.25;
        };
        const FQuat Rot=(PhysicsRot * FQuat(FVector::ForwardVector,
            FMath::DegreesToRadians(FMath::Lerp(KerbRoll(A),KerbRoll(B),Alpha)))).GetNormalized();
        CarTransforms[C] = FTransform(Rot, Loc, FVector(Model && !bRoadRace ? Model->Wheelbase/2.75 : 1.,1.,1.));
        if (bRoadRace)
        {
            RoadGrid.Apply(C,CarTransforms[C],*Recording,F0,F1,Alpha,PitCrew);
            continue;
        }
		if (bFormulaRace)
        {
            FormulaGrid.Apply(C,CarTransforms[C],*Recording,F0,F1,Alpha,PitCrew);
            continue;
        }
        GT3Cockpit.Apply(C,*Recording,F0,F1,Alpha);
		const bool bWithdrawn = A.Status[C].run_state == SIM_RUN_WITHDRAWN;
		struct FWheelVisualPose
		{
			FVector Hub;
			FQuat Wheel;
			FQuat Caliper;
		};
		TOptional<FWheelVisualPose> WheelPoses[WheelsPerCar];
		const FRotator BodyEuler = bOptimized ? Rot.Rotator() : FRotator::ZeroRotator;
		const auto MovePart = [&](AActor* Actor, const FWheelPartBinding* Binding, UStaticMeshComponent* Visual)
		{
			if (Actor)
			{
				FVector PartLoc = Loc;
				FQuat PartRot = Rot;
				if (Binding)
				{
					TOptional<FWheelVisualPose>& Pose = WheelPoses[Binding->Corner];
					if (!Pose.IsSet())
					{
						const int32 WheelIndex = C * WheelsPerCar + Binding->Corner;
						const SimPose& WA = A.Wheel[WheelIndex];
						const SimPose& WB = B.Wheel[WheelIndex];
						const FQuat WheelA = SimCoords::ToUeRotation(WA.orientation);
						const FQuat WheelB = SimCoords::ToUeRotation(WB.orientation);
						const FQuat BodyA = TA.GetRotation();
						const FQuat BodyB = TB.GetRotation();
						const FQuat CaliperA = CaliperRotation(BodyA, WheelA);
						const FQuat CaliperB = CaliperRotation(BodyB, WheelB);
						const FQuat Caliper = FQuat::Slerp(CaliperA, CaliperB, Alpha);
						const double SpeedMps = (A.Status[C].speed_mps + B.Status[C].speed_mps) * 0.5;
                        const double LegacyOffset=Model ? 0. : WheelPlayback->HubOffsetCm;
                        const FVector HubA = SimCoords::ToUeLocation(WA.position) + BodyA.GetForwardVector() * LegacyOffset;
                        const FVector HubB = SimCoords::ToUeLocation(WB.position) + BodyB.GetForwardVector() * LegacyOffset;
						Pose = FWheelVisualPose{
							FMath::Lerp(HubA, HubB, Alpha)+FVector(0,0,PitCrew.HubLiftCm(C)),
							WheelRotation(Caliper, CaliperA.Inverse() * WheelA, CaliperB.Inverse() * WheelB,
                                Alpha, SpeedMps*(1.-FMath::Max(A.BrakeSlip[C][Binding->Corner],B.BrakeSlip[C][Binding->Corner])/255.),
                                Binding->TyreRadiusCm),
							Caliper};
					}
					const FWheelVisualPose& WheelPose = Pose.GetValue();
					PartRot = Binding->Part == EWheelPart::Caliper ? WheelPose.Caliper : WheelPose.Wheel;
					PartLoc = WheelPose.Hub - PartRot.RotateVector(Binding->Pivot * Actor->GetActorScale3D());
				}
				if (Visual)
				{
					const FTransform& Current = Visual->GetComponentTransform();
					if (Current.GetLocation() != PartLoc || !Current.GetRotation().Equals(PartRot, 1.e-6))
					{
						Visual->SetWorldLocationAndRotationNoPhysics(PartLoc, Binding ? PartRot.Rotator() : BodyEuler);
					}
				}
				else
				{
					Actor->SetActorLocationAndRotation(PartLoc, PartRot, false, nullptr, ETeleportType::TeleportPhysics);
				}
                const bool bWheelOff=Binding && (Binding->Part==EWheelPart::Tyre || Binding->Part==EWheelPart::Rim) &&
                    PitCrew.WheelOff(C,Binding->Corner);
                const bool bHidePlaybackPart=bWithdrawn || bWheelOff || GarageHides(C);
				if (!bOptimized || Actor->IsHidden() != bHidePlaybackPart) { Actor->SetActorHiddenInGame(bHidePlaybackPart); }
			}
		};
		if (bOptimized)
		{
			for (const FRenderPartBinding& Part : WheelPlayback->RenderParts[C])
			{
				MovePart(Part.Actor.Get(), Part.Wheel.IsSet() ? &Part.Wheel.GetValue() : nullptr, Part.Visual.Get());
			}
		}
		else
		{
			for (const auto& Weak : CarActors[C])
			{
				MovePart(Weak.Get(), WheelPlayback ? WheelPlayback->Parts.Find(Weak) : nullptr, nullptr);
			}
		}
	}
}

void ARaceSpectatorGameMode::UpdateCamera(float DeltaSeconds)
{
	if (!Camera || CarActors.Num() == 0)
	{
		return;
	}
	// Fixed position, long lens: pan to the nearest car within range, zoom to hold the framing.
	const FVector RigPos = Camera->GetActorLocation();
	int32 Best = INDEX_NONE;
	double BestDist = CameraFollowRangeCm;
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		const double D = FVector::Dist(RigPos, CarTransforms[C].GetLocation());
		if (D < BestDist)
		{
			BestDist = D;
			Best = C;
		}
	}
	// No car in range: ease back to the level's framing (the grid / start-finish straight).
	const FRotator Desired = Best == INDEX_NONE
		? CameraHomeRot
		: (CarTransforms[Best].GetLocation() + FVector(0.0, 0.0, 80.0) - RigPos).Rotation();
	CameraRot = FMath::RInterpTo(CameraRot, Desired, DeltaSeconds, 4.0f);
	Camera->SetActorRotation(CameraRot);
	if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
	{
		const float Want = Best == INDEX_NONE ? CameraHomeFocal
			: FMath::Clamp(static_cast<float>(Cine->Filmback.SensorWidth * (BestDist / 100.0) / CameraFrameWidthM), 24.f, 600.f);
		Cine->CurrentFocalLength = FMath::FInterpTo(Cine->CurrentFocalLength, Want, DeltaSeconds, 2.0f);
	}
}

void ARaceSpectatorGameMode::LogCoordSample(int64 FrameIndex)
{
	if (FrameIndex >= Recording->NumPublished())
	{
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIndex);
	const SimPose& P = F.Body[0];
	const FVector L = SimCoords::ToUeLocation(P.position);
	const FQuat Q = SimCoords::ToUeRotation(P.orientation);
	const FVector Fw = Q.GetForwardVector(), Rt = Q.GetRightVector(), Up = Q.GetUpVector();
	UE_LOG(LogRaceSpectator, Display,
		TEXT("SIMAPP coord frame=%lld sim_pos=%.9g,%.9g,%.9g sim_quat=%.9g,%.9g,%.9g,%.9g ue_loc=%.9g,%.9g,%.9g ue_fwd=%.9g,%.9g,%.9g ue_right=%.9g,%.9g,%.9g ue_up=%.9g,%.9g,%.9g"),
		FrameIndex, P.position[0], P.position[1], P.position[2],
		P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3],
		L.X, L.Y, L.Z, Fw.X, Fw.Y, Fw.Z, Rt.X, Rt.Y, Rt.Z, Up.X, Up.Y, Up.Z);
}

void ARaceSpectatorGameMode::SetCabinMotion(float Value)
{
    if(!FMath::IsFinite(Value)) return;
    CabinMotionStrength=FMath::Clamp(Value,0.f,1.f);
    if(GConfig) GConfig->SetFloat(TEXT("RaceSpectator.Cockpit"),TEXT("MotionStrength"),CabinMotionStrength,GGameUserSettingsIni);
}

void ARaceSpectatorGameMode::ToggleTeamRadio() { RaceAudio.ToggleRadio(); }
void ARaceSpectatorGameMode::ToggleCommentary() { RaceAudio.ToggleCommentary(); }

void ARaceSpectatorGameMode::ToggleRaceAudio()
{
    RaceAudio.ToggleMute();
}
void ARaceSpectatorGameMode::FinishRun()
{
    RaceAudio.Stop();
    RaceAudio.Save();
	Phase = EPhase::Done;
	const double PlayWall = FPlatformTime::Seconds() - PlayWallStart;

	// Determinism evidence: FNV-1a 64 over the recorded body-pose bytes of frames 0..N
	// (same as tools/ue_build/ref_digest.py --mode frames).
	// Without -SimAppSeconds (scripted or interactive runs) every computed frame is hashed.
	const int64 HashFrames = RunSeconds > 0.0
		? FMath::Min<int64>(static_cast<int64>(FMath::RoundToDouble(RunSeconds * SimFrameHz)) + 1, Recording->NumPublished())
		: Recording->NumPublished();
	uint64 Digest = 0xcbf29ce484222325ull;
	int64 NonFinite = 0;
	uint32 Cars = 0;
	for (int64 I = 0; I < HashFrames; ++I)
	{
		const FSimFrame& F = Recording->Get(I);
		Cars = F.CarCount;
		const uint8* Bytes = reinterpret_cast<const uint8*>(F.Body);
		const int64 N = static_cast<int64>(F.CarCount) * sizeof(SimPose);
		for (int64 B = 0; B < N; ++B)
		{
			Digest ^= Bytes[B];
			Digest *= 0x100000001b3ull;
		}
		for (uint32 C = 0; C < F.CarCount; ++C)
		{
			for (double V : F.Body[C].position) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Body[C].orientation) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
		for (uint32 W = 0; W < F.CarCount * 4; ++W)
		{
			for (double V : F.Wheel[W].position) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Wheel[W].orientation) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
	}
	const FSimFrame& Last = Recording->Get(HashFrames - 1);

	ShutdownWorker(); // joins: worker fields below are final
	const double SimSecondsComputed = static_cast<double>(Recording->NumPublished() - 1) / SimFrameHz;
	const double Compute = Worker ? Worker->GetComputeSeconds() : 0.0;

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP abi=%u"), Worker ? Worker->GetAbi() : 0u);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cars=%u"), Cars);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP frames_hashed=%lld last_sim_tick=%llu"), HashFrames, Last.SimTick);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP nan=%lld"), NonFinite);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest=0x%016llx"), Digest);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP worker sim_s=%.2f compute_s=%.2f realtime_factor=%.2f"),
		SimSecondsComputed, Compute, Compute > 0.0 ? SimSecondsComputed / Compute : 0.0);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback race_s=%.2f wall_s=%.2f starved_frames=%d"),
		PlaySeconds, PlayWall, StarvedFrames);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("frame"), FrameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("game"), GameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("render"), RenderMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("gpu"), GpuMs));
	FString Top;
	for (uint32 I = 0; I < FMath::Min<uint32>(5, Last.ClassCount); ++I)
	{
		Top += FString::Printf(TEXT("%s%u"), I ? TEXT(",") : TEXT(""), Last.Classification[I]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP class=%s"), *Top);

	// Passes completed within the hashed range (the worker may have computed further).
	TArray<SimPassEvent> AllPasses;
	if (Worker)
	{
		Worker->CopyPasses(0, AllPasses);
	}
	int32 Shown = 0;
	for (const SimPassEvent& P : AllPasses)
	{
		if (P.tick <= Last.SimTick)
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass tick=%llu car=%u opp=%d"), P.tick, P.car, P.opponent);
			++Shown;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP passes=%d (worker total %d)"), Shown, AllPasses.Num());

	// Finish: the first recorded frame in which the leader has completed TotalLaps.
	int64 FinishFrame = -1;
	if (TotalLaps > 0)
	{
		for (int64 I = 0; I < Recording->NumPublished() && FinishFrame < 0; ++I)
		{
			const FSimFrame& F = Recording->Get(I);
			for (uint32 C = 0; C < F.CarCount; ++C)
			{
				if (F.Status[C].laps >= TotalLaps + GridLineCrossings) { FinishFrame = I; break; }
			}
		}
	}
	FString ReportPath;
    FString GT3Report;
    GT3Report = CmdGT3ReportPath; if(!GT3Report.IsEmpty()) { GT3Effects.WriteReport(GT3Report); }
    FString WetReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppWetVisualReport="),WetReport)) { WetVisuals.WriteReport(WetReport); }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP run_dust bound=%d dust_puffs_seen=%d smoke_puffs_seen=%d peak_puffs=%d"), RaceDust.IsBound()?1:0, RaceDust.DustPuffsSeen(), RaceDust.SmokePuffsSeen(), RaceDust.PuffPeak());
    UE_LOG(LogRaceSpectator, Display, TEXT("%s"), *CourseSmoke.Report());
    FString ModelReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppModelReport="),ModelReport))
    {
        FString Data=TEXT("car,style,body_xscale,axles_m,limiter,peak_rpm,shift_count\n");
        const auto* Models=WheelPlaybackByGameMode.Find(this);
        if(Models && Models->bModelledGT3)
            for(int32 C=0;C<SimMaxCars;++C)
            {
                const int32 S=GT3Cockpit.BodyStyle(C);
                double Peak=0.; int32 Shifts=0, PreviousGear=0;
                for(int64 J=0;J<Recording->NumPublished();++J)
                {
                    const auto& Frame=Recording->Get(J);
                    Peak=FMath::Max(Peak,Frame.EngineRpm[C]);
                    const int32 New=Frame.Gear[C];
                    Shifts+=PreviousGear>0 && New>0 && New!=PreviousGear; PreviousGear=New;
                }
                const auto& F=Recording->Get(0);
                const double W=FVector::DotProduct(
                    SimCoords::ToUeLocation(F.Wheel[C*4].position)-SimCoords::ToUeLocation(F.Wheel[C*4+2].position),
                    SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector())*.01;
                Data+=FString::Printf(TEXT("%d,%d,%.6f,%.6f,%.0f,%.1f,%d\n"),C+1,S,CarTransforms[C].GetScale3D().X,
                    W,Models->Style[S].Limiter,Peak,Shifts);
            }
        FFileHelper::SaveStringToFile(Data,*ModelReport);
    }
    FString CockpitReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppGT3CockpitReport="),CockpitReport)) { GT3Cockpit.WriteReport(CockpitReport); }
    FString BrakeReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppBrakeSmokeReport="),BrakeReport))
    {
        int64 First=INDEX_NONE, Count=0, PeakFrame=INDEX_NONE;
        float Peak=0.f;
        for (int64 I=0; I<Recording->NumPublished(); ++I)
        {
            const auto& F=Recording->Get(I);
            if (F.LockCount && First==INDEX_NONE) First=I;
            Count+=F.LockCount;
            for (int32 E=0; E<F.LockCount; ++E)
                if (F.LockSmoke[E].Level>Peak) {Peak=F.LockSmoke[E].Level; PeakFrame=I;}
        }
        FFileHelper::SaveStringToFile(FString::Printf(TEXT("bound=%d events=%lld first=%lld peak=%f peak_frame=%lld"),
            BrakeLockSmoke.IsBound(),Count,First,Peak,PeakFrame),*BrakeReport);
    }
	FString DustLine;
	if (RaceDust.IsBound() && Recording->NumPublished()>1)
	{
		// Census over the whole recording (read only): how much dust and smoke the race produces.
		const int64 Total=Recording->NumPublished();
		RaceDust.ResetCounters();
		for (int64 F=0; F<Total; F+=15) { RaceDust.Update(*Recording,F,Track,FVector(0,0,5000)); }
		DustLine=FString::Printf(TEXT("run_dust bound=1 dust_puffs=%d smoke_puffs=%d peak_puffs=%d first_dust_frame=%lld first_smoke_frame=%lld dust_st=%.1f,%.1f smoke_st=%.1f,%.1f dust_logged_gravel_share=%.3f\n"),
			RaceDust.DustPuffsSeen(),RaceDust.SmokePuffsSeen(),RaceDust.PuffPeak(),RaceDust.FirstDustFrame(),RaceDust.FirstSmokeFrame(),
			RaceDust.FirstDustST().X,RaceDust.FirstDustST().Y,RaceDust.FirstSmokeST().X,RaceDust.FirstSmokeST().Y,RaceDust.DustLoggedGravelShare());
	}
    FString CrewReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppPitCrewReport="),CrewReport)) { PitCrew.WriteReport(CrewReport); }
    FString ImmersionReport;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppImmersionReport="),ImmersionReport))
    {
        // Immersion ideas 6, 8, 12, 15 and 17 (display and sound only). The census reads the recording.
        int64 YellowFrames=0; int32 YellowPeak=0; TSet<int32> YellowCars;
        TArray<FRaceYellowFlags::FHazard> Hazards;
        for(int64 F=0; F<Recording->NumPublished(); F+=30)
        {
            YellowFlags.Scan(*Recording,F,LeaderFinishFrame,Hazards);
            YellowFrames+=Hazards.Num()>0;
            YellowPeak=FMath::Max(YellowPeak,Hazards.Num());
            for(const auto& H:Hazards) YellowCars.Add(H.Car);
        }
        const FString Head=FString::Printf(TEXT("roster_enabled=%d\nyellow_census_samples_30f=%lld\nyellow_census_peak_cars=%d\nyellow_census_cars=%d\n"),
            RaceRoster::Enabled()?1:0,YellowFrames,YellowPeak,YellowCars.Num());
        FFileHelper::SaveStringToFile(Head+FRaceImpactFx::Census(*Recording)+BattlePip.Report()+RaceAudio.SurroundReport(),*ImmersionReport);
        YellowFlags.WriteReport(ImmersionReport);
        ImpactFx.WriteReport(ImmersionReport);
    }
	if (!(ReportPath = CmdRaceReportPath).IsEmpty())
	{
		const FString Report=FString::Printf(TEXT(
			"cars=%u\nframes=%lld\nfinish_frame=%lld\nhud_finish_frame=%lld\nplay_s=%.3f\n"
			"compute_s=%.3f\nstarved_frames=%d\nnon_finite=%lld\n%s\n%s\n%s\n%s\n"),
			Cars,Recording->NumPublished(),FinishFrame,LeaderFinishFrame,PlaySeconds,Compute,
			StarvedFrames,NonFinite,*Stats(TEXT("frame"),FrameMs),*Stats(TEXT("game"),GameMs),
			*Stats(TEXT("render"),RenderMs),*Stats(TEXT("gpu"),GpuMs));
		FFileHelper::SaveStringToFile(Report+DustLine,*ReportPath);
	}
	if (!InstantReplayReportPath.IsEmpty())
	{
		const FString Summary = FString::Printf(TEXT("replays_started=%d completed=%d interrupted=%d deferred=%d live_end=%.3f\n"),
			InstantReplay.Started, InstantReplay.Completed, InstantReplay.Interrupted, InstantReplay.Deferred, PlaySeconds);
		FFileHelper::SaveStringToFile(Summary + TEXT("race_s,picture_s,swap_s,confirmed_s,car,rival\n") + InstantReplaySamples,
			*InstantReplayReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!LiveCameraReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,picture_s,dt,view_cut,replay,waiting,pause,kind,rig,car,x,y,z,pitch,yaw,roll,focal\n");
		FFileHelper::SaveStringToFile(Heading + LiveCameraReportRows, *LiveCameraReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!BroadcastReportPath.IsEmpty())
	{
		const FString Heading = TEXT("t,car,car2,focus,rival,phase,lens,rig,cut,first_visible,second_visible,x,y,z,yaw,focal\n");
		FFileHelper::SaveStringToFile(Heading + BroadcastReportRows, *BroadcastReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!SightReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,dt,shot_start,kind,rig_kind,rig,car,car2,x,y,z,need_car,need_car2,sight_cm,lift_cm,pos_err_cm,car_s,car_t,car2_s,car2_t\n");
		FFileHelper::SaveStringToFile(Heading + SightReportRows, *SightReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString::Printf(TEXT("queries=%d total_ms=%.3f max_ms=%.3f\n"), SightQueries, SightMsTotal, SightMsMax),
			*(SightReportPath + TEXT(".cost.txt")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString(TEXT("t,rig,rig_kind,car,car2,lift_cm,car_s,car_t,speed,env_cm\n")) + SightQueryRows,
			*(SightReportPath + TEXT(".queries.csv")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!TimingReportPath.IsEmpty())
	{
		// Wall/engine counters precede this tick; subsystem columns measure this tick.
		FString CSV(TEXT("race_s,frame,published,cut,camera,rig,car,waiting,paused,wall_ms,game_ms,render_ms,gpu_ms,scan_ms,parts_ms,director_ms,effects_ms,audio_ms,hud_ms\n"));
		CSV.Reserve(PlaybackTiming.Num() * 128);
		for (const FPlaybackTiming& P : PlaybackTiming)
		{
			CSV += FString::Printf(TEXT("%.5f,%d,%d,%d,%d,%d,%d,%d,%d,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f,%.4f\n"),
				P.RaceT, P.Frame, P.Published, int32(P.bCut), P.Camera, P.Rig, P.Car, int32(P.bWaiting), int32(P.bPaused),
				P.Wall, P.Game, P.Render, P.GPU, P.Scan, P.Parts, P.Director, P.Effects, P.Audio, P.HUD);
		}
		FFileHelper::SaveStringToFile(CSV, *TimingReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP finish_frame=%lld hud_finish_frame=%lld"), FinishFrame, LeaderFinishFrame);
	if (bUseDirector)
	{
		int32 SwapPlayed = 0, SwapSeen = 0, DonePlayed = 0, DoneSeen = 0;
		for (int32 I = 0; I < PassSeen.Num(); ++I)
		{
			const uint8 B = PassSeen[I];
			SwapPlayed += (B & 1) ? 1 : 0; SwapSeen += (B & 2) ? 1 : 0;
			DonePlayed += (B & 4) ? 1 : 0; DoneSeen += (B & 8) ? 1 : 0;
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass_cover car=%d opp=%d swap_t=%.2f done_t=%.2f swap_played=%d swap_seen=%d done_played=%d done_seen=%d"),
				DirPasses[I].Car, DirPasses[I].Opp, DirPasses[I].SwapT, DirPasses[I].DoneT, (B & 1) ? 1 : 0, (B & 2) ? 1 : 0, (B & 4) ? 1 : 0, (B & 8) ? 1 : 0);
		}
		{
			int32 DistinctCars = 0;
			for (double A : AirByCar) { DistinctCars += A >= 3.0 ? 1 : 0; }
			int32 Seen = 0;
			for (uint8 B : IncidentSeen) { Seen += B ? 1 : 0; }
			int32 ByKind[5] = {0, 0, 0, 0, 0};
			for (const FDirectorIncident& E : Incidents) { ++ByKind[E.bMinor ? 4 : FMath::Min<int32>(E.Kind, 3)]; }
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_kinds off=%d spin=%d slow=%d retired=%d minor_off=%d ref_ready_t=%.1f"),
				ByKind[0], ByKind[1], ByKind[2], ByKind[3], ByKind[4], RefReadyT);
			const double Race = FMath::Max(AirRace, 1e-9);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_air version=%s race_s=%.1f battle_avail=%.3f air_battle=%.3f air_leader=%.3f air_onboard=%.3f distinct_cars=%d pingpong=%d mean_shot_s=%.2f wide_shots=%d wide_early=%d incidents=%d incident_seen=%d"),
				TEXT("v1"), AirRace, AirBattleAvail / Race, AirBattle / Race, AirLeader / Race, AirOnboard / Race,
				DistinctCars, AirPingPong, AirShots > 0 ? AirShotSum / AirShots : 0.0, AirWide, AirWideEarly, Incidents.Num(), Seen);
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director cuts=%d short_cuts=%d shortest_cut_shot_s=%.2f longest_shot_s=%.2f pass_swap_seen=%d/%d pass_done_seen=%d/%d"),
			CutsCounted, CutsShort, CutsCounted > 0 ? ShortestCutShot : 0.0, LongestShot, SwapSeen, SwapPlayed, DoneSeen, DonePlayed);
	}
	{
		FString Flags;
		for (int32 C = 0; C < SimMaxCars; ++C)
		{
			Flags += FString::Printf(TEXT("%s%lld"), C ? TEXT(",") : TEXT(""), FlagFrame[C]);
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP flag_frames=%s"), *Flags);
	}
	for (int64 Frame : {int64(600), int64(3000), int64(9000)})
	{
		LogCoordSample(Frame);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP done exit=0"));
	FPlatformMisc::RequestExitWithStatus(false, 0);
}

void ARaceSpectatorGameMode::Fail(const FString& What, int32 ExitCode)
{
	if (BroadcastIntro) TraceBroadcastIntro(TEXT("failed"));
	RemoveBroadcastIntro();
	Phase = EPhase::Done;
	UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP error %s"), *What);
	if (!FApp::IsUnattended())
	{
		// A double-clicked package has no console: say why it is closing and where the log is.
		FMessageDialog::Open(EAppMsgType::Ok, FText::FromString(FString::Printf(
			TEXT("Race Spectator cannot start:\n%s\n\nLog: %s"), *What,
			*FPaths::ConvertRelativePathToFull(FPaths::ProjectLogDir()))));
	}
	ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, static_cast<uint8>(ExitCode));
}

void ARaceSpectatorGameMode::ShutdownWorker()
{
	if (Worker)
	{
		Worker->StopAndJoin();
	}
}

void ARaceSpectatorGameMode::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
    LeaveSeries();
    StudioShadows(false);
    GT3RearView.Stop(GetWorld());
    BattlePip.Stop();
    CloseStartMenuPrompt(false);
    if(SettingsPanel) CloseSettings(false);
    RaceAudio.Stop();
    PitCrew.Stop();
    if (GEngine && GEngine->GameViewport && GarageOverlay.IsValid())
    {
        // Its text lambdas capture this game mode: leaving it up across a level reload crashes in Prepass.
        GEngine->GameViewport->RemoveViewportWidgetContent(GarageOverlay.ToSharedRef());
    }
    GarageOverlay.Reset();
    HideLoading(); // the next world draws its own card from its first tick
	WheelPlaybackByGameMode.Remove(this);
	RemoveStartMenu();
	RemoveBroadcastIntro();
	if (Hud && GEngine && GEngine->GameViewport)
	{
		GEngine->GameViewport->RemoveViewportWidgetContent(Hud.ToSharedRef());
	}
	Hud.Reset();
	if (HudActivityWatcher.IsValid())
	{
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().UnregisterInputPreProcessor(HudActivityWatcher);
		HudActivityWatcher.Reset();
	}
	ShutdownWorker();
	Worker.Reset();
	Recording.Reset(); // after the join: nothing reads or writes it any more
	Super::EndPlay(EndPlayReason);
}

// --- M4: track, camera rigs and the director --------------------------------------------

namespace
{
	constexpr float TracksideFrameWidthM = 16.f; // long lens: hold about this much road width on the car
	constexpr float ChaseFocal = 28.f;
	constexpr float OnboardFocal = 16.f;
	constexpr double MaxVisibleM = 600.0;
	constexpr double MinCarScreenShare = 0.02; // a 4.7 m car must span at least 2 % of the frame width
}

bool ARaceSpectatorGameMode::SetupTrackAndRigs()
{
	const FString Assets = SimAssetsDir();
	FString Error;
	if (!Track.Load(Assets / TEXT("tracks/aoyama_ring.frames.json"), Error) || !SpawnTrackMesh(GetWorld(), Track, Error, bRaceRain, bCmdVenueWalls))
	{
		Fail(FString::Printf(TEXT("track: %s"), *Error), 3);
		return false;
	}

    FString VenueProbeFile;
    FParse::Value(FCommandLine::Get(),TEXT("SimAppVenueProbe="),VenueProbeFile);
    auto MarkVenue = [&](const TCHAR* Step) {
        if (!VenueProbeFile.IsEmpty())
            FFileHelper::SaveStringToFile(FString(Step)+TEXT("\n"), *VenueProbeFile,
                FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
    };
    if (bCmdVenueWalls &&
        !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoVenueScenery")))
    {
        MarkVenue(TEXT("terrain-start"));
        const bool bPolish = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoVenuePolish"));
        if (!VenueScene.Build(GetWorld(), Track,bPolish))
        {
            Fail(TEXT("cannot create Aoyama background terrain"), 3);
            return false;
        }
        MarkVenue(TEXT("terrain-ready"));
        bVenueSight = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoVenueSight"));
        FString PitJson;
        if (!FFileHelper::LoadFileToString(PitJson, *(Assets / TEXT("tracks/aoyama_ring.pit.json"))) ||
            !VenueFacilities.Build(GetWorld(),Track,VenueScene,PitJson,bPolish,VenueMotion::WindDirection(Seed)))
        {
            MarkVenue(TEXT("facilities-failed"));
            Fail(TEXT("cannot create Aoyama trackside facilities"),3);
            return false;
        }
        MarkVenue(bPolish ? TEXT("facilities-polished") : TEXT("facilities-baseline"));
        MarkVenue(TEXT("facilities-ready"));
        if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
            VenueScreens.Build(GetWorld(),Track,VenueScene);
        VenueWind.Begin(GetWorld(),Seed);
        if (!bRoadRace || (TotalLaps==8 && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPitCrew"))))
        {
            const bool bCrewReady=PitCrew.Build(GetWorld(),Track,PitJson,bFormulaRace,TotalLaps==8,bRoadRace,Assets);
            if (bRoadRace && !bCrewReady) { Fail(TEXT("cannot prepare Road Sport pit crew"),3); return false; }
        }
        if (!SpawnVenueRoadDetail(GetWorld(),Track,VenueScene))
        {
            MarkVenue(TEXT("road-markings-failed"));
            Fail(TEXT("cannot create Aoyama road markings"),3);
            return false;
        }
        MarkVenue(TEXT("road-markings-ready"));
    }

	FString Text;
	TSharedPtr<FJsonObject> Root;
	const FString RigPath = Assets / TEXT("tracks/aoyama_ring.cameras.json");
	if (!FFileHelper::LoadFileToString(Text, *RigPath)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid())
	{
		Fail(FString::Printf(TEXT("cannot read %s"), *RigPath), 3);
		return false;
	}
	for (const TSharedPtr<FJsonValue>& V : Root->GetArrayField(TEXT("cameras")))
	{
		const TSharedPtr<FJsonObject>& C = V->AsObject();
		const double S = C->GetNumberField(TEXT("s"));
		RigS.Add(S);
		const double Lateral = C->GetNumberField(TEXT("t"));
		RigLoc.Add(Track.ToUe(S, Lateral, C->GetNumberField(TEXT("height"))));
		LowRigLoc.Add(Track.ToUe(S, Lateral, 2.9));
	}
	Director->SetRigs(RigS, Track.Length);
	if (bRigSight && bVenueSight)
	{
		// Rig choice and the tripod lift see the same wall/hill model, along the shot's path.
		Director->SetRigSight([this](int32 Rig, EBroadcastRig Kind, int32 Car, int32 Car2, double T) -> double
		{
			const TArray<FVector>& Eyes = Kind == EBroadcastRig::LowFixed ? LowRigLoc : RigLoc;
			const double Begin = FPlatformTime::Seconds();
			double Road = 0.0;
			const double Lift = Eyes.IsValidIndex(Rig) ? SightLift(Eyes[Rig], Rig, Car, Car2, T, &Road) : 0.0;
			const double Ms = (FPlatformTime::Seconds() - Begin) * 1000.0;
			SightMsTotal += Ms;
			SightMsMax = FMath::Max(SightMsMax, Ms);
			++SightQueries;
			if (!SightReportPath.IsEmpty() && Recording && Recording->NumPublished() > 0)
			{
				const SimCarStatus* S = FindStatus(Recording->Get(FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)),
					0, Recording->NumPublished() - 1)), static_cast<uint32>(FMath::Max(Car, 0)));
				SightQueryRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%.0f,%.1f,%.2f,%.1f,%.0f\n"), T, Rig, int32(Kind), Car, Car2, Lift,
					S ? S->s : -1.0, S ? S->t : 0.0, S ? S->speed_mps : 0.0, Road);
			}
			return Lift;
		});
	}

	FActorSpawnParameters Params;
	Params.Name = TEXT("AppCam");
	AppCam = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, Params);
	if (!AppCam)
	{
		Fail(TEXT("cannot spawn the app camera"), 3);
		return false;
	}
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
		Cine->Filmback.SensorWidth = 23.76f;  // 16:9 so the frame is the viewport, no letterbox
		Cine->Filmback.SensorHeight = 13.365f;
		Cine->LensSettings.MinFocalLength = 10.f;
		Cine->LensSettings.MaxFocalLength = 1200.f;
        if (GaragePhotoCamera.bEnabled)
        {
            const auto& Photo = GaragePhotoCamera;
            ConfigureGaragePhotoLens(*Cine, Photo);
            UE_LOG(LogRaceSpectator, Display,
                TEXT("SIMAPP garage photo %s raster=%dx%d eye=%s rot=%s ortho_cm=%.3f focal_px=%.3f principal=(%.3f,%.3f)"),
                Photo.bOrtho ? TEXT("ortho") : TEXT("persp"), Photo.Width, Photo.Height,
                *Photo.Eye.ToString(), *Photo.Rotation.ToString(), Photo.OrthoWidthCm,
                Photo.FocalPx, Photo.PrincipalPx.X, Photo.PrincipalPx.Y);
        }
	}
	// Sector bounds for the display-only sector scan: the track's splits plus S/F.
	LapSectorBounds.Reset();
	LapSectorSfIdx = INDEX_NONE;
	LapSectorCount = 0;
	if (Track.Length > 0.0 && !Track.SectorSplits.IsEmpty())
	{
		for (const double F : Track.SectorSplits)
		{
			LapSectorBounds.Add(F * Track.Length);
		}
		double Sf = FMath::Fmod(Track.StartFinishS, Track.Length);
		if (Sf < 0.0) { Sf += Track.Length; }
		LapSectorBounds.Add(Sf);
		LapSectorBounds.Sort();
		TArray<double> Unique;
		for (const double B : LapSectorBounds)
		{
			if (Unique.IsEmpty() || FMath::Abs(B - Unique.Last()) > 1e-6) { Unique.Add(B); }
		}
		LapSectorBounds = Unique;
		LapSectorCount = LapSectorBounds.Num();
		for (int32 I = 0; I < LapSectorCount; ++I)
		{
			if (FMath::Abs(LapSectorBounds[I] - Sf) <= 1e-6) { LapSectorSfIdx = I; }
		}
		if (LapSectorSfIdx == INDEX_NONE)
		{
			LapSectorBounds.Reset();
			LapSectorCount = 0;
		}
	}

	// Track-map centreline, normalized once (stations are sim x/z on the ground plane).
	MapLinePts.Reset();
	bMapReady = false;
	if (Track.Stations.Num() >= 2 && Track.Length > 0.0)
	{
		double MinX = TNumericLimits<double>::Max(), MaxX = -MinX, MinZ = MinX, MaxZ = -MinX;
		for (const FTrackStation& St : Track.Stations)
		{
			MinX = FMath::Min(MinX, St.Pos.X); MaxX = FMath::Max(MaxX, St.Pos.X);
			MinZ = FMath::Min(MinZ, St.Pos.Z); MaxZ = FMath::Max(MaxZ, St.Pos.Z);
		}
		const double PadX = (MaxX - MinX) * 0.04, PadZ = (MaxZ - MinZ) * 0.04;
		MapMinX = MinX - PadX;
		MapMinZ = MinZ - PadZ;
		MapInvX = 1.0 / FMath::Max(1.0, (MaxX - MinX) + 2.0 * PadX);
		MapInvZ = 1.0 / FMath::Max(1.0, (MaxZ - MinZ) + 2.0 * PadZ);
		const int32 Stride = FMath::Max(1, Track.Stations.Num() / 360);
		for (int32 I = 0; I < Track.Stations.Num(); I += Stride)
		{
			const FTrackStation& St = Track.Stations[I];
			MapLinePts.Add(FVector2D((St.Pos.X - MapMinX) * MapInvX, (St.Pos.Z - MapMinZ) * MapInvZ));
		}
		bMapReady = MapLinePts.Num() >= 2;
	}

	// PiP camera + capture target (held at the subject car's onboard pose each frame).
	{
		FActorSpawnParameters PipParams;
		PipParams.Name = TEXT("PipCam");
		PipCamActor = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, PipParams);
		PipRT = NewObject<UTextureRenderTarget2D>(this);
		if (PipCamActor.IsValid() && PipRT.IsValid())
		{
			PipRT->InitCustomFormat(640, 360, PF_B8G8R8A8, false);
			PipRT->UpdateResource();
			PipCapture = NewObject<USceneCaptureComponent2D>(PipCamActor.Get());
			PipCapture->SetupAttachment(PipCamActor->GetRootComponent());
			PipCapture->RegisterComponent();
			PipCapture->TextureTarget = PipRT.Get();
			PipCapture->CaptureSource = SCS_FinalColorLDR;
			PipCapture->FOVAngle = 55.f;
			PipCapture->bCaptureEveryFrame = false;
			PipCapture->bCaptureOnMovement = false;
			// Same lean setup as FRaceBattlePip: without it every capture is a full second view (shadows, Lumen).
			PipCapture->bAlwaysPersistRenderingState = false;
			PipCapture->MaxViewDistanceOverride = 12000.f;
			PipCapture->LODDistanceFactor = 2.f;
			PipCapture->ShowFlags.SetDynamicShadows(false);
			PipCapture->ShowFlags.SetMotionBlur(false);
			PipCapture->ShowFlags.SetEyeAdaptation(false);
			PipCapture->ShowFlags.SetBloom(false);
			PipCapture->ShowFlags.SetScreenSpaceReflections(false);
			PipCapture->ShowFlags.SetAmbientOcclusion(false);
			PipCapture->ShowFlags.SetVolumetricFog(false);
			PipCapture->PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod = true;
			PipCapture->PostProcessSettings.DynamicGlobalIlluminationMethod = EDynamicGlobalIlluminationMethod::None;
			PipCapture->PostProcessSettings.bOverride_ReflectionMethod = true;
			PipCapture->PostProcessSettings.ReflectionMethod = EReflectionMethod::None;
			PipCapture->PostProcessBlendWeight = 1.f;
		}
		else
		{
			PipCamActor.Reset();
			PipCapture.Reset();
			PipRT.Reset();
			bPipEnabled = false;
		}
	}

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP rigs=%d lap_m=%.1f sectors=%d map=%d pip=%d"), RigS.Num(), Track.Length,
		LapSectorCount, bMapReady ? 1 : 0, PipCamActor.IsValid() ? 1 : 0);
	return true;
}

void ARaceSpectatorGameMode::BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out)
{
	const FSimFrame& F = Recording->Get(FrameIdx);
	Out.T = PlaySeconds;
	Out.CarS.Init(0.0, SimMaxCars);
	Out.Traffic.SetNum(SimMaxCars);
	const int64 PitAgo = FrameIdx - 6 * SimFrameHz;
	const FSimFrame* BeforePit = PitAgo >= 0 ? &Recording->Get(PitAgo) : nullptr;
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const auto& S = F.Status[I];
		if (S.car >= static_cast<uint32>(SimMaxCars)) continue;
		Out.CarS[S.car] = S.s;
		{
			auto& C = Out.Traffic[S.car];
			// S may be wrapped or unwrapped depending on the sim's track projection.
			const double Local = FMath::Fmod(FMath::Fmod(S.s, Track.Length) + Track.Length, Track.Length);
			C.ProgressM = static_cast<double>(S.laps) * Track.Length + Local;
			C.LateralM = S.t;
			C.SpeedMps = S.speed_mps;
			C.Position = static_cast<int32>(S.position);
			C.Pit = static_cast<uint8>(S.pit_phase);
			C.bRunning = S.run_state == SIM_RUN_RUNNING;
			if (C.Pit == SIM_PIT_IN_LANE || C.Pit == SIM_PIT_STATIONARY)
			{
				FVector Eye, Aim;
				C.bPitCrewReady = PitCrew.Camera(S.car, Eye, Aim, false);
			}
			const auto* Old = BeforePit ? FindStatus(*BeforePit, S.car) : nullptr;
			C.PitAgo = Old ? static_cast<uint8>(Old->pit_phase) : C.Pit;
		}
	}
	for (uint32 I = 0; I < F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		// Order indexes Traffic and CarS (SimMaxCars long) in the director: skip ids outside, as the status loop does.
		if (Car >= static_cast<uint32>(SimMaxCars)) continue;
		const SimCarStatus* S = FindStatus(F, Car);
		Out.Order.Add(static_cast<int32>(Car));
		Out.RunningByPos.Add(S && S->run_state == SIM_RUN_RUNNING);
		Out.IntervalByPos.Add(I > 0 && S ? TimeBehind(FrameIdx, F.Classification[I - 1], *S) : std::numeric_limits<double>::quiet_NaN());
		Out.PitPhaseByPos.Add(S ? static_cast<uint8>(S->pit_phase) : 0);
		Out.RunStateByPos.Add(S ? static_cast<uint8>(S->run_state) : 0);
		{
			// The same pair 5 s earlier (v1 closing rate).
			const int64 Ago = FrameIdx - 5 * SimFrameHz;
			const SimCarStatus* SA = Ago >= 0 ? FindStatus(Recording->Get(Ago), Car) : nullptr;
			Out.IntervalAgoByPos.Add(I > 0 && SA ? TimeBehind(Ago, F.Classification[I - 1], *SA) : std::numeric_limits<double>::quiet_NaN());
		}
	}
    Out.ComparePitA=PitCompareView.A;
    Out.ComparePitB=PitCompareView.B;
    Out.ComparePitStage=static_cast<uint8>(PitCompareView.Stage);
    Out.bComparePitALeads=PitCompareView.After>=0.;
	Out.Passes = DirPasses;
	Out.Incidents = Incidents;
	Out.bPreGreen = F.GreenTick == TNumericLimits<uint64>::Max() || F.SimTick < F.GreenTick;
	Out.GreenT = FMath::Max(GreenT, 0.0);

	// The finish: from the leader's last lap with 12 s or less to the line until 4 s after the flag.
	if (F.ClassCount > 0 && TotalLaps > 0 && Track.Length > 0.0)
	{
		const uint32 Lead = F.Classification[0];
		const SimCarStatus* S = FindStatus(F, Lead);
		bool bFinish = false;
		if (LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame)
		{
			bFinish = FrameIdx <= LeaderFinishFrame + 4 * SimFrameHz;
		}
		else if (S && S->run_state == SIM_RUN_RUNNING && RacingLaps(S->laps) + 1 == TotalLaps)
		{
			const double Local = FMath::Fmod(FMath::Fmod(S->s, Track.Length) + Track.Length, Track.Length);
			bFinish = (Track.Length - Local) / FMath::Max(1.0, static_cast<double>(S->speed_mps)) <= 12.0;
		}
		if (bFinish)
		{
			Out.FinishCar = static_cast<int32>(Lead);
			if (Out.IntervalByPos.IsValidIndex(1) && FMath::IsFinite(Out.IntervalByPos[1]) && Out.IntervalByPos[1] < 1.5)
			{
				Out.FinishCar2 = static_cast<int32>(F.Classification[1]);
			}
		}
	}
}

void ARaceSpectatorGameMode::ScanIncidents()
{
	// Director v1: incidents found in the recording, frame by frame as it is published (the same
	// for every playback, so seeking shows the same facts). Read-only.
	if (Track.Stations.Num() < 2)
	{
		return;
	}
	if (RefBins.Num() == 0)
	{
		RefBins.SetNum(FMath::Max(1, FMath::CeilToInt32(Track.Length / RefBinM)));
	}
	const int64 Published = Recording->NumPublished();
	for (; IncidentScanned < Published; ++IncidentScanned)
	{
		const FSimFrame& F = Recording->Get(IncidentScanned);
		const double T = static_cast<double>(IncidentScanned) / SimFrameHz;
		const int32 N = FMath::Min<int32>(static_cast<int32>(F.CarCount), SimMaxCars);
		if (GreenT < 0.0)
		{
			for (int32 C = 0; C < N; ++C)
			{
				if (F.Status[C].speed_mps > 1.0) { GreenT = T; break; }
			}
			if (GreenT < 0.0) { continue; }
		}
		for (int32 C = 0; C < N; ++C)
		{
			const SimCarStatus& S = F.Status[C];
			const uint32 Car = S.car;
			if (Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (S.run_state != SIM_RUN_RUNNING)
			{
				if (LastRunState[Car] == SIM_RUN_RUNNING)
				{
					Incidents.Add({T, T + 8.0, static_cast<int32>(Car), 3});
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=retired"), T, Car);
					IncidentNotes.Add({IncidentScanned, static_cast<int32>(Car), FRaceIncidentNote::Retired, false, static_cast<uint8>(S.dnf_reason)});
				}
				LastRunState[Car] = S.run_state;
				IncidentOpen[Car] = false;
				continue;
			}
			LastRunState[Car] = S.run_state;
			const FTrackStation St = Track.At(S.s);
			// The normal speed at this place: median of every car's entry speed into this 10 m bin
			// (64-sample ring, forward scan only, so the same recording gives the same answer).
			const int32 Bin = FMath::Clamp(static_cast<int32>(FMath::Fmod(FMath::Fmod(S.s, Track.Length) + Track.Length, Track.Length) / RefBinM), 0, RefBins.Num() - 1);
			const bool bRacing = S.pit_phase == SIM_PIT_RACING;
			if (bRacing && Bin != RefLastBin[Car])
			{
				FRefBin& RB = RefBins[Bin];
				if (RB.Samples.Num() < 64) { RB.Samples.Add(S.speed_mps); }
				else { RB.Samples[RB.Next] = S.speed_mps; }
				RB.Next = (RB.Next + 1) % 64;
				++RB.Count;
				TArray<double> Sorted = RB.Samples;
				Sorted.Sort();
				RB.Median = Sorted[Sorted.Num() / 2];
				if (RB.Count == 24) { ++RefBinsReady; }
				if (RefBinsReady == RefBins.Num() && RefReadyT < 0.0)
				{
					RefReadyT = T;
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_ref ready_t=%.2f bins=%d"), T, RefBins.Num());
				}
			}
			RefLastBin[Car] = Bin;
			const FRefBin& Ref = RefBins[Bin];
			const bool bRef = Ref.Count >= 24 && Ref.Median > 1.0;
			const double Width = S.t > 0.0 ? St.WidthLeft : St.WidthRight;
			OffRun[Car] = FMath::Abs(S.t) > Width + 1.0 ? OffRun[Car] + 1 : 0;
			// The pit road lies outside the track width: a car pitting (or on the pit road) is not off.
			if (!bRacing) { OffRun[Car] = 0; }
			const bool bOff = OffRun[Car] >= SimFrameHz / 2;
			// Heading against the track direction (sim frame: body +X is forward).
			const FVector3d Tan = (Track.At(S.s + 0.5).Pos - Track.At(S.s - 0.5).Pos).GetSafeNormal();
			const SimPose& P = F.Body[C]; // same array index as F.Status[C] (spawn order)
			const FQuat4d Q(P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3]);
			const FVector3d Fwd = Q.RotateVector(FVector3d(1.0, 0.0, 0.0));
			const double Yaw = FMath::Atan2(FVector3d::DotProduct(Fwd, St.Lateral), FVector3d::DotProduct(Fwd, Tan));
			const bool bSpin = bRacing && FMath::Abs(Yaw) > 0.8;
			const bool bSlowNow = T >= GreenT + 20.0 && bRacing && bRef && S.speed_mps < 0.6 * Ref.Median;
			SlowRun[Car] = bSlowNow ? SlowRun[Car] + 1 : 0;
			const bool bSlow = SlowRun[Car] >= SimFrameHz;
			const bool bOffSlow = bRef && S.speed_mps < 0.8 * Ref.Median;
			const bool bActive = bOff || bSpin || bSlow;
			if (bActive && !IncidentOpen[Car])
			{
				const uint8 Kind = bSpin ? 1 : bSlow ? 2 : 0;
				const bool bMinor = Kind == 0 && !bOffSlow;
				const int32 Last = LastIncident[Car];
				if (Last != INDEX_NONE && Incidents[Last].Kind != 3 && T - Incidents[Last].EndT <= 10.0)
				{
					Incidents[Last].EndT = T; // the same incident continues
					if (!bMinor && Incidents[Last].bMinor)
					{
						Incidents[Last].bMinor = false;
						Incidents[Last].Kind = Kind;
					}
				}
				else
				{
					const double Start = Kind == 0 ? T - 0.5 : Kind == 2 ? T - 1.0 : T;
					FDirectorIncident E{Start, T, static_cast<int32>(Car), Kind};
					E.bMinor = bMinor;
					LastIncident[Car] = Incidents.Add(E);
					static const TCHAR* Kinds[] = {TEXT("off"), TEXT("spin"), TEXT("slow")};
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=%s minor=%d"), Start, Car, Kinds[Kind], bMinor ? 1 : 0);
				}
			}
			if (bActive && LastIncident[Car] != INDEX_NONE)
			{
				Incidents[LastIncident[Car]].EndT = T;
			}
			// Commentary notes: each thing that happens inside one activation, once, when it first shows.
			{
				uint8& Noted = IncidentNoted[Car];
				const auto Note = [&](uint8 Bit, uint8 Kind, bool bMinor)
				{
					Noted |= Bit;
					IncidentNotes.Add({IncidentScanned, static_cast<int32>(Car), Kind, bMinor, 0});
				};
				if (bActive)
				{
					if (bOff && !(Noted & 1)) { Note(1, FRaceIncidentNote::Off, !bOffSlow); }
					if (bSpin && !(Noted & 2)) { Note(2, FRaceIncidentNote::Spin, false); }
					if (bSlow && !(Noted & 4)) { Note(4, FRaceIncidentNote::Slow, false); }
					if (FMath::Abs(Yaw) >= 1.57 && !(Noted & 8)) { Note(8, FRaceIncidentNote::Turned, false); }
				}
				else if (Noted)
				{
					Note(0, FRaceIncidentNote::End, false);
					Noted = 0;
				}
			}
			IncidentOpen[Car] = bActive;
		}
		NoteContactsAndYellows(F, N);
	}
	IncidentSeen.SetNumZeroed(Incidents.Num());
}

void ARaceSpectatorGameMode::NoteContactsAndYellows(const FSimFrame& F, int32 N)
{
	// Common gaps item 3 (docs/commentary-common-gaps.md), for the commentary only. A new car/car touch: the
	// solver keeps the strongest contact so far for each car, so a new one shows as a change in it (the same
	// test as RaceImpactFx). The other car is the nearest running car within 8 m along and 3.5 m across.
	if (IncidentScanned >= 1 && Track.Length > 0.0)
	{
		const FSimFrame& E = Recording->Get(IncidentScanned - 1);
		for (int32 C = 0; C < N; ++C)
		{
			const FSimGrime& G = F.Grime[C];
			const FSimGrime& H = E.Grime[C];
			if (G.Scuff == 0 || (G.Scuff == H.Scuff && G.ContactX == H.ContactX && G.ContactY == H.ContactY && G.ContactZ == H.ContactZ))
			{
				continue;
			}
			const SimCarStatus& S = F.Status[C];
			if (S.run_state != SIM_RUN_RUNNING || S.car >= static_cast<uint32>(SimMaxCars)) { continue; }
			int32 Other = INDEX_NONE;
			double Best = TNumericLimits<double>::Max();
			for (int32 J = 0; J < N; ++J)
			{
				const SimCarStatus& O = F.Status[J];
				if (J == C || O.run_state != SIM_RUN_RUNNING || O.car >= static_cast<uint32>(SimMaxCars)) { continue; }
				double D = FMath::Fmod(O.s - S.s, Track.Length);
				if (D > Track.Length * 0.5) { D -= Track.Length; }
				else if (D < -Track.Length * 0.5) { D += Track.Length; }
				const double Across = FMath::Abs(O.t - S.t);
				if (FMath::Abs(D) < 8.0 && Across < 3.5 && FMath::Abs(D) + Across < Best) { Best = FMath::Abs(D) + Across; Other = J; }
			}
			if (Other == INDEX_NONE) { continue; }
			const int32 Car = static_cast<int32>(S.car), Car2 = static_cast<int32>(F.Status[Other].car);
			const int32 Key = FMath::Min(Car, Car2) * SimMaxCars + FMath::Max(Car, Car2);
			const int64* Last = ContactNoted.Find(Key);
			if (Last && IncidentScanned - *Last < 10 * SimFrameHz) { continue; }
			ContactNoted.Add(Key, IncidentScanned);
			FRaceIncidentNote Note{IncidentScanned, Car, FRaceIncidentNote::Contact, false, 0};
			Note.Car2 = Car2;
			IncidentNotes.Add(Note);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident frame=%lld car=%d car2=%d kind=contact"), IncidentScanned, Car, Car2);
		}
	}
	// A car the yellow-flag display starts to show as stopped (the same scan as the flags themselves).
	YellowFlags.Scan(*Recording, IncidentScanned, LeaderFinishFrame, YellowScratch);
	uint32 Now = 0;
	for (const FRaceYellowFlags::FHazard& H : YellowScratch)
	{
		if (H.Car >= 0 && H.Car < 32) { Now |= 1u << H.Car; }
	}
	for (int32 Car = 0; Car < 32; ++Car)
	{
		if ((Now & ~YellowNoted) & (1u << Car))
		{
			IncidentNotes.Add({IncidentScanned, Car, FRaceIncidentNote::Yellow, false, 0});
		}
	}
	YellowNoted = Now;
}

void ARaceSpectatorGameMode::AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted)
{
	// Evidence for docs/director-v1.md rows A5-A11, measured independently of the director's own
	// labels, from green to the leader's chequered flag, in race time while playing.
	const FShot& Shot = Director->Shot();
	if (bNewShot && bCounted && !Shot.Story.IsEmpty())
	{
		const double* SE = AirStoryEnd.Find(Shot.Story);
		const double* CE = AirCarEnd.Find(Shot.Car);
		const bool bBack = (SE && In.T - *SE < 10.0) || (CE && In.T - *CE < 10.0);
		AirPingPong += bBack && !Shot.bUrgent && Director->Previous().Story != Shot.Story ? 1 : 0;
	}
	if (bNewShot && bCounted)
	{
		const FShot& P = Director->Previous();
		if (P.Story != Shot.Story)
		{
			AirStoryEnd.Add(P.Story, In.T);
			AirCarEnd.Add(P.Car, In.T);
		}
		AirShotSum += Shot.StartT - P.StartT;
		++AirShots;
	}
	if (bNewShot && Shot.bWide)
	{
		++AirWide;
		AirWideEarly += GreenT >= 0.0 && In.T <= GreenT + 25.0 ? 1 : 0;
	}
	const double Dt = static_cast<double>(GetWorld()->GetDeltaSeconds()) * (bPaused ? 0.0 : Speed);
	const bool bRacing = GreenT >= 0.0 && In.T >= GreenT && (LeaderFinishFrame < 0 || In.T * SimFrameHz < LeaderFinishFrame);
	if (Dt <= 0.0 || !bRacing || Director->IsManual())
	{
		return;
	}
	AirRace += Dt;
	TArray<double> Ahead, Behind;
	Ahead.Init(NAN, SimMaxCars);
	Behind.Init(NAN, SimMaxCars);
	bool bAvail = false;
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		const double G = In.IntervalByPos[Pos];
		if (!In.RunningByPos[Pos] || !In.RunningByPos[Pos - 1]) { continue; }
		Ahead[In.Order[Pos]] = G;
		Behind[In.Order[Pos - 1]] = G;
		bAvail |= FMath::IsFinite(G) && G < 1.0;
	}
	auto Close = [&](int32 Car)
	{
		return Car >= 0 && Car < SimMaxCars && ((FMath::IsFinite(Ahead[Car]) && Ahead[Car] < 1.0) || (FMath::IsFinite(Behind[Car]) && Behind[Car] < 1.0));
	};
	bool bPassWin = false;
	for (const FDirectorPass& P : DirPasses)
	{
		const bool bOpen = (In.T >= P.SwapT - 4.0 && In.T <= P.SwapT + 2.0) || FMath::Abs(In.T - P.DoneT) <= 2.0;
		bPassWin |= bOpen && (Shot.Car == P.Car || Shot.Car == P.Opp || Shot.Car2 == P.Car || Shot.Car2 == P.Opp);
	}
	const bool bBattle = Close(Shot.Car) || Close(Shot.Car2) || bPassWin;
	AirBattleAvail += bAvail ? Dt : 0.0;
	AirBattle += bBattle ? Dt : 0.0;
	AirLeader += In.Order.Num() > 0 && Shot.Car == In.Order[0] && !bBattle ? Dt : 0.0;
	AirOnboard += Shot.Kind == ECamKind::Onboard ? Dt : 0.0;
	if (AirByCar.IsValidIndex(Shot.Car)) { AirByCar[Shot.Car] += Dt; }
	for (int32 I = 0; I < Incidents.Num() && I < IncidentSeen.Num(); ++I)
	{
		IncidentSeen[I] |= Shot.Car == Incidents[I].Car && FMath::Abs(In.T - Incidents[I].StartT) <= 3.0 ? 1 : 0;
	}
}

void ARaceSpectatorGameMode::RecordOnAir(int64 Frame)
{
	const FShot& S = Director->Shot();
	const auto& Before = OnAirRing[NewestOnAir >= 0 ? NewestOnAir % OnAirRingSize : 0];
	if (RaceAudio.HasVoiceReport() && (NewestOnAir < 0 || Before.Car != S.Car || Before.Car2 != S.Car2 || Before.ObjectId != S.ObjectId || Before.StartT != S.StartT))
	{
		RaceAudio.TraceShot(Frame, S.Car, S.Car2, S.ObjectId, int32(S.Kind), S.Story);
	}
	OnAirRing[Frame % OnAirRingSize] = {S.Car, S.Car2, S.ObjectId, S.Story, S.StartT, Frame};
	NewestOnAir = Frame;
}

void ARaceSpectatorGameMode::UpdateDirector(float DeltaSeconds, bool bOmitLivePicture)
{
	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0 || !AppCam)
	{
		return;
	}
	if (!DigitBuffer.IsEmpty() && FPlatformTime::Seconds() > DigitDeadline)
	{
		const int32 Num = FCString::Atoi(*DigitBuffer);
		DigitBuffer.Reset();
		if (Num >= 1 && Num <= SimMaxCars) { SelectCar(Num - 1); }
	}

	// At 1x the director sees every recording frame once, so its choices do not depend on frame rate.
	const bool bStep = FMath::Abs(Speed - 1.f) < .05f && !bPaused && !bWaiting;
	bool bJumped = bJumpedSinceDirector;
	bJumpedSinceDirector = false;
	int64 First = FrameIdx;
	if (bStep && DirectorStepped >= 0 && !bJumped)
	{
		const int64 Span = FrameIdx - DirectorStepped;
		if (Span < 0 || Span > 30) bJumped = true;
		else
		{
			First = DirectorStepped + 1;
			if (Span >= 15 && RaceAudio.HasVoiceReport()) RaceAudio.TraceHitch(FrameIdx, int32(Span));
		}
	}
	const bool bAnyJump = bJumped;
	FDirectorInput In;
	const FShot Before = Director->Shot();
	bool bCut = false;
	for (int64 Frame = First; Frame <= FrameIdx; ++Frame)
	{
		In = FDirectorInput();
		BuildDirectorInput(Frame, In);
		if (bStep) In.T = static_cast<double>(Frame) / SimFrameHz;
		In.bJumped = bJumped;
		bJumped = false;
		RaceAudio.DirectorAsks(Frame, In.Request, In.Lock);
		bCut |= Director->Update(In);
		RecordOnAir(Frame);
	}
	if (First > FrameIdx)
	{
		BuildDirectorInput(FrameIdx, In);
		In.T = static_cast<double>(FrameIdx) / SimFrameHz;
	}
	In.bJumped = bAnyJump;
	DirectorStepped = bStep ? FrameIdx : -1;
	const FShot& Now = Director->Shot();
	if (bOmitLivePicture)
	{
		// Advance actual live decisions, but do not count an off-air picture as shown.
		FocusCar = Now.Car;
		return;
	}
	if (bCut && Director->LastCutCounted())
	{
		const double Len = Now.StartT - Director->Previous().StartT;
		++CutsCounted;
		CutsShort += Len < FRaceDirector::MinShotS - 1e-9 ? 1 : 0;
		ShortestCutShot = FMath::Min(ShortestCutShot, Len);
		LongestShot = FMath::Max(LongestShot, Len);
	}
	const bool bNewShot = In.bJumped || !bHasAppliedShot || Now.StartT != AppliedShot.StartT || Now.Car != AppliedShot.Car
		|| Now.Kind != AppliedShot.Kind || Now.Cam != AppliedShot.Cam;
	if (bNewShot)
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cut t=%.2f kind=%s car=%d rig=%d reason=\"%s\" counted=%d prev_len=%.2f story=%s score=%.1f wide=%d car2=%d urgent=%d"),
			PlaySeconds, CamKindName(Now.Kind), Now.Car, Now.Cam, *Now.Reason, bCut && Director->LastCutCounted() ? 1 : 0,
			bHasAppliedShot ? Now.StartT - AppliedShot.StartT : 0.0, *Now.Story, Now.Score, Now.bWide ? 1 : 0, Now.Car2, Now.bUrgent ? 1 : 0);
	}
	if ((Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival
		|| Now.FocusCar != Before.FocusCar || bNewShot))
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP broadcast t=%.2f phase=%d lens=%d car=%d rival=%d cut=%d"),
			PlaySeconds, int32(Now.BroadcastFocus), int32(Now.BroadcastRig), Now.FocusCar, Now.FocusRival, bNewShot ? 1 : 0);
	AccumulateAir(In, bNewShot, bCut && Director->LastCutCounted());
	const bool bViewCut = In.bJumped || !bHasAppliedShot || !RaceCameraStabilizer::SameEye(AppliedShot, Now);
	bLiveCameraCut = bViewCut;
	if (bViewCut) MarkReplayCameraCut();
	AimCamera(DeltaSeconds, bViewCut);
	if (!BroadcastReportPath.IsEmpty() && (PlaySeconds >= BroadcastReportNext || bNewShot ||
		Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival))
	{
		BroadcastReportNext = PlaySeconds + .25;
		BroadcastReportRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%.2f,%.2f,%.2f,%.2f,%.2f\n"),
			PlaySeconds, Now.Car, Now.Car2, Now.FocusCar, Now.FocusRival, int32(Now.BroadcastFocus),
			int32(Now.BroadcastRig), Now.Cam, int32(bNewShot), int32(IsOnScreen(Now.Car)),
			int32(Now.Car2 != INDEX_NONE && IsOnScreen(Now.Car2)), CamLoc.X, CamLoc.Y, CamLoc.Z, CamRot.Yaw, CamFocal);
	}
	AppliedShot = Now;
	bHasAppliedShot = true;
	FocusCar = Now.Car;
	TrackPassVisibility();
}

bool ARaceSpectatorGameMode::HasUrgentLiveAction(const FSimFrame& Frame) const
{
	const auto PhaseOnAir = Director->Shot().BroadcastFocus;
	if (PhaseOnAir == EBroadcastFocus::SideBySide || PhaseOnAir == EBroadcastFocus::Closing ||
		PhaseOnAir == EBroadcastFocus::PitBox || PhaseOnAir == EBroadcastFocus::PitRejoin) return true;
	for (int32 I = Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Incidents[I];
		if (!E.bMinor && E.StartT <= PlaySeconds && E.StartT + 4.0 >= PlaySeconds) return true;
	}
	for (int32 I = DirPasses.Num() - 1; I >= 0; --I)
	{
		const auto& P = DirPasses[I];
		if (P.DoneT <= PlaySeconds && P.DoneT + 2.4 >= PlaySeconds) return true;
	}
	// An overlap elsewhere can supersede a potential insert even if the live director
	// is still committed to a different camera. Ignore pit transit and distant traffic.
	for (uint32 I = 1; I < Frame.ClassCount; ++I)
	{
		const auto* A = FindStatus(Frame, Frame.Classification[I - 1]);
		const auto* B = FindStatus(Frame, Frame.Classification[I]);
		if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING ||
			A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING ||
			A->speed_mps < 13. || B->speed_mps < 13. || FMath::Abs(A->t) > 10. || FMath::Abs(B->t) > 10.) continue;
		const double Ds = FMath::Abs((double(A->laps) - double(B->laps)) * Track.Length + A->s - B->s);
		const double Dy = FMath::Abs(A->t - B->t);
		if ((Ds < 5.0 && Dy > 1.6 && Dy < 7.) ||
			(Ds >= 5.0 && Ds < 11. && B->speed_mps - A->speed_mps > 3.5)) return true;
	}
	return false;
}

void ARaceSpectatorGameMode::GatherReplayIncidents(int64 Live)
{
	const double Now = static_cast<double>(Live) / SimFrameHz;
	const auto Position = [this](int64 Frame, int32 Car)
	{
		const SimCarStatus* S = FindStatus(Recording->Get(Frame), static_cast<uint32>(Car));
		return S && S->run_state == SIM_RUN_RUNNING && S->position > 0 ? static_cast<int32>(S->position) : 99;
	};
	for (; ReplayNoteAt < IncidentNotes.Num() && IncidentNotes[ReplayNoteAt].Frame <= Live; ++ReplayNoteAt)
	{
		const FRaceIncidentNote& Note = IncidentNotes[ReplayNoteAt];
		const double T = static_cast<double>(Note.Frame) / SimFrameHz;
		const bool bSpin = Note.Kind == FRaceIncidentNote::Spin, bOff = Note.Kind == FRaceIncidentNote::Off && !Note.bMinor;
		const bool bContact = Note.Kind == FRaceIncidentNote::Contact, bSlow = Note.Kind == FRaceIncidentNote::Slow;
		if (!bSpin && !bOff && !bContact && !bSlow) continue;
		// One event within 5 s for the same car is one replay: a contact keeps its moment, and what follows makes it count.
		FReplayIncident* Same = nullptr;
		for (int32 N = ReplayIncidents.Num() - 1; N >= 0 && T - ReplayIncidents[N].T <= 5.; --N)
			if (ReplayIncidents[N].Car == Note.Car || ReplayIncidents[N].Car2 == Note.Car ||
				(bContact && (ReplayIncidents[N].Car == Note.Car2 || ReplayIncidents[N].Car2 == Note.Car2))) { Same = &ReplayIncidents[N]; break; }
		if (Same)
		{
			if (!bContact && Same->Kind == FReplayIncident::Contact && Same->ReadyT == -2.) Same->ReadyT = T;
			else if (bSpin && Same->Kind == FReplayIncident::Off) { Same->Kind = FReplayIncident::Spin; }
			continue;
		}
		if (bSlow) continue;
		// The top ten, or a car that was in the picture when it happened (the live picture, at most a moment ago).
		const bool bLivePicture = !InstantReplay.OnAir().IsSet() && Now - T < .1;
		const int32 P = Position(Note.Frame, Note.Car), P2 = bContact ? Position(Note.Frame, Note.Car2) : 99;
		const bool bWorth = FMath::Min(P, P2) <= 10 || (bLivePicture && (IsOnScreen(Note.Car) || (bContact && IsOnScreen(Note.Car2))));
		// -1: never shown. -2: a contact that still needs a consequence.
		const double Ready = !bWorth ? -1. : bContact && FMath::Max(P, P2) > 5 ? -2. : T;
		ReplayIncidents.Add({T, Ready, Note.Car, bContact ? Note.Car2 : INDEX_NONE,
			static_cast<uint8>(bContact ? FReplayIncident::Contact : bSpin ? FReplayIncident::Spin : FReplayIncident::Off)});
	}
}

int32 ARaceSpectatorGameMode::BreaksReplay(const FSimFrame& Frame) const
{
	// Once on air an insert is dropped only for news that cannot wait: a spin, a car off, a retirement or a new leader.
	// (The leader's finish ends it in UpdateInstantReplay.) docs/commentary/design-contract-2.md 7.
	for (int32 I = Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Incidents[I];
		if (!E.bMinor && E.Kind != 2 && E.StartT > InstantReplayLive && E.StartT <= PlaySeconds) return 1;
	}
	return Frame.ClassCount > 0 && Frame.Classification[0] != InstantReplayLeader ? 2 : 0;
}

TArray<uint32> ARaceSpectatorGameMode::FinishOrderAt(int64 FrameIdx) const
{
	TArray<uint32> Finished;
	const auto& F = Recording->Get(FrameIdx);
	for (uint32 I=0; I<F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		if (FlagFrame.IsValidIndex(Car) && FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx && FindStatus(F, Car))
			Finished.Add(Car);
	}
	Finished.StableSort([this](uint32 A, uint32 B)
	{
		return FlagLaps[A] != FlagLaps[B] ? FlagLaps[A] > FlagLaps[B] : FlagFrame[A] < FlagFrame[B];
	});
	return Finished;
}

void ARaceSpectatorGameMode::TraceFinishReview(const TCHAR* Stage) const
{
	if (FinishReviewReport.IsEmpty()) return;
	const auto& Clip = InstantReplay.OnAir();
	const FString Line = FString::Printf(TEXT("%s frame=%lld clock=%.3f video=%.3f %s | %s | %s\n"),
		Stage, ShownFrame(), PlaySeconds, Clip ? Clip->Video : -1., *FinishReviewWinner, *FinishReviewMover, *FinishReviewMove);
	FFileHelper::SaveStringToFile(Line, *FinishReviewReport, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

bool ARaceSpectatorGameMode::StartFinishReview(int64 FrameIdx)
{
	const auto& Final = Recording->Get(FrameIdx);
	for (uint32 I=0; I<Final.CarCount; ++I)
	{
		const auto& S = Final.Status[I];
		if (S.run_state == SIM_RUN_RUNNING &&
			(!FlagFrame.IsValidIndex(S.car) || FlagFrame[S.car] < 0 || FlagFrame[S.car] > FrameIdx)) return false;
	}
	const auto Order = FinishOrderAt(FrameIdx);
	if (Order.IsEmpty()) return false;

	const auto& Grid = Recording->Get(0);
	TMap<uint32,int32> Starts;
	for (uint32 I=0; I<Grid.ClassCount; ++I) Starts.Add(Grid.Classification[I],int32(I)+1);
	const uint32 Winner = Order[0];
	int32 Mover = INDEX_NONE, Gain = 0, From = 0, To = 0;
	for (int32 I=0; I<Order.Num(); ++I)
	{
		const int32* Start = Starts.Find(Order[I]);
		if (Start && *Start-I-1>Gain)
		{
			Mover = Order[I]; Gain = *Start-I-1; From = *Start; To = I+1;
		}
	}
	FinishReviewWinner = FString::Printf(TEXT("%s WINS  |  %d CLASSIFIED"), *RaceRoster::Label(int32(Winner)), Order.Num());
	FinishReviewMover = Mover == INDEX_NONE ? FString(TEXT("NO CLASSIFIED FINISHER GAINED POSITIONS"))
		: FString::Printf(TEXT("BIGGEST MOVER  %s   P%d TO P%d  (+%d)"), *RaceRoster::Label(Mover), From, To, Gain);
	bFinishReviewShown = true;
	FinishReviewTime = 15.;
	const FDirectorPass* Best = nullptr;
	int32 BestRank = 0, BestScore = 0;
	const double FinishTime = LeaderFinishFrame / double(SimFrameHz);
	for (const auto& Pass : DirPasses)
	{
		if (Pass.Car < 0 || Pass.Opp < 0 || Pass.Car == Pass.Opp || Pass.DoneT > FinishTime ||
			Pass.SwapT < FMath::Max(0.,GreenT) + 4. || Pass.DoneT < Pass.SwapT) continue;
		const int32 FinalRank = Order.IndexOfByKey(uint32(Pass.Car)) + 1;
		if (FinalRank == 0) continue;
		const auto& After = Recording->Get(BroadcastPictureFrame(Pass.DoneT, SimFrameHz, FrameIdx+1));
		const auto* A = FindStatus(After, Pass.Car);
		const auto* B = FindStatus(After, Pass.Opp);
		if (!A || !B || A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
			|| A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING
			|| A->laps != B->laps || A->position+1 != B->position) continue;
		const int32 Score = Pass.Car==int32(Winner) && A->position==1 ? 100
			: FinalRank<=3 && A->position<=3 ? 70 : Pass.Car==Mover ? 50 : 20;
		if (Score > BestScore || (Score == BestScore && Best && Pass.DoneT > Best->DoneT))
		{
			Best = &Pass; BestRank = A->position; BestScore = Score;
		}
	}
	if (Best && InstantReplay.BeginFinishReview(*Best, FMath::Max(0.,GreenT)))
	{
		bFinishReviewClip = true;
		FinishReviewMove = FString::Printf(TEXT("%s PASSES %s FOR P%d"), *RaceRoster::Label(Best->Car), *RaceRoster::Label(Best->Opp), BestRank);
	}
	TraceFinishReview(bFinishReviewClip ? TEXT("clip_start") : TEXT("summary_only"));
	return true;
}

void ARaceSpectatorGameMode::UpdateInstantReplay(float DeltaSeconds)
{
	const int64 I = ShownFrame();
	const bool bAutomatic = IsLiveBroadcastView() && AppCam
		&& !bPaused && !bWaiting && FMath::IsNearlyEqual(Speed, 1.f);
	if (I >= 0 && LeaderFinishFrame >= 0 && I >= LeaderFinishFrame)
	{
		const bool bRecapMode = bAutomatic && !bJumpedSinceDirector && Hud && HudModel->bShowBoard;
		if (bFinishReviewClip)
		{
			InstantReplay.StepFinishReview(DeltaSeconds, bRecapMode);
			bFinishReviewClip = InstantReplay.OnAir().IsSet();
			if (!bFinishReviewClip) TraceFinishReview(bRecapMode ? TEXT("clip_end") : TEXT("clip_cancel"));
		}
		else
		{
			if (InstantReplay.OnAir().IsSet()) InstantReplayBroke = 3;
			InstantReplay.Step(PlaySeconds, DeltaSeconds, 0., {}, false, false, bJumpedSinceDirector);
			if (bRecapMode && !bFinishReviewShown && I >= LeaderFinishFrame + 3*SimFrameHz && !(bReplayHold && RaceAudio.HoldsReplay(I)))
				StartFinishReview(I);
		}
		FinishReviewTime = bRecapMode ? FMath::Max(0.,FinishReviewTime-double(DeltaSeconds)) : 0.;
		return;
	}
	const bool bNormalTv = bAutomatic && I >= 0;
	if (bIncidentReplay && I >= 0) GatherReplayIncidents(I);
	const auto& Clip = InstantReplay.OnAir();
	const bool bWasOnAir = Clip.IsSet();
	const int32 Breaks = bNormalTv && bWasOnAir && bReplayHold ? BreaksReplay(Recording->Get(I)) : 0;
	const bool bBusy = bNormalTv && InstantReplay.NeedsLiveGate() &&
		(bWasOnAir && bReplayHold ? Breaks != 0 : HasUrgentLiveAction(Recording->Get(I)));
	if (bWasOnAir && bBusy) InstantReplayBroke = Breaks ? Breaks : 4;
	InstantReplay.Step(PlaySeconds, DeltaSeconds, FMath::Max(0., GreenT), DirPasses, bNormalTv, bBusy, bJumpedSinceDirector,
		bReplayHold && RaceAudio.HoldsReplay(I), ReplayIncidents);
	if (Clip.IsSet() && !bWasOnAir)
	{
		InstantReplayLive = PlaySeconds;
		InstantReplayBroke = 0;
		InstantReplayLeader = Recording->Get(I).Classification[0];
	}
	if (!InstantReplayReportPath.IsEmpty() && Clip.IsSet() && PlaySeconds >= InstantReplayNextSample)
	{
		InstantReplayNextSample = PlaySeconds + .25;
		InstantReplaySamples += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.3f,%d,%d\n"), PlaySeconds, Clip->Video,
			Clip->Pass.SwapT, Clip->Pass.DoneT, Clip->Pass.Car, Clip->Pass.Opp);
	}
}

void ARaceSpectatorGameMode::MarkReplayCameraCut() const
{
	if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
	{
		if (APlayerCameraManager* M = PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
	}
}

void ARaceSpectatorGameMode::AimInstantReplay(float DeltaSeconds, bool bSnap)
{
	const auto& C = *InstantReplay.OnAir();
	const bool bIncident = C.Kind != FReplayIncident::Pass;
	const int32 Other = bIncident && C.Pass.Opp == INDEX_NONE ? C.Pass.Car : C.Pass.Opp;
	if (!CarTransforms.IsValidIndex(C.Pass.Car) || !CarTransforms.IsValidIndex(Other)) return;
	const FTransform& A = CarTransforms[C.Pass.Car];
	const FTransform& B = CarTransforms[Other];
	const FVector ALoc = A.GetLocation(), BLoc = B.GetLocation();
	const FVector Aim = (ALoc + BLoc) * .5 + (bIncident ? FVector::ZeroVector : A.GetRotation().GetForwardVector() * 175.) + FVector(0., 0., 70.); // a spinning nose must not swing the lens
	if (bSnap)
	{
		const int64 Snap = FMath::Clamp<int64>(FMath::FloorToInt64(C.Pass.SwapT * SimFrameHz), 0, Recording->NumPublished() - 1);
		const auto* Status = FindStatus(Recording->Get(Snap), C.Pass.Car);
		const double TrackS = Status ? Status->s : 0.;
		// Fixed eye ahead of the recorded swap, not a pursuit drone. For the whole
		// insert only the pan/tilt and lens change.
		const auto Station = Track.At(TrackS + 70.);
		const bool bLeft = Station.WidthLeft < Station.WidthRight;
		const double Lateral = bLeft ? Station.WidthLeft + 11. : -Station.WidthRight - 11.;
		InstantReplayEye = Track.ToUe(TrackS + 70., Lateral, 6.4);
		if (bVenueSight)
		{
			const double Lift = FMath::Max(VenueScene.RequiredLift(InstantReplayEye, ALoc + FVector(0,0,70.)),
				VenueScene.RequiredLift(InstantReplayEye, BLoc + FVector(0,0,70.)));
			InstantReplayEye.Z += FMath::Clamp(Lift, 0., 1600.);
		}
	}
	const FRotator Target = (Aim - InstantReplayEye).Rotation();
	const double WidthM = FMath::Max(19., FVector::Dist(ALoc, BLoc) * .01 + 13.);
	const float Lens = FMath::Clamp(static_cast<float>(.2376 * FVector::Dist(Aim, InstantReplayEye) / WidthM), 15.f, 300.f);
	InstantReplayRotation = bSnap ? Target : FMath::RInterpTo(InstantReplayRotation, Target, DeltaSeconds, 7.f);
	InstantReplayFocal = bSnap ? Lens : FMath::FInterpTo(InstantReplayFocal, Lens, DeltaSeconds,
		Lens < InstantReplayFocal ? 7.f : 2.4f);
	AppCam->SetActorLocationAndRotation(InstantReplayEye, InstantReplayRotation);
	if (auto* Cine = AppCam->GetCineCameraComponent()) Cine->CurrentFocalLength = InstantReplayFocal;
}

double ARaceSpectatorGameMode::SightLift(const FVector& Eye, int32 Rig, int32 Car, int32 Car2, double T, double* OutRoad) const
{
	// How high the eye must stand to see the car(s) over the walls and hills for the whole look-ahead path
	// of the shot (docs/camera-sightline.md). Deterministic: it reads only the frame shown at T (never frames the
	// sim worker may not have written yet). The walls that hide a car are narrow in track distance and the need
	// swings by hundreds of cm per metre of lateral offset, so the path is sampled by distance (every StepM),
	// not by time, over everything the car can cover in a shot.
	// Two things are measured at each station of the path:
	//  - the lines near the car's own lateral position (+-SpreadM), at the car's own stations;
	//  - the whole road width and the kerb beyond it (EnvelopeAt), because a car brakes and swings across the road into a corner, and a
	//    tripod is cut once: whatever the car does within the road, the eye already stands high enough. Only the
	//    unforeseen (a car off the road) is left to the mast's backstop in AimCamera.
	constexpr double HorizonS = 10.0;      // a shot is at most 12 s and ends when the rig is lost
	constexpr double MinSpeed = 35.0;      // a slow car can still accelerate away
	constexpr double StepM = 10.0;
	constexpr double SpreadM = 3.0;        // lateral allowance either side of where the car is now
	constexpr double RigLostM = 120.0;     // FRaceDirector::RigLost
	constexpr double OvershootM = 60.0;    // a shot outlives RigLost: the cut comes frames late, and the pair's second car runs on
	constexpr double LateralStepM = 2.0;   // spacing of the road-width samples
	// A car's centre runs past the road edge on the kerb: 2.3 % of the frames in four races, 0.24 % by more than 1 m
	// (tools/camera_sight_report.py, docs/camera-sightline.md). The need grows by hundreds of cm per metre there, so
	// the envelope reaches this far beyond each edge.
	constexpr double EdgeMarginM = 1.0;
	constexpr double CapCm = FRaceDirectorV1::RigLiftCapCm; // beyond it the rig is dropped: only "too much" matters
	if (!bVenueSight || !VenueScene.IsReady() || !Recording || Recording->NumPublished() <= 0 || Track.Length <= 0.0)
	{
		return 0.0;
	}
	const int64 Idx = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)), 0, Recording->NumPublished() - 1);
	const FSimFrame& F = Recording->Get(Idx);
	double Worst = 0.0;    // lift for the lines the car can take within SpreadM of where it is now
	double Envelope = 0.0; // lift for any lateral position within the road, over the same stretch
	// The envelope depends on the rig's eye and the station only: it is computed once and kept.
	const uint64 EyeKey = (static_cast<uint64>(static_cast<uint32>(FMath::Max(Rig, 0))) << 48)
		| (static_cast<uint64>(static_cast<uint32>(FMath::RoundToInt(Eye.Z) + 100000)) << 20);
	const auto EnvelopeAt = [&](double Along) -> double
	{
		const int64 Station = static_cast<int64>(FMath::FloorToDouble(FMath::Fmod(Along, Track.Length) / StepM));
		const uint64 Key = EyeKey | static_cast<uint64>(Station);
		if (const float* Hit = RoadEnvelopeCache.Find(Key))
		{
			return *Hit;
		}
		const double Grid = FMath::FloorToDouble(Along / StepM) * StepM;
		const FTrackStation St = Track.At(Grid);
		const double Span = St.WidthLeft + St.WidthRight + 2.0 * EdgeMarginM;
		const int32 N = FMath::Max(2, FMath::CeilToInt(Span / LateralStepM) + 1);
		double Need = 0.0;
		for (int32 I = 0; I < N; ++I)
		{
			const double Lateral = -St.WidthRight - EdgeMarginM + Span * I / (N - 1);
			Need = FMath::Max(Need, VenueScene.RequiredLift(Eye, Track.ToUe(Grid, Lateral, 0.62)));
		}
		RoadEnvelopeCache.Add(Key, static_cast<float>(Need));
		return Need;
	};
	for (const int32 Id : {Car, Car2})
	{
		const SimCarStatus* S = Id >= 0 ? FindStatus(F, static_cast<uint32>(Id)) : nullptr;
		if (!S)
		{
			continue;
		}
		double Reach = FMath::Max(MinSpeed, static_cast<double>(S->speed_mps)) * HorizonS;
		if (RigS.IsValidIndex(Rig))
		{
			Reach = FMath::Min(Reach, Track.Delta(S->s, RigS[Rig]) + RigLostM + OvershootM); // beyond this the rig is lost
		}
		for (double Along = S->s; Along <= S->s + FMath::Max(0.0, Reach) + 1.e-9; Along += StepM)
		{
			const FTrackStation St = Track.At(Along);
			for (const double Offset : {0.0, SpreadM, -SpreadM})
			{
				const double Lateral = FMath::Clamp(static_cast<double>(S->t) + Offset, -St.WidthRight, St.WidthLeft);
				Worst = FMath::Max(Worst, VenueScene.RequiredLift(Eye, Track.ToUe(Along, Lateral, 0.62)));
			}
			Envelope = FMath::Max(Envelope, EnvelopeAt(Along));
			if (Worst > CapCm || Envelope > CapCm)
			{
				if (OutRoad) *OutRoad = Envelope;
				return FMath::Max(Worst, Envelope);
			}
		}
	}
	if (OutRoad) *OutRoad = Envelope;
	return FMath::Max(Worst, Envelope);
}

void ARaceSpectatorGameMode::RecordSightSample(const FShot& Shot, const FVector& CarLoc, bool bTwo, double RaceDt)
{
	// -SimAppSightReport: is the car (and the second car) hidden from the camera that is actually on air this frame?
	// need_* = the extra eye height [cm] the wall/hill model says is still missing (0 = the car is in view).
	if (SightReportPath.IsEmpty() || !VenueScene.IsReady() || RaceDt <= 0.0 || bInspect || bCockpit
		|| Shot.Kind == ECamKind::Onboard || !VenueOverview.IsEmpty())
	{
		return;
	}
	const double Need1 = VenueScene.RequiredLift(CamLoc, CarLoc + FVector(0, 0, 62.0));
	const double Need2 = bTwo ? VenueScene.RequiredLift(CamLoc, CarTransforms[Shot.Car2].GetLocation() + FVector(0, 0, 62.0)) : 0.0;
	// lift_cm: how far above its rig the eye stands. pos_err_cm: the track-coordinate position of the car (what SightLift
	// predicts from) against where the car is drawn; it must be small or the prediction looks at the wrong place.
	const bool bFixedRig = Shot.Kind == ECamKind::Trackside && (Shot.BroadcastRig == EBroadcastRig::LongLens || Shot.BroadcastRig == EBroadcastRig::LowFixed);
	const TArray<FVector>& Eyes = Shot.BroadcastRig == EBroadcastRig::LowFixed ? LowRigLoc : RigLoc;
	const double LiftCm = bFixedRig && Eyes.IsValidIndex(Shot.Cam) ? CamLoc.Z - Eyes[Shot.Cam].Z : VenueCameraLift;
	double PosErr = -1.0;
	double CarS = -1.0, CarT = 0.0, Car2S = -1.0, Car2T = 0.0;
	if (Recording && Recording->NumPublished() > 0)
	{
		const int64 Idx = FMath::Clamp<int64>(ShownFrame(), 0, Recording->NumPublished() - 1);
		if (const SimCarStatus* S = FindStatus(Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car, 0))))
		{
			PosErr = FVector::Dist(Track.ToUe(S->s, S->t, 0.62), CarLoc + FVector(0, 0, 62.0));
			CarS = S->s; CarT = S->t;
		}
		if (bTwo)
		{
			if (const SimCarStatus* S2 = FindStatus(Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car2, 0))))
			{
				Car2S = S2->s; Car2T = S2->t;
			}
		}
	}
	SightReportRows += FString::Printf(TEXT("%.3f,%.4f,%.3f,%s,%d,%d,%d,%d,%.0f,%.0f,%.0f,%.1f,%.1f,%.0f,%.0f,%.0f,%.1f,%.2f,%.1f,%.2f\n"),
		PlaySeconds, RaceDt, Shot.StartT, CamKindName(Shot.Kind), int32(Shot.BroadcastRig), Shot.Cam, Shot.Car, Shot.Car2,
		CamLoc.X, CamLoc.Y, CamLoc.Z, Need1, Need2, Shot.SightLiftCm, LiftCm, PosErr, CarS, CarT, Car2S, Car2T);
}

void ARaceSpectatorGameMode::AimCamera(float DeltaSeconds, bool bSnap)
{
	const FShot& Shot = Director->Shot();
	if (!CarTransforms.IsValidIndex(Shot.Car))
	{
		return;
	}
	const FTransform& Car = CarTransforms[Shot.Car];
	const FVector CarLoc = Car.GetLocation();
	// v1: a second car in frame (the centre between them, the frame wide enough for both).
	const bool bTwo = Shot.Kind == ECamKind::Trackside && CarTransforms.IsValidIndex(Shot.Car2);
	const FVector AimLoc = bTwo ? 0.5 * (CarLoc + CarTransforms[Shot.Car2].GetLocation()) : CarLoc;
	double FrameW = TracksideFrameWidthM * (Shot.bWide ? 3.5 : 1.0);
	if (bTwo)
	{
		FrameW = FMath::Max(FrameW, FVector::Dist(CarLoc, CarTransforms[Shot.Car2].GetLocation()) / 100.0 + 20.0);
	}
	const FQuat CarRot = Car.GetRotation();
	const FVector Fwd = CarRot.GetForwardVector();
	const FVector FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
	// Smoothing runs on race time so a fast-forward does not drag the camera behind.
	const float Dt = static_cast<float>(DeltaSeconds * (bPaused ? 0.0 : Speed));

    if (bVenueSight && bVenueBaseEye)
    {
        CamLoc = VenueBaseEye;
    }
	FVector WantLoc = CamLoc;
	FRotator WantRot = CamRot;
	float WantFocal = CamFocal;
	const bool bPhysicalRig = Shot.BroadcastRig != EBroadcastRig::Traditional &&
		Shot.Kind == ECamKind::Trackside && !bInspect && !bCockpit;
	switch (Shot.Kind)
	{
	case ECamKind::Trackside:
	{
		const int32 Rig = RigLoc.IsValidIndex(Shot.Cam) ? Shot.Cam : 0;
		WantLoc = RigLoc.IsValidIndex(Rig) ? RigLoc[Rig] : CarLoc + FVector(0, 0, 2000);
		if (bPhysicalRig)
		{
			const bool bGrid = Shot.BroadcastRig == EBroadcastRig::Grid;
			const bool bLow = Shot.BroadcastRig == EBroadcastRig::LowFixed;
			const bool bPitService = Shot.BroadcastRig == EBroadcastRig::PitService;
			const bool bPit = Shot.BroadcastRig == EBroadcastRig::PitObservation || bPitService;
			FVector CrewEye = FVector::ZeroVector, CrewAim = FVector::ZeroVector;
			const bool bFrameCrew = bPitService && PitCrew.Camera(Shot.Car, CrewEye, CrewAim, false);
			if (bSnap)
			{
				if (bLow && LowRigLoc.IsValidIndex(Rig)) WantLoc = LowRigLoc[Rig];
				if (bGrid)
				{
					const int64 Idx = ShownFrame();
					const auto* Status = Idx >= 0 ? FindStatus(Recording->Get(Idx), Shot.Car) : nullptr;
					if (Status) WantLoc = Track.ToUe(Status->s + 11., -23., 15.);
				}
				if (bFrameCrew) WantLoc = CrewEye;
				else if (bPit)
				{
					// Tripod on the garage side of the pit lane (outside the service apron).
					// Position is fixed at the cut, not attached to or following the car.
					const int64 Idx = ShownFrame();
					if (Idx >= 0)
					{
						const auto* Status = FindStatus(Recording->Get(Idx), Shot.Car);
						if (Status && Status->pit_phase != SIM_PIT_RACING)
						{
							const double PitS = FMath::RoundToDouble(Status->s / 55.) * 55. + 28.;
							WantLoc = Track.ToUe(PitS, Status->t >= 0. ? 25.8 : -25.8, 5.1);
						}
					}
				}
				if (bVenueSight)
				{
					double Lift = VenueScene.RequiredLift(WantLoc, CarLoc + FVector(0,0,62.0));
					if (bTwo) Lift = FMath::Max(Lift, VenueScene.RequiredLift(WantLoc,
						CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
					// The tripod stays where it is cut, so it must clear the whole path of the shot, not only this instant.
					if (bRigSight) Lift = FMath::Max(Lift, Shot.SightLiftCm);
					Lift = FMath::Clamp(Lift, 0., 1650.);
					WantLoc.Z += Lift;
					BroadcastSightLift = Lift;
				}
				else BroadcastSightLift = 0.0;
				BroadcastEye = WantLoc;
			}
			else if (bVenueSight && bRigSight && !bFrameCrew && !bPit && !bGrid && VenueScene.IsReady())
			{
				// The shot's path is predicted at the cut (Shot.SightLiftCm), but a car that takes another line than
				// the prediction can still go behind a wall. Raise the mast only as far as that car needs, never lower.
				double Need = VenueScene.RequiredLift(BroadcastEye, CarLoc + FVector(0,0,62.0));
				if (bTwo) Need = FMath::Max(Need, VenueScene.RequiredLift(BroadcastEye,
					CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
				const double Add = FMath::Clamp(Need, 0., FMath::Max(0., 1650. - BroadcastSightLift));
				BroadcastEye.Z += Add;
				BroadcastSightLift += Add;
			}
			CamLoc = BroadcastEye;
			const FVector Lead = FlatFwd * (bPit ? 120. : bTwo ? 175. : bLow ? 570. : 270.);
			const FVector Aim = bFrameCrew ? CrewAim : AimLoc + Lead + FVector(0.,0., bLow ? 76. : 91.);
			const FRotator Target = (Aim - CamLoc).Rotation();
			const double DistM = FVector::Dist(Aim, CamLoc) / 100.;
			const double Span = bTwo ? FVector::Dist(CarLoc, CarTransforms[Shot.Car2].GetLocation()) / 100. : 0.;
			const double Width = FMath::Max(Span + 13.0, bGrid ? 54. : bLow ? 34.0 : bPit ? 23.0 : 16.5);
			const float Lens = bFrameCrew ? 20.f : FMath::Clamp(static_cast<float>(23.76 * DistM / Width), bLow ? 15.f : 16.f,
				bLow ? 145.f : bPit ? 105.f : 400.f);
			if (bSnap)
			{
				StableCameraOperator.Reset();
				BroadcastAim = Target;
				BroadcastStartFocal = Lens;
				CamRot = Target;
				CamFocal = Lens;
			}
			else
			{
				float LensTarget = bGrid ? BroadcastStartFocal : bLow ? FMath::Min(BroadcastStartFocal, Lens) : Lens;
				CamRot = StableCameraOperator.Pan(CamRot, Target, Dt, bGrid ? 14. : bLow ? 19. : bPit ? 18. : 33.);
				if (!bGrid)
				{
					// If the same tripod has just taken a different subject, don't
					// tighten zoom faster than the pan can bring that subject into view.
					const FRotator Off = (Target - CamRot).GetNormalized();
					const double Margin = FMath::Max(FMath::Abs(Off.Yaw), FMath::Abs(Off.Pitch) * 1.5);
					const double LensRoom = 11.88 / FMath::Tan(FMath::DegreesToRadians(FMath::Clamp(Margin+4., 4., 52.)));
					LensTarget = FMath::Min(LensTarget, FMath::Max(15.f, float(LensRoom)));
				}
				CamFocal = StableCameraOperator.Zoom(CamFocal, LensTarget, Dt, LensTarget < CamFocal ? 19. : 7.);
			}
			break;
		}
		// Lead room: aim a little ahead of the car so it sits in the trailing part of the frame, as a
		// camera operator frames a moving subject (not for two-car battle shots, which centre the pair).
		const FVector Lead = bTwo ? FVector::ZeroVector : FlatFwd * (FrameW * 100.0 * 0.07);
		const FVector Aim = AimLoc + Lead + FVector(0.0, 0.0, 70.0);
		WantRot = (Aim - WantLoc).Rotation();
		const double DistM = FVector::Dist(Aim, WantLoc) / 100.0;
		WantFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / FrameW), 18.f, 1000.f);
		CamLoc = WantLoc;
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 24.);
		CamFocal = bSnap ? WantFocal : StableCameraOperator.Zoom(CamFocal, WantFocal, Dt, WantFocal < CamFocal ? 19. : 8.);
		break;
	}
	case ECamKind::Chase:
	{
		WantLoc = CarLoc - FlatFwd * 950.0 + FVector(0.0, 0.0, 300.0);
		CamLoc = bSnap ? WantLoc : FMath::VInterpTo(CamLoc, WantLoc, Dt, 8.f);
		WantRot = (CarLoc + FlatFwd * 800.0 + FVector(0.0, 0.0, 60.0) - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 23.);
		CamFocal = ChaseFocal;
		break;
	}
	case ECamKind::Onboard:
	{
		// Above and just behind the driver, looking down the car's own axis.
		// T-cam: above the roof line, ahead of the cockpit.
		CamLoc = Car.TransformPosition(FVector(30.0, 0.0, 145.0));
		FRotator R = CarRot.Rotator();
		R.Pitch -= 5.0;
		CamRot = R;
		CamFocal = OnboardFocal;
		break;
	}
	case ECamKind::Heli:
	{
		// Tactical aerial: ~60 m up and 55 m behind the car, aiming just ahead of
		// it, framed ~130 m wide so the nearby pack shape reads (not one car).
		// Manual any time (C cycle); the director also opens every fifth new
		// Leader story from here (HeliLeaderEvery, max HeliMaxS).
		HeliPhase += Dt * 0.10;
		const FVector SideVec(-FlatFwd.Y, FlatFwd.X, 0.0);
		const FVector Want = CarLoc - FlatFwd * 5500.0
			+ SideVec * (900.0 + FMath::Sin(HeliPhase) * 600.0) + FVector(0.0, 0.0, 6000.0);
		CamLoc = bSnap ? Want : FMath::VInterpTo(CamLoc, Want, Dt, 3.5f);
		const FVector Aim = CarLoc + FlatFwd * 1200.0 + FVector(0.0, 0.0, 60.0);
		WantRot = (Aim - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 10.);
		const double DistM = FVector::Dist(Aim, CamLoc) / 100.0;
		CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / 130.0), 13.f, 22.f);
		break;
	}
	}
	if (bInspect)
	{
		// Close-up inspection: orbit the selected car at 10 m so bodywork details can be checked in the real app.
		InspectAngle += DeltaSeconds * 0.4;
		const FVector Target = CarLoc + FVector(0.0, 0.0, 60.0);
		CamLoc = Target + FVector(FMath::Cos(InspectAngle) * 1000.0, FMath::Sin(InspectAngle) * 1000.0, 180.0);
		CamRot = (Target - CamLoc).Rotation();
		CamFocal = 50.f;
	}
    if (bVenueSight && !bPhysicalRig)
    {
        VenueBaseEye = CamLoc;
        bVenueBaseEye = true;
        if ((Shot.Kind != ECamKind::Onboard && Shot.Kind != ECamKind::Heli) || bInspect)
        {
            const FVector Primary = CarLoc + FVector(0.0, 0.0, 62.0);
            const FVector Secondary = bTwo ? CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0) : Primary;
            auto LiftAt = [&](const FVector& Eye) {
                return FMath::Max(VenueScene.RequiredLift(Eye, Primary),
                    bTwo ? VenueScene.RequiredLift(Eye, Secondary) : 0.0);
            };
            double Need = LiftAt(CamLoc);
            bool bFallback = false;
            if (Need > 1350.0 || (Shot.bInboardEye && Shot.Kind == ECamKind::Trackside))
            {
                // Near a wall at the subject, a tall lift on a distant rig is not
                // useful. Keep the selected car but bring the camera inboard.
                const FVector Side(-FlatFwd.Y, FlatFwd.X, 0.0);
                const FVector Rear = CarLoc - FlatFwd * 1050.0 + FVector(0,0,570.0);
                const FVector Eyes[] = {
                    Rear + Side * 600.0, Rear - Side * 600.0,
                    CarLoc - FlatFwd * 1200.0 + FVector(0,0,950.0),
                };
                Need = TNumericLimits<double>::Max();
                // A trackside pair must stay in view as well: the second car was hidden for over a second on the inboard
                // eyes that only looked at the first (docs/camera-sightline.md).
                const bool bBoth = bTwo && Shot.Kind == ECamKind::Trackside;
                for (const FVector& Eye : Eyes)
                {
                    const double Candidate = bBoth ? LiftAt(Eye) : VenueScene.RequiredLift(Eye, Primary);
                    if (Candidate < Need)
                    {
                        CamLoc = Eye;
                        Need = Candidate;
                    }
                }
                bFallback = true;
            }
            const double Lift = FMath::Min(Need, 1350.0);
            VenueCameraLift = (bSnap || bFallback) ? Lift :
                FMath::Max(Lift, FMath::FInterpTo(VenueCameraLift, 0.0, static_cast<double>(DeltaSeconds), 3.0));
            CamLoc.Z += VenueCameraLift;
            if (VenueCameraLift > 0.05 || bFallback)
            {
                CamRot = ((bFallback || bInspect ? Primary : AimLoc + FVector(0,0,70.0)) - CamLoc).Rotation();
                if (bFallback)
                {
                    // Favor a context shot here, not a crop of the selected car.
                    const double DistanceM = FVector::Dist(CamLoc, Primary) / 100.0;
                    CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistanceM / 20.0), 14.f, 32.f);
                }
            }
        }
        else
        {
            VenueCameraLift = 0.0;
        }
    }
    if((bScripted && VenueOverview==TEXT("pitwork")) ||
        (!bCockpit && !bInspect && VenueOverview.IsEmpty() && Shot.Kind==ECamKind::Chase))
    {
        FVector CrewEye,CrewTarget;
        if(PitCrew.Camera(Shot.Car,CrewEye,CrewTarget,bScripted && VenueOverview==TEXT("pitwork")))
        {
            CamLoc=CrewEye;
            CamRot=(CrewTarget-CamLoc).Rotation();
            CamFocal=20.f;
        }
    }
    if (bScripted && VenueOverview == TEXT("on") && VenueScene.IsReady())
    {
        CamLoc = Track.ToUe(Track.StartFinishS + 21.0,-49.0,26.0);
        CamRot = (Track.ToUe(Track.StartFinishS - 45.0,6.0,3.5) - CamLoc).Rotation();
        CamFocal = 22.f;
    }
    if (bScripted && VenueScene.IsReady() && Track.PitEntry.Valid() &&
        (VenueOverview==TEXT("pitentry-driver") || VenueOverview==TEXT("pitentry-overview")))
    {
        const auto& Pit=Track.PitEntry;
        const bool bDriver=VenueOverview==TEXT("pitentry-driver");
        const double EyeS=FMath::Lerp(Pit.Begin,Pit.End,bDriver?.23:.39);
        const double AimS=FMath::Lerp(Pit.Begin,Pit.End,.60);
        CamLoc=Track.ToUe(EyeS,Pit.Centre(EyeS)+(bDriver?0.:-13.),bDriver?1.35:18.5);
        CamRot=(Track.ToUe(AimS,Pit.Centre(AimS),0.)-CamLoc).Rotation();
        CamFocal=bDriver?28.f:30.f;
    }
    if (bScripted && VenueScene.IsReady())
    {
        struct FArtView { const TCHAR* Name; double From, FromT, Height, To, ToT; float Lens; };
        static constexpr FArtView Views[] = {
            {TEXT("gate"), 4108.0,-15.0,6.0, 0.0,0.0,25.f},
            {TEXT("stands"), 4032.0, 8.0, 9.0,3980.0,-32.0,24.f},
            {TEXT("crowdclose"), 3937.0,-24.0,3.0,3937.0,-34.0,35.f},
            {TEXT("local-turn1"), 109.,-1.,5.5,144.,-21.,25.f},
            {TEXT("local-final"), 3929.,-3.,4.0,3974.,-20.,25.f},
            {TEXT("local-pit-straight"), 3902.,-18.,8.8,3990.,1.,24.f},
            {TEXT("fast"), 1057.0, 6.0,10.0,1102.0,-20.0,25.f},
            {TEXT("woodfast"), 1062.0,-5.0,10.5,1112.0,-29.0,27.f},
            {TEXT("servicefast"), 1110.0,-85.0,32.0,1110.0,-48.0,24.f},
            {TEXT("serviceback"), 2570.0,-88.0,32.0,2570.0,-51.0,24.f},
            {TEXT("woodinside"), 2478.0,-8.0,11.2,2546.0,24.0,25.f},
            {TEXT("woodridge"), 3294.0,-8.0,12.0,3337.0,-22.0,26.f},
            {TEXT("woodstands"), 4032.0,8.0,9.0,3980.0,-32.0,24.f},
            {TEXT("meadow"), 690.0,-9.0,10.2,755.0,1.0,25.f},
            {TEXT("cornersign"), 1432.0,-2.0,2.6,1468.0,-12.0,30.f},
            {TEXT("dustview"), 1450.0,0.0,3.5,1496.0,8.0,32.f},
            {TEXT("smokeview"), 935.0,-8.0,3.0,979.0,-1.0,32.f},
            {TEXT("pitcrew"), 3858.0,3.0,3.2,3892.0,22.0,28.f},
            {TEXT("garage-low"), 3887.0,20.0,1.5,3895.0,33.0,24.f},
            {TEXT("acoustic-canopy"), 3885.0,30.0,1.8,3895.0,20.0,25.f},
            {TEXT("acoustic-fence"), 1080.0,-28.0,1.70,1090.0,-3.0,26.f},
            {TEXT("garage-overview"), 3862.0,8.0,21.0,3895.0,26.0,23.f},
            {TEXT("paddock"), 3858.0,22.0,24.0,3892.0,62.0,24.f},
            {TEXT("paddock-back"), 3892.0,110.0,16.0,3892.0,58.0,26.f},
            {TEXT("paddock-low"), 3858.0,59.0,1.7,3900.0,63.0,28.f},
            {TEXT("marshal"), 555.0,-6.0,2.6,598.0,-23.0,30.f},
            {TEXT("tyrerun1"), 1462.0,-5.0,3.0,1520.0,-20.0,30.f},
            {TEXT("tyrerun2"), 2842.0,-5.0,3.0,2880.0,-20.0,30.f},
            {TEXT("edgefast"), 1100.0,-9.0,2.7,1110.0,-13.5,31.f},
            {TEXT("edgehairpin"), 3315.0,-5.5,3.3,3325.0,-8.4,30.f},
            {TEXT("edgelast"), 3518.0,4.0,3.6,3532.0,10.4,29.f},
            {TEXT("wallinside"), 2490.0,5.0,7.5,2537.0,17.0,24.f},
            {TEXT("divider"), 40.0,-7.0,5.5,70.0,11.0,23.f},
            {TEXT("railclose"), 1090.0,-15.0,3.1,1103.0,-22.0,30.f},
            {TEXT("railend"), 1254.0,-14.0,4.1,1270.0,-22.4,29.f},
            {TEXT("back"), 2508.0, 4.0,10.0,2565.0,-24.0,24.f},
            {TEXT("hairpin"), 3294.0, -8.0,12.0,3337.0,-22.0,26.f},
            {TEXT("wall"), 3952.0,-9.0,3.5,3973.0,-23.0,24.f},
            {TEXT("wallpit"), 110.0,12.0,6.5,142.0,24.0,24.f},
            {TEXT("wallhp"), 3313.0,-13.5,3.4,3331.0,-22.0,31.f},
            // Trackside furniture (docs/trackside-furniture.md): flag posts, banners and the added fence.
            {TEXT("flagpostR"), 1538.0,-4.0,1.7,1562.0,-19.4,32.f},
            {TEXT("flagpostL"), 1538.0,4.0,1.7,1562.0,19.4,32.f},
            {TEXT("fencebanner"), 1668.0,-3.0,2.3,1706.0,-15.8,30.f},
            {TEXT("fenceleft"), 1480.0,3.0,2.0,1520.0,15.8,30.f},
            {TEXT("hairpinfence"), 3200.0,-7.0,4.0,3262.0,-15.8,28.f},
            // Venue-liveliness-2 stage 2: a paved corner exit, the fixed rigs toward the backdrop, the screens.
            {TEXT("gravelexit"), 1203.0,-8.0,2.4,1212.0,-13.0,32.f},
            {TEXT("rig1"), 290.0,30.0,7.0,184.0,0.0,45.f},
            {TEXT("rig2"), 520.0,30.0,7.0,450.0,0.0,45.f},
            {TEXT("rig8"), 1900.0,29.0,7.0,1883.0,0.0,45.f},
            {TEXT("rig13"), 3050.0,29.5,7.0,3020.0,0.0,45.f},
            {TEXT("rig15"), 3510.0,28.0,7.0,3345.0,0.0,45.f},
            {TEXT("rig16"), 3740.0,29.5,7.0,3630.0,0.0,45.f},
            {TEXT("backmedia"), 3650.0,-4.0,6.0,3725.0,74.0,35.f},
            {TEXT("backkiosk"), 4070.0,-34.0,4.5,4096.0,-52.0,30.f},
            {TEXT("backbank"), 1690.0,-46.0,6.0,1712.0,-60.0,30.f},
            {TEXT("screenstand"), 3978.0,-38.0,4.0,3978.0,47.0,50.f},
            {TEXT("screenterrace"), 144.0,-36.0,4.0,194.0,-34.0,50.f},
            {TEXT("screenbank"), 1720.0,-45.0,4.5,1702.0,43.0,50.f},
            {TEXT("screenhairpin"), 3345.0,-48.0,4.5,3412.0,-37.0,50.f},
            {TEXT("screenback"), 3425.0,-20.0,4.0,3412.0,-37.0,30.f},
        };
        for (const FArtView& View : Views)
            if (VenueOverview==View.Name)
            {
                CamLoc=Track.ToUe(View.From,View.FromT,View.Height);
                CamRot=(Track.ToUe(View.To,View.ToT,VenueOverview.StartsWith(TEXT("edge")) ? 0.12 : 2.0)-CamLoc).Rotation();
                CamFocal=View.Lens;
                break;
            }
    }
    bool bMirror=false;
    CabinMotionNow=FVector::ZeroVector;
    CabinMotionAngle=FRotator::ZeroRotator;
    if (bCockpit)
    {
        FVector Eye,Target;
        if (bRoadRace ? FRoadCarGrid::View(Shot.Car,true,Eye,Target) :
            bFormulaRace ? FFormulaGrid::View(Eye,Target) : GT3Cockpit.View(Shot.Car,Eye,Target))
        {
            bMirror=!bFormulaRace && !bRoadRace && !bInspect && !SettingsPanel && VenueOverview.IsEmpty();
            if(!bFormulaRace && !bRoadRace && Recording && CabinMotionStrength>.001f)
            {
                CabinMotionNow=GT3Cockpit.PassengerMotion(*Recording,PlaySeconds,Shot.Car,CabinMotionAngle)*CabinMotionStrength;
                CabinMotionAngle=CabinMotionAngle*CabinMotionStrength;
            }
            CamLoc=Car.TransformPosition(Eye+CabinMotionNow);
            FRotator LocalLook=(Target-Eye).Rotation()+CabinMotionAngle;
            LocalLook.Yaw=FMath::UnwindDegrees(LocalLook.Yaw+CabinYaw);
            LocalLook.Pitch=FMath::Clamp(LocalLook.Pitch+CabinPitch,-68.,63.);
            CamRot=Car.TransformRotation(LocalLook.Quaternion()).Rotator();
            CamFocal=15.4f;
        }
    }
    if (bScripted && bRoadRace && VenueOverview.StartsWith(TEXT("road")) && CarTransforms.Num())
    {
        const auto& Body=CarTransforms[FMath::Clamp(Shot.Car,0,CarTransforms.Num()-1)];
        FVector Eye(690.,-405.,135.),Target(10.,0.,62.);
        if(VenueOverview==TEXT("roadside")) Eye=FVector(10.,-800.,120.);
        if(VenueOverview==TEXT("roadrear")) Eye=FVector(-680.,-414.,150.);
        if(VenueOverview==TEXT("roadsquarefront")) Eye=FVector(820.,0.,114.);
        if(VenueOverview==TEXT("roadsquarerear")) Eye=FVector(-820.,0.,132.);
        if(VenueOverview==TEXT("roadcabin"))
        {
            FRoadCarGrid::View(Shot.Car,true,Eye,Target);
            Target=FVector(91.,-27.,63.);
        }
        CamFocal=VenueOverview==TEXT("roadcabin") ? 13.5f : 32.f;
        // Script-only fixture for press photos. Match perspective by changing
        // the physical camera, never by squeezing or skewing a render.
        // roadphoto / roadphotorear, range cm, height cm, yaw deg, aim height, mm.
        const bool bRearPhoto=VenueOverview.StartsWith(TEXT("roadphotorear,"));
        if(bRearPhoto || VenueOverview.StartsWith(TEXT("roadphoto,")))
        {
            TArray<FString> Fields;
            VenueOverview.ParseIntoArray(Fields,TEXT(","),false);
            if(Fields.Num()==6&&Fields[1].IsNumeric()&&Fields[2].IsNumeric()&&
               Fields[3].IsNumeric()&&Fields[4].IsNumeric()&&Fields[5].IsNumeric())
            {
                const double Distance=FMath::Clamp(FCString::Atod(*Fields[1]),420.,6500.);
                const double Yaw=FMath::DegreesToRadians(FMath::Clamp(FCString::Atod(*Fields[3]),-22.,22.));
                Eye=FVector((bRearPhoto?-1.:1.)*Distance*FMath::Cos(Yaw),Distance*FMath::Sin(Yaw),
                    FMath::Clamp(FCString::Atod(*Fields[2]),24.,360.));
                Target.Z=FMath::Clamp(FCString::Atod(*Fields[4]),10.,155.);
                CamFocal=FMath::Clamp(FCString::Atof(*Fields[5]),20.f,285.f);
            }
        }
        CamLoc=Body.TransformPosition(Eye);
        CamRot=(Body.TransformPosition(Target)-CamLoc).Rotation();
    }
    if (bScripted && bFormulaRace && VenueOverview.StartsWith(TEXT("formula")) && CarTransforms.Num())
    {
        const FTransform& Body=CarTransforms[0];
        FVector At(10.,0.,48.);
        FVector From(840.,-485.,154.);
        CamFocal=34.f;
        if (VenueOverview==TEXT("formulaside")) { From=FVector(25.,754.,110.); CamFocal=25.f; }
        if (VenueOverview==TEXT("formularear")) { From=FVector(-660.,-570.,160.); CamFocal=32.f; }
        if (VenueOverview==TEXT("formulapod")) { From=FVector(299.,355.,155.); At=FVector(-10.,0.,49.); CamFocal=38.f; }
        if (VenueOverview==TEXT("formulaeye")) { FFormulaGrid::View(From,At); CamFocal=15.4f; }
        CamLoc=Body.TransformPosition(From);
        CamRot=(Body.TransformPosition(At)-CamLoc).Rotation();
    }
    if (bScripted && (VenueOverview.StartsWith(TEXT("gt3front")) || VenueOverview.StartsWith(TEXT("gt3square"))))
    {
        const bool bSquare=VenueOverview.StartsWith(TEXT("gt3square"));
        const int32 C=FCString::Atoi(*VenueOverview.Mid(bSquare ? 9 : 8))-1;
        if(CarTransforms.IsValidIndex(C))
        {
            const FTransform& Body=CarTransforms[C];
            CamLoc=Body.TransformPosition(bSquare ? FVector(668.,0.,69.) : FVector(668.,-130.,118.));
            CamRot=bSquare ? Body.TransformRotation(FRotator(0.,180.,0.).Quaternion()).Rotator() : (Body.TransformPosition(FVector(92.,0.,65.))-CamLoc).Rotation();
            CamFocal=bSquare ? 42.f : 35.f;
        }
    }
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3feet")))
    {
        const int32 C=FCString::Atoi(*VenueOverview.Mid(7))-1;
        FVector Eye,Target;
        if(CarTransforms.IsValidIndex(C) && GT3Cockpit.View(C,Eye,Target))
        {
            const auto& Body=CarTransforms[C];
            const FVector LocalEye(Eye.X+68.,-Eye.Y*1.52,Target.Z-13.0);
            const FVector LocalTarget(Eye.X+95.,-Eye.Y*.94,Target.Z-22.);
            CamLoc=Body.TransformPosition(LocalEye);
            CamRot=Body.TransformRotation((LocalTarget-LocalEye).Rotation().Quaternion()).Rotator();
            CamFocal=16.f;
        }
    }
    if (bScripted && (VenueOverview.StartsWith(TEXT("gt3pipe")) || VenueOverview.StartsWith(TEXT("gt3wheel"))))
    {
        const bool bPipe=VenueOverview.StartsWith(TEXT("gt3pipe"));
        const int32 C=FCString::Atoi(*VenueOverview.Mid(bPipe?7:8))-1;
        if(CarTransforms.IsValidIndex(C))
        {
            const auto& Body=CarTransforms[C];
            const bool bCentre=C%3==1;
            FVector Target(120.,-89.,35.), Obs(166.,-248.,63.);
            if(bPipe)
            {
                Target=bCentre ? FVector(-228.,0.,41.) : FVector(82.,-94.,27.);
                Obs=bCentre ? FVector(-397.,37.,70.) : FVector(46.,-230.,52.);
            }
            CamLoc=Body.TransformPosition(Obs);
            CamRot=(Body.TransformPosition(Target)-CamLoc).Rotation();
            CamFocal=bPipe?55.f:49.f;
        }
    }
    // Perspective QA cameras matched to representative real-car photo angles.
    // They are scripted only and never change broadcast or free-look controls.
    if (bScripted && VenueOverview.StartsWith(TEXT("qaref")))
    {
        TArray<FString> Tokens;
        VenueOverview.ParseIntoArray(Tokens,TEXT("_"));
        if(Tokens.Num()==3)
        {
            const int32 C=FCString::Atoi(*Tokens[2])-1;
            if(CarTransforms.IsValidIndex(C))
            {
                const auto& Body=CarTransforms[C];
                const FString& Tag=Tokens[1];
                const bool bCentre=C%3==1, bBMW=C%3==2;
                const bool bOther=Tag==TEXT("right") || Tag==TEXT("portalt");
                const double Side=((bBMW != bOther) ? 1. : -1.);
                FVector Focus(0.,0.,62.), From(340.,-630.,135.);
                float Lens=34.f;
                if(Tag==TEXT("left") || Tag==TEXT("right")) { From=FVector(0.,(Tag==TEXT("left")?-1.:1.)*705.,115.); Lens=46.f; }
                else if(Tag==TEXT("front")) { From=FVector(520.,-355.,150.); Focus.X=35.; }
                else if(Tag==TEXT("rear")) { From=FVector(-560.,C%3==1?-148.:305.,156.); Focus.X=-65.; Lens=40.f; }
                else if(Tag==TEXT("aftleft") || Tag==TEXT("aftright"))
                {
                    // Opposed inspection cuts at equal focal length, not a
                    // reflection of one side. No change to the live director.
                    const double QuarterSide=Tag==TEXT("aftleft")?-1.:1.;
                    From=FVector(-515.,QuarterSide*295.,112.);
                    Focus=FVector(-170.,QuarterSide*67.,49.);
                    Lens=50.f;
                }
                else if(Tag==TEXT("port") || Tag==TEXT("portalt") || Tag==TEXT("portoblique"))
                {
                    const double SideX=bBMW?82.:-25.;
                    Focus=bCentre?FVector(-225.,0.,40.):FVector(SideX,Side*94.,26.);
                    From=bCentre?FVector(-389.,Tag==TEXT("portoblique")?-72.:12.,68.)
                                :FVector(SideX+(Tag==TEXT("portoblique")?(bBMW?-82.:61.):4.),Side*250.,bBMW?46.:57.);
                    Lens=43.f;
                }
                CamLoc=Body.TransformPosition(From);
                CamRot=(Body.TransformPosition(Focus)-CamLoc).Rotation();
                CamFocal=Lens;
            }
        }
    }
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3side")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*VenueOverview.Mid(7))-1,0,CarTransforms.Num()-1);
        FVector Eye,Target;
        if(CarTransforms.IsValidIndex(C) && GT3Cockpit.View(C,Eye,Target))
        {
            const auto& Body=CarTransforms[C];
            const FVector Near=Eye+FVector(65.0,Eye.Y>0.0 ? -200.0 : 200.0,28.0);
            CamLoc=Body.TransformPosition(Near);
            CamRot=(Body.TransformPosition(Target+FVector(-43.0,Eye.Y>0.0 ? -30.0 : 30.0,0.0))-CamLoc).Rotation();
            CamFocal=29.f;
        }
    }
    // Any class, from beside and a little behind: "gt3flankl7" / "gt3flankr7". For stills of smoke, dust and sparks.
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3flank")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*VenueOverview.Mid(9))-1,0,CarTransforms.Num()-1);
        if (CarTransforms.IsValidIndex(C))
        {
            const FTransform Flat(FRotator(0.,CarTransforms[C].Rotator().Yaw,0.),CarTransforms[C].GetLocation());
            const double Side=VenueOverview.Mid(8,1)==TEXT("r") ? 1. : -1.;
            CamLoc=Flat.TransformPosition(FVector(-250.,Side*1050.,190.));
            CamRot=(Flat.TransformPosition(FVector(-260.,0.,45.))-CamLoc).Rotation();
            CamFocal=26.f;
        }
    }
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3shift")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*VenueOverview.Mid(8))-1,0,CarTransforms.Num()-1);
        FVector Eye,Target;
        if(CarTransforms.IsValidIndex(C) && GT3Cockpit.ShiftView(C,Eye,Target))
        {
            const auto& Body=CarTransforms[C];
            CamLoc=Body.TransformPosition(Eye);
            CamRot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();
            CamFocal=31.f;
        }
    }
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3dash")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*VenueOverview.Mid(7))-1,0,CarTransforms.Num()-1);
        FVector Eye,Target;
        if(CarTransforms.IsValidIndex(C) && GT3Cockpit.InstrumentView(C,Eye,Target))
        {
            const auto& Body=CarTransforms[C];
            CamLoc=Body.TransformPosition(Eye);
            CamRot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();
            CamFocal=29.f;
        }
    }
    if (bScripted && VenueOverview.StartsWith(TEXT("gt3rear")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*VenueOverview.Mid(7))-1,0,CarTransforms.Num()-1);
        if(CarTransforms.IsValidIndex(C))
        {
            const FTransform& Body=CarTransforms[C];
            CamLoc=Body.TransformPosition(FVector(-660.0,165.0,127.0));
            CamRot=(Body.TransformPosition(FVector(-164.0,0.0,73.0))-CamLoc).Rotation();
            CamFocal=39.f;
        }
    }
    if (bScripted && VenueOverview == TEXT("road") && VenueScene.IsReady())
    {
        CamLoc = Track.ToUe(3225.0,-12.0,12.0);
        CamRot = (Track.ToUe(3281.0,0.0,0.8) - CamLoc).Rotation();
        CamFocal = 25.f;
    }
    if (bGarage) GarageAim(DeltaSeconds);
    const int32 CabinCameraCar=bCockpit && !bInspect && VenueOverview.IsEmpty() ? Shot.Car : INDEX_NONE;
    if(bCabinCameraCutPending || LastCabinCameraCar!=CabinCameraCar)
    {
        if(const APlayerController* PC=GetWorld()->GetFirstPlayerController())
        {
            if(APlayerCameraManager* M=PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
        }
        bCabinCameraCutPending=false;
        LastCabinCameraCar=CabinCameraCar;
    }
	RecordSightSample(Shot, CarLoc, bTwo, Dt);
	FRotator ApplyRot = CamRot;
	AppCam->SetActorLocationAndRotation(CamLoc, ApplyRot);
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = CamFocal;
        // Only the near cabin needs this; preserve the distance-camera projection.
        if(bMirror && Recording)
        {
            const double Horizontal=FMath::RadiansToDegrees(2.*FMath::Atan(Cine->Filmback.SensorWidth/(2.*CamFocal)));
            GT3RearView.Update(GetWorld(),Shot.Car,CarTransforms,CarActors,GT3Cockpit.MirrorAnchor(Shot.Car),CamLoc,ApplyRot,Horizontal,ShownFrame(),bSnap);
        }
        else GT3RearView.Hide();
        {
            // Battle / pit window (display only). Not over menus, settings, inspect or scripted shots.
            FRaceBattlePip::FInput Pip;
            Pip.Recording=Recording.Get();
            Pip.Frame=Recording ? ShownFrame() : INDEX_NONE;
            Pip.Shot=&Shot;
            Pip.Cars=&CarTransforms;
            Pip.Actors=&CarActors;
            Pip.PitCrew=&PitCrew;
            Pip.bRain=bRaceRain;
            Pip.bAllowed=bShowRaceHud && !bInspect && !SettingsPanel && !StartMenu.IsValid() && VenueOverview.IsEmpty()
                && (!bScripted || FSimAppOptions::Get().bPip);
            BattlePip.Update(GetWorld(),Pip);
        }
        Cine->bOverride_CustomNearClippingPlane=CabinCameraCar!=INDEX_NONE;
        if(Cine->bOverride_CustomNearClippingPlane) Cine->SetCustomNearClippingPlane(3.f);
        // A fixed camera shadow curve preserves definition in black trim without
        // adding a cabin light or pumping exposure when the driver looks outside.
        auto& Grade=Cine->PostProcessSettings;
        // Exposure stays manual/fixed via r.DefaultFeature.AutoExposure=False
        // (DefaultEngine.ini); forcing AEM_Manual here would switch to physical
        // camera exposure and crush the picture. Bias calibrated against
        // highlight clipping in scripted shots, overridable for calibration runs.
        Grade.bOverride_AutoExposureBias=true;
        Grade.AutoExposureBias=GaragePhotoCamera.bEnabled ? .3f : ExposureBias;
        if (GaragePhotoCamera.bEnabled)
        {
            Grade.bOverride_LumenReflectionsScreenTraces=true;
            Grade.LumenReflectionsScreenTraces=false;
        }
        // Broadcast finish: slightly richer contrast and warm highlights, soft
        // highlight bloom, contact occlusion and a fine lens texture. These
        // operate on the rendered image only and never touch the simulation.
        Grade.bOverride_ColorSaturation=true;
        Grade.ColorSaturation=FVector4(1.05,1.05,1.05,1.0);
        Grade.bOverride_ColorContrast=true;
        Grade.ColorContrast=FVector4(1.05,1.05,1.05,1.0);
        Grade.bOverride_ColorGain=true;
        // The warm gain and the deep toe stay with -SimAppLegacyDayLight: together they browned the asphalt
        // and closed the shadows compared with the reference photographs.
        const bool bDayGrade=CourseLook::DayLight() && !bGarage;
        Grade.ColorGain=bDayGrade ? FVector4(1.0,1.0,1.0,1.0) : FVector4(1.01,1.0,.98,1.0);
        Grade.bOverride_FilmSlope=true;
        Grade.FilmSlope=.92f;
        Grade.bOverride_FilmToe=true;
        Grade.FilmToe=bDayGrade ? .46f : .56f;
        Grade.bOverride_FilmShoulder=true;
        Grade.FilmShoulder=.28f;
        Grade.bOverride_BloomIntensity=true;
        Grade.BloomIntensity=GaragePhotoCamera.bEnabled ? 0.f : .85f;
        Grade.bOverride_VignetteIntensity=true;
        Grade.VignetteIntensity=GaragePhotoCamera.bEnabled ? 0.f : .30f;
        Grade.bOverride_FilmGrainIntensity=true;
        Grade.FilmGrainIntensity=.08f;
        Grade.bOverride_Sharpen=true;
        Grade.Sharpen=.25f;
        Grade.bOverride_AmbientOcclusionIntensity=true;
        Grade.AmbientOcclusionIntensity=.65f;
        Grade.bOverride_AmbientOcclusionRadius=true;
        Grade.AmbientOcclusionRadius=80.f;
        // Telephoto lens character: a weak depth of field and a touch of
        // chromatic aberration, as a long broadcast lens shows. Wide and
        // onboard shots stay sharp, and the cockpit keeps its overrides.
        const bool bLens = CabinCameraCar==INDEX_NONE && !bInspect;
        const bool bTeleDof = bLens && CamFocal>=85.f;
        Grade.bOverride_DepthOfFieldFocalDistance=bTeleDof;
        Grade.bOverride_DepthOfFieldFstop=bTeleDof;
        Grade.bOverride_DepthOfFieldSensorWidth=bTeleDof;
        if(bTeleDof)
        {
            Grade.DepthOfFieldFocalDistance=FMath::Max(1500.f,static_cast<float>(FVector::Dist(AimLoc,CamLoc)));
            // Daylight long lens (sunny-16): the pack stays sharp, only the
            // far background falls away.
            Grade.DepthOfFieldFstop=FMath::Clamp(CamFocal/20.f,5.6f,16.f);
            Grade.DepthOfFieldSensorWidth=23.76f;
        }
        Grade.bOverride_SceneFringeIntensity=bLens;
        Grade.SceneFringeIntensity=bLens
            ? FMath::Clamp(.20f+(CamFocal-80.f)*.0016f,0.f,.80f) : 0.f;
        Grade.bOverride_ColorGammaShadows=CabinCameraCar!=INDEX_NONE;
        Grade.bOverride_ColorOffsetShadows=CabinCameraCar!=INDEX_NONE;
        Grade.bOverride_MotionBlurAmount=CabinCameraCar!=INDEX_NONE;
        if(CabinCameraCar!=INDEX_NONE)
        {
            Grade.ColorGammaShadows=FVector4(1.24,1.24,1.24,1.0);
            Grade.ColorOffsetShadows=FVector4(.003,.003,.003,0.);
            Grade.MotionBlurAmount=0.f;
        }
	}
}

bool ARaceSpectatorGameMode::IsLiveBroadcastView() const
{
	return bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty();
}

bool ARaceSpectatorGameMode::IsOnScreen(int32 Car) const
{
	if (!AppCam || !CarTransforms.IsValidIndex(Car))
	{
		return false;
	}
	const UCineCameraComponent* Cine = AppCam->GetCineCameraComponent();
	if (!Cine)
	{
		return false;
	}
	const FVector Local = CamRot.UnrotateVector(CarTransforms[Car].GetLocation() + FVector(0.0, 0.0, 60.0) - CamLoc);
	if (Local.X <= 100.0 || Local.X > MaxVisibleM * 100.0)
	{
		return false; // behind the lens (the onboard car itself) or too far
	}
	const double HalfW = 0.5 * Cine->Filmback.SensorWidth / CamFocal;  // tan(hfov / 2)
	const double HalfH = 0.5 * Cine->Filmback.SensorHeight / CamFocal;
	const bool bInFrame = FMath::Abs(Local.Y) / Local.X <= HalfW && FMath::Abs(Local.Z) / Local.X <= HalfH;
	const double Share = (470.0 / Local.X) / (2.0 * HalfW);
	return bInFrame && Share >= MinCarScreenShare;
}

void ARaceSpectatorGameMode::TrackPassVisibility()
{
	for (int32 I = 0; I < DirPasses.Num(); ++I)
	{
		const FDirectorPass& P = DirPasses[I];
		const bool bInSwap = FMath::Abs(PlaySeconds - P.SwapT) <= 2.0;
		const bool bInDone = FMath::Abs(PlaySeconds - P.DoneT) <= 2.0;
		if (!bInSwap && !bInDone)
		{
			continue;
		}
		const bool bSeen = IsOnScreen(P.Car) || (P.Opp >= 0 && IsOnScreen(P.Opp));
		if (bInSwap) { PassSeen[I] |= 1 | (bSeen ? 2 : 0); }
		if (bInDone) { PassSeen[I] |= 4 | (bSeen ? 8 : 0); }
	}
}

void ARaceSpectatorGameMode::SelectCar(int32 Car)
{
	if (Car < 0 || Car >= SimMaxCars || !bUseDirector || bFreeCam)
	{
		return;
	}
	Director->SetManual(Car, Director->IsManual() ? Director->Shot().Kind : ECamKind::Chase, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op select car=%d kind=%s"), Car, CamKindName(Director->Shot().Kind));
}

void ARaceSpectatorGameMode::KeyDigit(int32 Digit)
{
	if (bFreeCam) { return; }
	DigitBuffer.AppendInt(Digit);
	DigitDeadline = FPlatformTime::Seconds() + 0.8;
	if (DigitBuffer.Len() >= 2)
	{
		DigitDeadline = 0.0; // two digits: commit on the next frame
	}
}

void ARaceSpectatorGameMode::ResetCockpitLook()
{
    CabinYaw=CabinPitch=0.;
}
void ARaceSpectatorGameMode::LookCockpit(FVector2D Delta)
{
    if(!bCockpitMouseCaptured || Delta.IsNearlyZero() || !FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    // Mouse delta is in pixels, not degrees per second. Independent of replay speed.
    CabinYaw=FMath::UnwindDegrees(CabinYaw+Delta.X*.22);
    CabinPitch=FMath::Clamp(CabinPitch-Delta.Y*.20,-72.,68.);
}
void ARaceSpectatorGameMode::SetCockpitLook(bool bEnabled)
{
    bCabinCameraCutPending|=(bCockpit!=bEnabled);
    bCockpit=bEnabled;
    HudModel->bCockpitLook=bEnabled;
    ResetCockpitLook();
    SetCockpitMouseCapture(bEnabled && !SettingsPanel && (!bShowRaceHud || (!HudModel->bShowHelp && !bCabinHudReleased)));
}
void ARaceSpectatorGameMode::CabinMouseX(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Free camera right-drag look (no mouse capture; GetMousePosition stays
    // unavailable under this HUD, so use the axis deltas while RMB is held).
    if(bFreeCam && !SettingsPanel && !StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        LookFree(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(bGarage)
    {
        if(!SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            GarageLook(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(!bCockpitMouseCaptured) return;
    LookCockpit(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
}
void ARaceSpectatorGameMode::CabinMouseY(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Read pre-smoothing deltas and ignore FOV/axis scaling. UE MouseY is upwards.
    if(bFreeCam && !SettingsPanel && !StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        LookFree(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(bGarage)
    {
        if(!SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            GarageLook(FVector2D(0.,PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(!bCockpitMouseCaptured) return;
    LookCockpit(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
}
void ARaceSpectatorGameMode::FreeMouseWheel(float Delta)
{
    if(bGarage) { if(!SettingsPanel) GarageZoom(Delta); return; }
    if(!bFreeCam || SettingsPanel || StartMenuPrompt || Delta == 0.f || !FMath::IsFinite(Delta)) return;
    ACineCameraActor* View = ActiveViewActor();
    UCineCameraComponent* Cine = View ? View->GetCineCameraComponent() : nullptr;
    if(!Cine) return;
    // Optical zoom: one notch (Delta=1) multiplies the focal length by ~1.18;
    // fractional/trackpad deltas scale proportionally. Clamp keeps the wide end
    // usable and the long end below the director's telephoto shots.
    Cine->CurrentFocalLength = FMath::Clamp(Cine->CurrentFocalLength * FMath::Pow(1.18f, Delta), 8.f, 300.f);
}
void ARaceSpectatorGameMode::SetCockpitMouseCapture(bool bCapture)
{
    if(bCockpitMouseCaptured==bCapture) return;
    bCockpitMouseCaptured=bCapture;
    HudModel->bCockpitMouseCaptured=bCapture;
    if(APlayerController* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=!bCapture;
        if(bCapture)
        {
            // Applies high-precision capture immediately; no button press required.
            PC->SetInputMode(FInputModeGameOnly());
            CaptureStartedAt=FPlatformTime::Seconds();
        }
        else
        {
            FInputModeGameAndUI Mode;
            Mode.SetHideCursorDuringCapture(false);
            Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
            PC->SetInputMode(Mode);
        }
    }
}
bool ARaceSpectatorGameMode::PlaybackBarVisible() const
{
    return bShowRaceHud && (!bCockpit || bInspect || !VenueOverview.IsEmpty() || !bCockpitMouseCaptured);
}

// The bar is on screen while the mode allows it and auto-hide has not faded it out.
bool ARaceSpectatorGameMode::ControlsShown() const
{
    return PlaybackBarVisible() && HudModel->ControlsOpacity > 0.f;
}

void ARaceSpectatorGameMode::NoteHudActivity()
{
    HudActivity->Touch();
}

void ARaceSpectatorGameMode::SetControlsAutoHide(bool bOn)
{
    bControlsAutoHide=bOn;
    NoteHudActivity();
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bOn,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP op bar_autohide=%d"),bOn?1:0);
}

void ARaceSpectatorGameMode::TickControlsAutoHide()
{
    const double Now=FPlatformTime::Seconds();
    const double Dt=ControlsTickAt>0.0 ? Now-ControlsTickAt : 0.0;
    ControlsTickAt=Now;
    HudActivity->bFreeCam=bFreeCam;
    const bool bEligible=PlaybackBarVisible();
    // Coming back from a mode that hid the bar (Tab, leaving the cockpit) starts a fresh countdown.
    if(bEligible && !bControlsEligiblePrev) NoteHudActivity();
    bControlsEligiblePrev=bEligible;
    // State the viewer needs to see, or is using right now, keeps the bar up.
    const bool bPointerBusy=FSlateApplication::IsInitialized() && FSlateApplication::Get().GetPressedMouseButtons().Contains(EKeys::LeftMouseButton);
    const bool bHold=bPaused || bWaiting || Phase!=EPhase::Playing || HudModel->bShowHelp || SettingsPanel.IsValid()
        || StartMenu.IsValid() || StartMenuPrompt.IsValid() || bPointerBusy || (Hud.IsValid() && Hud->IsBarHovered());
    if(bHold) NoteHudActivity();
    const bool bShown=RaceHudAutoHide::WantShown(bControlsAutoHide,bHold,Now,HudActivity->LastAt,ControlsIdleSeconds);
    HudModel->ControlsOpacity=RaceHudAutoHide::StepOpacity(HudModel->ControlsOpacity,bShown,Dt);
    HudModel->bShowControls=ControlsShown();
    // Verification log: one line per settled state change (fully hidden / fully shown), wall time and play time.
    if(!ControlsLogPath.IsEmpty())
    {
        const int32 Settled=HudModel->ControlsOpacity<=0.f ? 0 : HudModel->ControlsOpacity>=1.f ? 1 : -2;
        if(Settled>=0 && Settled!=ControlsLoggedState)
        {
            ControlsLoggedState=Settled;
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("wall=%.3f\tplay_s=%.2f\tbar=%s\thold=%d\tidle=%.2f\tpaused=%d\t%s\n"),
                Now,PlaySeconds,Settled?TEXT("shown"):TEXT("hidden"),bHold?1:0,Now-HudActivity->LastAt,bPaused?1:0,
                Hud.IsValid()?*Hud->BarReport():TEXT("bar_rect=none")),
                *ControlsLogPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
    }
}

FString ARaceSpectatorGameMode::BarAutoHideReport() const
{
    const double Now=FPlatformTime::Seconds();
    return FString::Printf(TEXT("autohide=%d\tidle_s=%.2f\tsince_activity_s=%.2f\tcontrols=%d\tpaused=%d\twaiting=%d\thelp=%d\tsettings=%d\t%s"),
        bControlsAutoHide?1:0,ControlsIdleSeconds,Now-HudActivity->LastAt,HudModel->bShowControls?1:0,bPaused?1:0,bWaiting?1:0,
        HudModel->bShowHelp?1:0,SettingsPanel.IsValid()?1:0,Hud.IsValid()?*Hud->BarReport():TEXT("bar_rect=none"));
}

void ARaceSpectatorGameMode::ToggleRaceHud()
{
    if (StartMenu || SettingsPanel) return;
    bShowRaceHud = !bShowRaceHud;
    if (!bShowRaceHud) bShowRaceInfoDuringCleanView = false;
    if (bCockpit && !bInspect && VenueOverview.IsEmpty())
    {
        bCabinHudReleased = bShowRaceHud;
        SetCockpitMouseCapture(!bShowRaceHud);
    }
    HudModel->bShowRaceHud = bShowRaceHud;
    HudModel->bShowBoard = (bShowRaceHud ? bShowRaceInfo : bShowRaceInfoDuringCleanView);
    NoteHudActivity();
    HudModel->bShowControls = ControlsShown();
}
void ARaceSpectatorGameMode::OpenStartMenuPrompt()
{
    if(StartMenu || SettingsPanel || StartMenuPrompt || bReturnToStartPending || !Worker || Phase==EPhase::Done) return;
    auto* World=GetWorld();
    auto* Viewport=World?World->GetGameViewport():nullptr;
    auto* PC=World?World->GetFirstPlayerController():nullptr;
    if(!Viewport || !PC) return;
    bReturnPromptPriorPaused=bPaused;
    bReturnPromptPriorCapture=bCockpitMouseCaptured;
    bReturnPromptPriorCursor=PC->bShowMouseCursor;
    if(bReturnPromptPriorCapture) SetCockpitMouseCapture(false);
    bPaused=true;
    SAssignNew(StartMenuPrompt,SRaceMenuReturnPrompt,TFunction<void(bool)>(
        [this](bool bReturn) { ChooseStartMenuReturn(bReturn); }));
    Viewport->AddViewportWidgetContent(StartMenuPrompt.ToSharedRef(),95);
    PC->bShowMouseCursor=true;
    FInputModeUIOnly Mode;
    Mode.SetWidgetToFocus(StartMenuPrompt);
    Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
    PC->SetInputMode(Mode);
    if(FSlateApplication::IsInitialized())
        FSlateApplication::Get().SetKeyboardFocus(StartMenuPrompt,EFocusCause::SetDirectly);
}

void ARaceSpectatorGameMode::CloseStartMenuPrompt(bool bRestore)
{
    if(!StartMenuPrompt) return;
    if(GetWorld() && GetWorld()->GetGameViewport())
        GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(StartMenuPrompt.ToSharedRef());
    StartMenuPrompt.Reset();
    if(!bRestore || !GetWorld()) return;
    bPaused=bReturnPromptPriorPaused;
    if(bCockpit && bReturnPromptPriorCapture) { SetCockpitMouseCapture(true); return; }
    if(auto* PC=GetWorld()->GetFirstPlayerController())
    {
        PC->bShowMouseCursor=bReturnPromptPriorCursor;
        FInputModeGameAndUI Mode;
        Mode.SetHideCursorDuringCapture(false);
        Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
        PC->SetInputMode(Mode);
        if(FSlateApplication::IsInitialized())
            FSlateApplication::Get().SetAllUserFocusToGameViewport(EFocusCause::SetDirectly);
    }
}

void ARaceSpectatorGameMode::ChooseStartMenuReturn(bool bReturn)
{
    if(!StartMenuPrompt || bReturnToStartPending) return;
    if(bReturn) bReturnToStartPending=true;
    else CloseStartMenuPrompt(true);
}

void ARaceSpectatorGameMode::HandleEscape()
{
    if(SettingsPanel) { CloseSettings(); return; }
    if(StartMenuPrompt) { ChooseStartMenuReturn(false); return; }
    // The garage holds no race worth confirming: Esc goes straight back to the menu.
    if(bGarage && bTestDrive) { GarageReload(false); return; }
    if(bGarage) { bReturnToStartPending=true; return; }
    // Free camera holds no mouse capture, so Esc leaves it in one press.
    if(bFreeCam) { ExitFreeCam(); return; }
    // In the cockpit, give mouse control back before opening a menu.
    if(bCockpit && bCockpitMouseCaptured)
    {
        SetCockpitMouseCapture(false);
        return;
    }
    OpenStartMenuPrompt();
}
void ARaceSpectatorGameMode::KeyCockpit()
{
    if(!bUseDirector || !Director || bFreeCam) {return;}
    SetCockpitLook(!bCockpit);
    bInspect=false;
    if(bCockpit)
    {
        Director->SetManual(Director->Shot().Car,ECamKind::Onboard,PlaySeconds);
    }
}

void ARaceSpectatorGameMode::KeyInspect()
{
    if (bFreeCam) { return; }
    SetCockpitLook(false);
	bInspect = !bInspect;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op inspect=%d"), bInspect ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyCamera()
{
	if (!bUseDirector || bFreeCam)
	{
		return;
	}
	SetCockpitLook(false);
	const ECamKind K = Director->Shot().Kind;
	const ECamKind Next = K == ECamKind::Trackside ? ECamKind::Chase
		: K == ECamKind::Chase ? ECamKind::Onboard
		: K == ECamKind::Onboard ? ECamKind::Heli : ECamKind::Trackside;
	Director->SetManual(INDEX_NONE, Next, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op camera kind=%s car=%d"), CamKindName(Next), Director->Shot().Car);
}

void ARaceSpectatorGameMode::ReadDisplayPreset()
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    DisplayPreset=Settings->GetScreenResolution();
    if(DisplayPreset.X<640 || DisplayPreset.Y<360) DisplayPreset=RaceDisplayPresets::Table[RaceDisplayPresets::Default].Output;
    bDisplayUpscaled=DisplayPreset.X>=3840 && Settings->ScalabilityQuality.ResolutionQuality<85.f;
    if(GConfig)
    {
        int32 X=0,Y=0;
        if(GConfig->GetInt(DisplayPresetSection,TEXT("PresetX"),X,GGameUserSettingsIni)
            && GConfig->GetInt(DisplayPresetSection,TEXT("PresetY"),Y,GGameUserSettingsIni)
            && X>=640 && Y>=360 && X<=7680 && Y<=4320)
        {
            DisplayPreset={X,Y};
            GConfig->GetBool(DisplayPresetSection,TEXT("Upscale4K"),bDisplayUpscaled,GGameUserSettingsIni);
            bDisplayUpscaled=DisplayPreset.X==3840 && DisplayPreset.Y==2160 && bDisplayUpscaled;
        }
    }
}

void ARaceSpectatorGameMode::RefreshDisplayRenderScale()
{
    if(!GEngine || !GEngine->GameViewport || !GEngine->GameViewport->Viewport || DisplayPreset.Y<=0) return;
    const FIntPoint Viewport=GEngine->GameViewport->Viewport->GetSizeXY();
    if(Viewport==LastDisplayViewport || Viewport.X<=0 || Viewport.Y<=0) return;
    LastDisplayViewport=Viewport;
    const FIntPoint Desired=RaceDisplayPresets::RenderFor(DisplayPreset,bDisplayUpscaled);
    // Presets describe the 3D raster, independent of monitor output. Use height
    // to retain the camera aspect ratio on ultrawide displays, with a safety cap
    // on the largest internal dimension and UE's supported 4x primary fraction.
    const float Fraction=FMath::Clamp(FMath::Min(float(Desired.Y)/Viewport.Y,
        7680.f/FMath::Max(Viewport.X,Viewport.Y)),.25f,4.f);
    if(auto* P=IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage")))
        P->Set(100.f*Fraction,ECVF_SetByGameOverride);
    if(auto* P=IConsoleManager::Get().FindConsoleVariable(TEXT("r.SecondaryScreenPercentage.GameViewport")))
        P->Set(100.f,ECVF_SetByGameOverride);
    DisplayRenderSize={FMath::RoundToInt(Viewport.X*Fraction),FMath::RoundToInt(Viewport.Y*Fraction)};
}

void ARaceSpectatorGameMode::ApplyDisplaySettings(EWindowMode::Type Mode)
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || IsRunningDedicatedServer() || FParse::Param(FCommandLine::Get(),TEXT("nullrhi"))) return;
    if(DisplayPreset.X<=0 || DisplayPreset.Y<=0) ReadDisplayPreset();
    const FIntPoint Size=SelectOutputMode(DisplayPreset,Mode,GetDisplayExtents(*Settings));
    Settings->SetFullscreenMode(Mode);
    Settings->SetScreenResolution(Size);
    if(IsDisplayOffscreen() && (bScripted || !SettingsTest.IsEmpty()) && GEngine->GameViewport && GEngine->GameViewport->GetGameViewport())
        GEngine->GameViewport->GetGameViewport()->SetViewportSize(Size.X,Size.Y);
    else
        Settings->ApplyResolutionSettings(false);

    Settings->SetDynamicResolutionEnabled(false);
    // Preserve the old scalability value for migration by other builds. The
    // actual renderer gets an independent fraction (including >100%) below.
    Settings->SetResolutionScaleValueEx(bDisplayUpscaled?66.67f:100.f);
    Settings->ApplyNonResolutionSettings();
    Settings->ConfirmVideoMode();
    Settings->SaveSettings();
    if(GConfig)
    {
        GConfig->SetInt(DisplayPresetSection,TEXT("PresetX"),DisplayPreset.X,GGameUserSettingsIni);
        GConfig->SetInt(DisplayPresetSection,TEXT("PresetY"),DisplayPreset.Y,GGameUserSettingsIni);
        GConfig->SetBool(DisplayPresetSection,TEXT("Upscale4K"),bDisplayUpscaled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
    LastDisplayViewport=FIntPoint::ZeroValue;
    RefreshDisplayRenderScale();
}

void ARaceSpectatorGameMode::SetDisplayResolution(FIntPoint Size, bool bUpscale4K)
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings || Size.X<=0 || Size.Y<=0) return;
    DisplayPreset=Size;
    bDisplayUpscaled=bUpscale4K && RaceDisplayPresets::Find(Size,true)!=INDEX_NONE;
    ApplyDisplaySettings(Settings->GetFullscreenMode());
}

void ARaceSpectatorGameMode::SetDisplayWindowMode(EWindowMode::Type Mode)
{
    ApplyDisplaySettings(Mode);
}

void ARaceSpectatorGameMode::ToggleDisplayFullscreen()
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const EWindowMode::Type Mode=Settings->GetFullscreenMode();
    SetDisplayWindowMode(Mode==EWindowMode::Windowed ? EWindowMode::WindowedFullscreen
        : Mode==EWindowMode::WindowedFullscreen ? EWindowMode::Fullscreen : EWindowMode::Windowed);
}

void ARaceSpectatorGameMode::CycleDisplayResolution()
{
    const auto& P=RaceDisplayPresets::Table[RaceDisplayPresets::Next(DisplayPreset,bDisplayUpscaled)];
    SetDisplayResolution(P.Output,P.bUpscaled);
}

bool ARaceSpectatorGameMode::IsHdrAvailable() const
{
    return IsHDRAllowed() && GRHISupportsHDROutput;
}

bool ARaceSpectatorGameMode::IsHdrEnabled() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings && Settings->IsHDREnabled();
}

int32 ARaceSpectatorGameMode::HdrPeakNits() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    return Settings ? Settings->GetMaximumHDRDisplayNits() : 0;
}

int32 ARaceSpectatorGameMode::HdrPaperWhiteIndex() const
{
    const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    const float Nits=Settings ? Settings->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits;
    return RaceHdrOutput::PaperWhiteIndex(Nits);
}

void ARaceSpectatorGameMode::ToggleHdr()
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const bool bTarget=!Settings->IsHDREnabled();
    if(bTarget && !IsHdrAvailable())
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP hdr enable rejected: display does not report HDR support (or r.AllowHDR=0)"));
        return;
    }
    const float OsMax=HdrOsMaxLuminance();
    const int32 TargetNits=bTarget ? RaceHdrOutput::SelectNits(OsMax) : FMath::Max(1000,Settings->GetMaximumHDRDisplayNits());
    Settings->EnableHDRDisplayOutput(bTarget,TargetNits);
    Settings->SetHDRUILuminanceSeparate(false);
    // Push the HDR state into the renderer (HDR cvars, ACES tonemap parameters, paper white).
    // The viewport notices the bHDRStale mismatch on the next paint and recreates the
    // swapchain with the HDR color space by itself (FSceneViewport::UpdateViewportRHI ->
    // FD3D12Viewport::Resize -> EnableHDR/ShutdownHDR), so no explicit resize is needed here.
    Settings->ApplyNonResolutionSettings();
    Settings->SaveSettings();
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr enabled=%d nits=%d paper_white=%.0f os_max=%.0f"),
        bTarget?1:0,bTarget?TargetNits:0,Settings->GetHDRPaperWhiteNits(),OsMax);
}

void ARaceSpectatorGameMode::SetHdrPaperWhite(int32 Index)
{
    auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr;
    if(!Settings) return;
    const float Nits=RaceHdrOutput::PaperWhiteValue(Index);
    Settings->SetHDRPaperWhiteNits(Nits);
    Settings->SetHDRUILuminanceSeparate(false);
    Settings->ApplyNonResolutionSettings();
    Settings->SaveSettings();
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP hdr paper_white=%.0f enabled=%d"),Nits,Settings->IsHDREnabled()?1:0);
}

void ARaceSpectatorGameMode::ToggleBoard()
{
    if (bShowRaceHud) bShowRaceInfo = !bShowRaceInfo;
    else
    {
        bShowRaceInfoDuringCleanView = !bShowRaceInfoDuringCleanView;
        bShowRaceInfo = bShowRaceInfoDuringCleanView;
    }
    HudModel->bShowBoard = (bShowRaceHud ? bShowRaceInfo : bShowRaceInfoDuringCleanView);
}

void ARaceSpectatorGameMode::ToggleTower()
{
    HudModel->bTowerExpanded = !HudModel->bTowerExpanded;
}

void ARaceSpectatorGameMode::ToggleHelp()
{
	HudModel->bShowHelp = !HudModel->bShowHelp;
    if(HudModel->bShowHelp) SetCockpitMouseCapture(false);
    else if (bCockpit && !bInspect && VenueOverview.IsEmpty() && !SettingsPanel
        && !bCabinHudReleased)
        SetCockpitMouseCapture(true);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), HudModel->bShowHelp ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyAuto()
{
	if (!bUseDirector || bFreeCam)
	{
		return;
	}
	SetCockpitLook(false);
	Director->ClearManual(PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op auto"));
}

ACineCameraActor* ARaceSpectatorGameMode::ActiveViewActor() const
{
	return bUseDirector && AppCam ? AppCam.Get() : Camera.Get();
}

void ARaceSpectatorGameMode::KeyFreeCam()
{
	if (Phase != EPhase::Playing)
	{
		return;
	}
	if (bFreeCam)
	{
		ExitFreeCam();
		return;
	}
	ACineCameraActor* View = ActiveViewActor();
	if (!View)
	{
		return;
	}
	SetCockpitLook(false);
	bInspect = false;
	FreeLoc = View->GetActorLocation();
	FreeRot = View->GetActorRotation();
	bFreeCam = true;
	if (UCineCameraComponent* Cine = View->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = 35.f;
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
	}
	// No mouse capture on entry: WASD flies, holding the right button and dragging turns.
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam on loc=%s"), *FreeLoc.ToString());
}

void ARaceSpectatorGameMode::ExitFreeCam()
{
	if (!bFreeCam)
	{
		return;
	}
	bFreeCam = false;
	// Resume the broadcast picture with a cut, exactly like a seek.
	bJumpedSinceDirector = true;
	bHasAppliedShot = false;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam off"));
}

void ARaceSpectatorGameMode::LookFree(FVector2D Delta)
{
	if (!bFreeCam || Delta.IsNearlyZero() || !FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y))
	{
		return;
	}
	// Uncaptured axis deltas arrive scaled well above screen pixels (≈3.4x at 150% DPI
	// scaling in verification), so the per-pixel sensitivity is lower than the old
	// captured look's .22/.20 (which targeted ≈0.22 deg per screen pixel here).
	FreeRot.Yaw = FMath::UnwindDegrees(FreeRot.Yaw + Delta.X * .065);
	FreeRot.Pitch = FMath::Clamp(FreeRot.Pitch - Delta.Y * .06, -89., 89.);
	FreeRot.Roll = 0.;
}

void ARaceSpectatorGameMode::UpdateFreeCamera(float DeltaSeconds)
{
	ACineCameraActor* View = ActiveViewActor();
	if (!View)
	{
		return;
	}
	if (!SettingsPanel && !StartMenuPrompt)
	{
		const APlayerController* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
		if (PC && PC->PlayerInput)
		{
			auto Key = [PC](const FKey& K) { return PC->PlayerInput->GetRawKeyValue(K); };
			const FQuat Q = FreeRot.Quaternion();
			const FVector Move = Q.GetForwardVector() * (Key(EKeys::W) - Key(EKeys::S))
				+ Q.GetRightVector() * (Key(EKeys::D) - Key(EKeys::A))
				+ FVector::UpVector * (Key(EKeys::E) - Key(EKeys::Q));
			if (!Move.IsNearlyZero())
			{
				const float SpeedCm = (Key(EKeys::LeftShift) > .5f || Key(EKeys::RightShift) > .5f) ? 10000.f : 2500.f;
				FreeLoc += Move.GetSafeNormal() * SpeedCm * DeltaSeconds;
				FreeLoc.Z = FMath::Max(FreeLoc.Z, 30.f);
			}
			// Right-drag look is applied from the MouseX/MouseY axis callbacks
			// (CabinMouseX/CabinMouseY) while the right button is held; see there.
		}
	}
	View->SetActorLocationAndRotation(FreeLoc, FreeRot);
}

void ARaceSpectatorGameMode::TogglePip()
{
	bPipEnabled = !bPipEnabled && PipCamActor.IsValid();
	PipLastFrame = -1;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op pip=%d"), bPipEnabled ? 1 : 0);
}

void ARaceSpectatorGameMode::UpdatePipPicture()
{
	if (auto* Target = bShowRaceHud ? BattlePip.VisibleTarget() : nullptr)
	{
		HudModel->bPipVisible = true;
		HudModel->PipTarget = Target;
		HudModel->PipLabel = BattlePip.Label();
		return;
	}
	bool bShow = false;
	int32 Subject = INDEX_NONE;
	if (bShowRaceHud && bPipEnabled && !SettingsPanel && PipCamActor.IsValid() && PipCapture.IsValid() && !bFreeCam && !bCockpit && !bInspect
		&& VenueOverview.IsEmpty() && Phase == EPhase::Playing)
	{
		const ECamKind Kind = (bUseDirector && Director && bHasAppliedShot) ? Director->Shot().Kind : ECamKind::Trackside;
		Subject = FocusCar;
		if (!CarTransforms.IsValidIndex(Subject))
		{
			Subject = bHasAppliedShot ? AppliedShot.Car : INDEX_NONE;
		}
		bShow = Kind != ECamKind::Onboard && CarTransforms.IsValidIndex(Subject);
	}
	HudModel->bPipVisible = bShow;
	HudModel->PipLabel = bShow ? FString::Printf(TEXT("ONBOARD  #%d"), Subject + 1) : FString();
	if (bShow)
	{
		HudModel->PipTarget = PipRT;
	}
	else
	{
		HudModel->PipTarget.Reset();
		PipLastFrame = -1;
		PipLastCar = INDEX_NONE;
		return;
	}
	const FTransform& Car = CarTransforms[Subject];
	PipCamActor->SetActorLocationAndRotation(Car.TransformPosition(FVector(30.0, 0.0, 145.0)),
		Car.GetRotation().Rotator() + FRotator(-5.0, 0.0, 0.0));
	const int64 Frame = ShownFrame();
	// At most 20 captures a second, as in FRaceBattlePip; a new car is captured at once.
	const double PipWall = FPlatformTime::Seconds();
	if (Subject != PipLastCar || (Frame != PipLastFrame && PipWall - PipLastCapture >= 0.05))
	{
		PipLastCapture = PipWall;
		// Wet race: same grade-down as the battle window (FRaceBattlePip::WetGain); a dry race leaves the capture's own grade.
		auto& PipGrade = PipCapture->PostProcessSettings;
		PipGrade.bOverride_ColorGain = bRaceRain;
		PipGrade.ColorGain = bRaceRain ? FVector4(FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, 1.0) : FVector4(1.0, 1.0, 1.0, 1.0);
		PipCapture->CaptureScene();
		PipLastFrame = Frame;
		PipLastCar = Subject;
	}
}

void ARaceSpectatorGameMode::ScanLaps()
{
	if (!Recording)
	{
		return;
	}
	const int64 Published = Recording->NumPublished();
	const double L = Track.Length;
	const bool bSectors = LapSectorCount > 0 && L > 0.0;
	for (; LapScanFrame < Published; ++LapScanFrame)
	{
		const FSimFrame& F = Recording->Get(LapScanFrame);
		const int32 N = FMath::Min<int32>(static_cast<int32>(F.CarCount), SimMaxCars);
		for (int32 I = 0; I < N; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars))
			{
				continue;
			}
			const int32 Car = static_cast<int32>(S.car);
			// Completed lap: the sim's own last_lap_s, recorded when it changes.
			if (FMath::IsFinite(S.last_lap_s) && S.last_lap_s > 0.0)
			{
				const float V = static_cast<float>(S.last_lap_s);
				if (!bPrevLapInit[Car] || FMath::Abs(V - PrevLastLap[Car]) > 1e-4f)
				{
					LapHist[Car].Add({LapScanFrame, V});
					PrevLastLap[Car] = V;
					bPrevLapInit[Car] = true;
				}
			}
			if (!bSectors)
			{
				continue;
			}
			if (S.run_state != SIM_RUN_RUNNING || !FMath::IsFinite(S.s))
			{
				SecInit[Car] = false;
				continue;
			}
			double Raw = FMath::Fmod(S.s, L);
			if (Raw < 0.0) { Raw += L; }
			if (!SecInit[Car])
			{
				SecU[Car] = Raw;
				SecPrevRaw[Car] = Raw;
				int32 Cur = LapSectorCount - 1;
				for (int32 B = 0; B < LapSectorCount; ++B)
				{
					if (LapSectorBounds[B] <= Raw) { Cur = B; }
				}
				SecCur[Car] = Cur;
				SecNextIdx[Car] = (Cur + 1) % LapSectorCount;
				double Delta = LapSectorBounds[SecNextIdx[Car]] - Raw;
				if (Delta <= 0.0) { Delta += L; }
				SecNextBoundU[Car] = Raw + Delta;
				SecBoundFrame[Car] = LapScanFrame;
				SecHonest[Car] = false;
				SecInit[Car] = true;
				continue;
			}
			double D = Raw - SecPrevRaw[Car];
			if (D > L * 0.5) { D -= L; }
			else if (D < -L * 0.5) { D += L; }
			SecPrevRaw[Car] = Raw;
			SecU[Car] += D;
			while (SecNextBoundU[Car] <= SecU[Car] + 1e-9)
			{
				const double Dur = static_cast<double>(LapScanFrame - SecBoundFrame[Car]) / SimFrameHz;
				if (SecHonest[Car] && Dur > 1.0)
				{
					SectorEvents[Car].Add({LapScanFrame, SecCur[Car], static_cast<float>(Dur)});
				}
				const int32 Crossed = SecNextIdx[Car];
				SecCur[Car] = Crossed;
				const int32 Next = (Crossed + 1) % LapSectorCount;
				double Gap = LapSectorBounds[Next] - LapSectorBounds[Crossed];
				if (Gap <= 0.0) { Gap += L; }
				SecNextIdx[Car] = Next;
				SecNextBoundU[Car] += Gap;
				SecBoundFrame[Car] = LapScanFrame;
				SecHonest[Car] = true;
			}
		}
	}
}

float ARaceSpectatorGameMode::LastLapAt(int32 Car, int64 Frame) const
{
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return NAN;
	}
	for (int32 I = LapHist[Car].Num() - 1; I >= 0; --I)
	{
		if (LapHist[Car][I].Frame <= Frame)
		{
			return LapHist[Car][I].Seconds;
		}
	}
	return NAN;
}

float ARaceSpectatorGameMode::BestLapAt(int32 Car, int64 Frame) const
{
	float Best = NAN;
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return Best;
	}
	for (const FLapMark& M : LapHist[Car])
	{
		if (M.Frame <= Frame && (!FMath::IsFinite(Best) || M.Seconds < Best))
		{
			Best = M.Seconds;
		}
	}
	return Best;
}

float ARaceSpectatorGameMode::BestSectorAt(int32 Car, int64 Frame, int32 Sector) const
{
	float Best = NAN;
	if (Car < 0 || Car >= SimMaxCars || Frame < 0)
	{
		return Best;
	}
	for (const FSectorEvent& E : SectorEvents[Car])
	{
		if (E.Frame <= Frame && E.Completed == Sector && (!FMath::IsFinite(Best) || E.Seconds < Best))
		{
			Best = E.Seconds;
		}
	}
	return Best;
}

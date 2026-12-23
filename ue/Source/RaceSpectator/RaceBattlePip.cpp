#include "RaceBattlePip.h"

#include "PitCrewPlayback.h"
#include "RaceDirector.h"
#include "RaceRoster.h"
#include "SimRecording.h"

#include "Components/SceneCaptureComponent2D.h"
#include "Engine/GameViewportClient.h"
#include "Engine/SceneCapture2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/World.h"
#include "Fonts/SlateFontInfo.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Slate/SceneViewport.h"

namespace
{
	constexpr int32 VideoW = 480, VideoH = 270;
	constexpr double MinCaptureGap = 0.05; // seconds of wall time: at most 20 captures a second

	bool Running(const SimCarStatus& S) { return S.run_state == SIM_RUN_RUNNING; }

	bool BattleFocus(EBroadcastFocus F)
	{
		return F == EBroadcastFocus::Closing || F == EBroadcastFocus::SideBySide || F == EBroadcastFocus::Settling;
	}

	// Roof height of a car in its own frame, from the bounds of its parts (cached per car).
	double RoofCm(const FTransform& Body, const TArray<TWeakObjectPtr<AActor>>& Parts)
	{
		double Top = 0.0;
		for (const TWeakObjectPtr<AActor>& Weak : Parts)
		{
			const AActor* A = Weak.Get();
			if (!A) { continue; }
			const FBox Box = A->GetComponentsBoundingBox(true);
			if (!Box.IsValid) { continue; }
			const FVector Up = Body.InverseTransformPosition(Box.GetCenter() + FVector(0, 0, Box.GetExtent().Z));
			if (FMath::Abs(Up.X) < 300.0 && FMath::Abs(Up.Y) < 150.0) { Top = FMath::Max(Top, Up.Z); }
		}
		return FMath::Clamp(Top, 95.0, 170.0);
	}
}

FRaceBattlePip::EMode FRaceBattlePip::Choose(const FSimRecording& Rec, int64 Frame, const FShot& Shot, int32& OutCar,
	TFunctionRef<bool(int32)> PitCameraOk)
{
	OutCar = INDEX_NONE;
	if (Frame < 0 || Frame >= Rec.NumPublished()) { return EMode::None; }
	const FSimFrame& K = Rec.Get(Frame);
	const int32 Cars = FMath::Min(int32(K.CarCount), SimMaxCars);

	// A stop in progress for a car the main picture is not showing: the best placed one.
	int32 PitCar = INDEX_NONE;
	for (int32 C = 0; C < Cars; ++C)
	{
		const SimCarStatus& S = K.Status[C];
		if (S.pit_phase != SIM_PIT_STATIONARY || !Running(S) || C == Shot.Car || C == Shot.FocusCar || !PitCameraOk(C)) { continue; }
		if (PitCar == INDEX_NONE || S.position < K.Status[PitCar].position) { PitCar = C; }
	}
	if (PitCar != INDEX_NONE)
	{
		OutCar = PitCar;
		return EMode::Pit;
	}

	// A close fight on air: the chasing car's roof camera.
	if (BattleFocus(Shot.BroadcastFocus) && Shot.FocusCar >= 0 && Shot.FocusCar < Cars
		&& Shot.FocusRival >= 0 && Shot.FocusRival < Cars && Shot.FocusCar != Shot.FocusRival)
	{
		const SimCarStatus& A = K.Status[Shot.FocusCar];
		const SimCarStatus& B = K.Status[Shot.FocusRival];
		if (!Running(A) || !Running(B) || A.pit_phase != SIM_PIT_RACING || B.pit_phase != SIM_PIT_RACING) { return EMode::None; }
		const int32 Behind = A.position > B.position ? Shot.FocusCar : Shot.FocusRival;
		// The main picture is already this car's onboard: nothing to add.
		if (Shot.Kind == ECamKind::Onboard && Shot.Car == Behind) { return EMode::None; }
		OutCar = Behind;
		return EMode::Battle;
	}
	return EMode::None;
}

bool FRaceBattlePip::Create(UWorld* World)
{
	auto* Viewport = World ? World->GetGameViewport() : nullptr;
	if (!Viewport || IsRunningDedicatedServer() || FParse::Param(FCommandLine::Get(), TEXT("nullrhi"))) { return false; }
	auto* Rig = World->SpawnActor<ASceneCapture2D>();
	auto* Camera = Rig ? Rig->GetCaptureComponent2D() : nullptr;
	if (!Camera) { return false; }
	// Same lean setup as the rear-view mirror: no shadows, GI, reflections or eye adaptation.
	Camera->bCaptureEveryFrame = false;
	Camera->bCaptureOnMovement = false;
	Camera->bAlwaysPersistRenderingState = false;
	Camera->PrimitiveRenderMode = ESceneCapturePrimitiveRenderMode::PRM_RenderScenePrimitives;
	Camera->MaxViewDistanceOverride = 12000.f;
	Camera->LODDistanceFactor = 2.f;
	Camera->CaptureSource = SCS_FinalColorLDR;
	Camera->ShowFlags.SetDynamicShadows(false);
	Camera->ShowFlags.SetMotionBlur(false);
	Camera->ShowFlags.SetEyeAdaptation(false);
	Camera->ShowFlags.SetBloom(false);
	Camera->ShowFlags.SetScreenSpaceReflections(false);
	Camera->ShowFlags.SetAmbientOcclusion(false);
	Camera->ShowFlags.SetVolumetricFog(false);
	Camera->PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod = true;
	Camera->PostProcessSettings.DynamicGlobalIlluminationMethod = EDynamicGlobalIlluminationMethod::None;
	Camera->PostProcessSettings.bOverride_ReflectionMethod = true;
	Camera->PostProcessSettings.ReflectionMethod = EReflectionMethod::None;
	Camera->PostProcessBlendWeight = 1.f;
	auto* RT = NewObject<UTextureRenderTarget2D>(Rig, TEXT("BattlePipVideo"));
	RT->ClearColor = FLinearColor(.031f, .046f, .056f, 1.f);
	RT->InitCustomFormat(VideoW, VideoH, PF_B8G8R8A8, false);
	RT->UpdateResourceImmediate(true);
	Camera->TextureTarget = RT;
	Capture = Rig;

	return true;
}

void FRaceBattlePip::Update(UWorld* World, const FInput& In)
{
	// The command line does not change while the process runs: read -SimAppNoPip on the first update only.
	if (!bCommandLineChecked) { bCommandLineChecked = true; bDisabledByCommandLine = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoPip")); }
	if (!bEnabled || bDisabledByCommandLine || bCreateFailed || !In.bAllowed || !In.Recording || !In.Shot || !In.Cars || !In.Actors)
	{
		Hide();
		return;
	}
	auto* V = World ? World->GetGameViewport() : nullptr;
	if (!V || !V->Viewport) { Hide(); return; }
	const FIntPoint Size = V->Viewport->GetSizeXY();
	if (Size.X < 640 || Size.Y < 360) { Hide(); return; }

	int32 Car = INDEX_NONE;
	FVector PitEye, PitTarget;
	const FPitCrewPlayback* Crew = In.PitCrew;
	const EMode Mode = Choose(*In.Recording, In.Frame, *In.Shot, Car,
		[Crew](int32 C) { FVector E, T; return Crew && Crew->Camera(C, E, T); });
	if (Mode == EMode::Pit) { Crew->Camera(Car, PitEye, PitTarget); }
	if (Mode == EMode::None || !In.Cars->IsValidIndex(Car)) { Hide(); return; }
	if (!Capture.IsValid() && !Create(World)) { bCreateFailed = true; return; }

	if (Mode != LastMode || Car != LastCar) { Mode == EMode::Pit ? ++PitShows : ++BattleShows; }

	const double Wall = FPlatformTime::Seconds();
	const bool bChanged = Mode != LastMode || Car != LastCar;
	if (!bChanged && (Wall - LastCapture < MinCaptureGap || In.Frame == LastFrame)) { return; }

	auto* Camera = Capture->GetCaptureComponent2D();
	// Wet race: the SkyLight and wet road wash the capture out (no eye adaptation here, so the main camera's
	// exposure bias does not apply). 2^-1.5 on the colour gain; a dry race keeps the capture's own grade.
	Camera->PostProcessSettings.bOverride_ColorGain = In.bRain;
	Camera->PostProcessSettings.ColorGain = In.bRain ? FVector4(WetGain, WetGain, WetGain, 1.0) : FVector4(1.0, 1.0, 1.0, 1.0);
	if (Mode == EMode::Battle)
	{
		// Roof camera just above the chasing car, looking down the road at the car ahead.
		const FTransform& Body = (*In.Cars)[Car];
		if (Roof.Num() <= Car) { Roof.SetNumZeroed(Car + 1); }
		if (Roof[Car] <= 0.0) { Roof[Car] = In.Actors->IsValidIndex(Car) ? RoofCm(Body, (*In.Actors)[Car]) : 125.0; }
		const double Z = Roof[Car] + 14.0;
		Camera->FOVAngle = 74.f;
		Capture->SetActorLocationAndRotation(Body.TransformPosition(FVector(-20.0, 0.0, Z)),
			Body.TransformRotation(FRotator(-4.0, 0.0, 0.0).Quaternion()));
	}
	else
	{
		Camera->FOVAngle = 52.f;
		Capture->SetActorLocationAndRotation(PitEye, (PitTarget - PitEye).Rotation());
	}
	Camera->CaptureScene();
	++Captures;
	LastCapture = Wall;
	LastFrame = In.Frame;
	LastMode = Mode;
	LastCar = Car;
}

void FRaceBattlePip::Hide()
{
	LastMode = EMode::None;
	LastCar = INDEX_NONE;
}

void FRaceBattlePip::Stop()
{
	if (auto* A = Capture.Get()) { A->Destroy(); }
	Capture.Reset();
	LastCar = INDEX_NONE;
	LastFrame = INDEX_NONE;
	LastMode = EMode::None;
}

UTextureRenderTarget2D* FRaceBattlePip::VisibleTarget() const
{
	const auto* Rig = Capture.Get();
	return LastMode != EMode::None && Rig ? Rig->GetCaptureComponent2D()->TextureTarget.Get() : nullptr;
}

FString FRaceBattlePip::Label() const
{
	const FString Who = RaceRoster::Label(LastCar);
	return LastMode == EMode::Pit ? FString::Printf(TEXT("PIT STOP   %s"), *Who) : FString::Printf(TEXT("ONBOARD   %s"), *Who);
}

FString FRaceBattlePip::Report() const
{
	return FString::Printf(TEXT("pip_enabled=%d\npip_disabled_cmdline=%d\npip_captures=%d\npip_battle_shows=%d\npip_pit_shows=%d\n"),
		bEnabled ? 1 : 0, bDisabledByCommandLine ? 1 : 0, Captures, BattleShows, PitShows);
}

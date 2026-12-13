#include "RaceBattlePip.h"

#include "PitCrewPlayback.h"
#include "RaceDirector.h"
#include "RaceRoster.h"
#include "SimRecording.h"

#include "Brushes/SlateColorBrush.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/GameViewportClient.h"
#include "Engine/SceneCapture2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/World.h"
#include "Fonts/SlateFontInfo.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Slate/SceneViewport.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SConstraintCanvas.h"
#include "Widgets/SOverlay.h"
#include "Widgets/Text/STextBlock.h"

struct FRaceBattlePipPanel
{
	FSlateBrush Video;
	FAnchors Corners;
	FString Label;
	bool bVisible = false;
};

namespace
{
	constexpr int32 VideoW = 480, VideoH = 270;
	constexpr double MinCaptureGap = 0.05; // seconds of wall time: at most 20 captures a second
	constexpr double PanelWidth = 0.235;    // of the viewport width
	constexpr double PanelRight = 0.985, PanelTop = 0.105;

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

	Panel = MakeShared<FRaceBattlePipPanel>();
	Panel->Video.DrawAs = ESlateBrushDrawType::Image;
	Panel->Video.SetImageSize(FVector2D(VideoW, VideoH));
	Panel->Video.SetResourceObject(RT);
	static const FSlateColorBrush Bezel(FLinearColor(.012f, .016f, .019f, 1.f));
	static const FSlateColorBrush Tag(FLinearColor(.02f, .025f, .03f, .78f));
	Widget = SNew(SConstraintCanvas)
		.Visibility_Lambda([Model = Panel]() { return Model->bVisible ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
		+ SConstraintCanvas::Slot().Anchors_Lambda([Model = Panel]() { return Model->Corners; }).Offset(FMargin(0))
		[
			SNew(SBorder).BorderImage(&Bezel).Padding(FMargin(3))
			[
				SNew(SOverlay)
				+ SOverlay::Slot()[SNew(SImage).Image(&Panel->Video)]
				+ SOverlay::Slot().HAlign(HAlign_Left).VAlign(VAlign_Top).Padding(6.f)
				[
					SNew(SBorder).BorderImage(&Tag).Padding(FMargin(7.f, 2.f))
					[
						SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold", 10)).ColorAndOpacity(FLinearColor(.93f, .95f, .97f))
						.Text_Lambda([Model = Panel]() { return FText::FromString(Model->Label); })
					]
				]
			]
		];
	Viewport->AddViewportWidgetContent(Widget.ToSharedRef(), 8);
	return true;
}

void FRaceBattlePip::Update(UWorld* World, const FInput& In)
{
	if (!bDisabledByCommandLine && FParse::Param(FCommandLine::Get(), TEXT("SimAppNoPip"))) { bDisabledByCommandLine = true; }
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

	const double W = PanelWidth;
	const double H = W * double(Size.X) / Size.Y * VideoH / VideoW;
	Panel->Corners = FAnchors(PanelRight - W, PanelTop, PanelRight, PanelTop + H);
	const FString Who = RaceRoster::Label(Car);
	Panel->Label = Mode == EMode::Pit ? FString::Printf(TEXT("PIT STOP   %s"), *Who) : FString::Printf(TEXT("ONBOARD   %s"), *Who);
	if (!Panel->bVisible || Mode != LastMode || Car != LastCar) { Mode == EMode::Pit ? ++PitShows : ++BattleShows; }
	Panel->bVisible = true;

	const double Wall = FPlatformTime::Seconds();
	const bool bChanged = Mode != LastMode || Car != LastCar;
	if (!bChanged && (Wall - LastCapture < MinCaptureGap || In.Frame == LastFrame)) { return; }

	auto* Camera = Capture->GetCaptureComponent2D();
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
	if (Panel) { Panel->bVisible = false; }
	LastMode = EMode::None;
	LastCar = INDEX_NONE;
}

void FRaceBattlePip::Stop(UWorld* World)
{
	if (World && World->GetGameViewport() && Widget)
	{
		World->GetGameViewport()->RemoveViewportWidgetContent(Widget.ToSharedRef());
	}
	Widget.Reset();
	Panel.Reset();
	if (auto* A = Capture.Get()) { A->Destroy(); }
	Capture.Reset();
	LastCar = INDEX_NONE;
	LastFrame = INDEX_NONE;
	LastMode = EMode::None;
}

FString FRaceBattlePip::Report() const
{
	return FString::Printf(TEXT("pip_enabled=%d\npip_disabled_cmdline=%d\npip_captures=%d\npip_battle_shows=%d\npip_pit_shows=%d\n"),
		bEnabled ? 1 : 0, bDisabledByCommandLine ? 1 : 0, Captures, BattleShows, PitShows);
}

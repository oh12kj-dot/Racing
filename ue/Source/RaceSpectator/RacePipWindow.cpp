#include "RacePipWindow.h"
#include "RaceSpectatorGameMode.h"
#include "BrakeLockSmoke.h"
#include "GenericPlatform/GenericWindow.h"
#include "GameFramework/GameModeBase.h"
#include "RaceHud.h"
#include "RaceDirector.h"
#include "RaceDirectorV1.h"
#include "RaceCameraStabilizer.h"
#include "BroadcastReplay.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "VenueMotion.h"
#include "VenueFacilities.h"
#include "VenueScreens.h"
#include "CineCameraSettings.h"
#include "GT3Effects.h"
#include "RaceWetVisuals.h"
#include "RaceDust.h"
#include "CourseSmoke.h"
#include "CourseHeatShimmer.h"
#include "CourseLensDrops.h"
#include "RaceYellowFlags.h"
#include "RaceImpactFx.h"
#include "RaceBattlePip.h"
#include "GT3Cockpit.h"
#include "FormulaGrid.h"
#include "RoadCarGrid.h"
#include "GaragePhotoCamera.h"
#include "GT3RearView.h"
#include "PitCrewPlayback.h"
#include "RaceAudio.h"
#include "PitComparison.h"
#include "SeriesStore.h"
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
#include "RaceGarageStudio.h"
#include "RaceQaViews.h"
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
#include "Misc/FileHelper.h"
#include "Misc/ConfigCacheIni.h"
#include "GenericPlatform/GenericApplication.h"
#include "Widgets/SWindow.h"
#include "SceneViewExtension.h"
#include "SceneView.h"
#include "DynamicResolutionState.h"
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
#include "RaceFiles.h"
#include "RaceText.h"

using namespace RaceFiles;
using namespace RaceText;

/** PiP camera + capture target (held at the subject car's onboard pose each frame). */
void FRacePipWindow::SpawnPip()
{
	FActorSpawnParameters PipParams;
	PipParams.Name = TEXT("PipCam");
	PipCamActor = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, PipParams);
	PipRT = NewObject<UTextureRenderTarget2D>(&Host);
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

void FRacePipWindow::UpdateBattlePip(const FShot& Shot, bool bAllowed)
{
    // Battle / pit window (display only). Not over menus, settings, inspect or scripted shots.
    FRaceBattlePip::FInput Pip;
    Pip.Recording=Host.Playback.Recording.Get();
    Pip.Frame=Host.Playback.Recording ? Host.Playback.ShownFrame() : INDEX_NONE;
    Pip.Shot=&Shot;
    Pip.Cars=&Host.Field.CarTransforms;
    Pip.Actors=&Host.Field.CarActors;
    Pip.PitCrew=&Host.Field.PitCrew;
    Pip.bRain=Host.Run.bRaceRain;
    Pip.bAllowed=bAllowed && Host.Screen.bShowRaceHud && !Host.Screen.SettingsPanel && !Host.Screen.StartMenu.IsValid() && Host.Run.VenueOverview.IsEmpty()
        && (!Host.Run.bScripted || FSimAppOptions::Get().bPip);
    BattlePip.Update(GetWorld(),Pip);
}

void FRacePipWindow::TogglePip()
{
	bPipEnabled = !bPipEnabled && PipCamActor.IsValid();
	PipLastFrame = -1;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op pip=%d"), bPipEnabled ? 1 : 0);
}

void FRacePipWindow::UpdatePipPicture(int32 Subject)
{
	if (auto* Target = Host.Screen.bShowRaceHud ? BattlePip.VisibleTarget() : nullptr)
	{
		Host.Screen.HudModel->bPipVisible = true;
		Host.Screen.HudModel->PipTarget = Target;
		Host.Screen.HudModel->PipLabel = BattlePip.Label();
		return;
	}
	const bool bShow = Host.Screen.bShowRaceHud && bPipEnabled && !Host.Screen.SettingsPanel && PipCamActor.IsValid() && PipCapture.IsValid()
		&& Host.Playback.Phase == ERacePhase::Playing && Host.Field.CarTransforms.IsValidIndex(Subject);
	Host.Screen.HudModel->bPipVisible = bShow;
	Host.Screen.HudModel->PipLabel = bShow ? FString::Printf(TEXT("ONBOARD  #%d"), Subject + 1) : FString();
	if (bShow)
	{
		Host.Screen.HudModel->PipTarget = PipRT;
	}
	else
	{
		Host.Screen.HudModel->PipTarget.Reset();
		PipLastFrame = -1;
		PipLastCar = INDEX_NONE;
		return;
	}
	const FTransform& Car = Host.Field.CarTransforms[Subject];
	PipCamActor->SetActorLocationAndRotation(Car.TransformPosition(FVector(30.0, 0.0, 145.0)),
		Car.GetRotation().Rotator() + FRotator(-5.0, 0.0, 0.0));
	const int64 Frame = Host.Playback.ShownFrame();
	// At most 20 captures a second, as in FRaceBattlePip; a new car is captured at once.
	const double PipWall = FPlatformTime::Seconds();
	if (Subject != PipLastCar || (Frame != PipLastFrame && PipWall - PipLastCapture >= 0.05))
	{
		PipLastCapture = PipWall;
		// Wet race: same grade-down as the battle window (FRaceBattlePip::WetGain); a dry race leaves the capture's own grade.
		auto& PipGrade = PipCapture->PostProcessSettings;
		PipGrade.bOverride_ColorGain = Host.Run.bRaceRain;
		PipGrade.ColorGain = Host.Run.bRaceRain ? FVector4(FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, FRaceBattlePip::WetGain, 1.0) : FVector4(1.0, 1.0, 1.0, 1.0);
		PipCapture->CaptureScene();
		PipLastFrame = Frame;
		PipLastCar = Subject;
	}
}

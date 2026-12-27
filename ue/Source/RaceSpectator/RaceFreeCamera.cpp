#include "RaceFreeCamera.h"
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

ACineCameraActor* FRaceFreeCamera::ActiveViewActor() const
{
	return Host.Run.bUseDirector && Host.AppCam ? Host.AppCam.Get() : Host.Camera.Get();
}

void FRaceFreeCamera::StartFreeCamera(const FVector& Loc, const FRotator& Rot)
{
	FreeLoc = Loc;
	FreeRot = Rot;
	bFreeCam = true;
}

void FRaceFreeCamera::StopFreeCamera()
{
	bFreeCam = false;
}

void FRaceFreeCamera::LookFree(FVector2D Delta)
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

void FRaceFreeCamera::UpdateFreeCamera(float DeltaSeconds)
{
	ACineCameraActor* ViewActor = ActiveViewActor();
	if (!ViewActor)
	{
		return;
	}
	if (!Host.Screen.SettingsPanel && !Host.Screen.StartMenuPrompt)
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
	ViewActor->SetActorLocationAndRotation(FreeLoc, FreeRot);
}

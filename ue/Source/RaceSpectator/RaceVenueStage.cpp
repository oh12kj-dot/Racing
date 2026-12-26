#include "RaceVenueStage.h"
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

bool FRaceVenueStage::BuildCircuit()
{
	FString Error;
	if (!Track.Load(SimAssetsDir() / TEXT("tracks/aoyama_ring.frames.json"), Error) || !SpawnTrackMesh(GetWorld(), Track, Error, Host.Run.bRaceRain, Host.Run.bCmdVenueWalls))
	{
		Host.Fail(FString::Printf(TEXT("track: %s"), *Error), 3);
		return false;
	}
	return true;
}

/** -SimAppVenueProbe=: how far the venue's construction got. */
void FRaceVenueStage::MarkVenue(const TCHAR* Step) const
{
	FString File;
	if (!FSimAppOptions::Get().VenueProbe.Read(File) || File.IsEmpty()) return;
	FFileHelper::SaveStringToFile(FString(Step) + TEXT("\n"), *File, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

bool FRaceVenueStage::BuildVenue(FString& PitJson)
{
    MarkVenue(TEXT("terrain-start"));
    const bool bPolish = !FSimAppOptions::Get().bNoVenuePolish;
    if (!VenueScene.Build(GetWorld(), Track,bPolish))
    {
        Host.Fail(TEXT("cannot create Aoyama background terrain"), 3);
        return false;
    }
    MarkVenue(TEXT("terrain-ready"));
    bVenueSight = !FSimAppOptions::Get().bNoVenueSight;
    if (!FFileHelper::LoadFileToString(PitJson, *(SimAssetsDir() / TEXT("tracks/aoyama_ring.pit.json"))) ||
        !VenueFacilities.Build(GetWorld(),Track,VenueScene,PitJson,bPolish,VenueMotion::WindDirection(Host.Run.Seed)))
    {
        MarkVenue(TEXT("facilities-failed"));
        Host.Fail(TEXT("cannot create Aoyama trackside facilities"),3);
        return false;
    }
    MarkVenue(bPolish ? TEXT("facilities-polished") : TEXT("facilities-baseline"));
    MarkVenue(TEXT("facilities-ready"));
    if (bPolish && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
        VenueScreens.Build(GetWorld(),Track,VenueScene);
    VenueWind.Begin(GetWorld(),Host.Run.Seed);
	return true;
}

bool FRaceVenueStage::BuildRoadDetail()
{
    if (!SpawnVenueRoadDetail(GetWorld(),Track,VenueScene))
    {
        MarkVenue(TEXT("road-markings-failed"));
        Host.Fail(TEXT("cannot create Aoyama road markings"),3);
        return false;
    }
    MarkVenue(TEXT("road-markings-ready"));
	return true;
}

#include "RacePlayback.h"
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
#include "RaceStatus.h"
#include "RaceText.h"

using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;

namespace
{
	constexpr float Speeds[] = {0.5f, 1.f, 2.f, 4.f, 8.f};
}

void FRacePlayback::NoteScan(FRaceFrameTimer& Timer)
{
	Timer.Mark(Timer.Row->Scan);
	Timer.Row->RaceT = PlaySeconds; Timer.Row->Frame = static_cast<int32>(ShownFrame());
	Timer.Row->Published = static_cast<int32>(Recording->NumPublished());
	Timer.Row->bWaiting = bWaiting; Timer.Row->bPaused = bPaused;
}

void FRacePlayback::SetPaused(bool bPause)
{
	bPaused = bPause;
}

/** Moves the read position. Nothing is recomputed. */
void FRacePlayback::ShowAt(double Seconds)
{
	PlaySeconds = Seconds;
}

void FRacePlayback::SetGridClock(double Seconds)
{
	GridShow = Seconds;
}

void FRacePlayback::ShowBanner(const FString& Text, uint64 UntilTick)
{
	BannerText = Text;
	BannerUntilTick = UntilTick;
}

void FRacePlayback::StartPlayback()
{
	Phase = ERacePhase::Playing;
	PlaySeconds = 0.0;
}

void FRacePlayback::EndPlayback()
{
	Phase = ERacePhase::Done;
}

void FRacePlayback::ReleaseRecording()
{
	ShutdownWorker();
	Worker.Reset();
	Recording.Reset(); // after the join: nothing reads or writes it any more
}

void FRacePlayback::AdvancePicture(double RaceSeconds)
{
	PlaySeconds += RaceSeconds;
}

/** The shown time never passes the computed edge (LIVE). */
void FRacePlayback::HoldAtLiveEdge(bool bDrive)
{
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
	if (bDrive)
	{
		// Real-time drive: show the newest finished tick one tick late, interpolated, never "buffering".
		PlaySeconds = FMath::Max(0.0, LiveEdge - 1.0 / SimFrameHz);
		bWaiting = false;
	}
}

void FRacePlayback::ClearWaiting()
{
	bWaiting = false;
}

double FRacePlayback::LiveEdgeSeconds() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	return Published > 0 ? static_cast<double>(Published - 1) / SimFrameHz : 0.0;
}

int64 FRacePlayback::ShownFrame() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (Published == 0)
	{
		return -1;
	}
	// The frame at or just before the shown time (the HUD shows recorded values, not interpolated ones).
	return FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(PlaySeconds * SimFrameHz + 1e-6)), 0, Published - 1);
}

void FRacePlayback::TogglePause()
{
	bPaused = !bPaused;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op %s play_s=%.3f"), bPaused ? TEXT("pause") : TEXT("play"), PlaySeconds);
}

void FRacePlayback::SetSpeed(float NewSpeed)
{
	Speed = FMath::Clamp(NewSpeed, 0.5f, 8.f);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op speed=%.1f play_s=%.3f"), Speed, PlaySeconds);
}

void FRacePlayback::StepSpeed(int32 Dir)
{
	int32 Idx = 1;
	for (int32 I = 0; I < static_cast<int32>(UE_ARRAY_COUNT(Speeds)); ++I)
	{
		if (FMath::IsNearlyEqual(Speeds[I], Speed)) { Idx = I; }
	}
	SetSpeed(Speeds[FMath::Clamp(Idx + Dir, 0, static_cast<int32>(UE_ARRAY_COUNT(Speeds)) - 1)]);
}

int64 FRacePlayback::OvertakeFrame(const SimPassEvent& P) const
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

void FRacePlayback::RefreshPasses()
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
		}
	}
}

void FRacePlayback::ShutdownWorker()
{
	if (Worker)
	{
		Worker->StopAndJoin();
	}
}

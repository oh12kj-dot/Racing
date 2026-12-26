#include "RaceRunSummary.h"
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
#include "RaceWheels.h"

using namespace RaceFiles;
using namespace RaceText;
using namespace RaceWheels;

namespace
{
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
}

void FRaceRunSummary::Quit()
{
	if (Host.Playback.Phase == ERacePhase::Playing)
	{
		FinishRun();
	}
}

void FRaceRunSummary::FinishRun()
{
    Host.RaceAudio.Stop();
    Host.RaceAudio.Save();
	Host.Playback.EndPlayback();
	const double PlayWall = FPlatformTime::Seconds() - Host.Reports.PlayWallStart;
	const FRaceTotals Totals = HashRecording();
	Host.Playback.ShutdownWorker(); // joins: worker fields below are final
	const uint64 LastTick = Host.Playback.Recording->Get(Totals.HashFrames - 1).SimTick;
	LogTotals(Totals, PlayWall);
	LogPasses(LastTick);
	const int64 FinishFrame = Host.Facts.FindFinishFrame();
	Host.Field.WriteCarReports();
	const FString DustLine = Host.Field.CountDust();
	WriteSceneReports();
	WriteRaceReport(Totals, FinishFrame, DustLine);
	WriteCameraReports();
	Host.Reports.WriteTimingReport();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP finish_frame=%lld hud_finish_frame=%lld"), FinishFrame, Host.Facts.LeaderFinishFrame);
	if (Host.Run.bUseDirector) Host.Desk.LogDirector();
	Host.Facts.LogFlagFrames();
	for (int64 Frame : {int64(600), int64(3000), int64(9000)})
	{
		Host.Field.LogCoordSample(Frame);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP done exit=0"));
	FPlatformMisc::RequestExitWithStatus(false, 0);
}

/** Hashes the recorded body poses (the determinism digest) and counts what is not a number. */
FRaceTotals FRaceRunSummary::HashRecording() const
{
	FRaceTotals T;
	// Determinism evidence: FNV-1a 64 over the recorded body-pose bytes of frames 0..N
	// (same as tools/ue_build/ref_digest.py --mode frames).
	// Without -SimAppSeconds (scripted or interactive runs) every computed frame is hashed.
	T.HashFrames = Host.Run.RunSeconds > 0.0
		? FMath::Min<int64>(static_cast<int64>(FMath::RoundToDouble(Host.Run.RunSeconds * SimFrameHz)) + 1, Host.Playback.Recording->NumPublished())
		: Host.Playback.Recording->NumPublished();
	uint64 Digest = 0xcbf29ce484222325ull;
	for (int64 I = 0; I < T.HashFrames; ++I)
	{
		const FSimFrame& F = Host.Playback.Recording->Get(I);
		T.Cars = F.CarCount;
		const uint8* Bytes = reinterpret_cast<const uint8*>(F.Body);
		const int64 N = static_cast<int64>(F.CarCount) * sizeof(SimPose);
		for (int64 B = 0; B < N; ++B)
		{
			Digest ^= Bytes[B];
			Digest *= 0x100000001b3ull;
		}
		// So that a short run (-SimAppSeconds) can be compared with the log of a long one, and a difference has a place in time.
		if (I > 0 && I % 600 == 0) { UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest_at frame=%lld digest=0x%016llx"), I, Digest); }
		for (uint32 C = 0; C < F.CarCount; ++C)
		{
			for (double V : F.Body[C].position) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Body[C].orientation) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
		for (uint32 W = 0; W < F.CarCount * 4; ++W)
		{
			for (double V : F.Wheel[W].position) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Wheel[W].orientation) { T.NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
	}
	T.Digest = Digest;
	return T;
}

void FRaceRunSummary::LogTotals(const FRaceTotals& T, double PlayWall) const
{
	const FSimFrame& Last = Host.Playback.Recording->Get(T.HashFrames - 1);
	const double SimSecondsComputed = static_cast<double>(Host.Playback.Recording->NumPublished() - 1) / SimFrameHz;
	const double Compute = Host.Playback.Worker ? Host.Playback.Worker->GetComputeSeconds() : 0.0;

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP abi=%u"), Host.Playback.Worker ? Host.Playback.Worker->GetAbi() : 0u);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cars=%u"), T.Cars);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP frames_hashed=%lld last_sim_tick=%llu"), T.HashFrames, Last.SimTick);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP nan=%lld"), T.NonFinite);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest=0x%016llx"), T.Digest);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP worker sim_s=%.2f compute_s=%.2f realtime_factor=%.2f"),
		SimSecondsComputed, Compute, Compute > 0.0 ? SimSecondsComputed / Compute : 0.0);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback race_s=%.2f wall_s=%.2f starved_frames=%d"),
		Host.Playback.PlaySeconds, PlayWall, Host.Playback.StarvedFrames);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("frame"), Host.Reports.FrameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("game"), Host.Reports.GameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("render"), Host.Reports.RenderMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("gpu"), Host.Reports.GpuMs));
	FString Top;
	for (uint32 I = 0; I < FMath::Min<uint32>(5, Last.ClassCount); ++I)
	{
		Top += FString::Printf(TEXT("%s%u"), I ? TEXT(",") : TEXT(""), Last.Classification[I]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP class=%s"), *Top);
}

void FRaceRunSummary::LogPasses(uint64 LastTick) const
{
	// Passes completed within the hashed range (the worker may have computed further).
	TArray<SimPassEvent> AllPasses;
	if (Host.Playback.Worker)
	{
		Host.Playback.Worker->CopyPasses(0, AllPasses);
	}
	int32 Shown = 0;
	for (const SimPassEvent& P : AllPasses)
	{
		if (P.tick <= LastTick)
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass tick=%llu car=%u opp=%d"), P.tick, P.car, P.opponent);
			++Shown;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP passes=%d (worker total %d)"), Shown, AllPasses.Num());
}

void FRaceRunSummary::WriteSceneReports()
{
    FString CrewReport;
    if(FSimAppOptions::Get().PitCrewReport.Read(CrewReport)) { Host.Field.PitCrew.WriteReport(CrewReport); }
    FString ImmersionReport;
    if(!FSimAppOptions::Get().ImmersionReport.Read(ImmersionReport)) return;
    // Immersion ideas 6, 8, 12, 15 and 17 (display and sound only). The census reads the recording.
    int64 YellowFrames=0; int32 YellowPeak=0; TSet<int32> YellowCars;
    TArray<FRaceYellowFlags::FHazard> Hazards;
    for(int64 F=0; F<Host.Playback.Recording->NumPublished(); F+=30)
    {
        Host.Field.YellowFlags.Scan(*Host.Playback.Recording,F,Host.Facts.LeaderFinishFrame,Hazards);
        YellowFrames+=Hazards.Num()>0;
        YellowPeak=FMath::Max(YellowPeak,Hazards.Num());
        for(const auto& H:Hazards) YellowCars.Add(H.Car);
    }
    const FString Head=FString::Printf(TEXT("roster_enabled=%d\nyellow_census_samples_30f=%lld\nyellow_census_peak_cars=%d\nyellow_census_cars=%d\n"),
        RaceRoster::Enabled()?1:0,YellowFrames,YellowPeak,YellowCars.Num());
    FFileHelper::SaveStringToFile(Head+FRaceImpactFx::Census(*Host.Playback.Recording)+Host.Pip.BattlePip.Report()+Host.RaceAudio.SurroundReport(),*ImmersionReport);
    Host.Field.YellowFlags.WriteReport(ImmersionReport);
    Host.Field.ImpactFx.WriteReport(ImmersionReport);
}

void FRaceRunSummary::WriteRaceReport(const FRaceTotals& T, int64 FinishFrame, const FString& DustLine) const
{
	const double Compute = Host.Playback.Worker ? Host.Playback.Worker->GetComputeSeconds() : 0.0;
	if (!Host.Reports.CmdRaceReportPath.IsEmpty())
	{
		const FString Report=FString::Printf(TEXT(
			"cars=%u\nframes=%lld\nfinish_frame=%lld\nhud_finish_frame=%lld\nplay_s=%.3f\n"
			"compute_s=%.3f\nstarved_frames=%d\nnon_finite=%lld\n%s\n%s\n%s\n%s\n"),
			T.Cars,Host.Playback.Recording->NumPublished(),FinishFrame,Host.Facts.LeaderFinishFrame,Host.Playback.PlaySeconds,Compute,
			Host.Playback.StarvedFrames,T.NonFinite,*Stats(TEXT("frame"),Host.Reports.FrameMs),*Stats(TEXT("game"),Host.Reports.GameMs),
			*Stats(TEXT("render"),Host.Reports.RenderMs),*Stats(TEXT("gpu"),Host.Reports.GpuMs));
		FFileHelper::SaveStringToFile(Report+DustLine,*Host.Reports.CmdRaceReportPath);
	}
}

void FRaceRunSummary::WriteCameraReports() const
{
	if (!Host.Reports.InstantReplayReportPath.IsEmpty())
	{
		const FString Summary = FString::Printf(TEXT("replays_started=%d completed=%d interrupted=%d deferred=%d live_end=%.3f\n"),
			Host.Replay.InstantReplay.Started, Host.Replay.InstantReplay.Completed, Host.Replay.InstantReplay.Interrupted, Host.Replay.InstantReplay.Deferred, Host.Playback.PlaySeconds);
		FFileHelper::SaveStringToFile(Summary + TEXT("race_s,picture_s,swap_s,confirmed_s,car,rival\n") + Host.Reports.InstantReplaySamples,
			*Host.Reports.InstantReplayReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Host.Reports.LiveCameraReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,picture_s,dt,view_cut,replay,waiting,pause,kind,rig,car,x,y,z,pitch,yaw,roll,focal\n");
		FFileHelper::SaveStringToFile(Heading + Host.Reports.LiveCameraReportRows, *Host.Reports.LiveCameraReportPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Host.Reports.BroadcastReportPath.IsEmpty())
	{
		const FString Heading = TEXT("t,car,car2,focus,rival,phase,lens,rig,cut,first_visible,second_visible,x,y,z,yaw,focal\n");
		FFileHelper::SaveStringToFile(Heading + Host.Reports.BroadcastReportRows, *Host.Reports.BroadcastReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
	if (!Host.Reports.SightReportPath.IsEmpty())
	{
		const FString Heading = TEXT("race_s,dt,shot_start,kind,rig_kind,rig,car,car2,x,y,z,need_car,need_car2,sight_cm,lift_cm,pos_err_cm,car_s,car_t,car2_s,car2_t\n");
		FFileHelper::SaveStringToFile(Heading + Host.Reports.SightReportRows, *Host.Reports.SightReportPath,
			FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString::Printf(TEXT("queries=%d total_ms=%.3f max_ms=%.3f\n"), Host.Reports.SightQueries, Host.Reports.SightMsTotal, Host.Reports.SightMsMax),
			*(Host.Reports.SightReportPath + TEXT(".cost.txt")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		FFileHelper::SaveStringToFile(FString(TEXT("t,rig,rig_kind,car,car2,lift_cm,car_s,car_t,speed,env_cm\n")) + Host.Reports.SightQueryRows,
			*(Host.Reports.SightReportPath + TEXT(".queries.csv")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}
}

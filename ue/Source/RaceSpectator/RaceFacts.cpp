#include "RaceFacts.h"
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

void FRaceFacts::ResetFacts()
{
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
		SectorClock[C] = {};
	}
	Sectors = {};
}

void FRaceFacts::UpdatePitCompare()
{
	PitCompareView = (Host.Run.IsPitComparisonRace() || Host.Run.bRaceStrategy) ? PitComparison.Update(*Host.Playback.Recording,Host.Playback.ShownFrame(),Host.Venue.Track.Length,Host.Playback.PassCache,true)
		: FPitComparison::FView{};
}

void FRaceFacts::ReportPitCompare()
{
    const auto& V=PitCompareView;
    const auto K=V.Id*4+int64(V.Stage);
    if (!Host.Reports.PitCompareReport.IsEmpty() && K!=LastPitCompareKey)
    {
        const FString Line=FString::Printf(TEXT("frame=%lld stage=%d a=%d b=%d before=%+.3f rejoin_m=%+.3f after=%+.3f both_m=%+.3f\n"),
            Host.Playback.ShownFrame(),int32(V.Stage),V.A+1,V.B+1,V.Before,V.Rejoin,V.After,V.Both);
        FFileHelper::SaveStringToFile(Line,*Host.Reports.PitCompareReport,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
            &IFileManager::Get(),FILEWRITE_Append);
        LastPitCompareKey=K;
    }
}

void FRaceFacts::ScanFlags()
{
	// Incremental and from the recording only: the result is a fact about the race; the HUD then
	// shows the part of it that has happened by the shown frame, so rewinding shows the same thing.
	const int64 Published = Host.Playback.Recording->NumPublished();
	if (Host.Run.TotalLaps == 0)
	{
		ScannedFrames = Published;
		return;
	}
	for (; ScannedFrames < Published; ++ScannedFrames)
	{
		const FSimFrame& F = Host.Playback.Recording->Get(ScannedFrames);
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
			bFinished |= F.Status[I].laps >= Host.Run.TotalLaps + GridLineCrossings;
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
			if (S.laps >= Host.Run.TotalLaps + GridLineCrossings)
			{
				FlagFrame[S.car] = ScannedFrames;
				FlagLaps[S.car] = S.laps;
			}
		}
	}
}

/** Seconds since this car last crossed the line, or NaN. */
double FRaceFacts::CurrentLapAt(int32 PanelCar, int64 FrameIdx) const
{
	double CurLapS = NAN;
	if (Sectors.Num() > 0)
	{
		const int32 LastSector = (Sectors.Line + Sectors.Num() - 1) % Sectors.Num();
		for (int32 I = SectorEvents[PanelCar].Num() - 1; I >= 0; --I)
		{
			const FRaceSectorEvent& E = SectorEvents[PanelCar][I];
			if (E.Frame > FrameIdx || E.Completed != LastSector) { continue; }
			CurLapS = static_cast<double>(FrameIdx - E.Frame) / SimFrameHz;
			break;
		}
	}
	return CurLapS;
}

FString FRaceFacts::BestSectorsText(int32 PanelCar, int64 FrameIdx) const
{
	if (Sectors.Num() <= 0) return TEXT("SECTORS --");
	FString Sec = TEXT("BEST ");
	for (int32 I = 0; I < Sectors.Num(); ++I)
	{
		Sec += FString::Printf(TEXT("%sS%d %s"), I > 0 ? TEXT("  ") : TEXT(""), I + 1,
			*LapClock(BestSectorAt(PanelCar, FrameIdx, I)));
	}
	return Sec;
}

double FRaceFacts::TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const
{
	// Timing-loop gap from the recording: how long ago the car ahead was where this car is now
	// (first recorded frame in which its (laps, s) reached this car's). Display only.
	auto Reached = [this, AheadCar, &Car](int64 I)
	{
		const SimCarStatus* A = FindStatus(Host.Playback.Recording->Get(I), AheadCar);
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
		const SimCarStatus* A = FindStatus(Host.Playback.Recording->Get(FrameIdx), AheadCar);
		if (!A || Host.Venue.Track.Length <= 0.0)
		{
			return std::numeric_limits<double>::quiet_NaN();
		}
		return RaceOrder::Metres(PlaceOf(*A), PlaceOf(Car), Host.Venue.Track.Length) / FMath::Max(Car.speed_mps, 5.0);
	}
	const int64 Hi = RaceOrder::FirstFrame(0, FrameIdx, Reached);
	return static_cast<double>(FrameIdx - Hi) / SimFrameHz;
}

int64 FRaceFacts::FindFinishFrame() const
{
	// Finish: the first recorded frame in which the leader has completed TotalLaps.
	int64 FinishFrame = -1;
	if (Host.Run.TotalLaps > 0)
	{
		for (int64 I = 0; I < Host.Playback.Recording->NumPublished() && FinishFrame < 0; ++I)
		{
			const FSimFrame& F = Host.Playback.Recording->Get(I);
			for (uint32 C = 0; C < F.CarCount; ++C)
			{
				if (F.Status[C].laps >= Host.Run.TotalLaps + GridLineCrossings) { FinishFrame = I; break; }
			}
		}
	}
	return FinishFrame;
}

void FRaceFacts::LogFlagFrames() const
{
	FString Flags;
	for (int32 C = 0; C < SimMaxCars; ++C)
	{
		Flags += FString::Printf(TEXT("%s%lld"), C ? TEXT(",") : TEXT(""), FlagFrame[C]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP flag_frames=%s"), *Flags);
}

void FRaceFacts::FindSectorBounds()
{
	const FTrackGeometry& Track = Host.Venue.Track;
	Sectors = RaceSectors::Find(Track.SectorSplits.GetData(), Track.SectorSplits.Num(), Track.Length, Track.StartFinishS);
}

TArray<uint32> FRaceFacts::FinishOrderAt(int64 FrameIdx) const
{
	TArray<uint32> Finished;
	const auto& F = Host.Playback.Recording->Get(FrameIdx);
	for (uint32 I=0; I<F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		if (FlagFrame.IsValidIndex(Car) && FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx && FindStatus(F, Car))
			Finished.Add(Car);
	}
	Finished.StableSort([this](uint32 A, uint32 B)
	{
		return RaceOrder::FinishedBefore(FlagLaps[A], FlagFrame[A], FlagLaps[B], FlagFrame[B]);
	});
	return Finished;
}

void FRaceFacts::ScanLaps()
{
	if (!Host.Playback.Recording)
	{
		return;
	}
	const int64 Published = Host.Playback.Recording->NumPublished();
	for (; LapScanFrame < Published; ++LapScanFrame)
	{
		const FSimFrame& F = Host.Playback.Recording->Get(LapScanFrame);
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
			if (Sectors.Num() > 0)
			{
				SectorClock[Car].Step(Sectors, S.s, S.run_state == SIM_RUN_RUNNING, LapScanFrame, SimFrameHz, [&](int32 Sector, double Seconds)
				{
					SectorEvents[Car].Add({LapScanFrame, Sector, static_cast<float>(Seconds)});
				});
			}
		}
	}
}

float FRaceFacts::LastLapAt(int32 Car, int64 Frame) const
{
	if (!HasCar(Car, Frame))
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

float FRaceFacts::BestLapAt(int32 Car, int64 Frame) const
{
	float Best = NAN;
	if (!HasCar(Car, Frame))
	{
		return Best;
	}
	for (const FRaceLapMark& M : LapHist[Car])
	{
		if (M.Frame <= Frame && (!FMath::IsFinite(Best) || M.Seconds < Best))
		{
			Best = M.Seconds;
		}
	}
	return Best;
}

float FRaceFacts::BestSectorAt(int32 Car, int64 Frame, int32 Sector) const
{
	float Best = NAN;
	if (!HasCar(Car, Frame))
	{
		return Best;
	}
	for (const FRaceSectorEvent& E : SectorEvents[Car])
	{
		if (E.Frame <= Frame && E.Completed == Sector && (!FMath::IsFinite(Best) || E.Seconds < Best))
		{
			Best = E.Seconds;
		}
	}
	return Best;
}

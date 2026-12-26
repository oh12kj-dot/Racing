#include "RaceIncidentLog.h"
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

void FRaceIncidentLog::ResetIncidents()
{
	OffRun.Init(0, SimMaxCars);
	LastIncident.Init(INDEX_NONE, SimMaxCars);
	IncidentOpen.Init(false, SimMaxCars);
	IncidentNoted.Init(0, SimMaxCars);
	IncidentNotes.Reset();
	ContactNoted.Reset();
	YellowNoted = 0;
	LastRunState.Init(SIM_RUN_RUNNING, SimMaxCars);
	SlowRun.Init(0, SimMaxCars);
	RefLastBin.Init(INDEX_NONE, SimMaxCars);
}

void FRaceIncidentLog::ScanIncidents()
{
	// Director v1: incidents found in the recording, frame by frame as it is published (the same
	// for every playback, so seeking shows the same facts). Read-only.
	if (Host.Venue.Track.Stations.Num() < 2)
	{
		return;
	}
	if (RefBins.Num() == 0)
	{
		RefBins.SetNum(FMath::Max(1, FMath::CeilToInt32(Host.Venue.Track.Length / RefBinM)));
	}
	const int64 Published = Host.Playback.Recording->NumPublished();
	for (; IncidentScanned < Published; ++IncidentScanned)
	{
		const FSimFrame& F = Host.Playback.Recording->Get(IncidentScanned);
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
			const FTrackStation St = Host.Venue.Track.At(S.s);
			// The normal speed at this place: median of every car's entry speed into this 10 m bin
			// (64-sample ring, forward scan only, so the same recording gives the same answer).
			const int32 Bin = FMath::Clamp(static_cast<int32>(FMath::Fmod(FMath::Fmod(S.s, Host.Venue.Track.Length) + Host.Venue.Track.Length, Host.Venue.Track.Length) / RefBinM), 0, RefBins.Num() - 1);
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
			const FVector3d Tan = (Host.Venue.Track.At(S.s + 0.5).Pos - Host.Venue.Track.At(S.s - 0.5).Pos).GetSafeNormal();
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
}

void FRaceIncidentLog::NoteContactsAndYellows(const FSimFrame& F, int32 N)
{
	// Common gaps item 3 (docs/commentary-common-gaps.md), for the commentary only. A new car/car touch: the
	// solver keeps the strongest contact so far for each car, so a new one shows as a change in it (the same
	// test as RaceImpactFx). The other car is the nearest running car within 8 m along and 3.5 m across.
	if (IncidentScanned >= 1 && Host.Venue.Track.Length > 0.0)
	{
		const FSimFrame& E = Host.Playback.Recording->Get(IncidentScanned - 1);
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
				double D = FMath::Fmod(O.s - S.s, Host.Venue.Track.Length);
				if (D > Host.Venue.Track.Length * 0.5) { D -= Host.Venue.Track.Length; }
				else if (D < -Host.Venue.Track.Length * 0.5) { D += Host.Venue.Track.Length; }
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
	Host.Field.YellowFlags.Scan(*Host.Playback.Recording, IncidentScanned, Host.Facts.LeaderFinishFrame, YellowScratch);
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

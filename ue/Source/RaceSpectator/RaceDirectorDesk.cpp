#include "RaceDirectorDesk.h"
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
#include "RaceWheels.h"

using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;
using namespace RaceWheels;

/** Fixture only: the road car on camera stands alone in the picture. Also on a paused, cached frame. */
void FRaceDirectorDesk::IsolatePhotoCar()
{
    if(Host.Run.bRoadRace && Host.Run.bScripted && Host.Run.bRoadPhotoIsolate && Director)
        Host.Field.RoadGrid.SetPhotoSubject(Host.Run.VenueOverview.StartsWith(TEXT("road")) ? Director->Shot().Car : INDEX_NONE);
}

FRaceShotMark FRaceDirectorDesk::ShotMark() const
{
	return {bHasAppliedShot, AppliedShot.StartT, AppliedShot.Cam, AppliedShot.Car, AppliedShot.Kind};
}

void FRaceDirectorDesk::NoteShot(FRaceFrameTimer& Timer, const FRaceShotMark& Before)
{
	Timer.Mark(Timer.Row->Director);
	if (!Host.Run.bUseDirector || !bHasAppliedShot) return;
	Timer.Row->Camera = static_cast<int32>(AppliedShot.Kind); Timer.Row->Rig = AppliedShot.Cam; Timer.Row->Car = AppliedShot.Car;
	Timer.Row->bCut = !Before.bShot || Before.StartT != AppliedShot.StartT || Before.Rig != AppliedShot.Cam
		|| Before.Car != AppliedShot.Car || Before.Kind != AppliedShot.Kind;
}

void FRaceDirectorDesk::ReportLiveCamera(double MotionSeconds, float DeltaSeconds, bool bReplay)
{
	if (Host.Reports.LiveCameraReportPath.IsEmpty() || !Host.AppCam || Host.Reports.LiveCameraSamples >= 54000) return;
	++Host.Reports.LiveCameraSamples;
	const FVector P = Host.AppCam->GetActorLocation();
	const FRotator R = Host.AppCam->GetActorRotation();
	const auto* Lens = Host.AppCam->GetCineCameraComponent();
	Host.Reports.LiveCameraReportRows += FString::Printf(
		TEXT("%.6f,%.6f,%.6f,%d,%d,%d,%d,%d,%d,%d,%.4f,%.4f,%.4f,%.6f,%.6f,%.6f,%.5f\n"),
		Host.Playback.PlaySeconds, MotionSeconds, DeltaSeconds, int32(Host.View.bLiveCameraCut), int32(bReplay), int32(Host.Playback.bWaiting),
		int32(Host.Playback.bPaused), int32(AppliedShot.Kind), AppliedShot.Cam, AppliedShot.Car,
		P.X, P.Y, P.Z, R.Pitch, R.Yaw, R.Roll, Lens ? Lens->CurrentFocalLength : 0.);
}

void FRaceDirectorDesk::SpeakPitCompare(bool bReplay)
{
	const auto& V=Host.Facts.PitCompareView;
	const auto K=V.Id*4+int64(V.Stage);
    // No calls from an inspection or a skim through clips; the RaceAudio
    // commentary setting and cast still own the cadence and voice.
    if(K!=LastPitSpokenKey && !bReplay && !Host.Playback.bPaused && !Host.Playback.bWaiting && FMath::Abs(Host.Playback.Speed-1.)<.05 &&
        IsLiveBroadcastView() &&
        V.Stage!=FPitComparison::EStage::Entry && AppliedShot.BroadcastFocus!=EBroadcastFocus::SideBySide &&
        // The result may be about the car that stopped later; the audio names only a car in the picture.
        (AppliedShot.Car==V.A || AppliedShot.Car2==V.A ||
            (V.Stage==FPitComparison::EStage::Result && (AppliedShot.Car==V.B || AppliedShot.Car2==V.B))) &&
        Host.RaceAudio.CuePitComparison(V,Host.Playback.ShownFrame()))
    { LastPitSpokenKey=K; }
}

/** What the director showed: passes seen, air time, cuts. */
void FRaceDirectorDesk::LogDirector()
{
	PassSeen.SetNumZeroed(Host.Playback.DirPasses.Num());
	IncidentSeen.SetNumZeroed(Host.IncidentLog.Incidents.Num());
	int32 SwapPlayed = 0, SwapSeen = 0, DonePlayed = 0, DoneSeen = 0;
	for (int32 I = 0; I < PassSeen.Num(); ++I)
	{
		const uint8 B = PassSeen[I];
		SwapPlayed += (B & 1) ? 1 : 0; SwapSeen += (B & 2) ? 1 : 0;
		DonePlayed += (B & 4) ? 1 : 0; DoneSeen += (B & 8) ? 1 : 0;
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass_cover car=%d opp=%d swap_t=%.2f done_t=%.2f swap_played=%d swap_seen=%d done_played=%d done_seen=%d"),
			Host.Playback.DirPasses[I].Car, Host.Playback.DirPasses[I].Opp, Host.Playback.DirPasses[I].SwapT, Host.Playback.DirPasses[I].DoneT, (B & 1) ? 1 : 0, (B & 2) ? 1 : 0, (B & 4) ? 1 : 0, (B & 8) ? 1 : 0);
	}
	{
		int32 DistinctCars = 0;
		for (double A : AirByCar) { DistinctCars += A >= 3.0 ? 1 : 0; }
		int32 Seen = 0;
		for (uint8 B : IncidentSeen) { Seen += B ? 1 : 0; }
		int32 ByKind[5] = {0, 0, 0, 0, 0};
		for (const FDirectorIncident& E : Host.IncidentLog.Incidents) { ++ByKind[E.bMinor ? 4 : FMath::Min<int32>(E.Kind, 3)]; }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_kinds off=%d spin=%d slow=%d retired=%d minor_off=%d ref_ready_t=%.1f"),
			ByKind[0], ByKind[1], ByKind[2], ByKind[3], ByKind[4], Host.IncidentLog.RefReadyT);
		const double Race = FMath::Max(AirRace, 1e-9);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_air version=%s race_s=%.1f battle_avail=%.3f air_battle=%.3f air_leader=%.3f air_onboard=%.3f distinct_cars=%d pingpong=%d mean_shot_s=%.2f wide_shots=%d wide_early=%d incidents=%d incident_seen=%d"),
			TEXT("v1"), AirRace, AirBattleAvail / Race, AirBattle / Race, AirLeader / Race, AirOnboard / Race,
			DistinctCars, AirPingPong, AirShots > 0 ? AirShotSum / AirShots : 0.0, AirWide, AirWideEarly, Host.IncidentLog.Incidents.Num(), Seen);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director cuts=%d short_cuts=%d shortest_cut_shot_s=%.2f longest_shot_s=%.2f pass_swap_seen=%d/%d pass_done_seen=%d/%d"),
		CutsCounted, CutsShort, CutsCounted > 0 ? ShortestCutShot : 0.0, LongestShot, SwapSeen, SwapPlayed, DoneSeen, DonePlayed);
}

/** The director chooses among these rigs, and asks here how high each must stand to see a car. */
void FRaceDirectorDesk::GiveRigsTo(IRaceDirector& Chooser)
{
	Chooser.SetRigs(Host.View.RigS, Host.Venue.Track.Length);
	if (Host.Venue.bVenueSight)
	{
		// Rig choice and the tripod lift see the same wall/hill model, along the shot's path.
		Chooser.SetRigSight([this](int32 Rig, EBroadcastRig Kind, int32 Car, int32 Car2, double T) -> double
		{
			const TArray<FVector>& Eyes = Kind == EBroadcastRig::LowFixed ? Host.View.LowRigLoc : Host.View.RigLoc;
			const double Begin = FPlatformTime::Seconds();
			double Road = 0.0;
			const double Lift = Eyes.IsValidIndex(Rig) ? Host.View.SightLift(Eyes[Rig], Rig, Car, Car2, T, &Road) : 0.0;
			const double Ms = (FPlatformTime::Seconds() - Begin) * 1000.0;
			Host.Reports.SightMsTotal += Ms;
			Host.Reports.SightMsMax = FMath::Max(Host.Reports.SightMsMax, Ms);
			++Host.Reports.SightQueries;
			if (!Host.Reports.SightReportPath.IsEmpty() && Host.Playback.Recording && Host.Playback.Recording->NumPublished() > 0)
			{
				const SimCarStatus* S = FindStatus(Host.Playback.Recording->Get(FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)),
					0, Host.Playback.Recording->NumPublished() - 1)), static_cast<uint32>(FMath::Max(Car, 0)));
				Host.Reports.SightQueryRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%.0f,%.1f,%.2f,%.1f,%.0f\n"), T, Rig, int32(Kind), Car, Car2, Lift,
					S ? S->s : -1.0, S ? S->t : 0.0, S ? S->speed_mps : 0.0, Road);
			}
			return Lift;
		});
	}
}

void FRaceDirectorDesk::BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out)
{
	const FSimFrame& F = Host.Playback.Recording->Get(FrameIdx);
	Out.T = Host.Playback.PlaySeconds;
	Out.CarS.Init(0.0, SimMaxCars);
	Out.Traffic.SetNum(SimMaxCars);
	const int64 PitAgo = FrameIdx - 6 * SimFrameHz;
	const FSimFrame* BeforePit = PitAgo >= 0 ? &Host.Playback.Recording->Get(PitAgo) : nullptr;
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const auto& S = F.Status[I];
		if (S.car >= static_cast<uint32>(SimMaxCars)) continue;
		Out.CarS[S.car] = S.s;
		{
			auto& C = Out.Traffic[S.car];
			// S may be wrapped or unwrapped depending on the sim's track projection.
			const double Local = FMath::Fmod(FMath::Fmod(S.s, Host.Venue.Track.Length) + Host.Venue.Track.Length, Host.Venue.Track.Length);
			C.ProgressM = static_cast<double>(S.laps) * Host.Venue.Track.Length + Local;
			C.LateralM = S.t;
			C.SpeedMps = S.speed_mps;
			C.Position = static_cast<int32>(S.position);
			C.Pit = static_cast<uint8>(S.pit_phase);
			C.bRunning = S.run_state == SIM_RUN_RUNNING;
			if (C.Pit == SIM_PIT_IN_LANE || C.Pit == SIM_PIT_STATIONARY)
			{
				FVector Eye, Aim;
				C.bPitCrewReady = Host.Field.PitCrew.Camera(S.car, Eye, Aim, false);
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
		Out.IntervalByPos.Add(I > 0 && S ? Host.Facts.TimeBehind(FrameIdx, F.Classification[I - 1], *S) : std::numeric_limits<double>::quiet_NaN());
		Out.PitPhaseByPos.Add(S ? static_cast<uint8>(S->pit_phase) : 0);
		Out.RunStateByPos.Add(S ? static_cast<uint8>(S->run_state) : 0);
		{
			// The same pair 5 s earlier (v1 closing rate).
			const int64 Ago = FrameIdx - 5 * SimFrameHz;
			const SimCarStatus* SA = Ago >= 0 ? FindStatus(Host.Playback.Recording->Get(Ago), Car) : nullptr;
			Out.IntervalAgoByPos.Add(I > 0 && SA ? Host.Facts.TimeBehind(Ago, F.Classification[I - 1], *SA) : std::numeric_limits<double>::quiet_NaN());
		}
	}
    Out.ComparePitA=Host.Facts.PitCompareView.A;
    Out.ComparePitB=Host.Facts.PitCompareView.B;
    Out.ComparePitStage=static_cast<uint8>(Host.Facts.PitCompareView.Stage);
    Out.bComparePitALeads=Host.Facts.PitCompareView.After>=0.;
	Out.Passes = Host.Playback.DirPasses;
	Out.Incidents = Host.IncidentLog.Incidents;
	Out.bPreGreen = F.GreenTick == TNumericLimits<uint64>::Max() || F.SimTick < F.GreenTick;
	Out.GreenT = FMath::Max(Host.IncidentLog.GreenT, 0.0);

	// The finish: from the leader's last lap with 12 s or less to the line until 4 s after the flag.
	if (F.ClassCount > 0 && Host.Run.TotalLaps > 0 && Host.Venue.Track.Length > 0.0)
	{
		const uint32 Lead = F.Classification[0];
		const SimCarStatus* S = FindStatus(F, Lead);
		bool bFinish = false;
		if (Host.Facts.LeaderFinishFrame >= 0 && FrameIdx >= Host.Facts.LeaderFinishFrame)
		{
			bFinish = FrameIdx <= Host.Facts.LeaderFinishFrame + 4 * SimFrameHz;
		}
		else if (S && S->run_state == SIM_RUN_RUNNING && RacingLaps(S->laps) + 1 == Host.Run.TotalLaps)
		{
			const double Local = FMath::Fmod(FMath::Fmod(S->s, Host.Venue.Track.Length) + Host.Venue.Track.Length, Host.Venue.Track.Length);
			bFinish = (Host.Venue.Track.Length - Local) / FMath::Max(1.0, static_cast<double>(S->speed_mps)) <= 12.0;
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

void FRaceDirectorDesk::ResetAirTime()
{
	AirByCar.Init(0.0, SimMaxCars);
}

void FRaceDirectorDesk::AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted)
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
		AirWideEarly += Host.IncidentLog.GreenT >= 0.0 && In.T <= Host.IncidentLog.GreenT + 25.0 ? 1 : 0;
	}
	const double Dt = static_cast<double>(GetWorld()->GetDeltaSeconds()) * (Host.Playback.bPaused ? 0.0 : Host.Playback.Speed);
	const bool bRacing = Host.IncidentLog.GreenT >= 0.0 && In.T >= Host.IncidentLog.GreenT && (Host.Facts.LeaderFinishFrame < 0 || In.T * SimFrameHz < Host.Facts.LeaderFinishFrame);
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
	for (const FDirectorPass& P : Host.Playback.DirPasses)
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
	IncidentSeen.SetNumZeroed(Host.IncidentLog.Incidents.Num());
	for (int32 I = 0; I < Host.IncidentLog.Incidents.Num(); ++I)
	{
		IncidentSeen[I] |= Shot.Car == Host.IncidentLog.Incidents[I].Car && FMath::Abs(In.T - Host.IncidentLog.Incidents[I].StartT) <= 3.0 ? 1 : 0;
	}
}

void FRaceDirectorDesk::RecordOnAir(int64 Frame)
{
	const FShot& S = Director->Shot();
	const auto& Before = OnAirRing[NewestOnAir >= 0 ? NewestOnAir % OnAirRingSize : 0];
	if (Host.RaceAudio.HasVoiceReport() && (NewestOnAir < 0 || Before.Car != S.Car || Before.Car2 != S.Car2 || Before.ObjectId != S.ObjectId || Before.StartT != S.StartT))
	{
		Host.RaceAudio.TraceShot(Frame, S.Car, S.Car2, S.ObjectId, int32(S.Kind), S.Story);
	}
	OnAirRing[Frame % OnAirRingSize] = {S.Car, S.Car2, S.ObjectId, S.Story, S.StartT, Frame};
	NewestOnAir = Frame;
}

/** The next picture is a new one, whatever the director does. */
void FRaceDirectorDesk::ForgetShot()
{
	bHasAppliedShot = false;
}

void FRaceDirectorDesk::NoteDirectorJump()
{
	bJumpedSinceDirector = true;
}

void FRaceDirectorDesk::RestDirector()
{
	DirectorStepped = -1;
}

void FRaceDirectorDesk::FollowPass(int32 Car, double Seconds)
{
	FocusCar = Car;
	if (Director->IsManual())
	{
		Director->SetManual(FocusCar, Director->Shot().Kind, Seconds);
	}
}

void FRaceDirectorDesk::UpdateDirector(float DeltaSeconds, bool bOmitLivePicture)
{
	const int64 FrameIdx = Host.Playback.ShownFrame();
	if (FrameIdx < 0 || !Host.AppCam)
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
	const bool bStep = FMath::Abs(Host.Playback.Speed - 1.f) < .05f && !Host.Playback.bPaused && !Host.Playback.bWaiting;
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
			if (Span >= 15 && Host.RaceAudio.HasVoiceReport()) Host.RaceAudio.TraceHitch(FrameIdx, int32(Span));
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
		Host.RaceAudio.DirectorAsks(Frame, In.Request, In.Lock);
		bCut |= Director->Update(In);
		RecordOnAir(Frame);
	}
	if (First > FrameIdx)
	{
		BuildDirectorInput(FrameIdx, In);
		In.T = static_cast<double>(FrameIdx) / SimFrameHz;
        if(bStep && !bOmitLivePicture && IsLiveBroadcastView()){
            Host.RaceAudio.DirectorAsks(FrameIdx,In.Request,In.Lock);
            if(In.Request.bOfficialFinal){bCut|=Director->Update(In);RecordOnAir(FrameIdx);}
        }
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
			Host.Playback.PlaySeconds, CamKindName(Now.Kind), Now.Car, Now.Cam, *Now.Reason, bCut && Director->LastCutCounted() ? 1 : 0,
			bHasAppliedShot ? Now.StartT - AppliedShot.StartT : 0.0, *Now.Story, Now.Score, Now.bWide ? 1 : 0, Now.Car2, Now.bUrgent ? 1 : 0);
	}
	if ((Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival
		|| Now.FocusCar != Before.FocusCar || bNewShot))
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP broadcast t=%.2f phase=%d lens=%d car=%d rival=%d cut=%d"),
			Host.Playback.PlaySeconds, int32(Now.BroadcastFocus), int32(Now.BroadcastRig), Now.FocusCar, Now.FocusRival, bNewShot ? 1 : 0);
	AccumulateAir(In, bNewShot, bCut && Director->LastCutCounted());
	const bool bViewCut = In.bJumped || !bHasAppliedShot || !RaceCameraStabilizer::SameEye(AppliedShot, Now);
	Host.View.NoteCameraCut(bViewCut);
	AimCamera(DeltaSeconds, bViewCut);
	if (!Host.Reports.BroadcastReportPath.IsEmpty() && (Host.Playback.PlaySeconds >= BroadcastReportNext || bNewShot ||
		Now.BroadcastFocus != Before.BroadcastFocus || Now.FocusRival != Before.FocusRival))
	{
		BroadcastReportNext = Host.Playback.PlaySeconds + .25;
		Host.Reports.BroadcastReportRows += FString::Printf(TEXT("%.3f,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%.2f,%.2f,%.2f,%.2f,%.2f\n"),
			Host.Playback.PlaySeconds, Now.Car, Now.Car2, Now.FocusCar, Now.FocusRival, int32(Now.BroadcastFocus),
			int32(Now.BroadcastRig), Now.Cam, int32(bNewShot), int32(Host.View.IsOnScreen(Now.Car)),
			int32(Now.Car2 != INDEX_NONE && Host.View.IsOnScreen(Now.Car2)), Host.View.CamLoc.X, Host.View.CamLoc.Y, Host.View.CamLoc.Z, Host.View.CamRot.Yaw, Host.View.CamFocal);
	}
	AppliedShot = Now;
	bHasAppliedShot = true;
	FocusCar = Now.Car;
	TrackPassVisibility();
}

bool FRaceDirectorDesk::HasUrgentLiveAction(const FSimFrame& Frame) const
{
	const auto PhaseOnAir = Director->Shot().BroadcastFocus;
	if (PhaseOnAir == EBroadcastFocus::SideBySide || PhaseOnAir == EBroadcastFocus::Closing ||
		PhaseOnAir == EBroadcastFocus::PitBox || PhaseOnAir == EBroadcastFocus::PitRejoin) return true;
	for (int32 I = Host.IncidentLog.Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Host.IncidentLog.Incidents[I];
		if (!E.bMinor && E.StartT <= Host.Playback.PlaySeconds && E.StartT + 4.0 >= Host.Playback.PlaySeconds) return true;
	}
	for (int32 I = Host.Playback.DirPasses.Num() - 1; I >= 0; --I)
	{
		const auto& P = Host.Playback.DirPasses[I];
		if (P.DoneT <= Host.Playback.PlaySeconds && P.DoneT + 2.4 >= Host.Playback.PlaySeconds) return true;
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
		const double Ds = FMath::Abs((double(A->laps) - double(B->laps)) * Host.Venue.Track.Length + A->s - B->s);
		const double Dy = FMath::Abs(A->t - B->t);
		if ((Ds < 5.0 && Dy > 1.6 && Dy < 7.) ||
			(Ds >= 5.0 && Ds < 11. && B->speed_mps - A->speed_mps > 3.5)) return true;
	}
	return false;
}

void FRaceDirectorDesk::AimCamera(float DeltaSeconds, bool bSnap)
{
	const FShot& Shot = Director->Shot();
	if (!Host.Field.CarTransforms.IsValidIndex(Shot.Car))
	{
		return;
	}
	const FRaceFraming Framing = Host.View.FrameSubject(Shot, DeltaSeconds);
	const bool bMirror = Host.View.ComposeShot(Shot, Framing, DeltaSeconds, bSnap);
	if (Host.Run.bGarage) Host.Garage.GarageAim(DeltaSeconds);
	Host.View.ShowShot(Shot, Framing, bMirror, bSnap);
}

bool FRaceDirectorDesk::IsLiveBroadcastView() const
{
	return Host.Run.bUseDirector && Director && !Director->IsManual() && !Host.View.bInspect && !Host.Cabin.bCockpit && Host.Run.VenueOverview.IsEmpty();
}

void FRaceDirectorDesk::TrackPassVisibility()
{
	PassSeen.SetNumZeroed(Host.Playback.DirPasses.Num());
	for (int32 I = 0; I < Host.Playback.DirPasses.Num(); ++I)
	{
		const FDirectorPass& P = Host.Playback.DirPasses[I];
		const bool bInSwap = FMath::Abs(Host.Playback.PlaySeconds - P.SwapT) <= 2.0;
		const bool bInDone = FMath::Abs(Host.Playback.PlaySeconds - P.DoneT) <= 2.0;
		if (!bInSwap && !bInDone)
		{
			continue;
		}
		const bool bSeen = Host.View.IsOnScreen(P.Car) || (P.Opp >= 0 && Host.View.IsOnScreen(P.Opp));
		if (bInSwap) { PassSeen[I] |= 1 | (bSeen ? 2 : 0); }
		if (bInDone) { PassSeen[I] |= 4 | (bSeen ? 8 : 0); }
	}
}

void FRaceDirectorDesk::SelectCar(int32 Car)
{
	if (Car < 0 || Car >= RaceLineup::Num() || !Host.Run.bUseDirector || Host.FreeCam.bFreeCam)
	{
		return;
	}
	Director->SetManual(Car, Director->IsManual() ? Director->Shot().Kind : ECamKind::Chase, Host.Playback.PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op select car=%d kind=%s"), Car, CamKindName(Director->Shot().Kind));
}

void FRaceDirectorDesk::KeyDigit(int32 Digit)
{
	if (Host.FreeCam.bFreeCam) { return; }
	DigitBuffer.AppendInt(Digit);
	DigitDeadline = FPlatformTime::Seconds() + 0.8;
	if (DigitBuffer.Len() >= 2)
	{
		DigitDeadline = 0.0; // two digits: commit on the next frame
	}
}

/** The car whose cabin the small window may show beside this shot, or none. */
int32 FRaceDirectorDesk::OnboardWindowCar() const
{
	if (Host.FreeCam.bFreeCam || Host.Cabin.bCockpit || Host.View.bInspect || !Host.Run.VenueOverview.IsEmpty()) return INDEX_NONE;
	if (Host.Run.bUseDirector && Director && bHasAppliedShot && Director->Shot().Kind == ECamKind::Onboard) return INDEX_NONE;
	return Host.Field.CarTransforms.IsValidIndex(FocusCar) ? FocusCar : bHasAppliedShot ? AppliedShot.Car : INDEX_NONE;
}

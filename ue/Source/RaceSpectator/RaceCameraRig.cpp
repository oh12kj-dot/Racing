#include "RaceCameraRig.h"
#include "DriverQaOptions.h"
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
	// Fixed long-lens camera: frame about this many metres of track width at the target.
	constexpr double CameraFrameWidthM = 30.0;
	// Follow only cars within this range: from the 40 m rig, cars farther away put the view at a
	// grazing angle where the placeholder road renders washed out (M1 run, 2026-12-08).
	constexpr double CameraFollowRangeCm = 20000.0;
	constexpr float TracksideFrameWidthM = 16.f; // long lens: hold about this much road width on the car
	constexpr float ChaseFocal = 28.f;
	constexpr float OnboardFocal = 16.f;
	constexpr double MaxVisibleM = 600.0;
	constexpr double MinCarScreenShare = 0.02; // a 4.7 m car must span at least 2 % of the frame width
}

void FRaceCameraRig::TakeViewTarget()
{
	if (!bViewTargetSet && Host.Camera)
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			PC->SetViewTarget(Host.Run.bUseDirector && Host.AppCam ? Host.AppCam.Get() : Host.Camera.Get());
			CameraRot = CameraHomeRot = Host.Camera->GetActorRotation();
			if (UCineCameraComponent* Cine = Host.Camera->GetCineCameraComponent())
			{
				CameraHomeFocal = Cine->CurrentFocalLength;
				Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
			}
			bViewTargetSet = true;
		}
	}
}

void FRaceCameraRig::ConfigureGaragePhotoLens(UCineCameraComponent& Cine, const FGaragePhotoCamera& Photo) const
{
    Cine.SetConstraintAspectRatio(true);
    Cine.Filmback.SensorWidth = 36.f;
    Cine.Filmback.SensorHeight = 36.f * Photo.Height / Photo.Width;
    Cine.Filmback.SensorHorizontalOffset = 36.f * (0.5 - Photo.PrincipalPx.X / Photo.Width);
    Cine.Filmback.SensorVerticalOffset = Cine.Filmback.SensorHeight *
        (Photo.PrincipalPx.Y / Photo.Height - 0.5);
    Cine.LensSettings.MinFocalLength = 8.f;
    Cine.LensSettings.MaxFocalLength = 1800.f;
    Cine.SetProjectionMode(Photo.bOrtho ? ECameraProjectionMode::Orthographic : ECameraProjectionMode::Perspective);
    if (Photo.bOrtho)
    {
        Cine.SetAutoCalculateOrthoPlanes(false);
        Cine.SetUpdateOrthoPlanes(false);
        Cine.SetOrthoWidth(Photo.OrthoWidthCm);
        Cine.SetOrthoNearClipPlane(1.f);
        Cine.SetOrthoFarClipPlane(6000.f);
    }
}

void FRaceCameraRig::SetInspect(bool bOn)
{
	bInspect = bOn;
}

void FRaceCameraRig::UpdateCamera(float DeltaSeconds)
{
	if (!Host.Camera || Host.Field.CarActors.Num() == 0)
	{
		return;
	}
	// Fixed position, long lens: pan to the nearest car within range, zoom to hold the framing.
	const FVector RigPos = Host.Camera->GetActorLocation();
	int32 Best = INDEX_NONE;
	double BestDist = CameraFollowRangeCm;
	for (int32 C = 0; C < Host.Field.CarActors.Num(); ++C)
	{
		const double D = FVector::Dist(RigPos, Host.Field.CarTransforms[C].GetLocation());
		if (D < BestDist)
		{
			BestDist = D;
			Best = C;
		}
	}
	// No car in range: ease back to the level's framing (the grid / start-finish straight).
	const FRotator Desired = Best == INDEX_NONE
		? CameraHomeRot
		: (Host.Field.CarTransforms[Best].GetLocation() + FVector(0.0, 0.0, 80.0) - RigPos).Rotation();
	CameraRot = FMath::RInterpTo(CameraRot, Desired, DeltaSeconds, 4.0f);
	Host.Camera->SetActorRotation(CameraRot);
	if (UCineCameraComponent* Cine = Host.Camera->GetCineCameraComponent())
	{
		const float Want = Best == INDEX_NONE ? CameraHomeFocal
			: FMath::Clamp(static_cast<float>(Cine->Filmback.SensorWidth * (BestDist / 100.0) / CameraFrameWidthM), 24.f, 600.f);
		Cine->CurrentFocalLength = FMath::FInterpTo(Cine->CurrentFocalLength, Want, DeltaSeconds, 2.0f);
	}
}

bool FRaceCameraRig::LoadRigs()
{
	FString Text;
	TSharedPtr<FJsonObject> Root;
	const FString RigPath = SimAssetsDir() / TEXT("tracks/aoyama_ring.cameras.json");
	if (!FFileHelper::LoadFileToString(Text, *RigPath)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid())
	{
		Host.Fail(FString::Printf(TEXT("cannot read %s"), *RigPath), 3);
		return false;
	}
	for (const TSharedPtr<FJsonValue>& V : Root->GetArrayField(TEXT("cameras")))
	{
		const TSharedPtr<FJsonObject>& C = V->AsObject();
		const double S = C->GetNumberField(TEXT("s"));
		RigS.Add(S);
		const double Lateral = C->GetNumberField(TEXT("t"));
		RigLoc.Add(Host.Venue.Track.ToUe(S, Lateral, C->GetNumberField(TEXT("height"))));
		LowRigLoc.Add(Host.Venue.Track.ToUe(S, Lateral, 2.9));
	}
	return true;
}

bool FRaceCameraRig::SpawnAppCamera()
{
	FActorSpawnParameters Params;
	Params.Name = TEXT("AppCam");
	Host.AppCam = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, Params);
	if (!Host.AppCam)
	{
		Host.Fail(TEXT("cannot spawn the app camera"), 3);
		return false;
	}
	if (UCineCameraComponent* Cine = Host.AppCam->GetCineCameraComponent())
	{
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
		Cine->Filmback.SensorWidth = 23.76f;  // 16:9 so the frame is the viewport, no letterbox
		Cine->Filmback.SensorHeight = 13.365f;
		Cine->LensSettings.MinFocalLength = 10.f;
		Cine->LensSettings.MaxFocalLength = 1200.f;
        if (Host.Run.GaragePhotoCamera.bEnabled)
        {
            const auto& Photo = Host.Run.GaragePhotoCamera;
            ConfigureGaragePhotoLens(*Cine, Photo);
            UE_LOG(LogRaceSpectator, Display,
                TEXT("SIMAPP garage photo %s raster=%dx%d eye=%s rot=%s ortho_cm=%.3f focal_px=%.3f principal=(%.3f,%.3f)"),
                Photo.bOrtho ? TEXT("ortho") : TEXT("persp"), Photo.Width, Photo.Height,
                *Photo.Eye.ToString(), *Photo.Rotation.ToString(), Photo.OrthoWidthCm,
                Photo.FocalPx, Photo.PrincipalPx.X, Photo.PrincipalPx.Y);
        }
	}
	return true;
}

/** Whether this frame begins a new picture; a cut also resets the temporal history. */
void FRaceCameraRig::NoteCameraCut(bool bCut)
{
	bLiveCameraCut = bCut;
	if (bCut) MarkReplayCameraCut();
}

void FRaceCameraRig::MarkReplayCameraCut() const
{
	if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
	{
		if (APlayerCameraManager* M = PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
	}
}

double FRaceCameraRig::SightLift(const FVector& Eye, int32 Rig, int32 Car, int32 Car2, double T, double* OutRoad) const
{
	// How high the eye must stand to see the car(s) over the walls and hills for the whole look-ahead path
	// of the shot (docs/camera-sightline.md). Deterministic: it reads only the frame shown at T (never frames the
	// sim worker may not have written yet). The walls that hide a car are narrow in track distance and the need
	// swings by hundreds of cm per metre of lateral offset, so the path is sampled by distance (every StepM),
	// not by time, over everything the car can cover in a shot.
	// Two things are measured at each station of the path:
	//  - the lines near the car's own lateral position (+-SpreadM), at the car's own stations;
	//  - the whole road width and the kerb beyond it (EnvelopeAt), because a car brakes and swings across the road into a corner, and a
	//    tripod is cut once: whatever the car does within the road, the eye already stands high enough. Only the
	//    unforeseen (a car off the road) is left to the mast's backstop in AimCamera.
	constexpr double HorizonS = 10.0;      // a shot is at most 12 s and ends when the rig is lost
	constexpr double MinSpeed = 35.0;      // a slow car can still accelerate away
	constexpr double StepM = 10.0;
	constexpr double SpreadM = 3.0;        // lateral allowance either side of where the car is now
	constexpr double RigLostM = 120.0;     // FRaceDirector::RigLost
	constexpr double OvershootM = 60.0;    // a shot outlives RigLost: the cut comes frames late, and the pair's second car runs on
	constexpr double LateralStepM = 2.0;   // spacing of the road-width samples
	// A car's centre runs past the road edge on the kerb: 2.3 % of the frames in four races, 0.24 % by more than 1 m
	// (tools/camera_sight_report.py, docs/camera-sightline.md). The need grows by hundreds of cm per metre there, so
	// the envelope reaches this far beyond each edge.
	constexpr double EdgeMarginM = 1.0;
	constexpr double CapCm = FRaceDirectorV1::RigLiftCapCm; // beyond it the rig is dropped: only "too much" matters
	if (!Host.Venue.bVenueSight || !Host.Venue.VenueScene.IsReady() || !Host.Playback.Recording || Host.Playback.Recording->NumPublished() <= 0 || Host.Venue.Track.Length <= 0.0)
	{
		return 0.0;
	}
	const int64 Idx = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(T * SimFrameHz)), 0, Host.Playback.Recording->NumPublished() - 1);
	const FSimFrame& F = Host.Playback.Recording->Get(Idx);
	double Worst = 0.0;    // lift for the lines the car can take within SpreadM of where it is now
	double Envelope = 0.0; // lift for any lateral position within the road, over the same stretch
	// The envelope depends on the rig's eye and the station only: it is computed once and kept.
	const uint64 EyeKey = (static_cast<uint64>(static_cast<uint32>(FMath::Max(Rig, 0))) << 48)
		| (static_cast<uint64>(static_cast<uint32>(FMath::RoundToInt(Eye.Z) + 100000)) << 20);
	const auto EnvelopeAt = [&](double Along) -> double
	{
		const int64 Station = static_cast<int64>(FMath::FloorToDouble(FMath::Fmod(Along, Host.Venue.Track.Length) / StepM));
		const uint64 Key = EyeKey | static_cast<uint64>(Station);
		if (const float* Hit = RoadEnvelopeCache.Find(Key))
		{
			return *Hit;
		}
		const double StationS = FMath::FloorToDouble(Along / StepM) * StepM;
		const FTrackStation St = Host.Venue.Track.At(StationS);
		const double Span = St.WidthLeft + St.WidthRight + 2.0 * EdgeMarginM;
		const int32 N = FMath::Max(2, FMath::CeilToInt(Span / LateralStepM) + 1);
		double Need = 0.0;
		for (int32 I = 0; I < N; ++I)
		{
			const double Lateral = -St.WidthRight - EdgeMarginM + Span * I / (N - 1);
			Need = FMath::Max(Need, Host.Venue.VenueScene.RequiredLift(Eye, Host.Venue.Track.ToUe(StationS, Lateral, 0.62)));
		}
		RoadEnvelopeCache.Add(Key, static_cast<float>(Need));
		return Need;
	};
	for (const int32 Id : {Car, Car2})
	{
		const SimCarStatus* S = Id >= 0 ? FindStatus(F, static_cast<uint32>(Id)) : nullptr;
		if (!S)
		{
			continue;
		}
		double Reach = FMath::Max(MinSpeed, static_cast<double>(S->speed_mps)) * HorizonS;
		if (RigS.IsValidIndex(Rig))
		{
			Reach = FMath::Min(Reach, Host.Venue.Track.Delta(S->s, RigS[Rig]) + RigLostM + OvershootM); // beyond this the rig is lost
		}
		for (double Along = S->s; Along <= S->s + FMath::Max(0.0, Reach) + 1.e-9; Along += StepM)
		{
			const FTrackStation St = Host.Venue.Track.At(Along);
			for (const double Offset : {0.0, SpreadM, -SpreadM})
			{
				const double Lateral = FMath::Clamp(static_cast<double>(S->t) + Offset, -St.WidthRight, St.WidthLeft);
				Worst = FMath::Max(Worst, Host.Venue.VenueScene.RequiredLift(Eye, Host.Venue.Track.ToUe(Along, Lateral, 0.62)));
			}
			Envelope = FMath::Max(Envelope, EnvelopeAt(Along));
			if (Worst > CapCm || Envelope > CapCm)
			{
				if (OutRoad) *OutRoad = Envelope;
				return FMath::Max(Worst, Envelope);
			}
		}
	}
	if (OutRoad) *OutRoad = Envelope;
	return FMath::Max(Worst, Envelope);
}

void FRaceCameraRig::RecordSightSample(const FShot& Shot, const FVector& CarLoc, bool bTwo, double RaceDt)
{
	// -SimAppSightReport: is the car (and the second car) hidden from the camera that is actually on air this frame?
	// need_* = the extra eye height [cm] the wall/hill model says is still missing (0 = the car is in view).
	if (Host.Reports.SightReportPath.IsEmpty() || !Host.Venue.VenueScene.IsReady() || RaceDt <= 0.0 || bInspect || Host.Cabin.bCockpit
		|| Shot.Kind == ECamKind::Onboard || !Host.Run.VenueOverview.IsEmpty())
	{
		return;
	}
	const double Need1 = Host.Venue.VenueScene.RequiredLift(CamLoc, CarLoc + FVector(0, 0, 62.0));
	const double Need2 = bTwo ? Host.Venue.VenueScene.RequiredLift(CamLoc, Host.Field.CarTransforms[Shot.Car2].GetLocation() + FVector(0, 0, 62.0)) : 0.0;
	// lift_cm: how far above its rig the eye stands. pos_err_cm: the track-coordinate position of the car (what SightLift
	// predicts from) against where the car is drawn; it must be small or the prediction looks at the wrong place.
	const bool bFixedRig = Shot.Kind == ECamKind::Trackside && (Shot.BroadcastRig == EBroadcastRig::LongLens || Shot.BroadcastRig == EBroadcastRig::LowFixed);
	const TArray<FVector>& Eyes = Shot.BroadcastRig == EBroadcastRig::LowFixed ? LowRigLoc : RigLoc;
	const double LiftCm = bFixedRig && Eyes.IsValidIndex(Shot.Cam) ? CamLoc.Z - Eyes[Shot.Cam].Z : VenueCameraLift;
	double PosErr = -1.0;
	double CarS = -1.0, CarT = 0.0, Car2S = -1.0, Car2T = 0.0;
	if (Host.Playback.Recording && Host.Playback.Recording->NumPublished() > 0)
	{
		const int64 Idx = FMath::Clamp<int64>(Host.Playback.ShownFrame(), 0, Host.Playback.Recording->NumPublished() - 1);
		if (const SimCarStatus* S = FindStatus(Host.Playback.Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car, 0))))
		{
			PosErr = FVector::Dist(Host.Venue.Track.ToUe(S->s, S->t, 0.62), CarLoc + FVector(0, 0, 62.0));
			CarS = S->s; CarT = S->t;
		}
		if (bTwo)
		{
			if (const SimCarStatus* S2 = FindStatus(Host.Playback.Recording->Get(Idx), static_cast<uint32>(FMath::Max(Shot.Car2, 0))))
			{
				Car2S = S2->s; Car2T = S2->t;
			}
		}
	}
	Host.Reports.SightReportRows += FString::Printf(TEXT("%.3f,%.4f,%.3f,%s,%d,%d,%d,%d,%.0f,%.0f,%.0f,%.1f,%.1f,%.0f,%.0f,%.0f,%.1f,%.2f,%.1f,%.2f\n"),
		Host.Playback.PlaySeconds, RaceDt, Shot.StartT, CamKindName(Shot.Kind), int32(Shot.BroadcastRig), Shot.Cam, Shot.Car, Shot.Car2,
		CamLoc.X, CamLoc.Y, CamLoc.Z, Need1, Need2, Shot.SightLiftCm, LiftCm, PosErr, CarS, CarT, Car2S, Car2T);
}

FRaceFraming FRaceCameraRig::FrameSubject(const FShot& Shot, float DeltaSeconds) const
{
	FRaceFraming Out;
	const FTransform& Car = Host.Field.CarTransforms[Shot.Car];
	Out.CarLoc = Car.GetLocation();
	// v1: a second car in frame (the centre between them, the frame wide enough for both).
	Out.bTwo = Shot.Kind == ECamKind::Trackside && Host.Field.CarTransforms.IsValidIndex(Shot.Car2);
	Out.AimLoc = Out.bTwo ? 0.5 * (Out.CarLoc + Host.Field.CarTransforms[Shot.Car2].GetLocation()) : Out.CarLoc;
	Out.WidthM = TracksideFrameWidthM * (Shot.bWide ? 3.5 : 1.0);
	if (Out.bTwo)
	{
		Out.WidthM = FMath::Max(Out.WidthM, FVector::Dist(Out.CarLoc, Host.Field.CarTransforms[Shot.Car2].GetLocation()) / 100.0 + 20.0);
	}
	const FVector Fwd = Car.GetRotation().GetForwardVector();
	Out.FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
	// Smoothing runs on race time so a fast-forward does not drag the camera behind.
	Out.RaceDt = static_cast<float>(DeltaSeconds * (Host.Playback.bPaused ? 0.0 : Host.Playback.Speed));
	Out.bTripod = Shot.BroadcastRig != EBroadcastRig::Traditional &&
		Shot.Kind == ECamKind::Trackside && !bInspect && !Host.Cabin.bCockpit;
	return Out;
}

void FRaceCameraRig::SetCameraPose(const FVector& Loc, const FRotator& Rot, float Focal)
{
	CamLoc = Loc;
	CamRot = Rot;
	CamFocal = Focal;
}

bool FRaceCameraRig::ComposeShot(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap)
{
	const FTransform& Car = Host.Field.CarTransforms[Shot.Car];
    if (Host.Venue.bVenueSight && bVenueBaseEye)
    {
        CamLoc = VenueBaseEye;
    }
	AimByKind(Shot, In, bSnap);
	if (bInspect)
	{
		// Close-up inspection: orbit the selected car at 10 m so bodywork details can be checked in the real app.
		InspectAngle += DeltaSeconds * 0.4;
		const FVector Target = In.CarLoc + FVector(0.0, 0.0, 60.0);
		CamLoc = Target + FVector(FMath::Cos(InspectAngle) * 1000.0, FMath::Sin(InspectAngle) * 1000.0, 180.0);
		CamRot = (Target - CamLoc).Rotation();
		CamFocal = 50.f;
	}
	if (Host.Venue.bVenueSight && !In.bTripod) KeepCarInSight(Shot, In, DeltaSeconds, bSnap);
    if((Host.Run.bScripted && Host.Run.VenueOverview==TEXT("pitwork")) ||
        (!Host.Cabin.bCockpit && !bInspect && Host.Run.VenueOverview.IsEmpty() && Shot.Kind==ECamKind::Chase))
    {
        FVector CrewEye,CrewTarget;
        if(Host.Field.PitCrew.Camera(Shot.Car,CrewEye,CrewTarget,Host.Run.bScripted && Host.Run.VenueOverview==TEXT("pitwork")))
        {
            CamLoc=CrewEye;
            CamRot=(CrewTarget-CamLoc).Rotation();
            CamFocal=20.f;
        }
    }
	RaceQaViews::FPose Pose{CamLoc, CamRot, CamFocal};
	const RaceQaViews::FScene Scene{Host.Run.VenueOverview, Host.Venue.Track, Host.Venue.VenueScene.IsReady(), Host.Run.bRoadRace, Host.Run.bFormulaRace, Host.Field.CarTransforms, Shot.Car, Host.Field.GT3Cockpit};
	if (Host.Run.bScripted) RaceQaViews::Venue(Scene, Pose);
	CamLoc = Pose.Loc; CamRot = Pose.Rot; CamFocal = Pose.Focal;
	const bool bMirror = AimFromCabin(Shot, Car);
	Pose = {CamLoc, CamRot, CamFocal};
	if (Host.Run.bScripted) RaceQaViews::Cars(Scene, Pose);
	CamLoc = Pose.Loc; CamRot = Pose.Rot; CamFocal = Pose.Focal;
	return bMirror;
}

void FRaceCameraRig::AimByKind(const FShot& Shot, const FRaceFraming& In, bool bSnap)
{
	const FTransform& Car = Host.Field.CarTransforms[Shot.Car];
	const FQuat CarRot = Car.GetRotation();
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
	const float Dt = In.RaceDt;
	const double FrameW = In.WidthM;
	FVector WantLoc = CamLoc;
	FRotator WantRot = CamRot;
	float WantFocal = CamFocal;
	switch (Shot.Kind)
	{
	case ECamKind::Trackside:
	{
		const int32 Rig = RigLoc.IsValidIndex(Shot.Cam) ? Shot.Cam : 0;
		WantLoc = RigLoc.IsValidIndex(Rig) ? RigLoc[Rig] : CarLoc + FVector(0, 0, 2000);
		if (In.bTripod)
		{
			AimTripod(Shot, In, WantLoc, Rig, bSnap);
			break;
		}
		// Lead room: aim a little ahead of the car so it sits in the trailing part of the frame, as a
		// camera operator frames a moving subject (not for two-car battle shots, which centre the pair).
		const FVector Lead = bTwo ? FVector::ZeroVector : FlatFwd * (FrameW * 100.0 * 0.07);
		const FVector Aim = AimLoc + Lead + FVector(0.0, 0.0, 70.0);
		WantRot = (Aim - WantLoc).Rotation();
		const double DistM = FVector::Dist(Aim, WantLoc) / 100.0;
		WantFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / FrameW), 18.f, 1000.f);
		CamLoc = WantLoc;
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 24.);
		CamFocal = bSnap ? WantFocal : StableCameraOperator.Zoom(CamFocal, WantFocal, Dt, WantFocal < CamFocal ? 19. : 8.);
		break;
	}
	case ECamKind::Chase:
	{
		WantLoc = CarLoc - FlatFwd * 950.0 + FVector(0.0, 0.0, 300.0);
		CamLoc = bSnap ? WantLoc : FMath::VInterpTo(CamLoc, WantLoc, Dt, 8.f);
		WantRot = (CarLoc + FlatFwd * 800.0 + FVector(0.0, 0.0, 60.0) - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 23.);
		CamFocal = ChaseFocal;
		break;
	}
	case ECamKind::Onboard:
	{
		// Above and just behind the driver, looking down the car's own axis.
		// T-cam: above the roof line, ahead of the cockpit.
		CamLoc = Car.TransformPosition(FVector(30.0, 0.0, 145.0));
		FRotator R = CarRot.Rotator();
		R.Pitch -= 5.0;
		CamRot = R;
		CamFocal = OnboardFocal;
		break;
	}
	case ECamKind::Heli:
	{
		// Tactical aerial: ~60 m up and 55 m behind the car, aiming just ahead of
		// it, framed ~130 m wide so the nearby pack shape reads (not one car).
		// Manual any time (C cycle); the director also opens every fifth new
		// Leader story from here (HeliLeaderEvery, max HeliMaxS).
		HeliPhase += Dt * 0.10;
		const FVector SideVec(-FlatFwd.Y, FlatFwd.X, 0.0);
		const FVector Want = CarLoc - FlatFwd * 5500.0
			+ SideVec * (900.0 + FMath::Sin(HeliPhase) * 600.0) + FVector(0.0, 0.0, 6000.0);
		CamLoc = bSnap ? Want : FMath::VInterpTo(CamLoc, Want, Dt, 3.5f);
		const FVector Aim = CarLoc + FlatFwd * 1200.0 + FVector(0.0, 0.0, 60.0);
		WantRot = (Aim - CamLoc).Rotation();
		if (bSnap) StableCameraOperator.Reset();
		CamRot = bSnap ? WantRot : StableCameraOperator.Pan(CamRot, WantRot, Dt, 10.);
		const double DistM = FVector::Dist(Aim, CamLoc) / 100.0;
		CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / 130.0), 13.f, 22.f);
		break;
	}
	}
}

void FRaceCameraRig::AimTripod(const FShot& Shot, const FRaceFraming& In, FVector WantLoc, int32 Rig, bool bSnap)
{
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
	const float Dt = In.RaceDt;
	const bool bGrid = Shot.BroadcastRig == EBroadcastRig::Grid;
	const bool bLow = Shot.BroadcastRig == EBroadcastRig::LowFixed;
	const bool bPitService = Shot.BroadcastRig == EBroadcastRig::PitService;
	const bool bPit = Shot.BroadcastRig == EBroadcastRig::PitObservation || bPitService;
	FVector CrewEye = FVector::ZeroVector, CrewAim = FVector::ZeroVector;
	const bool bFrameCrew = bPitService && Host.Field.PitCrew.Camera(Shot.Car, CrewEye, CrewAim, false);
	if (bSnap)
	{
		if (bLow && LowRigLoc.IsValidIndex(Rig)) WantLoc = LowRigLoc[Rig];
		if (bGrid)
		{
			const int64 Idx = Host.Playback.ShownFrame();
			const auto* Status = Idx >= 0 ? FindStatus(Host.Playback.Recording->Get(Idx), Shot.Car) : nullptr;
			if (Status) WantLoc = Host.Venue.Track.ToUe(Status->s + 11., -23., 15.);
		}
		if (bFrameCrew) WantLoc = CrewEye;
		else if (bPit)
		{
			// Tripod on the garage side of the pit lane (outside the service apron).
			// Position is fixed at the cut, not attached to or following the car.
			const int64 Idx = Host.Playback.ShownFrame();
			if (Idx >= 0)
			{
				const auto* Status = FindStatus(Host.Playback.Recording->Get(Idx), Shot.Car);
				if (Status && Status->pit_phase != SIM_PIT_RACING)
				{
					const double PitS = FMath::RoundToDouble(Status->s / 55.) * 55. + 28.;
					WantLoc = Host.Venue.Track.ToUe(PitS, Status->t >= 0. ? 25.8 : -25.8, 5.1);
				}
			}
		}
		if (Host.Venue.bVenueSight)
		{
			double Lift = Host.Venue.VenueScene.RequiredLift(WantLoc, CarLoc + FVector(0,0,62.0));
			if (bTwo) Lift = FMath::Max(Lift, Host.Venue.VenueScene.RequiredLift(WantLoc,
				Host.Field.CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
			// The tripod stays where it is cut, so it must clear the whole path of the shot, not only this instant.
			Lift = FMath::Max(Lift, Shot.SightLiftCm);
			Lift = FMath::Clamp(Lift, 0., 1650.);
			WantLoc.Z += Lift;
			BroadcastSightLift = Lift;
		}
		else BroadcastSightLift = 0.0;
		BroadcastEye = WantLoc;
	}
	else if (Host.Venue.bVenueSight && !bFrameCrew && !bPit && !bGrid && Host.Venue.VenueScene.IsReady())
	{
		// The shot's path is predicted at the cut (Shot.SightLiftCm), but a car that takes another line than
		// the prediction can still go behind a wall. Raise the mast only as far as that car needs, never lower.
		double Need = Host.Venue.VenueScene.RequiredLift(BroadcastEye, CarLoc + FVector(0,0,62.0));
		if (bTwo) Need = FMath::Max(Need, Host.Venue.VenueScene.RequiredLift(BroadcastEye,
			Host.Field.CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0)));
		const double Add = FMath::Clamp(Need, 0., FMath::Max(0., 1650. - BroadcastSightLift));
		BroadcastEye.Z += Add;
		BroadcastSightLift += Add;
	}
	CamLoc = BroadcastEye;
	const FVector Lead = FlatFwd * (bPit ? 120. : bTwo ? 175. : bLow ? 570. : 270.);
	const FVector Aim = bFrameCrew ? CrewAim : AimLoc + Lead + FVector(0.,0., bLow ? 76. : 91.);
	const FRotator Target = (Aim - CamLoc).Rotation();
	const double DistM = FVector::Dist(Aim, CamLoc) / 100.;
	const double Span = bTwo ? FVector::Dist(CarLoc, Host.Field.CarTransforms[Shot.Car2].GetLocation()) / 100. : 0.;
	const double Width = FMath::Max(Span + 13.0, bGrid ? 54. : bLow ? 34.0 : bPit ? 23.0 : 16.5);
	const float Lens = bFrameCrew ? 20.f : FMath::Clamp(static_cast<float>(23.76 * DistM / Width), bLow ? 15.f : 16.f,
		bLow ? 145.f : bPit ? 105.f : 400.f);
	if (bSnap)
	{
		StableCameraOperator.Reset();
		BroadcastAim = Target;
		BroadcastStartFocal = Lens;
		CamRot = Target;
		CamFocal = Lens;
	}
	else
	{
		float LensTarget = bGrid ? BroadcastStartFocal : bLow ? FMath::Min(BroadcastStartFocal, Lens) : Lens;
		CamRot = StableCameraOperator.Pan(CamRot, Target, Dt, bGrid ? 14. : bLow ? 19. : bPit ? 18. : 33.);
		if (!bGrid)
		{
			// If the same tripod has just taken a different subject, don't
			// tighten zoom faster than the pan can bring that subject into view.
			const FRotator Off = (Target - CamRot).GetNormalized();
			const double Margin = FMath::Max(FMath::Abs(Off.Yaw), FMath::Abs(Off.Pitch) * 1.5);
			const double LensRoom = 11.88 / FMath::Tan(FMath::DegreesToRadians(FMath::Clamp(Margin+4., 4., 52.)));
			LensTarget = FMath::Min(LensTarget, FMath::Max(15.f, float(LensRoom)));
		}
		CamFocal = StableCameraOperator.Zoom(CamFocal, LensTarget, Dt, LensTarget < CamFocal ? 19. : 7.);
	}
}

void FRaceCameraRig::KeepCarInSight(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap)
{
	const FVector& CarLoc = In.CarLoc;
	const FVector& AimLoc = In.AimLoc;
	const FVector& FlatFwd = In.FlatFwd;
	const bool bTwo = In.bTwo;
    VenueBaseEye = CamLoc;
    bVenueBaseEye = true;
    if ((Shot.Kind != ECamKind::Onboard && Shot.Kind != ECamKind::Heli) || bInspect)
    {
        const FVector Primary = CarLoc + FVector(0.0, 0.0, 62.0);
        const FVector Secondary = bTwo ? Host.Field.CarTransforms[Shot.Car2].GetLocation() + FVector(0,0,62.0) : Primary;
        auto LiftAt = [&](const FVector& Eye) {
            return FMath::Max(Host.Venue.VenueScene.RequiredLift(Eye, Primary),
                bTwo ? Host.Venue.VenueScene.RequiredLift(Eye, Secondary) : 0.0);
        };
        double Need = LiftAt(CamLoc);
        bool bFallback = false;
        if (Need > 1350.0 || (Shot.bInboardEye && Shot.Kind == ECamKind::Trackside))
        {
            // Near a wall at the subject, a tall lift on a distant rig is not
            // useful. Keep the selected car but bring the camera inboard.
            const FVector Side(-FlatFwd.Y, FlatFwd.X, 0.0);
            const FVector Rear = CarLoc - FlatFwd * 1050.0 + FVector(0,0,570.0);
            const FVector Eyes[] = {
                Rear + Side * 600.0, Rear - Side * 600.0,
                CarLoc - FlatFwd * 1200.0 + FVector(0,0,950.0),
            };
            Need = TNumericLimits<double>::Max();
            // A trackside pair must stay in view as well: the second car was hidden for over a second on the inboard
            // eyes that only looked at the first (docs/camera-sightline.md).
            const bool bBoth = bTwo && Shot.Kind == ECamKind::Trackside;
            for (const FVector& Eye : Eyes)
            {
                const double Candidate = bBoth ? LiftAt(Eye) : Host.Venue.VenueScene.RequiredLift(Eye, Primary);
                if (Candidate < Need)
                {
                    CamLoc = Eye;
                    Need = Candidate;
                }
            }
            bFallback = true;
        }
        const double Lift = FMath::Min(Need, 1350.0);
        VenueCameraLift = (bSnap || bFallback) ? Lift :
            FMath::Max(Lift, FMath::FInterpTo(VenueCameraLift, 0.0, static_cast<double>(DeltaSeconds), 3.0));
        CamLoc.Z += VenueCameraLift;
        if (VenueCameraLift > 0.05 || bFallback)
        {
            CamRot = ((bFallback || bInspect ? Primary : AimLoc + FVector(0,0,70.0)) - CamLoc).Rotation();
            if (bFallback)
            {
                // Favor a context shot here, not a crop of the selected car.
                const double DistanceM = FVector::Dist(CamLoc, Primary) / 100.0;
                CamFocal = FMath::Clamp(static_cast<float>(23.76 * DistanceM / 20.0), 14.f, 32.f);
            }
        }
    }
    else
    {
        VenueCameraLift = 0.0;
    }
}

bool FRaceCameraRig::AimFromCabin(const FShot& Shot, const FTransform& Car)
{
    bool bMirror=false;
    Host.Cabin.RestInCabin();
    if (Host.Cabin.bCockpit)
    {
        FVector Eye,Target;
        const ERaceClass Class=Host.Run.ClassOf(Shot.Car);
        if (Class==ERaceClass::Road ? FRoadCarGrid::View(Shot.Car,true,Eye,Target) :
            Class==ERaceClass::Formula ? FFormulaGrid::View(Shot.Car,Eye,Target) : Host.Field.GT3Cockpit.View(Shot.Car,Eye,Target))
        {
            bMirror=Class==ERaceClass::GT3 && !bInspect && !Host.Screen.SettingsPanel && Host.Run.VenueOverview.IsEmpty();
            Host.Cabin.FollowCabinMotion(Shot.Car);
            CamLoc=Car.TransformPosition(Eye+Host.Cabin.CabinMotionNow);
            FRotator LocalLook=(Target-Eye).Rotation()+Host.Cabin.CabinMotionAngle;
            LocalLook.Yaw=FMath::UnwindDegrees(LocalLook.Yaw+Host.Cabin.CabinYaw);
            LocalLook.Pitch=FMath::Clamp(LocalLook.Pitch+Host.Cabin.CabinPitch,-68.,63.);
            CamRot=Car.TransformRotation(LocalLook.Quaternion()).Rotator();
            CamFocal=15.4f;
        }
    }
    return bMirror;
}

void FRaceCameraRig::ShowShot(const FShot& Shot, const FRaceFraming& In, bool bMirror, bool bSnap)
{
    const int32 CabinCameraCar=Host.Cabin.bCockpit && !bInspect && Host.Run.VenueOverview.IsEmpty() ? Shot.Car : INDEX_NONE;
    if(Host.Cabin.TakeCabinCut(CabinCameraCar))
    {
        if(const APlayerController* PC=GetWorld()->GetFirstPlayerController())
        {
            if(APlayerCameraManager* M=PC->PlayerCameraManager) M->SetGameCameraCutThisFrame();
        }
    }
	RecordSightSample(Shot, In.CarLoc, In.bTwo, In.RaceDt);
	FRotator ApplyRot = CamRot;
	Host.AppCam->SetActorLocationAndRotation(CamLoc, ApplyRot);
	if (UCineCameraComponent* Cine = Host.AppCam->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = CamFocal;
        // Only the near cabin needs this; preserve the distance-camera projection.
        if(bMirror && Host.Playback.Recording)
        {
            const double Horizontal=FMath::RadiansToDegrees(2.*FMath::Atan(Cine->Filmback.SensorWidth/(2.*CamFocal)));
            Host.Field.GT3RearView.Update(GetWorld(),Shot.Car,Host.Field.CarTransforms,Host.Field.CarActors,Host.Field.GT3Cockpit.MirrorAnchor(Shot.Car),CamLoc,ApplyRot,Horizontal,Host.Playback.ShownFrame(),bSnap);
        }
        else Host.Field.GT3RearView.Hide();
		Host.Pip.UpdateBattlePip(Shot, !bInspect);
		GradePicture(*Cine, In.AimLoc, CabinCameraCar);
	}
}

void FRaceCameraRig::GradePicture(UCineCameraComponent& Cine, const FVector& AimLoc, int32 CabinCameraCar) const
{
    Cine.bOverride_CustomNearClippingPlane=CabinCameraCar!=INDEX_NONE;
    if(Cine.bOverride_CustomNearClippingPlane) Cine.SetCustomNearClippingPlane(3.f);
    #if !UE_BUILD_SHIPPING
    if(CabinCameraCar!=INDEX_NONE && Host.Run.ClassOf(CabinCameraCar)==ERaceClass::GT3 &&
        DriverQaOptions::GT3CockpitReport().IsSet() && Cine.CurrentFocalLength>0.)
    {
        Host.Field.GT3Cockpit.RememberHumanQACamera(CabinCameraCar,Cine.GetComponentLocation(),Cine.GetComponentQuat(),
            Cine.Filmback.SensorWidth/(2.*Cine.CurrentFocalLength),Cine.Filmback.SensorHeight/(2.*Cine.CurrentFocalLength),3.);
    }
    #endif
    // A fixed camera shadow curve preserves definition in black trim without
    // adding a cabin light or pumping exposure when the driver looks outside.
    auto& Grade=Cine.PostProcessSettings;
    // Exposure stays manual/fixed via r.DefaultFeature.AutoExposure=False
    // (DefaultEngine.ini); forcing AEM_Manual here would switch to physical
    // camera exposure and crush the picture. Bias calibrated against
    // highlight clipping in scripted shots, overridable for calibration runs.
    Grade.bOverride_AutoExposureBias=true;
    Grade.AutoExposureBias=Host.Run.GaragePhotoCamera.bEnabled ? .3f : ExposureBias;
    if (Host.Run.GaragePhotoCamera.bEnabled)
    {
        Grade.bOverride_LumenReflectionsScreenTraces=true;
        Grade.LumenReflectionsScreenTraces=false;
    }
    // Broadcast finish: slightly richer contrast and warm highlights, soft
    // highlight bloom, contact occlusion and a fine lens texture. These
    // operate on the rendered image only and never touch the simulation.
    Grade.bOverride_ColorSaturation=true;
    Grade.ColorSaturation=FVector4(1.05,1.05,1.05,1.0);
    Grade.bOverride_ColorContrast=true;
    Grade.ColorContrast=FVector4(1.05,1.05,1.05,1.0);
    Grade.bOverride_ColorGain=true;
    // The warm gain and the deep toe stay with -SimAppLegacyDayLight: together they browned the asphalt
    // and closed the shadows compared with the reference photographs.
    const bool bDayGrade=CourseLook::DayLight() && !Host.Run.bGarage;
    Grade.ColorGain=bDayGrade ? FVector4(1.0,1.0,1.0,1.0) : FVector4(1.01,1.0,.98,1.0);
    Grade.bOverride_FilmSlope=true;
    Grade.FilmSlope=.92f;
    Grade.bOverride_FilmToe=true;
    Grade.FilmToe=bDayGrade ? .46f : .56f;
    Grade.bOverride_FilmShoulder=true;
    Grade.FilmShoulder=.28f;
    Grade.bOverride_BloomIntensity=true;
    Grade.BloomIntensity=Host.Run.GaragePhotoCamera.bEnabled ? 0.f : .85f;
    Grade.bOverride_VignetteIntensity=true;
    Grade.VignetteIntensity=Host.Run.GaragePhotoCamera.bEnabled ? 0.f : .30f;
    Grade.bOverride_FilmGrainIntensity=true;
    Grade.FilmGrainIntensity=.08f;
    Grade.bOverride_Sharpen=true;
    Grade.Sharpen=.25f;
    Grade.bOverride_AmbientOcclusionIntensity=true;
    Grade.AmbientOcclusionIntensity=.65f;
    Grade.bOverride_AmbientOcclusionRadius=true;
    Grade.AmbientOcclusionRadius=80.f;
    // Telephoto lens character: a weak depth of field and a touch of
    // chromatic aberration, as a long broadcast lens shows. Wide and
    // onboard shots stay sharp, and the cockpit keeps its overrides.
    const bool bLens = CabinCameraCar==INDEX_NONE && !bInspect;
    const bool bTeleDof = bLens && CamFocal>=85.f;
    Grade.bOverride_DepthOfFieldFocalDistance=bTeleDof;
    Grade.bOverride_DepthOfFieldFstop=bTeleDof;
    Grade.bOverride_DepthOfFieldSensorWidth=bTeleDof;
    if(bTeleDof)
    {
        Grade.DepthOfFieldFocalDistance=FMath::Max(1500.f,static_cast<float>(FVector::Dist(AimLoc,CamLoc)));
        // Daylight long lens (sunny-16): the pack stays sharp, only the
        // far background falls away.
        Grade.DepthOfFieldFstop=FMath::Clamp(CamFocal/20.f,5.6f,16.f);
        Grade.DepthOfFieldSensorWidth=23.76f;
    }
    Grade.bOverride_SceneFringeIntensity=bLens;
    Grade.SceneFringeIntensity=bLens
        ? FMath::Clamp(.20f+(CamFocal-80.f)*.0016f,0.f,.80f) : 0.f;
    Grade.bOverride_ColorGammaShadows=CabinCameraCar!=INDEX_NONE;
    Grade.bOverride_ColorOffsetShadows=CabinCameraCar!=INDEX_NONE;
    Grade.bOverride_MotionBlurAmount=CabinCameraCar!=INDEX_NONE;
    if(CabinCameraCar!=INDEX_NONE)
    {
        Grade.ColorGammaShadows=FVector4(1.24,1.24,1.24,1.0);
        Grade.ColorOffsetShadows=FVector4(.003,.003,.003,0.);
        Grade.MotionBlurAmount=0.f;
    }
}

bool FRaceCameraRig::IsOnScreen(int32 Car) const
{
	if (!Host.AppCam || !Host.Field.CarTransforms.IsValidIndex(Car))
	{
		return false;
	}
	const UCineCameraComponent* Cine = Host.AppCam->GetCineCameraComponent();
	if (!Cine)
	{
		return false;
	}
	const FVector Local = CamRot.UnrotateVector(Host.Field.CarTransforms[Car].GetLocation() + FVector(0.0, 0.0, 60.0) - CamLoc);
	if (Local.X <= 100.0 || Local.X > MaxVisibleM * 100.0)
	{
		return false; // behind the lens (the onboard car itself) or too far
	}
	const double HalfW = 0.5 * Cine->Filmback.SensorWidth / CamFocal;  // tan(hfov / 2)
	const double HalfH = 0.5 * Cine->Filmback.SensorHeight / CamFocal;
	const bool bInFrame = FMath::Abs(Local.Y) / Local.X <= HalfW && FMath::Abs(Local.Z) / Local.X <= HalfH;
	const double Share = (470.0 / Local.X) / (2.0 * HalfW);
	return bInFrame && Share >= MinCarScreenShare;
}

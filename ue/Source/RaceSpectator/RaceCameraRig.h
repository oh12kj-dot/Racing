#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "GaragePhotoCamera.h"
#include "RaceCameraStabilizer.h"
#include "RaceDirector.h"

class UCineCameraComponent;

/** The subject of one shot: where to aim and how wide. */
struct FRaceFraming
{
	FVector CarLoc = FVector::ZeroVector, AimLoc = FVector::ZeroVector, FlatFwd = FVector::ForwardVector;
	double WidthM = 0.;
	float RaceDt = 0.f;       // race time since the last picture, for the smoothing
	bool bTwo = false;        // the second car is in the picture too
	bool bTripod = false;     // a fixed broadcast position (EBroadcastRig), not the traditional trackside eye
};

/** Position, direction and lens of the race cameras, and how high a rig must stand to see its car. */
class FRaceCameraRig : public FRacePart
{
public:
	explicit FRaceCameraRig(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void SetCameraPose(const FVector& Loc, const FRotator& Rot, float Focal);
	void NoteCameraCut(bool bCut);
	void SetInspect(bool bOn);
	void TakeViewTarget();
	void UpdateCamera(float DeltaSeconds);
	bool LoadRigs();
	bool SpawnAppCamera();
	void ConfigureGaragePhotoLens(UCineCameraComponent& Cine, const FGaragePhotoCamera& Photo) const;
	void MarkReplayCameraCut() const;
	/** Who is in the picture and how wide it must be. */
	FRaceFraming FrameSubject(const FShot& Shot, float DeltaSeconds) const;
	/** Sets CamLoc, CamRot and CamFocal for the shot. True: seen from a cabin with a mirror. */
	bool ComposeShot(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap);
	void AimByKind(const FShot& Shot, const FRaceFraming& In, bool bSnap);
	void AimTripod(const FShot& Shot, const FRaceFraming& In, FVector WantLoc, int32 Rig, bool bSnap);
	void KeepCarInSight(const FShot& Shot, const FRaceFraming& In, float DeltaSeconds, bool bSnap);
	bool AimFromCabin(const FShot& Shot, const FTransform& Car);
	/** Puts the composed pose on the app camera, with its mirror, lens and grade. */
	void ShowShot(const FShot& Shot, const FRaceFraming& In, bool bMirror, bool bSnap);
	void GradePicture(UCineCameraComponent& Cine, const FVector& AimLoc, int32 CabinCameraCar) const;
	/** Lift [cm] a fixed rig eye needs to see Car (and Car2) over the look-ahead path of a shot (docs/camera-sightline.md). */
	double SightLift(const FVector& Eye, int32 Rig, int32 Car, int32 Car2, double T, double* OutRoad = nullptr) const;
	void RecordSightSample(const FShot& Shot, const FVector& CarLoc, bool bTwo, double RaceDt);
	bool IsOnScreen(int32 Car) const;

	float ExposureBias=-0.5f; // EV stops on the fixed manual exposure; -SimAppExposureBias= overrides for calibration. -0.5 chosen from scripted-shot clipping/crush measurements (bias 0 / -0.7 / -1.4)
	bool bInspect = false;
	double InspectAngle = 0.0;
	FRotator CameraRot;
	FRotator CameraHomeRot;
	float CameraHomeFocal = 50.f;
	bool bViewTargetSet = false;
	double HeliPhase = 0.0;
	FVector VenueBaseEye = FVector::ZeroVector;
	double VenueCameraLift = 0.0;
	bool bVenueBaseEye = false;
	bool bRigSight = true;         // rig choice and tripod lift look along the shot's path (-SimAppNoRigSight = old behaviour)
	TArray<FVector> RigLoc;        // UE cm
	TArray<FVector> LowRigLoc;
	FVector BroadcastEye = FVector::ZeroVector;
	mutable TMap<uint64, float> RoadEnvelopeCache; // SightLift: need over the whole road width per rig eye and 10 m station
	double BroadcastSightLift = 0.0; // cm the fixed rig's eye stands above its rig (cut-time lift plus the mast's later rise)
	FRotator BroadcastAim = FRotator::ZeroRotator;
	float BroadcastStartFocal = 35.f;
	RaceCameraStabilizer::FOperator StableCameraOperator;
	bool bLiveCameraCut = false;
	TArray<double> RigS;
	FVector CamLoc = FVector::ZeroVector;
	FRotator CamRot = FRotator::ZeroRotator;
	float CamFocal = 35.f;
};

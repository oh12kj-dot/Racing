#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceSettings.h"

/** The view from the driver's seat and the mouse it captures. */
class FRaceCabinView : public FRacePart
{
public:
	explicit FRaceCabinView(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	bool TakeCabinCut(int32 Car);
	void NoteCabinJump();
	void RestInCabin();
	void FollowCabinMotion(int32 Car);
	void CheckCockpitMouse();
	void SetCabinMotion(float Value);
	void LookCockpit(FVector2D Delta);
	void ResetCockpitLook();
	void SetCockpitLook(bool bEnabled);
	void SetCockpitMouseCapture(bool bCapture);

	bool bCockpit = false;
	bool bCabinCameraCutPending = false;
	int32 LastCabinCameraCar=INDEX_NONE;
	double CabinYaw=0.,CabinPitch=0.;
	float CabinMotionStrength=StandardCabinMotion;
	FVector CabinMotionNow=FVector::ZeroVector;
	FRotator CabinMotionAngle=FRotator::ZeroRotator;
	bool bCockpitMouseCaptured = false;
	double CaptureStartedAt = 0.;
};

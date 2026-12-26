#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

class ACineCameraActor;

/** The camera the viewer flies. */
class FRaceFreeCamera : public FRacePart
{
public:
	explicit FRaceFreeCamera(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void StartFreeCamera(const FVector& Loc, const FRotator& Rot);
	void StopFreeCamera();
	void LookFree(FVector2D Delta);
	void UpdateFreeCamera(float DeltaSeconds);
	ACineCameraActor* ActiveViewActor() const;

	// Free camera (X): the picture poses AppCam directly, the director is only resumed on exit.
	// No mouse capture: WASD/QE flies, and the view turns from MouseX/MouseY axis deltas
	// only while the right button is held (right-drag; see CabinMouseX/CabinMouseY).
	bool bFreeCam = false;
	FVector FreeLoc = FVector::ZeroVector;
	FRotator FreeRot = FRotator::ZeroRotator;
};

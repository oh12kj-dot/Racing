#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "CineCameraSettings.h"

/** The scenes on the grid before the start. */
class FRaceGridShow : public FRacePart
{
public:
	explicit FRaceGridShow(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	static double GridShowLength() { return 25.0; }
	bool WantsGridShow() const;
	void BeginGridShow();
	double AdvanceGridShow(double DeltaSeconds);
	void EndGridShow();
	// The car the grid camera shows as its subject, since when and for how much longer (seconds).
	int32 GridShownCar(double& Since, double& Left) const;
	void OpenRacePicture();
	void UpdateGridCamera();

	int32 GridShot = INDEX_NONE;
	bool bGridOpening = false;
	float GridLensFocal = 0.f;
	FCameraFocusSettings GridLensFocus;
};

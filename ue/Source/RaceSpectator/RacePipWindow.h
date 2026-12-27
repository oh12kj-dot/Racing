#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceBattlePip.h"
#include "RaceDirector.h"

class ACineCameraActor;

/** The small window: another car's cabin (P) or the battle behind the shot. */
class FRacePipWindow : public FRacePart
{
public:
	explicit FRacePipWindow(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void SpawnPip();
	void UpdateBattlePip(const FShot& Shot, bool bAllowed);
	void TogglePip();
	void UpdatePipPicture(int32 Subject);

	FRaceBattlePip BattlePip; // immersion idea 15: onboard / pit window during battles
	// Picture-in-picture: a second camera held at the subject car's onboard pose.
	// Off by default (the extra scene capture costs ~8 ms/frame at 1080p in measured
	// Editor runs); key P or -SimAppPip enables it.
	bool bPipEnabled = false;
	TWeakObjectPtr<ACineCameraActor> PipCamActor;
	TWeakObjectPtr<class USceneCaptureComponent2D> PipCapture;
	TWeakObjectPtr<class UTextureRenderTarget2D> PipRT;
	int64 PipLastFrame = -1;
	double PipLastCapture = 0.0; // wall time of the last capture
	int32 PipLastCar = INDEX_NONE;
};

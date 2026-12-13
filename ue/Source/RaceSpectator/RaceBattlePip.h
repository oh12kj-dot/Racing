#pragma once

#include "CoreMinimal.h"

class AActor;
class ASceneCapture2D;
class FPitCrewPlayback;
class FSimRecording;
class SWidget;
class UWorld;
struct FShot;
struct FRaceBattlePipPanel;

/**
 * Picture in picture during a battle (immersion idea 15, 2026-12-13).
 *
 * - While the director follows a close fight (closing, side by side, settling), a small window
 *   in the top right shows the roof camera of the car behind, looking at the car it chases.
 * - While a car stands in its pit box and the main picture is elsewhere, the window shows the
 *   crew at work instead (the pit camera the director already uses for pit stops).
 *
 * Built like the GT3 rear-view mirror (FGT3RearView): one scene capture into a small render target,
 * captured at most 20 times a second and only when the picture frame changes. Display only.
 *
 * -SimAppNoPip turns it off; the settings panel can switch it off too. The frame-time cost has to be
 * measured on the target PC with -SimAppTimingReport (see docs/immersion-ideas-6-7-8-12-15-17.md).
 */
class FRaceBattlePip
{
public:
	enum class EMode : uint8 { None, Battle, Pit };

	struct FInput
	{
		const FSimRecording* Recording = nullptr;
		int64 Frame = INDEX_NONE;
		const FShot* Shot = nullptr;
		const TArray<FTransform>* Cars = nullptr;
		const TArray<TArray<TWeakObjectPtr<AActor>>>* Actors = nullptr;
		const FPitCrewPlayback* PitCrew = nullptr;
		bool bAllowed = true; // false in menus, settings, inspect and scripted views
	};

	// Which window to show, and for which car. PitCameraOk says whether a car's pit bay has a camera.
	static EMode Choose(const FSimRecording& Rec, int64 Frame, const FShot& Shot, int32& OutCar,
		TFunctionRef<bool(int32)> PitCameraOk);

	void Update(UWorld* World, const FInput& In);
	void Hide();
	void Stop(UWorld* World);
	void SetEnabled(bool bOn) { bEnabled = bOn; if (!bOn) Hide(); }
	bool IsEnabled() const { return bEnabled; }
	FString Report() const;

private:
	bool Create(UWorld* World);

	TWeakObjectPtr<ASceneCapture2D> Capture;
	TSharedPtr<FRaceBattlePipPanel> Panel;
	TSharedPtr<SWidget> Widget;
	bool bEnabled = true, bDisabledByCommandLine = false, bCreateFailed = false;
	EMode LastMode = EMode::None;
	int32 LastCar = INDEX_NONE;
	int64 LastFrame = INDEX_NONE;
	double LastCapture = -100.0;
	int32 Captures = 0, BattleShows = 0, PitShows = 0;
	TArray<double> Roof; // roof height per car, cm, measured once
};

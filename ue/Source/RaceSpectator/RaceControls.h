#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

/** What a viewer can do that touches several parts, and the keys for it. */
class FRaceControls : public FRacePart
{
public:
	explicit FRaceControls(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ToggleRaceAudio();
	void ToggleTeamRadio();
	void ToggleCommentary();
	void SkipSeconds(double Delta);
	void SeekSeconds(double Seconds);
	void GoLive();
	void NextPass();
	void BindKeys();
	void CreateHud();
	void KeyCamera();
	void KeyInspect();
	void KeyCockpit();
	void HandleEscape();
	void CabinMouseX(float Delta);
	void CabinMouseY(float Delta);
	void KeyAuto();
	// Free camera (X): WASD/QE moves, right-drag looks, wheel zooms (focal length).
	// PiP (P), lap/sector scan and picture updates.
	void KeyFreeCam();
	void ExitFreeCam();
	void FreeMouseWheel(float Delta);
	void KeyScreenshot();
};

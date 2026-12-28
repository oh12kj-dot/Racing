#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceHud.h"

class SRaceBroadcastIntro;
class SRaceGarageOverlay;
class SRaceHud;
class SRaceLoadingOverlay;
class SRaceMenuReturnPrompt;
class SRaceSettings;
class SRaceSetupScreen;
class SRaceStartMenu;

/** The widgets on the screen and the values the race screen shows. */
class FRaceScreen : public FRacePart
{
public:
	explicit FRaceScreen(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	TSharedPtr<SRaceBroadcastIntro> BroadcastIntro;
	TSharedPtr<SRaceSettings> SettingsPanel;
	TSharedPtr<SRaceStartMenu> StartMenu;
	TSharedPtr<SRaceSetupScreen> SetupScreen;
	TSharedPtr<SRaceMenuReturnPrompt> StartMenuPrompt;
	TSharedRef<FHudModel> HudModel = MakeShared<FHudModel>();
	TSharedPtr<SRaceHud> Hud;
	bool bShowRaceInfo = true; // B: timing tower and right-hand commentary card only
	bool bShowRaceHud = true;  // Tab: all race overlays, without changing the B preference
	bool bCabinHudReleased = false; // Tab can reveal controls and release the cockpit cursor
	TSharedPtr<SRaceGarageOverlay> GarageOverlay;
	TSharedPtr<SRaceLoadingOverlay> LoadingOverlay;
};

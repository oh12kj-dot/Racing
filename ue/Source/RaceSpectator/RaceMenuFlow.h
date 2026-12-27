#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

struct FRaceStartActions;

enum class ERaceMenuStep : uint8 { Busy, Open, StartRace };

/** Start menu, settings, opening card, loading card, and the way back. */
class FRaceMenuFlow : public FRacePart
{
public:
	explicit FRaceMenuFlow(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void AskReturnToStart();
	void SetWaitingForChoice(bool bWait);
	void ReadIntroOptions();
	void TickGarageLoading();
	bool TickGarageReload();
	bool TickReturnToStart();
	uint32 TakeIntroLaps();
	void ShowPreroll(int64 Published, int64 Target);
	/** False while the opening card has not shown the first five of the grid long enough to read. They are known with the
	 *  first frame of the race; the 2.7 s are what they had when the race was computed only after the venue was built. */
	bool GridWasRead() const;
	/** Shows and steps the start menu. StartRace: the choice is made and RaceLaps holds its laps. */
	ERaceMenuStep TickStartMenu(uint32& RaceLaps);
	FRaceStartActions StartMenuActions();
	void RemoveStartMenu();
	bool QueueBroadcastIntro(uint32 Laps);
	void RemoveBroadcastIntro();
	void TraceBroadcastIntro(const TCHAR* Stage, int64 Published=0, int64 Target=0);
	void FocusStartMenu();
	void ToggleSettings();
	void CloseSettings(bool bRestore=true);
	void FocusSettings();
	void FocusOn(const TSharedPtr<SWidget>& Screen);
	/** The class and conditions of the chosen race, for the parts that ask Run. */
	void TakeChosen();
	void StartChosen();
	void OpenSetupScreen();
	void CloseSetupScreen(bool bRestore);
	void OpenStartMenuPrompt();
	void CloseStartMenuPrompt(bool bRestore);
	void ChooseStartMenuReturn(bool bReturn);
	void ShowLoading(const TCHAR* Subtitle);
	void HideLoading();

	uint32 BroadcastIntroPendingLaps = 0;
	uint64 BroadcastIntroQueuedFrame = 0;
	bool bGridPreviewShown = false;
	double GridShownAt = 0.0;      // FPlatformTime::Seconds()
	uint64 GridShownFrame = 0;
	bool bForceBroadcastIntro = false;
	bool bSettingsPriorPaused=false, bSettingsPriorCapture=false, bSettingsPriorCursor=true;
	bool bWaitingForRaceChoice = false;
	bool bRefocusStartMenu = false;
	bool bStartMenuCaptureRequested = false;
	bool bStartMenuTestInputSent = false;
	uint32 PendingMenuLaps = 0;
	double StartMenuShownAt = 0.;
	bool bReturnToStartPending=false;
	bool bReturnPromptPriorPaused=false;
	bool bReturnPromptPriorCapture=false;
	bool bReturnPromptPriorCursor=false;
	int32 LoadingHoldFrames = 0;     // frames the card must be drawn before a blocking load starts
	int32 LoadingShownFrames = 0;    // frames since the garage / drive became playable
};

#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

struct FSimRaceInputs;
struct FRaceQualifyingRun;
class SRaceQualifyingBoard;

/**
 * Qualifying before the race (docs/qualifying/2026-12-29/DESIGN-CONTRACT.md): every car's timed lap is run by the
 * simulation on threads of its own while a table fills; the times set the grid places of the race, and nothing else.
 * Enter skips ahead. Off unless the setup or -SimAppQualifying=on asks for it.
 */
class FRaceQualifying : public FRacePart
{
public:
	explicit FRaceQualifying(ARaceSpectatorGameMode& InHost);
	~FRaceQualifying();

	/** Before the race starts. True: the inputs were taken, and the start waits for the times. */
	bool Begin(FSimRaceInputs& Inputs);
	enum class EStep : uint8 { Idle, Busy, Ready };
	/** Every frame. Ready, once: the inputs carry the grid and are to be taken back. */
	EStep TickRun();
	FSimRaceInputs TakeInputs();
	/** Every frame before playback. True while the result is on the screen. */
	bool HoldsStart();
	/** The grid of this race was set by qualifying. */
	bool Ran() const { return bRan; }
	/** The viewer pressed Enter: no waiting on the way to the grid. */
	bool Skipped() const { return bSkipped; }
	/** Waits for the threads and takes the table down. */
	void Stop();

	// Set by the checks only: where the picture of the result goes, and the scene in which Enter is taken as pressed.
	FString CapturePath, AsIfEnter;
private:
	bool EnterPressed(const TCHAR* Stage);
	void ShowTimes();
	void ShowResult();
	void WriteCommentary(const TArray<int32>& ByPlace);
	void Say(double Since);
	void TakeDown();

	TUniquePtr<FRaceQualifyingRun> Run;
	TSharedPtr<SRaceQualifyingBoard> Board;
	TArray<TPair<FString, FString>> Lines; // the commentary of the result, English and Japanese
	int32 Said = INDEX_NONE;
	double ResultShownAt = 0.0, BoardSeconds = 10.0;
	uint64 BoardFrame = 0, ResultFrame = 0;
	int32 ShownCount = -1;
	bool bRan = false, bSkipped = false, bResult = false, bCaptured = false;
};

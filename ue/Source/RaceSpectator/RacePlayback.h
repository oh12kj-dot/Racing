#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceDirector.h"
#include "SimRecording.h"
#include "SimWorker.h"

struct FRaceFrameTimer;

enum class ERacePhase : uint8 { Preroll, Playing, Done };

/** Owns the recording and its worker, the clock of what is shown, pause and speed, and the list of passes. */
class FRacePlayback : public FRacePart
{
public:
	explicit FRacePlayback(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void SetPaused(bool bPause);
	void ShowAt(double Seconds);
	void SetGridClock(double Seconds);
	void ShowBanner(const FString& Text, uint64 UntilTick);
	void StartPlayback();
	void EndPlayback();
	void ReleaseRecording();
	void AdvancePicture(double RaceSeconds);
	void HoldAtLiveEdge(bool bDrive);
	void ClearWaiting();
	void NoteScan(FRaceFrameTimer& Timer);
	void ShutdownWorker();
	// Playback control (M3). Only the read position moves; nothing is recomputed or written back.
	double LiveEdgeSeconds() const;
	void TogglePause();
	void SetSpeed(float NewSpeed);
	void StepSpeed(int32 Dir);
	void RefreshPasses();
	int64 OvertakeFrame(const SimPassEvent& P) const;
	int64 ShownFrame() const;

	// The time before the race (RaceSpectatorGameModeGrid.cpp): -25 s up to 0 while the recording's first frame is
	// shown; 0 at every other time.
	double GridShow = 0.0;
	TUniquePtr<FSimRecording> Recording;
	TUniquePtr<FSimWorker> Worker;
	void* FfiDllHandle = nullptr;
	ERacePhase Phase = ERacePhase::Preroll;
	double PlaySeconds = 0.0;   // race time being shown, seconds since frame 0
	int32 StarvedFrames = 0;
	// Playback state (M3).
	bool bPaused = false;
	float Speed = 1.f;
	bool bWaiting = false;      // clamped at the computed edge while the worker is still running
	uint64 BannerUntilTick = 0;
	FString BannerText;
	TArray<SimPassEvent> PassCache; // copy of the worker's list, oldest first
	TArray<FDirectorPass> DirPasses; // parallel to PassCache
};

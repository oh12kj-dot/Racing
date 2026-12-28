#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "BroadcastReplay.h"
#include "SimRecording.h"

/** Replays during the race and the recap after the finish. */
class FRaceReplayDesk : public FRacePart
{
public:
	explicit FRaceReplayDesk(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ResetReplayNotes();
	void CancelReplay();
	void UpdateInstantReplay(float DeltaSeconds);
	bool StartFinishReview(int64 FrameIdx);
	void TraceFinishReview(const TCHAR* Stage) const;
	void AimInstantReplay(float DeltaSeconds, bool bSnap);
	int32 BreaksReplay(const FSimFrame& Frame) const;
	void GatherReplayIncidents(int64 Live);
    bool ShownContactInvestigation() const;

	FString FinishReviewWinner, FinishReviewMover, FinishReviewMove;
	double FinishReviewTime = 0.;
	bool bFinishReviewShown = false, bFinishReviewClip = false;
	FBroadcastReplay InstantReplay;
	bool bInstantReplayEnabled = false;
	bool bReplayHold = true;              // -SimAppNoReplayHold: inserts neither wait for a line nor hold against small news
	double InstantReplayLive = 0.;        // live clock and leader when the insert now on air began
	uint32 InstantReplayLeader = 0;
	int32 InstantReplayBroke = 0; // why the last insert ended early: 0 it did not, 1 an incident, 2 a new leader, 3 the finish, 4 any live action (only with -SimAppNoReplayHold)
	// Incidents worth a replay, gathered from the commentary notes as the live clock passes them (-SimAppNoIncidentReplay).
	bool bIncidentReplay = true;
	TArray<FReplayIncident> ReplayIncidents;
	int32 ReplayNoteAt = 0;               // next note to look at
	FVector InstantReplayEye = FVector::ZeroVector;
	FRotator InstantReplayRotation = FRotator::ZeroRotator;
	float InstantReplayFocal = 45.f;
	double InstantReplayNextSample = 0.;
};

#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceAudio.h"
#include "RaceDirector.h"
#include "SimRecording.h"

struct FRaceFrameTimer;

/** The shot on air before the cameras moved, to notice a cut. */
struct FRaceShotMark { bool bShot; double StartT; int32 Rig, Car; ECamKind Kind; };

/** Asks the director what to show, counts what was shown. */
class FRaceDirectorDesk : public FRacePart
{
public:
	explicit FRaceDirectorDesk(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ResetAirTime();
	void ForgetShot();
	void NoteDirectorJump();
	void RestDirector();
	void FollowPass(int32 Car, double Seconds);
	FRaceShotMark ShotMark() const;
	void NoteShot(FRaceFrameTimer& Timer, const FRaceShotMark& Before);
	void ReportLiveCamera(double MotionSeconds, float DeltaSeconds, bool bReplay);
	void SpeakPitCompare(bool bReplay);
	void LogDirector();
	void GiveRigsTo(IRaceDirector& Chooser);
	void BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out);
	void UpdateDirector(float DeltaSeconds, bool bOmitLivePicture = false);
	bool HasUrgentLiveAction(const FSimFrame& Frame) const;
	void AimCamera(float DeltaSeconds, bool bSnap);
	// The automatic broadcast picture is on: a director drives the camera, and the viewer
	// has not taken it over (manual car, free camera, cockpit) nor opened the venue overview.
	bool IsLiveBroadcastView() const;
	void TrackPassVisibility();
	void AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted);
	void SelectCar(int32 Car);
	void KeyDigit(int32 Digit);
	int32 OnboardWindowCar() const;
	void RecordOnAir(int64 Frame);
	void IsolatePhotoCar();

	// Screen match: at 1x the director steps once per recording frame and keeps what was on air at each.
	static constexpr int32 OnAirRingSize = 128;
	int64 LastPitSpokenKey=-1;
	FRaceAudioOnAir OnAirRing[OnAirRingSize];
	int64 DirectorStepped = -1, NewestOnAir = -1;
	int32 FocusCar = INDEX_NONE; // car followed after "next pass"
	double BroadcastReportNext = 0.;
	TUniquePtr<IRaceDirector> Director; // director v1 (v0 was retired 2026-12-13; FRaceDirector remains for rig picking)
	double AirRace = 0.0, AirBattleAvail = 0.0, AirBattle = 0.0, AirLeader = 0.0, AirOnboard = 0.0, AirShotSum = 0.0;
	int32 AirShots = 0, AirPingPong = 0, AirWide = 0, AirWideEarly = 0;
	TArray<double> AirByCar;
	TMap<FString, double> AirStoryEnd;
	TMap<int32, double> AirCarEnd;
	TArray<uint8> IncidentSeen;
	FShot AppliedShot;             // last shot the camera was set up for
	bool bHasAppliedShot = false;
	bool bJumpedSinceDirector = false;
	FString DigitBuffer;
	double DigitDeadline = 0.0;
	// Evidence for the acceptance rows: cuts and pass coverage.
	int32 CutsCounted = 0;
	int32 CutsShort = 0;
	double ShortestCutShot = 1e9;
	double LongestShot = 0.0;
	TArray<uint8> PassSeen;        // bit 0 swap window played, 1 seen in it, 2 done window played, 3 seen in it
};

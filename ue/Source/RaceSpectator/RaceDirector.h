#pragma once

#include "CoreMinimal.h"

/** APP1 M4 camera kinds. Heli (tactical aerial) is manual (C cycle) and, rarely,
 *  the director's establishing shot for a new Leader story (RaceDirectorV1). */
enum class ECamKind : uint8 { Trackside, Chase, Onboard, Heli };

inline const TCHAR* CamKindName(ECamKind K)
{
	switch (K)
	{
	case ECamKind::Chase: return TEXT("chase");
	case ECamKind::Onboard: return TEXT("onboard");
	case ECamKind::Heli: return TEXT("heli");
	default: return TEXT("trackside");
	}
}

/** A completed pass as the director sees it (race seconds on the playback clock). */
struct FDirectorPass
{
	double SwapT = 0.0; // the passing car first ahead (M3 OvertakeFrame)
	double DoneT = 0.0; // the sim's pass_completed event
	int32 Car = INDEX_NONE;
	int32 Opp = INDEX_NONE;
};

enum class EBroadcastFocus : uint8 { None, Closing, SideBySide, Settling, PitEntry, PitBox, PitRival, PitRejoin, PitExit, PitReview };
enum class EBroadcastRig : uint8 { Traditional, LowFixed, LongLens, PitObservation, Grid, PitService };

struct FDirectorTraffic
{
	double ProgressM = NAN; // using recorded lap and track distance, not relative classification
	double LateralM = NAN;
	double SpeedMps = 0.;
	int32 Position = INDEX_NONE;
	uint8 Pit = 0;
	uint8 PitAgo = 0;
	bool bRunning = false;
	bool bPitCrewReady = false; // a fixed service-side view is available
};

/** Screen match (docs/screen-match.md): the commentary wants to talk about a car that is not on air.
 * E1: Also supports spectators and objects (pit crew, carts, barriers) via ObjectId.
 * ObjectId > 10000: spectator/object ID (e.g., pit crew member, event banner)
 * ObjectId < 0: invalid (INDEX_NONE)
 */
struct FDirectorCall
{
	int32 Car = INDEX_NONE;   // main subject (car id or spectator/object id)
	int32 Car2 = INDEX_NONE;  // second subject (pair calls)
	int32 ObjectId = INDEX_NONE; // for spectator/object calls: the object being named
	double Score = 0.0;
	bool bUrgent = false;
	int32 Id = 0;
	bool bOfficialFinal = false; // exact sealed terminal recording frame; no advancing sim clock
};

/** A sentence about these cars/spectators is being spoken: until UntilT no cut may lose them.
 * E1: Also locks on spectator/object ids.
 */
struct FDirectorLock
{
	int32 Car = INDEX_NONE;
	int32 Car2 = INDEX_NONE;
	int32 ObjectId = INDEX_NONE; // spectator/object being locked
	double UntilT = 0.0;
};

/** What the director reads each frame. Everything comes from the recording at the shown time. */
struct FDirectorInput
{
	double T = 0.0;                 // play seconds
	bool bJumped = false;           // the read position was moved (seek, skip, live, next pass)
	TArray<int32> Order;            // car ids, running order
	TArray<double> IntervalByPos;   // seconds to the car ahead (timing loop), NaN = unknown
	TArray<bool> RunningByPos;
	TArray<FDirectorTraffic, TInlineAllocator<24>> Traffic; // empty for v0 / legacy comparisons
	TArray<double> CarS;            // per car id, track s [m]
	TArrayView<const FDirectorPass> Passes;
	// Director v1 (docs/director-v1.md); v0 ignores these.
	TArray<double> IntervalAgoByPos; // the same pair's interval 5 s earlier, NaN = unknown
	TArray<uint8> PitPhaseByPos;     // SIM_PIT_*
	TArray<uint8> RunStateByPos;     // SIM_RUN_*
	TArrayView<const struct FDirectorIncident> Incidents;
    // Optional selected pair from the playback-only pit timing comparison.
    int32 ComparePitA=INDEX_NONE, ComparePitB=INDEX_NONE;
    uint8 ComparePitStage=0;
    bool bComparePitALeads=false;
	bool bPreGreen = false;
	double GreenT = 0.0;             // play seconds of the green flag
	FDirectorCall Request;
	FDirectorLock Lock;
	int32 FinishCar = INDEX_NONE;    // the leader (and a close second) around the chequered flag
	int32 FinishCar2 = INDEX_NONE;
};

/** Director v1: an incident found in the recording (off track, spin, slow, retired). */
struct FDirectorIncident
{
	double StartT = 0.0;
	double EndT = 0.0;
	int32 Car = INDEX_NONE;
	uint8 Kind = 0; // 0 off track, 1 spin, 2 slow, 3 retired
	bool bMinor = false; // off track at near-normal speed: 30 points, not urgent
};

/** The shot on air. */
struct FShot
{
	ECamKind Kind = ECamKind::Trackside;
	int32 Car = INDEX_NONE;
	int32 Cam = INDEX_NONE;  // trackside rig index
	double StartT = 0.0;
	int32 Priority = 0;      // 4 pass window not yet on air, 3 pass (served or between windows), 2 battle, 1 leader, 5 manual
	FString Reason;
	// Director v1 (defaults in v0).
	int32 Car2 = INDEX_NONE; // second car to keep in frame (trackside)
	int32 ObjectId = INDEX_NONE; // spectator/object being shown
	bool bWide = false;      // wide framing (packs, incidents)
	FString Story;           // story id, e.g. "battle:3-7"
	double Score = 0.0;      // the story's score at the cut
	bool bUrgent = false;    // cut through the urgent rule
	bool bSwapWindow = false; // a pass swap window is open for this story (no onboard)
	EBroadcastFocus BroadcastFocus = EBroadcastFocus::None;
	EBroadcastRig BroadcastRig = EBroadcastRig::Traditional;
	int32 FocusCar = INDEX_NONE;
	int32 FocusRival = INDEX_NONE;
	// Sightline (docs/camera-sightline.md): the lift [cm] a fixed rig needs so its view of the car(s) stays
	// clear of walls and hills over the look-ahead path of this shot. 0 when no sight query is installed.
	double SightLiftCm = 0.0;
	// No fixed rig can see the subject over the shot's path (docs/camera-sightline.md): the traditional shot starts on the
	// inboard eyes and stays there, instead of cutting from the rig to them part-way through.
	bool bInboardEye = false;
};

/** The lift [cm] the eye of rig Rig (of the given broadcast kind) needs to see Car (and Car2) over the
 *  look-ahead path starting at race time T; 0 = the view is clear. Installed by the game mode. */
using FRigSightFn = TFunction<double(int32 Rig, EBroadcastRig Kind, int32 Car, int32 Car2, double T)>;

/** What the game mode drives: director v0 or v1. */
class IRaceDirector
{
public:
	virtual ~IRaceDirector() = default;
	virtual void SetRigs(TArray<double> InRigS, double InLapLength) = 0;
	virtual bool Update(const FDirectorInput& In) = 0;
	virtual void SetManual(int32 Car, ECamKind Kind, double T) = 0;
	virtual void ClearManual(double T) = 0;
	virtual bool IsManual() const = 0;
	virtual const FShot& Shot() const = 0;
	virtual const FShot& Previous() const = 0;
	virtual bool LastCutCounted() const = 0;
	/** Optional: lets rig choice avoid walls and hills between a rig and the car (null = rig by arc length only). */
	virtual void SetRigSight(FRigSightFn) {}
};

/**
 * Rule-based director v0 (PLAN APP1 §3 M4): priority pass about to happen > battle under 1.0 s >
 * leader; a shot lasts 3 to 12 s of race time. Pure logic: the game mode supplies the race view
 * and moves the camera. Cuts forced by the viewer (seek, manual) are marked as not counted.
 */
class FRaceDirector : public IRaceDirector
{
public:
	static constexpr double MinShotS = 3.0;
	static constexpr double MaxShotS = 12.0;
	static constexpr double BattleGapS = 1.0;
	static constexpr double PassLeadS = 4.0;  // pass priority from this long before the swap
	static constexpr double PassTailS = 2.0;  // swap window ends this long after the swap
	static constexpr double DoneHalfS = 2.0;  // done window: pass_completed +- this

	/** Trackside rigs by arc length, and the lap length, for picking and dropping rigs. */
	void SetRigs(TArray<double> InRigS, double InLapLength) override;

	/** Returns true when the shot changed this frame. */
	bool Update(const FDirectorInput& In) override;

	/** Manual override: car (INDEX_NONE = keep current) and kind; ClearManual returns to auto. */
	void SetManual(int32 Car, ECamKind Kind, double T) override;
	void ClearManual(double T) override;
	bool IsManual() const override { return bManual; }

	const FShot& Shot() const override { return Current; }
	/** The shot that just ended (valid right after Update returned true). */
	const FShot& Previous() const override { return Prev; }
	bool LastCutCounted() const override { return bLastCounted; }

	int32 PickRig(double CarS) const;
	bool RigLost(int32 Rig, double CarS) const;

	void SetRigSight(FRigSightFn Fn) override { RigSight = MoveTemp(Fn); }
	bool HasRigSight() const { return static_cast<bool>(RigSight); }
	struct FRigChoice { int32 Rig = INDEX_NONE; double LiftCm = 0.0; };
	/** PickRig, but when the rig it would pick has its view of the car(s) blocked, the clearest of the rigs the car
	 *  is driving towards (30 to 400 m ahead) wins. A clear rig is never replaced, so unobstructed shots are unchanged. */
	FRigChoice PickRigSighted(double CarS, int32 Car, int32 Car2, EBroadcastRig Kind, double T) const;
	/** A different rig must save at least this much lift [cm] to replace the arc-length pick. */
	static constexpr double SightGainCm = 30.0;

private:
	struct FWant { int32 Car = INDEX_NONE; int32 Priority = 0; FString Reason; };
	bool Decide(const FDirectorInput& In);
	FWant Desire(const FDirectorInput& In) const;
	int32 LivePriority(const FDirectorInput& In) const;
	void MarkServed(const FDirectorInput& In);
	bool WindowOpen(const FDirectorPass& P, int32 Which, double T) const;
	void Cut(const FDirectorInput& In, const FWant& W, ECamKind Kind, bool bCounted);
	ECamKind KindFor(int32 Priority, bool bSameCar) const;
	double Delta(double A, double B) const;

	TArray<double> RigS;
	double LapLength = 1.0;
	FRigSightFn RigSight;
	FShot Current;
	FShot Prev;
	bool bHasShot = false;
	bool bLastCounted = false;
	bool bManual = false;
	int32 Rotation = 0;
	TArray<uint8> Served; // per pass: bit 0 swap window, bit 1 done window, had a participant on air
};

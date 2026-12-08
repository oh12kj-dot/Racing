#pragma once

#include "CoreMinimal.h"

/** APP1 M4 camera kinds. */
enum class ECamKind : uint8 { Trackside, Chase, Onboard };

inline const TCHAR* CamKindName(ECamKind K)
{
	return K == ECamKind::Trackside ? TEXT("trackside") : K == ECamKind::Chase ? TEXT("chase") : TEXT("onboard");
}

/** A completed pass as the director sees it (race seconds on the playback clock). */
struct FDirectorPass
{
	double SwapT = 0.0; // the passing car first ahead (M3 OvertakeFrame)
	double DoneT = 0.0; // the sim's pass_completed event
	int32 Car = INDEX_NONE;
	int32 Opp = INDEX_NONE;
};

/** What the director reads each frame. Everything comes from the recording at the shown time. */
struct FDirectorInput
{
	double T = 0.0;                 // play seconds
	bool bJumped = false;           // the read position was moved (seek, skip, live, next pass)
	TArray<int32> Order;            // car ids, running order
	TArray<double> IntervalByPos;   // seconds to the car ahead (timing loop), NaN = unknown
	TArray<bool> RunningByPos;
	TArray<double> CarS;            // per car id, track s [m]
	TArrayView<const FDirectorPass> Passes;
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
};

/**
 * Rule-based director v0 (PLAN APP1 §3 M4): priority pass about to happen > battle under 1.0 s >
 * leader; a shot lasts 3 to 12 s of race time. Pure logic: the game mode supplies the race view
 * and moves the camera. Cuts forced by the viewer (seek, manual) are marked as not counted.
 */
class FRaceDirector
{
public:
	static constexpr double MinShotS = 3.0;
	static constexpr double MaxShotS = 12.0;
	static constexpr double BattleGapS = 1.0;
	static constexpr double PassLeadS = 4.0;  // pass priority from this long before the swap
	static constexpr double PassTailS = 2.0;  // swap window ends this long after the swap
	static constexpr double DoneHalfS = 2.0;  // done window: pass_completed +- this

	/** Trackside rigs by arc length, and the lap length, for picking and dropping rigs. */
	void SetRigs(TArray<double> InRigS, double InLapLength);

	/** Returns true when the shot changed this frame. */
	bool Update(const FDirectorInput& In);

	/** Manual override: car (INDEX_NONE = keep current) and kind; ClearManual returns to auto. */
	void SetManual(int32 Car, ECamKind Kind, double T);
	void ClearManual(double T);
	bool IsManual() const { return bManual; }

	const FShot& Shot() const { return Current; }
	/** The shot that just ended (valid right after Update returned true). */
	const FShot& Previous() const { return Prev; }
	bool LastCutCounted() const { return bLastCounted; }

	int32 PickRig(double CarS) const;
	bool RigLost(int32 Rig, double CarS) const;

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
	FShot Current;
	FShot Prev;
	bool bHasShot = false;
	bool bLastCounted = false;
	bool bManual = false;
	int32 Rotation = 0;
	TArray<uint8> Served; // per pass: bit 0 swap window, bit 1 done window, had a participant on air
};

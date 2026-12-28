#pragma once

#include "CoreMinimal.h"
#include "RaceDirector.h"

/**
 * Director v1 (docs/director-v1.md, Opus 2026-12-09): every frame the candidate stories (passes,
 * battles, packs, incidents, the leader, pit stops) get a ViewerInterestScore; the director cuts
 * when a challenger beats the story on air by a margin, with minimum and maximum shot lengths, no
 * ping-pong, and camera kinds chosen by the story. Pure logic: time is In.T only.
 */
class FRaceDirectorV1 : public IRaceDirector
{
public:
	enum class EStory : uint8 { Pass, Battle, Pack, Incident, Leader, Pit, Grid, Call, Finish };

	explicit FRaceDirectorV1(bool bInPhysicalBroadcast = true) : bPhysicalBroadcast(bInPhysicalBroadcast) {}
	struct FCandidate
	{
		EStory Kind = EStory::Leader;
		FString Story;
		int32 Car = INDEX_NONE;
		int32 Car2 = INDEX_NONE;
		int32 ObjectId = INDEX_NONE; // E1: spectator/object calls
		double Base = 0.0;
		bool bUrgent = false;     // unserved pass window (>= 65) or a fresh incident (>= 60)
		bool bNoFatigue = false;  // a pass or incident window is open
		bool bSwapWindow = false; // pass swap window open: no onboard
		bool bWide = false;
		double Gap = NAN;         // battle gap [s] (onboard only under 0.8 s)
		FString Reason;
		EBroadcastFocus Focus = EBroadcastFocus::None;
		int32 PitSubject = INDEX_NONE;
		int32 PitRival = INDEX_NONE;
		bool bPitService = false;
	};

	// Cut rules (contract §2).
	static constexpr double MinShotS = 3.0;
	static constexpr double NormalCutS = 5.0;
	static constexpr double MaxShotS = 12.0;
	static constexpr double NormalMargin = 12.0;
	static constexpr double UrgentMargin = 5.0;
	static constexpr double PingPongS = 10.0;
	static constexpr double OnboardMaxS = 6.0;
	static constexpr double OnboardRestS = 40.0;
	static constexpr double OnboardShare = 0.20;
	// Tactical aerial establishing shot (max HeliMaxS): the first new story
	// opening at/after HeliAfterS and at least HeliMinGapS after the previous
	// auto aerial opens from the air instead of its normal kind (2026-12-15).
	// Counting Leader stories starved the shot: in packaged mixed-field races
	// the Leader story may not reopen for 300 s+, so no aerial ever fired
	// (editor L_Spike probes looked fine). The time gate matches how real
	// broadcasts space helicopter establishing shots.
	static constexpr double HeliMaxS = 8.0;
	static constexpr double HeliAfterS = 60.0;
	static constexpr double HeliMinGapS = 120.0;

	// Sightline policy for the fixed broadcast rigs (docs/camera-sightline.md). Only used when the game mode
	// installs a sight query; without one the rig is picked by arc length alone (the self-tests).
	static constexpr double LowLiftTolCm = 250.0;   // a low rig lifted more than this is no longer a low shot
	// The most lift a rig may need at the cut. AimCamera raises a fixed rig by at most 1650 cm; the rest is headroom
	// for the mast to rise later if a car takes another line than the one predicted.
	static constexpr double RigLiftCapCm = 1400.0;

	void SetRigs(TArray<double> InRigS, double InLapLength) override { Rigs.SetRigs(MoveTemp(InRigS), InLapLength); }
	void SetRigSight(FRigSightFn Fn) override { Rigs.SetRigSight(MoveTemp(Fn)); }
	bool Update(const FDirectorInput& In) override;
	void SetManual(int32 Car, ECamKind Kind, double T) override;
	void ClearManual(double T) override;
	bool IsManual() const override { return bManual; }
	const FShot& Shot() const override { return Current; }
	const FShot& Previous() const override { return Prev; }
	bool LastCutCounted() const override { return bLastCounted; }

	/** The candidates of this input (public for the self-test and logs). */
	TArray<FCandidate> BuildCandidates(const FDirectorInput& In) const;
	/** Update with given candidates (the self-test's seam; Update calls it). */
	bool UpdateWith(const FDirectorInput& In, const TArray<FCandidate>& Cands);
    bool TryOfficialFinalCut(const FDirectorInput& In,const TArray<FCandidate>& Cands,bool bLocked);
    bool StartFresh(const FDirectorInput& In,const FCandidate* Best,double BestScore);

private:
	double Scored(const FCandidate& C, double T, bool bOnAir) const;
	bool Allowed(const FCandidate& C, double T) const;
	ECamKind KindFor(const FCandidate& C, bool bSameStory, double T) const;
	void Cut(const FDirectorInput& In, const FCandidate& C, double Score, bool bCounted, bool bUrgent, bool bSameStory);
	void MarkServed(const FDirectorInput& In);
	void ResetMemory();

	bool bPhysicalBroadcast = true;
	void TrackPitRivals(const FDirectorInput& In);
	int32 FindRecordedRival(const FDirectorInput& In, int32 Car, double MaxDistance) const;
	void UpdateFocus(const FCandidate& C);
	double BattleLastActiveT = -1e9;
	int32 PitLastRivalCar = INDEX_NONE;
	TArray<int32, TInlineAllocator<24>> PitRivals;
	TArray<uint8, TInlineAllocator<24>> PitPrevious;
	FRaceDirector Rigs; // rig picking shared with v0 (its decision logic is not used)
	FShot Current;
	FShot Prev;
	bool bHasShot = false;
	bool bLastCounted = false;
	bool bManual = false;
	int32 LockedA = INDEX_NONE, LockedB = INDEX_NONE, LockedObject = INDEX_NONE; // objects the shot on air holds, this frame
	bool Keeps(int32 Car, int32 Car2, int32 Obj = INDEX_NONE) const
	{
		return (LockedA == INDEX_NONE || LockedA == Car || LockedA == Car2 || LockedA == Obj)
			&& (LockedB == INDEX_NONE || LockedB == Car || LockedB == Car2 || LockedB == Obj)
			&& (LockedObject == INDEX_NONE || LockedObject == Car || LockedObject == Car2 || LockedObject == Obj);
	}
	EStory CurrentKind = EStory::Leader;
	double StoryStartT = 0.0;
	int32 ShotInStory = 0;
	double LastT = 0.0;
	double OnboardTime = 0.0;
	double TotalTime = 0.0;
	double LastOnboardEndT = -1e9;
	TMap<FString, double> StoryEndT; // story id -> when it last went off air
	TMap<int32, double> CarEndT;     // main car -> when it last went off air
	TMap<int32, double> CarAirT;     // main car -> last time on air
	TMap<int32, double> ShownT;      // car on air as main or Car2 -> last time
	double SeekT = 0.0;
	double LeaderLockTau = 0.0;
	double LastAutoHeliT = -HeliMinGapS; // last auto aerial opening (drives the Heli spacing)
	static constexpr double LeaderHoldS = 10.0;
	TArray<uint8> Served;            // per pass: bit 0 swap, bit 1 done window had a participant on air
};

/** Scripted checks of the cut rules (`-SimAppDirectorTest`): name and pass per check. */
TArray<TPair<FString, bool>> RunDirectorSelfTest();

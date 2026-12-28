#pragma once

#include "CoreMinimal.h"
#include "RaceDirector.h"

// Something other than a pass worth showing again (docs/commentary/design-contract-2.md 1). Car2 only for a contact.
struct FReplayIncident
{
	enum EKind : uint8 { Pass, Spin, Contact, Off };
	double T = 0.;                 // when it happened
	double ReadyT = -1.;           // live clock from which it may be shown; below 0 it does not (yet) qualify
	int32 Car = INDEX_NONE, Car2 = INDEX_NONE;
	uint8 Kind = Spin;
    uint64 IncidentId=0; // actual incident id, zero for legacy guesses
};

// A broadcast insert is only an alternate render cursor. The caller owns the official race clock.
class FBroadcastReplay
{
public:
	struct FClip
	{
		FDirectorPass Pass;
		double Start = 0.;
		double End = 0.;
		double Video = 0.;
		uint8 Kind = FReplayIncident::Pass; // for an incident Pass.SwapT = Pass.DoneT is its moment, Opp the other car
        uint64 IncidentId=0; // exact recorded contact for seek-safe replay subtitle
	};

	void Step(double RaceSeconds, double Dt, double GreenSeconds, TArrayView<const FDirectorPass> Passes,
		bool bNormalTv, bool bImmediateLive, bool bSought, bool bSpeaking = false,
		TArrayView<const FReplayIncident> Incidents = {});
	const TOptional<FClip>& OnAir() const { return Active; }
	bool BeginFinishReview(const FDirectorPass& Pass, double GreenSeconds);
	void StepFinishReview(double Dt, bool bKeepOnAir);
	bool NeedsLiveGate() const { return Active.IsSet() || Pending.IsSet(); }
	int32 Started = 0;
	int32 Completed = 0;
	int32 Interrupted = 0;
	int32 Deferred = 0;
	int32 IncidentsShown = 0;
	static constexpr int32 MaxIncidents = 3; // per race, apart from the passes

private:
	void Cancel(double RaceSeconds);
	TOptional<FClip> Active;
	TOptional<FClip> Pending;
	double LiveHighWater = 0.;
	double NextAllowed = 0.;
	double QuietSince = -1.;
	double IncidentFloor = -1.;    // incidents up to here were shown, passed over or jumped across
	bool bCountedDeferral = false;
};

// Discrete recording frame for effects following the picture, not the live HUD.
inline int64 BroadcastPictureFrame(double PictureSeconds, double FrameHz, int64 Published)
{
    if (Published <= 0) return -1;
    return FMath::Clamp<int64>(FMath::FloorToInt64(PictureSeconds * FrameHz + 1e-6), 0, Published - 1);
}

bool RunBroadcastReplaySelfTest();

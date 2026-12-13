#pragma once

#include "CoreMinimal.h"
#include "RaceDirector.h"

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
	};

	void Step(double RaceSeconds, double Dt, double GreenSeconds, TArrayView<const FDirectorPass> Passes,
		bool bNormalTv, bool bImmediateLive, bool bSought);
	const TOptional<FClip>& OnAir() const { return Active; }
	bool BeginFinishReview(const FDirectorPass& Pass, double GreenSeconds);
	void StepFinishReview(double Dt, bool bKeepOnAir);
	bool NeedsLiveGate() const { return Active.IsSet() || Pending.IsSet(); }
	int32 Started = 0;
	int32 Completed = 0;
	int32 Interrupted = 0;
	int32 Deferred = 0;

private:
	void Cancel(double RaceSeconds);
	TOptional<FClip> Active;
	TOptional<FClip> Pending;
	double LiveHighWater = 0.;
	double NextAllowed = 0.;
	double QuietSince = -1.;
	bool bCountedDeferral = false;
};

// Discrete recording frame for effects following the picture, not the live HUD.
inline int64 BroadcastPictureFrame(double PictureSeconds, double FrameHz, int64 Published)
{
    if (Published <= 0) return -1;
    return FMath::Clamp<int64>(FMath::FloorToInt64(PictureSeconds * FrameHz + 1e-6), 0, Published - 1);
}

bool RunBroadcastReplaySelfTest();

#include "BroadcastReplay.h"

namespace
{
	constexpr double MaxAge = 18.;
	constexpr double WaitAfterConfirmation = 2.6;
	constexpr double LiveDwell = 1.1;
	constexpr double Cooldown = 62.;
	constexpr double BuildUp = 5.8;
	constexpr double Tail = 1.15;
}

void FBroadcastReplay::Cancel(double RaceSeconds)
{
	if (Active.IsSet())
	{
		Active.Reset();
		++Interrupted;
		NextAllowed = RaceSeconds + Cooldown;
	}
}

void FBroadcastReplay::Step(double RaceSeconds, double Dt, double GreenSeconds, TArrayView<const FDirectorPass> Passes,
	bool bNormalTv, bool bImmediateLive, bool bSought)
{
	if (bSought || !bNormalTv)
	{
		Cancel(RaceSeconds);
		Pending.Reset();
		QuietSince = -1.;
		// A rewind or a jump never starts an insert or re-announces old results.
		LiveHighWater = FMath::Max(LiveHighWater, RaceSeconds);
		return;
	}
	const bool bForward = RaceSeconds > LiveHighWater;
	if (Active.IsSet())
	{
		if (bImmediateLive) Cancel(RaceSeconds);
		else
		{
			Active->Video = FMath::Min(Active->End, Active->Video + FMath::Clamp(Dt, 0., .25));
			if (Active->Video >= Active->End)
			{
				Active.Reset();
				++Completed;
				NextAllowed = RaceSeconds + Cooldown;
			}
		}
		LiveHighWater = FMath::Max(LiveHighWater, RaceSeconds);
		return;
	}
	if (bForward && RaceSeconds >= NextAllowed)
	{
		// Worker may know the rest of the race. Only a pass confirmed between the last
		// live frame and this frame can enter the pending slot.
		for (const FDirectorPass& P : Passes)
		{
			if (P.DoneT <= LiveHighWater || P.DoneT > RaceSeconds || P.SwapT < GreenSeconds + 12.
				|| P.Car < 0 || P.Opp < 0 || P.Car == P.Opp) continue;
			const double Start = FMath::Max(GreenSeconds, P.SwapT - BuildUp);
			const double End = FMath::Min(P.DoneT, P.SwapT + Tail);
			if (End - Start < 5. || End - Start > 8.) continue;
			if (!Pending.IsSet() || P.DoneT > Pending->Pass.DoneT)
			{
				Pending = FClip{P, Start, End, Start};
				bCountedDeferral = false;
				QuietSince = -1.;
			}
		}
	}
	LiveHighWater = FMath::Max(LiveHighWater, RaceSeconds);
	if (!Pending.IsSet()) return;
	const double Age = RaceSeconds - Pending->Pass.DoneT;
	if (Age > MaxAge)
	{
		Pending.Reset(); // The official pass marker remains available with N.
		return;
	}
	if (bImmediateLive)
	{
		QuietSince = -1.;
		if (!bCountedDeferral) { ++Deferred; bCountedDeferral = true; }
		return;
	}
	if (QuietSince < 0.) QuietSince = RaceSeconds;
	if (Age >= WaitAfterConfirmation && RaceSeconds - QuietSince >= LiveDwell && bForward)
	{
		Active = Pending;
		Pending.Reset();
		++Started;
	}
}

bool FBroadcastReplay::BeginFinishReview(const FDirectorPass& Pass, double GreenSeconds)
{
	const double Start = FMath::Max(GreenSeconds, Pass.SwapT - BuildUp);
	const double End = FMath::Min(Pass.DoneT, Pass.SwapT + Tail);
	if (Active || !FMath::IsFinite(Start) || !FMath::IsFinite(End) || End-Start < 3. ||
		Pass.Car < 0 || Pass.Opp < 0 || Pass.Car == Pass.Opp) return false;
	Active = FClip{Pass, Start, End, Start};
	return true;
}

void FBroadcastReplay::StepFinishReview(double Dt, bool bKeepOnAir)
{
	if (!Active) return;
	if (!bKeepOnAir) { Active.Reset(); return; }
	Active->Video = FMath::Min(Active->End, Active->Video + FMath::Clamp(Dt, 0., .25));
	if (Active->Video >= Active->End) Active.Reset();
}

bool RunBroadcastReplaySelfTest()
{
	TArray<FDirectorPass> Passes{{18., 19.8, 1, 2}, {27., 29., 0, 3}};
	FBroadcastReplay R;
	R.Step(18.1, .1, 2., Passes, true, false, false);
	if (R.OnAir().IsSet() || R.Started) return false; // prebuffer cannot spoil the result
	R.Step(19.9, .1, 2., Passes, true, true, false);
	R.Step(22.5, .1, 2., Passes, true, true, false);
	if (R.OnAir().IsSet() || R.Deferred != 1) return false;
	R.Step(22.6, .1, 2., Passes, true, false, false);
	if (R.OnAir().IsSet()) return false; // a single empty frame is not a quiet window
	R.Step(23.8, .1, 2., Passes, true, false, false);
	if (!R.OnAir().IsSet() || R.OnAir()->Pass.Car != 1 || R.OnAir()->End - R.OnAir()->Start < 5.
		|| R.OnAir()->End - R.OnAir()->Start > 8.) return false;
	const double ClipT = R.OnAir()->Video;
	const int64 ClipFrame = BroadcastPictureFrame(ClipT, 120., 10000);
	const int64 LiveFrame = BroadcastPictureFrame(23.8, 120., 10000);
	if (ClipFrame >= LiveFrame || LiveFrame != 2856
		|| BroadcastPictureFrame(0., 120., 0) != -1
		|| BroadcastPictureFrame(-1., 120., 10000) != 0
		|| BroadcastPictureFrame(23.8, 120., 100) != 99) return false;
	R.Step(23.9, .1, 2., Passes, true, false, false);
	if (!R.OnAir().IsSet() || !FMath::IsNearlyEqual(R.OnAir()->Video, ClipT+.1)) return false;
	R.Step(24., .1, 2., Passes, true, true, false);
	if (R.OnAir().IsSet() || R.Interrupted != 1) return false;
	R.Step(35., .1, 2., Passes, true, false, true);
	R.Step(18., .1, 2., Passes, true, false, true);
	R.Step(31., .1, 2., Passes, true, false, false);
	if (R.Started != 1) return false;
	// Quiet window completes and hands back; pause or manual mode cancels rather than rewinding live time.
	FBroadcastReplay Complete;
	Complete.Step(19.9, .1, 2., Passes, true, false, false);
	Complete.Step(22.5, .1, 2., Passes, true, false, false);
	for (int32 I = 1; I < 33; ++I) Complete.Step(22.5+I*.25,.25,2.,Passes,true,false,false);
	if (Complete.Completed != 1 || Complete.Started != 1 || Complete.OnAir().IsSet()) return false;
	FBroadcastReplay Manual;
	Manual.Step(19.9,.1,2.,Passes,true,false,false);
	Manual.Step(22.5,.1,2.,Passes,true,false,false);
	Manual.Step(22.6,.1,2.,Passes,false,false,false);
	if (Manual.Interrupted != 1 || Manual.OnAir().IsSet()) return false;
	FBroadcastReplay Recap;
	if (!Recap.BeginFinishReview(Passes[0], 2.) || !Recap.OnAir() || Recap.OnAir()->Video >= Passes[0].SwapT) return false;
	for (int32 I=0; I<40; ++I) Recap.StepFinishReview(.25, true);
	if (Recap.OnAir() || !Recap.BeginFinishReview(Passes[0], 2.)) return false;
	Recap.StepFinishReview(.25, false);
	return !Recap.OnAir();
}

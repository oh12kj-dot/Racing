#include "BroadcastReplay.h"

namespace
{
	constexpr double MaxAge = 18.;
	constexpr double WaitAfterConfirmation = 2.6;
	constexpr double LiveDwell = 1.1;
	constexpr double Cooldown = 62.;
	constexpr double BuildUp = 5.8;
	constexpr double Tail = 1.15;
	constexpr double IncidentSide = 3.5; // before and after the moment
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
	bool bNormalTv, bool bImmediateLive, bool bSought, bool bSpeaking,
	TArrayView<const FReplayIncident> Incidents)
{
	if (bSought || !bNormalTv)
	{
		Cancel(RaceSeconds);
		Pending.Reset();
		QuietSince = -1.;
		// A rewind or a jump never starts an insert or re-announces old results.
		IncidentFloor = RaceSeconds;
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
			if (Pending.IsSet() && Pending->Kind != FReplayIncident::Pass) break; // an incident goes first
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
	if (bForward && RaceSeconds >= NextAllowed && IncidentsShown < MaxIncidents)
	{
		for (const FReplayIncident& E : Incidents)
		{
			// The clip must have gone out live already: nothing is shown that the viewer has not had the chance to see.
			if (E.ReadyT < 0. || E.T <= IncidentFloor || RaceSeconds < FMath::Max(E.ReadyT, E.T + IncidentSide)
				|| RaceSeconds - E.T > MaxAge || E.T - IncidentSide < GreenSeconds || E.Car < 0) continue;
			if (Pending.IsSet() && Pending->Kind != FReplayIncident::Pass && Pending->Pass.SwapT >= E.T) continue;
			Pending = FClip{{E.T, E.T, E.Car, E.Car2}, E.T - IncidentSide, E.T + IncidentSide, E.T - IncidentSide, E.Kind,E.IncidentId};
			bCountedDeferral = false;
			QuietSince = -1.;
		}
	}
	LiveHighWater = FMath::Max(LiveHighWater, RaceSeconds);
	if (!Pending.IsSet()) return;
	const double Age = RaceSeconds - Pending->Pass.DoneT;
	if (Age > MaxAge)
	{
		if (Pending->Kind != FReplayIncident::Pass) IncidentFloor = Pending->Pass.SwapT;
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
	// A commentary line is never cut by an insert: it waits for the end of the line, or grows too old.
	if (!bSpeaking && Age >= WaitAfterConfirmation && RaceSeconds - QuietSince >= LiveDwell && bForward)
	{
		Active = Pending;
		Pending.Reset();
		if (Active->Kind != FReplayIncident::Pass) { ++IncidentsShown; IncidentFloor = Active->Pass.SwapT; }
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
	FBroadcastReplay Talk;
	Talk.Step(19.9, .1, 2., Passes, true, false, false, true);
	Talk.Step(22.5, .1, 2., Passes, true, false, false, true);
	Talk.Step(24., .1, 2., Passes, true, false, false, true);
	if (Talk.OnAir().IsSet()) return false; // the line is still being said
	Talk.Step(24.1, .1, 2., Passes, true, false, false, false);
	if (!Talk.OnAir().IsSet()) return false;
	Talk.Step(24.2, .1, 2., Passes, true, false, false, true);
	if (!Talk.OnAir().IsSet()) return false; // the replay's own line does not end it
	// Incidents: shown once the footage has gone out live, before a waiting pass, never twice, three a race.
	{
		const auto Quiet = [](FBroadcastReplay& X, double From, double To, TArrayView<const FDirectorPass> P, TArrayView<const FReplayIncident> E)
		{
			for (double T = From; T < To; T += .1) X.Step(T, .1, 2., P, true, false, false, false, E);
		};
		TArray<FReplayIncident> E{{18.5, 18.5, 5, INDEX_NONE, FReplayIncident::Spin}};
		FBroadcastReplay A;
		Quiet(A, 17., 21.9, Passes, E);
		if (A.OnAir().IsSet()) return false; // the last of its 3.5 s has not been live yet
		Quiet(A, 21.9, 24., Passes, E);
		if (!A.OnAir() || A.OnAir()->Kind != FReplayIncident::Spin || A.OnAir()->Pass.Car != 5
			|| !FMath::IsNearlyEqual(A.OnAir()->End - A.OnAir()->Start, 7.)) return false;
		A.Step(24.1, .1, 2., Passes, true, true, false, false, E);
		Quiet(A, 24.2, 36., {}, E);
		if (A.OnAir() || A.IncidentsShown != 1) return false; // dropped for live news and not shown again
		TArray<FReplayIncident> No{{18.5, -1., 5, 6, FReplayIncident::Contact}};
		FBroadcastReplay B;
		Quiet(B, 17., 35., {}, No);
		if (B.Started) return false; // a contact that did not qualify
		TArray<FReplayIncident> Many;
		for (int32 N = 0; N < 5; ++N) Many.Add({100. + 100. * N, 100. + 100. * N, N, INDEX_NONE, FReplayIncident::Off});
		FBroadcastReplay C;
		Quiet(C, 90., 600., {}, Many);
		if (C.IncidentsShown != FBroadcastReplay::MaxIncidents || C.Completed != FBroadcastReplay::MaxIncidents) return false;
		FBroadcastReplay S;
		Quiet(S, 17., 19., {}, E);
		S.Step(21., .1, 2., {}, true, false, true, false, E);
		Quiet(S, 21.1, 35., {}, E);
		if (S.Started) return false; // jumped across
	}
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

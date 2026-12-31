#include "RaceDirectorV1.h"

#include "sim_ffi.h"

namespace
{
	// Position weight of a story at running position P (1 = leader), contract §1.
	double PosWeight(int32 P)
	{
		return P <= 2 ? 1.0 : P == 3 ? 0.9 : P <= 6 ? 0.75 : P <= 10 ? 0.6 : 0.5;
	}

	bool Within(double T, double A, double B) { return T >= A && T <= B; }
	bool Racing(const FDirectorTraffic& C) { return C.bRunning && C.Pit == SIM_PIT_RACING; }
	bool PitCycle(uint8 P) { return P >= SIM_PIT_BOXING && P <= SIM_PIT_RELEASED; }
	bool BattleFocus(EBroadcastFocus F)
	{
		return F == EBroadcastFocus::Closing || F == EBroadcastFocus::SideBySide || F == EBroadcastFocus::Settling;
	}
	bool SamePair(int32 A, int32 B, int32 C, int32 D)
	{
		return B != INDEX_NONE && ((A == C && B == D) || (A == D && B == C));
	}
}

TArray<FRaceDirectorV1::FCandidate> FRaceDirectorV1::BuildCandidates(const FDirectorInput& In) const
{
	const double T = In.T;
	const bool bLive = bPhysicalBroadcast && !In.Traffic.IsEmpty();
	TArray<FCandidate> Out;
	if (bLive && In.bPreGreen && !In.Order.IsEmpty())
	{
		FCandidate C;
		C.Kind = EStory::Grid;
		C.Story = TEXT("grid");
		C.Car = In.Order[FMath::Min(6, In.Order.Num() - 1)];
		C.Car2 = In.Order[0];
		C.bWide = true;
		C.Base = 95.;
		C.Reason = TEXT("grid before green flag");
		Out.Add(MoveTemp(C));
		return Out;
	}
	if (In.Request.Car != INDEX_NONE)
	{
		FCandidate C;
		C.Kind = EStory::Call;
		C.Story = FString::Printf(TEXT("call:%d"), In.Request.Id);
		C.Car = In.Request.Car;
		C.Car2 = In.Request.Car2;
		C.ObjectId = In.Request.ObjectId; // E1: spectator/object calls
		C.Base = In.Request.Score;
		C.bUrgent = In.Request.bUrgent;
		C.bNoFatigue = true;
		C.Reason = FString::Printf(TEXT("commentary car=%d%s%s"), C.Car,
			C.Car2 != INDEX_NONE ? TEXT(" car2=") : TEXT(""),
			C.Car2 != INDEX_NONE ? *FString::FromInt(C.Car2) : TEXT(""));
		if (C.ObjectId != INDEX_NONE)
		{
			C.Reason = FString::Printf(TEXT("commentary object=%d"), C.ObjectId);
		}
		Out.Add(MoveTemp(C));
	}
	if (In.FinishCar != INDEX_NONE)
	{
		FCandidate C;
		C.Kind = EStory::Finish;
		C.Story = TEXT("finish");
		C.Car = In.FinishCar;
		C.Car2 = In.FinishCar2;
		C.Base = 90.0;
		C.bUrgent = true;
		C.bNoFatigue = true;
		C.Reason = TEXT("chequered flag");
		Out.Add(MoveTemp(C));
	}
	auto Running = [&In](int32 Pos) { return In.RunningByPos.IsValidIndex(Pos) && In.RunningByPos[Pos]; };

	// Passes: the swap window (-4 s .. +2 s around the swap), its preview (-6 .. -4 s), the done
	// window (pass_completed +- 2 s) and the settle time between them.
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
		if (bLive && T < P.SwapT) { continue; } // do not preview a future result
		const uint8 Bits = Served.IsValidIndex(I) ? Served[I] : 0;
		const bool bSwap = Within(T, P.SwapT - 4.0, P.SwapT + 2.0);
		const bool bDone = Within(T, P.DoneT - 2.0, P.DoneT + 2.0);
		FCandidate C;
		C.Kind = EStory::Pass;
		C.Story = FString::Printf(TEXT("pass:%d"), I);
		C.Car = P.Car;
		C.Car2 = P.Opp;
		C.bNoFatigue = bSwap || bDone;
		C.bSwapWindow = bSwap;
		if (bLive && FMath::Abs(T - P.SwapT) <= 4.0) C.Focus = EBroadcastFocus::Settling;
		if (bSwap && !(Bits & 1)) { C.Base = 70.0; C.bUrgent = true; }
		else if (bDone && !(Bits & 2)) { C.Base = 65.0; C.bUrgent = true; }
		else if (Within(T, P.SwapT - 6.0, P.SwapT - 4.0)) { C.Base = 30.0 + 40.0 * (T - (P.SwapT - 6.0)) / 2.0; }
		else if (Within(T, P.SwapT - 6.0, P.DoneT + 2.0)) { C.Base = 30.0; }
		else { continue; }
		C.Reason = FString::Printf(TEXT("pass car=%d opp=%d"), P.Car, P.Opp);
		Out.Add(C);
	}

	// Battles: neighbours under 2.0 s, the following car is the subject.
	TSet<int32> BattleFronts;
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		double G = In.IntervalByPos.IsValidIndex(Pos) ? In.IntervalByPos[Pos] : NAN;
		if (bLive && !FMath::IsFinite(G))
		{
			const auto& A = In.Traffic[In.Order[Pos]];
			const auto& B = In.Traffic[In.Order[Pos - 1]];
			// Timing loops can still be empty near race start; this exists only for
			// shot scoring, never as a displayed or announced official gap.
			if (Racing(A) && Racing(B) && A.SpeedMps > 9. && B.SpeedMps > 9.)
				G = FMath::Abs(A.ProgressM - B.ProgressM) / FMath::Max(A.SpeedMps, B.SpeedMps);
		}
		if (!FMath::IsFinite(G) || G >= 2.0 || !Running(Pos) || !Running(Pos - 1))
		{
			continue;
		}
		const double Ago = In.IntervalAgoByPos.IsValidIndex(Pos) ? In.IntervalAgoByPos[Pos] : NAN;
		const double R = FMath::IsFinite(Ago) ? (Ago - G) / 5.0 : 0.0;
		double Base = PosWeight(Pos + 1)
			* (40.0 * FMath::Clamp((1.5 - G) / 1.2, 0.0, 1.0) + 25.0 * FMath::Clamp(R / 0.10, 0.0, 1.0));
		EBroadcastFocus Focus = EBroadcastFocus::None;
		if (bLive)
		{
			const auto& A = In.Traffic[In.Order[Pos]];
			const auto& B = In.Traffic[In.Order[Pos - 1]];
			if (!Racing(A) || !Racing(B)) continue;
			const double Ds = FMath::Abs(A.ProgressM - B.ProgressM);
			const double Dy = FMath::Abs(A.LateralM - B.LateralM);
			const double Closing = A.SpeedMps - B.SpeedMps;
			if (T > In.GreenT + 1.5 && A.SpeedMps > 9. && B.SpeedMps > 9. &&
				FMath::Abs(A.LateralM) < 10. && FMath::Abs(B.LateralM) < 10.)
			{
				if (Ds < 5.0 && Dy > 1.55 && Dy < 7.0)
				{
					Focus = EBroadcastFocus::SideBySide;
					Base = 74. + 8. * PosWeight(Pos + 1) - Ds;
				}
				else if (Ds > 5.0 && Ds < 34.0 && G < 1.15 && (Closing > 1.8 || (R > .036 && Ds < 25.)))
				{
					Focus = EBroadcastFocus::Closing;
					Base = FMath::Max(Base, 53. + 10. * PosWeight(Pos + 1) - .20 * Ds + FMath::Min(5., Closing));
				}
			}
		}
		if (Base <= 0.0) continue;
		FCandidate C;
		C.Kind = EStory::Battle;
		C.Focus = Focus;
		C.bUrgent = Focus == EBroadcastFocus::SideBySide;
		C.bNoFatigue = Focus != EBroadcastFocus::None;
		C.Car = In.Order[Pos];
		C.Car2 = In.Order[Pos - 1];
		C.Story = bLive ? FString::Printf(TEXT("battle:%d-%d"), FMath::Min(C.Car, C.Car2), FMath::Max(C.Car, C.Car2))
			: FString::Printf(TEXT("battle:%d-%d"), C.Car2, C.Car);
		C.Base = Base;
		C.Gap = G;
		C.Reason = FString::Printf(TEXT("battle p%d gap=%.2f close=%.3f phase=%d"), Pos + 1, G, R, int32(Focus));
		BattleFronts.Add(C.Car2);
		Out.Add(C);
	}

	// Packs: 3 or more cars each under 1.0 s to the car ahead; the middle car is the subject.
	for (int32 A = 0; A < In.Order.Num();)
	{
		int32 B = A;
		while (B + 1 < In.Order.Num() && Running(B + 1) && In.IntervalByPos.IsValidIndex(B + 1)
			&& FMath::IsFinite(In.IntervalByPos[B + 1]) && In.IntervalByPos[B + 1] < 1.0)
		{
			++B;
		}
		const int32 K = B - A + 1;
		if (K >= 3)
		{
			FCandidate C;
			C.Kind = EStory::Pack;
			C.Car = In.Order[(A + B) / 2];
			C.Car2 = In.Order[A];
			C.Story = FString::Printf(TEXT("pack:%d"), C.Car2);
			C.Base = T < In.GreenT + 25.0 ? 45.0 : PosWeight(A + 1) * (20.0 + 8.0 * FMath::Min(K - 2, 3));
			C.bWide = true;
			C.Reason = FString::Printf(TEXT("pack p%d k=%d"), A + 1, K);
			Out.Add(C);
		}
		A = B + 1;
	}

	// Incidents.
	for (int32 I = 0; I < In.Incidents.Num(); ++I)
	{
		const FDirectorIncident& E = In.Incidents[I];
		const double Hold = E.Kind == 3 ? 8.0 : 6.0;
		double Base = -1.0;
		if (Within(T, E.StartT - 2.0, E.StartT - 1e-9)) { Base = 40.0; }
		else if (Within(T, E.StartT, E.StartT + Hold)) { Base = 60.0; }
		else if (E.Kind != 3 && Within(T, E.StartT + Hold, E.StartT + 12.0)) { Base = 60.0 * (1.0 - (T - E.StartT - Hold) / 6.0); }
		if (Base <= 0.0)
		{
			continue;
		}
		if (E.bMinor)
		{
			Base = Base >= 60.0 ? 30.0 : Base * 0.5;
		}
		FCandidate C;
		C.Kind = EStory::Incident;
		C.Story = FString::Printf(TEXT("incident:%d"), I);
		C.Car = E.Car;
		C.Base = Base;
		C.bUrgent = Base >= 60.0;
		C.bNoFatigue = !E.bMinor && Within(T, E.StartT - 2.0, E.StartT + Hold);
		C.bWide = true;
		static const TCHAR* Kinds[] = {TEXT("off"), TEXT("spin"), TEXT("slow"), TEXT("retired")};
		C.Reason = FString::Printf(TEXT("incident %s car=%d"), Kinds[FMath::Min<int32>(E.Kind, 3)], E.Car);
		Out.Add(C);
	}

	// The leader, unless it is already the front car of a battle.
	if (In.Order.Num() > 0 && !BattleFronts.Contains(In.Order[0]))
	{
		FCandidate C;
		C.Kind = EStory::Leader;
		C.Story = TEXT("leader");
		C.Car = In.Order[0];
		// Back to the leader about every 50 s: tau = time since it was last on air (main or Car2).
		// On air the score is held at the value it had when the story started, until it has run
		// 10 s; then tau restarts from 0 (docs/director-v1.md, run 2 fix).
		const double* Seen = ShownT.Find(C.Car);
		const bool bLeaderOnAir = bHasShot && Current.Story == TEXT("leader");
		const double Tau = bLeaderOnAir ? (T - StoryStartT >= LeaderHoldS ? 0.0 : LeaderLockTau)
			: T - FMath::Max(Seen ? *Seen : 0.0, SeekT);
		C.Base = 15.0 + FMath::Min(30.0, 0.75 * FMath::Max(0.0, Tau - 20.0));
		C.Reason = FString::Printf(TEXT("leader tau=%.0f"), Tau);
		Out.Add(C);
	}

	// A recorded in/out sequence, not a stop inferred from a slow main-track car.
	if (bLive)
	{
        const bool bUrgentLive=Out.ContainsByPredicate([](const FCandidate& C)
        {
            return C.bUrgent || C.Focus==EBroadcastFocus::SideBySide;
        });
		for (int32 Pos = 0; Pos < In.Order.Num(); ++Pos)
		{
			const int32 Id = In.Order[Pos];
			const auto& A = In.Traffic[Id];
			const bool bRejoined = Racing(A) && PitCycle(A.PitAgo);
			// BOXING is the call from the team, before the physical pit lane. RELEASED is
			// leaving the box, not yet a merge back on track.
			if (!A.bRunning || !(A.Pit == SIM_PIT_IN_LANE || A.Pit == SIM_PIT_STATIONARY ||
				A.Pit == SIM_PIT_RELEASED || bRejoined)) continue;
			int32 Rival = PitRivals.IsValidIndex(Id) ? PitRivals[Id] : INDEX_NONE;
			if (!In.Traffic.IsValidIndex(Rival) || !Racing(In.Traffic[Rival])) Rival = INDEX_NONE;
			if (bRejoined && Rival == INDEX_NONE) Rival = FindRecordedRival(In, Id, 75.);

			FCandidate C;
			C.Kind = EStory::Pit;
			C.PitSubject = Id;
			C.PitRival = Rival;
			C.Car = Id;
			C.Story = FString::Printf(TEXT("pit:%d"), Id);
			const bool bOnPitStory = bHasShot && !In.bJumped && Current.Story == C.Story;
			const double Age = bOnPitStory ? T - StoryStartT : 0.;
			C.bPitService = !bRejoined && A.Pit != SIM_PIT_RELEASED && A.bPitCrewReady;
			// A rival cut is useful while the car is in transit, not while its crew is working.
			const bool bTrackCut = !C.bPitService && !bRejoined && A.Pit != SIM_PIT_RELEASED && Rival != INDEX_NONE &&
				Age >= 4.0 && Age < 12.0;
			if (bRejoined)
			{
				C.Focus = EBroadcastFocus::PitRejoin;
				C.Car2 = bRejoined && In.Traffic.IsValidIndex(Rival) &&
					FMath::Abs(A.ProgressM - In.Traffic[Rival].ProgressM) < 48. ? Rival : INDEX_NONE;
			}
			else if (A.Pit == SIM_PIT_RELEASED) C.Focus = EBroadcastFocus::PitExit;
			else if (bTrackCut) { C.Focus = EBroadcastFocus::PitRival; C.Car = Rival; }
			else C.Focus = A.Pit == SIM_PIT_STATIONARY ? EBroadcastFocus::PitBox : EBroadcastFocus::PitEntry;
			C.Base = (bOnPitStory ? 48. : 42.) + 13. * PosWeight(Pos + 1);
			if (C.Focus == EBroadcastFocus::PitRejoin) C.Base += bOnPitStory ? 23. : 16.;
			if (Id == PitLastRivalCar && !bRejoined && !bOnPitStory) C.Base -= 10.;
            if(!bUrgentLive && In.ComparePitStage>0 && In.ComparePitStage<3 && Id==In.ComparePitA)
                C.Base+=22.;
			C.Reason = FString::Printf(TEXT("pit car=%d rival=%d phase=%d"), Id, Rival, int32(C.Focus));
			Out.Add(MoveTemp(C));
		}
        if(!bUrgentLive && In.ComparePitStage==3 && In.Traffic.IsValidIndex(In.ComparePitA) &&
            In.Traffic.IsValidIndex(In.ComparePitB) && Racing(In.Traffic[In.ComparePitA]) && Racing(In.Traffic[In.ComparePitB]))
        {
            const int32 Ahead=In.bComparePitALeads ? In.ComparePitA : In.ComparePitB;
            const int32 Behind=In.bComparePitALeads ? In.ComparePitB : In.ComparePitA;
            FCandidate Compare;
            Compare.Kind=EStory::Pit;
            Compare.Focus=EBroadcastFocus::PitReview;
            Compare.PitSubject=In.ComparePitA;
            Compare.PitRival=In.ComparePitB;
            Compare.Car=Ahead;
            const double Gap=FMath::Abs(In.Traffic[Ahead].ProgressM-In.Traffic[Behind].ProgressM);
            if(Gap<48.) Compare.Car2=Behind;
            Compare.Base=72.;
            Compare.Story=FString::Printf(TEXT("pit-review:%d-%d"),In.ComparePitA,In.ComparePitB);
            Compare.Reason=TEXT("pit comparison after both cars pass the same timing line");
            Out.Add(MoveTemp(Compare));
        }
		return Out;
	}
	// Legacy pit selection for deterministic A/B.
	for (int32 Pos = 0; Pos < In.Order.Num(); ++Pos)
	{
		const uint8 Ph = In.PitPhaseByPos.IsValidIndex(Pos) ? In.PitPhaseByPos[Pos] : 0;
		if (Running(Pos) && (Ph == SIM_PIT_BOXING || Ph == SIM_PIT_IN_LANE || Ph == SIM_PIT_STATIONARY))
		{
			FCandidate C;
			C.Kind = EStory::Pit;
			C.Car = In.Order[Pos];
			C.Story = FString::Printf(TEXT("pit:%d"), C.Car);
			C.Base = 20.0;
			C.Reason = FString::Printf(TEXT("pit car=%d"), C.Car);
			Out.Add(C);
		}
	}
	return Out;
}

double FRaceDirectorV1::Scored(const FCandidate& C, double T, bool bOnAir) const
{
	double S = C.Base;
	if (bOnAir)
	{
		const double TOn = T - StoryStartT;
		if (!C.bNoFatigue && TOn > 8.0)
		{
			S *= FMath::Max(0.55, 1.0 - 0.03 * (TOn - 8.0));
		}
		return S;
	}
	const double* Aired = CarAirT.Find(C.Car);
	if (!Aired || T - *Aired > 90.0)
	{
		S += 6.0; // a car not seen for a while
	}
	const double* Ended = StoryEndT.Find(C.Story);
	if (Ended && T - *Ended < 20.0 && C.Base < 60.0)
	{
		S -= 10.0; // a story just shown
	}
	return S;
}

bool FRaceDirectorV1::Allowed(const FCandidate& C, double T) const
{
	if (C.bUrgent)
	{
		return true;
	}
	const double* Ended = StoryEndT.Find(C.Story);
	if (Ended && T - *Ended < PingPongS)
	{
		return false;
	}
	const double* CarEnded = CarEndT.Find(C.Car);
	return !(CarEnded && T - *CarEnded < PingPongS);
}

ECamKind FRaceDirectorV1::KindFor(const FCandidate& C, bool bSameStory, double T) const
{
	const int32 N = bSameStory ? ShotInStory + 1 : 0;
	const bool bPrevOnboard = bHasShot && Current.Kind == ECamKind::Onboard;
	const bool bOnboardOk = !C.bSwapWindow && !bPrevOnboard && T - LastOnboardEndT >= OnboardRestS
		&& (TotalTime <= 0.0 || OnboardTime / TotalTime < OnboardShare);
	ECamKind K = ECamKind::Trackside;
	switch (C.Kind)
	{
	case EStory::Pass:
		if (BattleFocus(C.Focus)) return ECamKind::Trackside;
		K = C.bSwapWindow || N == 0 ? ECamKind::Trackside
			: (Current.Kind == ECamKind::Trackside ? ECamKind::Chase : ECamKind::Trackside);
		break;
	case EStory::Battle:
	{
		if (BattleFocus(C.Focus)) return ECamKind::Trackside;
		static const ECamKind Cycle[] = {ECamKind::Trackside, ECamKind::Chase, ECamKind::Onboard, ECamKind::Trackside};
		K = Cycle[N % 4];
		if (K == ECamKind::Onboard && !(bOnboardOk && FMath::IsFinite(C.Gap) && C.Gap < 0.8))
		{
			K = Current.Kind == ECamKind::Trackside ? ECamKind::Chase : ECamKind::Trackside;
		}
		break;
	}
	case EStory::Pack:
		K = N % 2 == 0 ? ECamKind::Trackside : ECamKind::Chase;
		break;
	case EStory::Incident:
		K = N == 0 ? ECamKind::Trackside : ECamKind::Chase;
		break;
	case EStory::Leader:
		K = N % 3 == 0 ? ECamKind::Trackside : N % 3 == 1 ? ECamKind::Chase : (bOnboardOk ? ECamKind::Onboard : ECamKind::Trackside);
		break;
	case EStory::Grid:
		return ECamKind::Trackside;
	case EStory::Finish:
		return ECamKind::Trackside;
	case EStory::Call:
		if (C.Car2 != INDEX_NONE) return ECamKind::Trackside;
		K = N % 2 == 0 ? ECamKind::Trackside : ECamKind::Chase;
		break;
	case EStory::Pit:
		if (C.Focus != EBroadcastFocus::None) return ECamKind::Trackside;
		K = ECamKind::Chase;
		break;
	}
	if (bSameStory && K == Current.Kind && K != ECamKind::Trackside)
	{
		K = ECamKind::Trackside; // an angle change must change the angle
	}
	if (!bSameStory && bPrevOnboard)
	{
		K = ECamKind::Trackside; // never onboard to onboard across stories
	}
	return K;
}

void FRaceDirectorV1::Cut(const FDirectorInput& In, const FCandidate& C, double Score, bool bCounted, bool bUrgent, bool bSameStory)
{
	const double T = In.T;
	ECamKind Kind = KindFor(C, bSameStory, T);
	const bool bLocked = LockedA != INDEX_NONE || LockedB != INDEX_NONE || LockedObject != INDEX_NONE;
	if (!bLocked && C.Kind != EStory::Call && C.Kind != EStory::Finish && !bSameStory && !bUrgent && !C.bSwapWindow && T >= HeliAfterS && T - LastAutoHeliT >= HeliMinGapS)
	{
		// Aerial establishing shot for the new story (see HeliAfterS/HeliMinGapS).
		Kind = ECamKind::Heli;
		LastAutoHeliT = T;
	}
	// Two locked cars, or a locked car that is only the second one, need the trackside pair framing.
	// E1: Also handle locked objects (spectators, pit crew, etc.)
	if ((LockedA != INDEX_NONE && LockedB != INDEX_NONE) || (LockedA != INDEX_NONE && LockedA != C.Car && LockedA != C.ObjectId)
		|| (LockedB != INDEX_NONE && LockedB != C.Car && LockedB != C.ObjectId)
		|| (LockedObject != INDEX_NONE && LockedObject != C.Car && LockedObject != C.Car2 && LockedObject != C.ObjectId))
	{
		Kind = ECamKind::Trackside;
	}
	if (bHasShot && Current.Kind == ECamKind::Onboard)
	{
		LastOnboardEndT = T;
	}
	if (!bSameStory && C.Kind == EStory::Leader)
	{
		const double* Seen = ShownT.Find(C.Car);
		LeaderLockTau = T - FMath::Max(Seen ? *Seen : 0.0, SeekT);
	}
	if (!bSameStory)
	{
		if (bHasShot)
		{
			StoryEndT.Add(Current.Story, T);
			CarEndT.Add(Current.Car, T);
		}
		StoryStartT = T;
		ShotInStory = 0;
		CurrentKind = C.Kind;
	}
	else
	{
		++ShotInStory;
	}
	Prev = Current;
	bLastCounted = bCounted && bHasShot;
	Current.Kind = Kind;
	Current.Car = C.Car;
	Current.Car2 = Kind == ECamKind::Trackside ? C.Car2 : INDEX_NONE;
	Current.bWide = Kind == ECamKind::Trackside && C.bWide;
	Current.Story = C.Story;
	Current.Score = Score;
	Current.bUrgent = bUrgent;
	Current.bSwapWindow = C.bSwapWindow;
	Current.Reason = C.Reason;
	Current.StartT = T;
	BattleLastActiveT = BattleFocus(C.Focus) ? T : -1e9;
	Current.Priority = C.Kind == EStory::Pass ? (C.bUrgent ? 4 : 3) : C.Kind == EStory::Leader ? 1 : 2;
	UpdateFocus(C);
	Current.BroadcastRig = EBroadcastRig::Traditional;
	if (bPhysicalBroadcast && !In.Traffic.IsEmpty() && Kind == ECamKind::Trackside)
	{
		if (C.Kind == EStory::Grid) Current.BroadcastRig = EBroadcastRig::Grid;
		else if (C.Kind == EStory::Pit && C.Focus != EBroadcastFocus::PitRival && C.Focus != EBroadcastFocus::PitReview)
			Current.BroadcastRig = C.bPitService ? EBroadcastRig::PitService : EBroadcastRig::PitObservation;
		else if (C.Kind == EStory::Pack || C.Kind == EStory::Incident)
			Current.BroadcastRig = EBroadcastRig::LowFixed;
		else Current.BroadcastRig = EBroadcastRig::LongLens;
	}
	Current.Cam = Kind == ECamKind::Trackside && In.CarS.IsValidIndex(C.Car) ? Rigs.PickRig(In.CarS[C.Car]) : INDEX_NONE;
	Current.SightLiftCm = 0.0;
	Current.bInboardEye = false;
	if (Kind == ECamKind::Trackside && Rigs.HasRigSight() && In.CarS.IsValidIndex(C.Car) &&
		(Current.BroadcastRig == EBroadcastRig::LongLens || Current.BroadcastRig == EBroadcastRig::LowFixed))
	{
		// Pick the rig that sees the car(s) over this shot's path. A low rig that would need a tall lift is
		// not a low shot any more, so take the long-lens rig if that is clearer; a rig that no lift can
		// clear is dropped for the arc-length rig with the per-frame lift of the traditional shot.
		const double CarS = In.CarS[C.Car];
		auto Choice = Rigs.PickRigSighted(CarS, C.Car, Current.Car2, Current.BroadcastRig, T);
		if (Current.BroadcastRig == EBroadcastRig::LowFixed && Choice.LiftCm > LowLiftTolCm)
		{
			const auto High = Rigs.PickRigSighted(CarS, C.Car, Current.Car2, EBroadcastRig::LongLens, T);
			if (High.LiftCm < Choice.LiftCm)
			{
				Current.BroadcastRig = EBroadcastRig::LongLens;
				Choice = High;
			}
		}
		if (Choice.LiftCm > RigLiftCapCm)
		{
			Current.BroadcastRig = EBroadcastRig::Traditional;
			Choice.Rig = Rigs.PickRig(CarS);
			Choice.LiftCm = 0.0;
			Current.bInboardEye = true;
		}
		Current.Cam = Choice.Rig;
		Current.SightLiftCm = Choice.LiftCm;
	}
	bHasShot = true;
}

void FRaceDirectorV1::MarkServed(const FDirectorInput& In)
{
	Served.SetNumZeroed(In.Passes.Num());
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
		const bool bOn = Current.Car == P.Car || Current.Car == P.Opp || Current.Car2 == P.Car || Current.Car2 == P.Opp;
		if (!bOn) { continue; }
		if (Within(In.T, P.SwapT - 4.0, P.SwapT + 2.0)) { Served[I] |= 1; }
		if (Within(In.T, P.DoneT - 2.0, P.DoneT + 2.0)) { Served[I] |= 2; }
	}
}

int32 FRaceDirectorV1::FindRecordedRival(const FDirectorInput& In, int32 Car, double MaxDistance) const
{
	if (!In.Traffic.IsValidIndex(Car)) return INDEX_NONE;
	const auto& A = In.Traffic[Car];
	int32 BestId = INDEX_NONE;
	double BestCost = MaxDistance;
	for (int32 Other = 0; Other < In.Traffic.Num(); ++Other)
	{
		const auto& B = In.Traffic[Other];
		if (Other == Car || !Racing(B) || A.Position < 1 || B.Position < 1 ||
			FMath::Abs(A.Position - B.Position) > 2) continue;
		const double Cost = FMath::Abs(A.ProgressM - B.ProgressM) + 3. * FMath::Abs(A.Position - B.Position);
		if (Cost < BestCost) { BestCost = Cost; BestId = Other; }
	}
	return BestId;
}

void FRaceDirectorV1::TrackPitRivals(const FDirectorInput& In)
{
	const int32 N = In.Traffic.Num();
	if (PitRivals.Num() != N) PitRivals.Init(INDEX_NONE, N);
	if (PitPrevious.Num() != N) PitPrevious.Init(SIM_PIT_RACING, N);
	for (int32 Car = 0; Car < N; ++Car)
	{
		const auto& C = In.Traffic[Car];
		if (PitCycle(C.Pit) && !PitCycle(PitPrevious[Car]))
		{
			// Only bind a qualifying nearby racing car at the actual entry, not a car
			// that happens to drive by the pit straight during the service.
			const bool bEntryKnown = C.Pit == SIM_PIT_BOXING ||
				(C.Pit == SIM_PIT_IN_LANE && !PitCycle(C.PitAgo));
			PitRivals[Car] = bEntryKnown ? FindRecordedRival(In, Car, 135.) : INDEX_NONE;
		}
		else if (!PitCycle(C.Pit) && !PitCycle(C.PitAgo)) PitRivals[Car] = INDEX_NONE;
		PitPrevious[Car] = C.Pit;
	}
}

void FRaceDirectorV1::UpdateFocus(const FCandidate& C)
{
	Current.BroadcastFocus = C.Focus;
	Current.FocusCar = C.Focus == EBroadcastFocus::None ? INDEX_NONE :
		C.PitSubject != INDEX_NONE ? C.PitSubject : C.Car;
	Current.FocusRival = C.Focus == EBroadcastFocus::None ? INDEX_NONE :
		C.PitSubject != INDEX_NONE ? C.PitRival : C.Car2;
}

void FRaceDirectorV1::ResetMemory()
{
	StoryEndT.Reset();
	CarEndT.Reset();
	CarAirT.Reset();
	Served.Reset();
	LastOnboardEndT = -1e9;
	OnboardTime = TotalTime = 0.0;
	LeaderLockTau = 0.0;
	LastAutoHeliT = -HeliMinGapS;
	ShownT.Reset();
}

void FRaceDirectorV1::SetManual(int32 Car, ECamKind Kind, double T)
{
	bManual = true;
	Prev = Current;
	bLastCounted = false;
	if (Car != INDEX_NONE)
	{
		Current.Car = Car;
	}
	Current.Kind = Kind;
	Current.Car2 = INDEX_NONE;
	Current.bWide = false;
	Current.Priority = 5;
	Current.BroadcastFocus = EBroadcastFocus::None;
	Current.BroadcastRig = EBroadcastRig::Traditional;
	Current.FocusCar = Current.FocusRival = INDEX_NONE;
	Current.Story = TEXT("manual");
	Current.Reason = TEXT("manual");
	Current.StartT = T;
	Current.SightLiftCm = 0.0;
	Current.bInboardEye = false;
	Current.Cam = INDEX_NONE;
}

void FRaceDirectorV1::ClearManual(double T)
{
	bManual = false;
	bHasShot = false;
}

bool FRaceDirectorV1::Update(const FDirectorInput& In)
{
	if (In.bJumped)
	{
		Served.Reset(); // windows are about the clock, which moved (UpdateWith resets the rest)
		PitRivals.Reset();
		PitPrevious.Reset();
		PitLastRivalCar = INDEX_NONE;
		BattleLastActiveT = -1e9;
	}
	if (bPhysicalBroadcast && !In.Traffic.IsEmpty()) TrackPitRivals(In);
	return UpdateWith(In, BuildCandidates(In));
}

bool FRaceDirectorV1::UpdateWith(const FDirectorInput& In, const TArray<FCandidate>& Cands)
{
	const double T = In.T;
	if (In.bJumped)
	{
		ResetMemory();
	}
	if (bHasShot && !In.bJumped)
	{
		const double Dt = FMath::Clamp(T - LastT, 0.0, 1.0);
		TotalTime += Dt;
		OnboardTime += Current.Kind == ECamKind::Onboard ? Dt : 0.0;
	}
	LastT = T;
	if (In.bJumped)
	{
		SeekT = T;
	}

	if (bManual)
	{
		if (Current.Kind == ECamKind::Trackside && In.CarS.IsValidIndex(Current.Car)
			&& (Current.Cam == INDEX_NONE || Rigs.RigLost(Current.Cam, In.CarS[Current.Car])))
		{
			Current.Cam = Rigs.PickRig(In.CarS[Current.Car]);
		}
		return false;
	}

	const bool bFresh = !bHasShot || In.bJumped;
	// Only cars the shot already holds are locked: the lock keeps, it never forces a cut.
	const bool bLockOn = !bFresh && In.Lock.Car != INDEX_NONE && T < In.Lock.UntilT;
	const auto Holds = [this](int32 Car) { return Car != INDEX_NONE && (Current.Car == Car || Current.Car2 == Car); };
	LockedA = bLockOn && Holds(In.Lock.Car) ? In.Lock.Car : INDEX_NONE;
	LockedB = bLockOn && Holds(In.Lock.Car2) ? In.Lock.Car2 : INDEX_NONE;
	const bool bLocked = LockedA != INDEX_NONE || LockedB != INDEX_NONE;

    if(TryOfficialFinalCut(In,Cands,bLocked))return true;

	const FCandidate* OnAir = nullptr;
	for (const FCandidate& C : Cands)
	{
		if (bHasShot && C.Story == Current.Story) { OnAir = &C; break; }
	}
	const double OnAirScore = OnAir ? Scored(*OnAir, T, true) : 0.0;
	const FCandidate* Best = nullptr;
	double BestScore = -1e9;
	for (const FCandidate& C : Cands)
	{
		if (!bFresh && (C.Story == Current.Story || !Allowed(C, T) || !Keeps(C.Car, C.Car2))) { continue; }
		const double S = Scored(C, T, false);
		if (S > BestScore) { BestScore = S; Best = &C; }
	}

	bool bCut = false;
	if (bFresh) return StartFresh(In,Best,BestScore);
	CarAirT.Add(Current.Car, T);
	if (Current.Story != TEXT("leader") || T - StoryStartT >= LeaderHoldS) { ShownT.Add(Current.Car, T); }
	if (Current.Car2 != INDEX_NONE) { ShownT.Add(Current.Car2, T); }
	const double Age = T - Current.StartT;
	bool bHoldPair = false;
	bool bPitTransition = false;
	if (bPhysicalBroadcast && !In.Traffic.IsEmpty() && Current.Kind == ECamKind::Trackside)
	{
		if (BattleFocus(Current.BroadcastFocus))
		{
			const bool bValidPair = In.Traffic.IsValidIndex(Current.Car) && In.Traffic.IsValidIndex(Current.Car2)
				&& Racing(In.Traffic[Current.Car]) && Racing(In.Traffic[Current.Car2])
				&& FMath::Abs(In.Traffic[Current.Car].ProgressM - In.Traffic[Current.Car2].ProgressM) < 65.;
			const FCandidate* Beat = nullptr;
			for (const auto& C : Cands)
			{
				if (BattleFocus(C.Focus) && SamePair(Current.Car, Current.Car2, C.Car, C.Car2))
				{
					if (!Beat || C.Focus == EBroadcastFocus::SideBySide) Beat = &C;
				}
			}
			if (bValidPair && Beat) BattleLastActiveT = T;
			bHoldPair = bValidPair && (Beat || T - BattleLastActiveT <= 2.9) && Age < MaxShotS;
			if (bHoldPair)
			{
				Current.BroadcastFocus = Beat ? Beat->Focus : EBroadcastFocus::Settling;
				Current.FocusCar = Current.Car;
				Current.FocusRival = Current.Car2;
			}
			else
			{
				Current.BroadcastFocus = EBroadcastFocus::None;
				Current.FocusCar = Current.FocusRival = INDEX_NONE;
			}
		}
		else if (OnAir && OnAir->Kind == EStory::Pit && OnAir->Focus != EBroadcastFocus::None)
		{
			bPitTransition = Current.Car != OnAir->Car ||
				(Current.BroadcastRig == EBroadcastRig::PitService) != OnAir->bPitService ||
				(OnAir->Focus == EBroadcastFocus::PitRejoin &&
				Current.BroadcastFocus != EBroadcastFocus::PitRejoin);
			bPitTransition = bPitTransition && Keeps(OnAir->Car, OnAir->Car2);
			if (!bPitTransition && Keeps(Current.Car, OnAir->Car2))
			{
				UpdateFocus(*OnAir);
				Current.Car2 = OnAir->Car2; // local racing rival can enter/leave the framing safely
			}
		}
		else if (CurrentKind == EStory::Pit)
		{
			Current.BroadcastFocus = EBroadcastFocus::None;
			Current.FocusCar = Current.FocusRival = INDEX_NONE;
			if (Keeps(Current.Car, INDEX_NONE)) Current.Car2 = INDEX_NONE;
		}
	}
	// A battle call (not urgent) rarely beats another battle by the margin. When a cut is due anyway,
	// point it at the request instead (docs/screen-match.md revision 1). Cut times do not change.
	const FCandidate* Ask = Cands.FindByPredicate([](const FCandidate& C) { return C.Kind == EStory::Call && !C.bUrgent; });
	const auto Fixed = [](EStory K) { return K == EStory::Pass || K == EStory::Incident || K == EStory::Pit || K == EStory::Finish || K == EStory::Grid; };
	const auto Shows = [this](int32 Car) { return Car == INDEX_NONE || Current.Car == Car || Current.Car2 == Car; };
	const auto Redirect = [&](const FCandidate& Target)
	{
		if (!Ask || Ask->Story == Current.Story || !Allowed(*Ask, T) || bLocked || (Shows(Ask->Car) && Shows(Ask->Car2))
			|| Fixed(CurrentKind) || (OnAir && OnAir->bUrgent) || Fixed(Target.Kind) || Target.bUrgent || Target.bSwapWindow)
		{
			return false;
		}
		Cut(In, *Ask, Scored(*Ask, T, false), true, false, false);
		return true;
	};
	// Revision 3 (docs/screen-match.md). A call below pass weight (fastest lap, launch, final lap, pit,
	// podium, score-58) does not take the picture from a pass, incident or urgent story; it stays open.
	const auto LowCall = [](const FCandidate& C) { return C.Kind == EStory::Call && C.Base < 75.0; };
	const bool bProtected = Fixed(CurrentKind) || (OnAir && OnAir->bUrgent);
	// Revision 3: an actual position change elsewhere beats a running battle.
	const FCandidate* Swap = nullptr;
	double SwapScore = -1e9;
	const auto Elsewhere = [this](int32 Car) { return Car == INDEX_NONE || (Car != Current.Car && Car != Current.Car2); };
	for (const FCandidate& C : Cands)
	{
		if (C.Kind != EStory::Pass || !C.bSwapWindow || !C.bUrgent || !Elsewhere(C.Car) || !Elsewhere(C.Car2)
			|| !Allowed(C, T) || !Keeps(C.Car, C.Car2)) { continue; }
		const double S = Scored(C, T, false);
		if (S > SwapScore) { SwapScore = S; Swap = &C; }
	}
	if (Age >= MinShotS)
	{
		// The story on air as a candidate (it may have gone: then only its car and kind remain).
		FCandidate Same;
		if (OnAir) { Same = *OnAir; }
		else { Same.Kind = CurrentKind; Same.Story = Current.Story; Same.Car = Current.Car; Same.Car2 = Current.Car2; Same.Reason = Current.Reason; }
		if (bLocked) { Same.Car = Current.Car; Same.Car2 = Current.Car2; } // the angle may change, the cars may not
		if (CurrentKind == EStory::Grid && !In.bPreGreen && Best)
		{
			Cut(In, *Best, BestScore, true, false, false);
			bCut = true;
		}
		else if (bPitTransition)
		{
			if (OnAir->Focus == EBroadcastFocus::PitRival) PitLastRivalCar = OnAir->PitSubject;
			Cut(In, *OnAir, OnAirScore, true, false, true);
			bCut = true;
		}
		else if (Swap && !bLocked && !Fixed(CurrentKind))
		{
			Cut(In, *Swap, SwapScore, true, true, false);
			bCut = true;
		}
		else if (bHoldPair && !Rigs.RigLost(Current.Cam, In.CarS[Current.Car]) &&
			(!Best || !Best->bUrgent || (Best->Kind != EStory::Incident &&
			((Best->Kind != EStory::Call && Best->Kind != EStory::Finish) || LowCall(*Best) || BestScore < OnAirScore + UrgentMargin))))
		{
			// Stay on this exact pair through overlap and exit, even if the classification
			// swaps or a pass event changes the story id. The camera never teleports in a shot.
		}
		else if (Best && Best->bUrgent && BestScore >= OnAirScore + UrgentMargin && !(LowCall(*Best) && bProtected))
		{
			Cut(In, *Best, BestScore, true, true, false);
			bCut = true;
		}
		else if (Best && Age >= NormalCutS && BestScore >= OnAirScore + NormalMargin && !(LowCall(*Best) && bProtected))
		{
			if (!Redirect(*Best)) Cut(In, *Best, BestScore, true, false, false);
			bCut = true;
		}
		else if (Age >= MaxShotS || (Current.Kind == ECamKind::Onboard && Age >= OnboardMaxS)
			|| (Current.Kind == ECamKind::Heli && Age >= HeliMaxS))
		{
			const bool bSame = bLocked || OnAir || !Best;
			if (!Redirect(bSame ? Same : *Best))
			{
				if (bSame) { Cut(In, Same, OnAirScore, true, false, true); }
				else { Cut(In, *Best, BestScore, true, false, false); }
			}
			bCut = true;
		}
		else if (Current.Kind == ECamKind::Trackside && In.CarS.IsValidIndex(Current.Car) && Rigs.RigLost(Current.Cam, In.CarS[Current.Car]))
		{
			if (!Redirect(Same)) Cut(In, Same, OnAirScore, true, false, true);
			bCut = true;
		}
	}
	MarkServed(In);
	return bCut;
}

bool FRaceDirectorV1::TryOfficialFinalCut(const FDirectorInput& In,const TArray<FCandidate>& Cands,bool bLocked)
{
    // Finished recording cannot age its current shot. Audio requests only
    // after normal final seal, automatic live view and physical silence.
    if(!In.Request.bOfficialFinal || bLocked || !In.CarS.IsValidIndex(In.Request.Car)
       || Current.Car==In.Request.Car || Current.Car2==In.Request.Car)return false;
    const auto* Ask=Cands.FindByPredicate([](const FCandidate& C){return C.Kind==EStory::Call;});
    if(!Ask)return false;
    Cut(In,*Ask,Scored(*Ask,In.T,false),false,false,false);
    MarkServed(In);return true;
}

bool FRaceDirectorV1::StartFresh(const FDirectorInput& In,const FCandidate* Best,double BestScore)
{
    bool bCut=false;
    if(Best)
    {
        const bool bHad=bHasShot;
        Cut(In,*Best,BestScore,false,false,false);
        bCut=bHad;
    }
    MarkServed(In);
    return bCut;
}

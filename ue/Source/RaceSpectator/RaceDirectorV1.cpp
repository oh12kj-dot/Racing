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
}

TArray<FRaceDirectorV1::FCandidate> FRaceDirectorV1::BuildCandidates(const FDirectorInput& In) const
{
	const double T = In.T;
	TArray<FCandidate> Out;
	auto Running = [&In](int32 Pos) { return In.RunningByPos.IsValidIndex(Pos) && In.RunningByPos[Pos]; };

	// Passes: the swap window (-4 s .. +2 s around the swap), its preview (-6 .. -4 s), the done
	// window (pass_completed +- 2 s) and the settle time between them.
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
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
		const double G = In.IntervalByPos.IsValidIndex(Pos) ? In.IntervalByPos[Pos] : NAN;
		if (!FMath::IsFinite(G) || G >= 2.0 || !Running(Pos) || !Running(Pos - 1))
		{
			continue;
		}
		const double Ago = In.IntervalAgoByPos.IsValidIndex(Pos) ? In.IntervalAgoByPos[Pos] : NAN;
		const double R = FMath::IsFinite(Ago) ? (Ago - G) / 5.0 : 0.0;
		const double Base = PosWeight(Pos + 1)
			* (40.0 * FMath::Clamp((1.5 - G) / 1.2, 0.0, 1.0) + 25.0 * FMath::Clamp(R / 0.10, 0.0, 1.0));
		if (Base <= 0.0)
		{
			continue;
		}
		FCandidate C;
		C.Kind = EStory::Battle;
		C.Car = In.Order[Pos];
		C.Car2 = In.Order[Pos - 1];
		C.Story = FString::Printf(TEXT("battle:%d-%d"), C.Car2, C.Car);
		C.Base = Base;
		C.Gap = G;
		C.Reason = FString::Printf(TEXT("battle p%d gap=%.2f close=%.3f"), Pos + 1, G, R);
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

	// Pit stops.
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
		K = C.bSwapWindow || N == 0 ? ECamKind::Trackside
			: (Current.Kind == ECamKind::Trackside ? ECamKind::Chase : ECamKind::Trackside);
		break;
	case EStory::Battle:
	{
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
	case EStory::Pit:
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
	const ECamKind Kind = KindFor(C, bSameStory, T);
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
	Current.Priority = C.Kind == EStory::Pass ? (C.bUrgent ? 4 : 3) : C.Kind == EStory::Leader ? 1 : 2;
	Current.Cam = Kind == ECamKind::Trackside && In.CarS.IsValidIndex(C.Car) ? Rigs.PickRig(In.CarS[C.Car]) : INDEX_NONE;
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

void FRaceDirectorV1::ResetMemory()
{
	StoryEndT.Reset();
	CarEndT.Reset();
	CarAirT.Reset();
	Served.Reset();
	LastOnboardEndT = -1e9;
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
	Current.Story = TEXT("manual");
	Current.Reason = TEXT("manual");
	Current.StartT = T;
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
	}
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

	const FCandidate* OnAir = nullptr;
	for (const FCandidate& C : Cands)
	{
		if (bHasShot && C.Story == Current.Story) { OnAir = &C; break; }
	}
	const double OnAirScore = OnAir ? Scored(*OnAir, T, true) : 0.0;
	const FCandidate* Best = nullptr;
	double BestScore = -1e9;
	const bool bFresh = !bHasShot || In.bJumped;
	for (const FCandidate& C : Cands)
	{
		if (!bFresh && (C.Story == Current.Story || !Allowed(C, T))) { continue; }
		const double S = Scored(C, T, false);
		if (S > BestScore) { BestScore = S; Best = &C; }
	}

	bool bCut = false;
	if (bFresh)
	{
		if (Best)
		{
			const bool bHad = bHasShot;
			Cut(In, *Best, BestScore, false, false, false);
			bCut = bHad;
		}
		MarkServed(In);
		return bCut;
	}
	CarAirT.Add(Current.Car, T);
	if (Current.Story != TEXT("leader") || T - StoryStartT >= LeaderHoldS) { ShownT.Add(Current.Car, T); }
	if (Current.Car2 != INDEX_NONE) { ShownT.Add(Current.Car2, T); }
	const double Age = T - Current.StartT;
	if (Age >= MinShotS)
	{
		// The story on air as a candidate (it may have gone: then only its car and kind remain).
		FCandidate Same;
		if (OnAir) { Same = *OnAir; }
		else { Same.Kind = CurrentKind; Same.Story = Current.Story; Same.Car = Current.Car; Same.Car2 = Current.Car2; Same.Reason = Current.Reason; }
		if (Best && Best->bUrgent && BestScore >= OnAirScore + UrgentMargin)
		{
			Cut(In, *Best, BestScore, true, true, false);
			bCut = true;
		}
		else if (Best && Age >= NormalCutS && BestScore >= OnAirScore + NormalMargin)
		{
			Cut(In, *Best, BestScore, true, false, false);
			bCut = true;
		}
		else if (Age >= MaxShotS || (Current.Kind == ECamKind::Onboard && Age >= OnboardMaxS))
		{
			if (OnAir || !Best) { Cut(In, Same, OnAirScore, true, false, true); }
			else { Cut(In, *Best, BestScore, true, false, false); }
			bCut = true;
		}
		else if (Current.Kind == ECamKind::Trackside && In.CarS.IsValidIndex(Current.Car) && Rigs.RigLost(Current.Cam, In.CarS[Current.Car]))
		{
			Cut(In, Same, OnAirScore, true, false, true);
			bCut = true;
		}
	}
	MarkServed(In);
	return bCut;
}

#include "RaceDirector.h"

void FRaceDirector::SetRigs(TArray<double> InRigS, double InLapLength)
{
	RigS = MoveTemp(InRigS);
	LapLength = FMath::Max(1.0, InLapLength);
}

double FRaceDirector::Delta(double A, double B) const
{
	double D = FMath::Fmod(B - A, LapLength);
	if (D <= -0.5 * LapLength) { D += LapLength; }
	if (D > 0.5 * LapLength) { D -= LapLength; }
	return D;
}

int32 FRaceDirector::PickRig(double CarS) const
{
	// The rig the car is driving towards (at least 30 m off, within 400 m); else the nearest.
	int32 Best = INDEX_NONE, Nearest = INDEX_NONE;
	double BestD = TNumericLimits<double>::Max(), NearestD = TNumericLimits<double>::Max();
	for (int32 I = 0; I < RigS.Num(); ++I)
	{
		const double D = Delta(CarS, RigS[I]); // > 0: rig ahead of the car
		if (D >= 30.0 && D <= 400.0 && D < BestD) { BestD = D; Best = I; }
		if (FMath::Abs(D) < NearestD) { NearestD = FMath::Abs(D); Nearest = I; }
	}
	return Best != INDEX_NONE ? Best : Nearest;
}

FRaceDirector::FRigChoice FRaceDirector::PickRigSighted(double CarS, int32 Car, int32 Car2, EBroadcastRig Kind, double T) const
{
	FRigChoice Out;
	Out.Rig = PickRig(CarS);
	if (!RigSight || Out.Rig == INDEX_NONE)
	{
		return Out;
	}
	Out.LiftCm = RigSight(Out.Rig, Kind, Car, Car2, T);
	if (Out.LiftCm <= 0.0)
	{
		return Out; // the arc-length pick sees the car: nothing changes
	}
	// Same window as PickRig (30 to 400 m ahead of the car): the clearest rig wins, a rig must beat the
	// pick by SightGainCm so near-ties keep the established choice.
	for (int32 I = 0; I < RigS.Num(); ++I)
	{
		const double D = Delta(CarS, RigS[I]);
		if (I == Out.Rig || D < 30.0 || D > 400.0)
		{
			continue;
		}
		const double Lift = RigSight(I, Kind, Car, Car2, T);
		if (Lift < Out.LiftCm - SightGainCm)
		{
			Out.Rig = I;
			Out.LiftCm = Lift;
		}
	}
	return Out;
}

bool FRaceDirector::RigLost(int32 Rig, double CarS) const
{
	// The car is well past the rig: the shot would be its gearbox at a grazing angle.
	return Rig == INDEX_NONE || !RigS.IsValidIndex(Rig) || Delta(RigS[Rig], CarS) > 120.0;
}

FRaceDirector::FWant FRaceDirector::Desire(const FDirectorInput& In) const
{
	FWant W;
	// 1a. A pass moment not yet on air: the swap window (4 s before the cars change places to
	//     2 s after) or the done window (pass_completed +- 2 s). When several are open, the one
	//     that closes first wins, so overlapping passes elsewhere on the lap are interleaved.
	double Best = TNumericLimits<double>::Max();
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
		const uint8 Bits = Served.IsValidIndex(I) ? Served[I] : 0;
		for (int32 Which = 0; Which < 2; ++Which)
		{
			const double End = Which == 0 ? P.SwapT + PassTailS : P.DoneT + DoneHalfS;
			if (!(Bits & (1 << Which)) && WindowOpen(P, Which, In.T) && End < Best)
			{
				Best = End;
				W = FWant{P.Car, 4, FString::Printf(TEXT("%s car=%d opp=%d"), Which == 0 ? TEXT("pass") : TEXT("pass_done"), P.Car, P.Opp)};
			}
		}
	}
	if (W.Car != INDEX_NONE)
	{
		return W;
	}
	// 1b. Otherwise stay with a pass from 4 s before the swap until its done window closes.
	for (const FDirectorPass& P : In.Passes)
	{
		if (In.T >= P.SwapT - PassLeadS && In.T <= P.DoneT + DoneHalfS && P.DoneT < Best)
		{
			Best = P.DoneT;
			W = FWant{P.Car, 3, FString::Printf(TEXT("pass_settle car=%d opp=%d"), P.Car, P.Opp)};
		}
	}
	if (W.Car != INDEX_NONE)
	{
		return W;
	}
	// 2. The battle nearest the front: the following car of the first pair under 1.0 s.
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		const double Gap = In.IntervalByPos.IsValidIndex(Pos) ? In.IntervalByPos[Pos] : NAN;
		if (FMath::IsFinite(Gap) && Gap < BattleGapS && In.RunningByPos[Pos] && In.RunningByPos[Pos - 1])
		{
			W.Car = In.Order[Pos];
			W.Priority = 2;
			W.Reason = FString::Printf(TEXT("battle p%d gap=%.2f"), Pos + 1, Gap);
			return W;
		}
	}
	// 3. The leader.
	if (In.Order.Num() > 0)
	{
		W.Car = In.Order[0];
		W.Priority = 1;
		W.Reason = TEXT("leader");
	}
	return W;
}

int32 FRaceDirector::LivePriority(const FDirectorInput& In) const
{
	// What the car on air is worth now (the same ladder as Desire), 0 = nothing any more.
	// A pass window already served counts as 3, so an unserved one elsewhere can take over.
	const int32 Car = Current.Car;
	int32 Best = 0;
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
		if (P.Car != Car && P.Opp != Car) { continue; }
		const uint8 Bits = Served.IsValidIndex(I) ? Served[I] : 0;
		for (int32 Which = 0; Which < 2; ++Which)
		{
			if (WindowOpen(P, Which, In.T) && !(Bits & (1 << Which))) { return 4; }
		}
		if (In.T >= P.SwapT - PassLeadS && In.T <= P.DoneT + DoneHalfS) { Best = 3; }
	}
	if (Best > 0)
	{
		return Best;
	}
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		if (In.Order[Pos] == Car)
		{
			const double Gap = In.IntervalByPos[Pos];
			if (FMath::IsFinite(Gap) && Gap < BattleGapS && In.RunningByPos[Pos]) { return 2; }
			break;
		}
	}
	return In.Order.Num() > 0 && In.Order[0] == Car ? 1 : 0;
}

bool FRaceDirector::WindowOpen(const FDirectorPass& P, int32 Which, double T) const
{
	return Which == 0 ? (T >= P.SwapT - PassLeadS && T <= P.SwapT + PassTailS)
	                  : (T >= P.DoneT - DoneHalfS && T <= P.DoneT + DoneHalfS);
}

void FRaceDirector::MarkServed(const FDirectorInput& In)
{
	// A window is served once one of the pass's two cars is on air inside it.
	Served.SetNumZeroed(In.Passes.Num());
	for (int32 I = 0; I < In.Passes.Num(); ++I)
	{
		const FDirectorPass& P = In.Passes[I];
		if (Current.Car != P.Car && Current.Car != P.Opp) { continue; }
		for (int32 Which = 0; Which < 2; ++Which)
		{
			if (WindowOpen(P, Which, In.T)) { Served[I] |= 1 << Which; }
		}
	}
}

ECamKind FRaceDirector::KindFor(int32 Priority, bool bSameCar) const
{
	// Passes from the trackside long lens (both cars in frame). Battles and the leader rotate
	// trackside, chase, trackside, onboard; a second shot of the same car changes the angle.
	static const ECamKind Cycle[] = {ECamKind::Trackside, ECamKind::Chase, ECamKind::Trackside, ECamKind::Onboard};
	if (Priority >= 3)
	{
		return bSameCar && Current.Kind == ECamKind::Trackside ? ECamKind::Chase : ECamKind::Trackside;
	}
	if (bSameCar)
	{
		return Current.Kind == ECamKind::Trackside ? (Rotation % 2 ? ECamKind::Onboard : ECamKind::Chase) : ECamKind::Trackside;
	}
	return Cycle[Rotation % 4];
}

void FRaceDirector::Cut(const FDirectorInput& In, const FWant& W, ECamKind Kind, bool bCounted)
{
	Prev = Current;
	bLastCounted = bCounted && bHasShot;
	Current.Kind = Kind;
	Current.Car = W.Car;
	Current.Priority = W.Priority;
	Current.Reason = W.Reason;
	Current.StartT = In.T;
	Current.Cam = Kind == ECamKind::Trackside && In.CarS.IsValidIndex(W.Car) ? PickRig(In.CarS[W.Car]) : INDEX_NONE;
	bHasShot = true;
	if (W.Priority <= 2)
	{
		++Rotation;
	}
}

void FRaceDirector::SetManual(int32 Car, ECamKind Kind, double T)
{
	bManual = true;
	Prev = Current;
	bLastCounted = false;
	if (Car != INDEX_NONE)
	{
		Current.Car = Car;
	}
	Current.Kind = Kind;
	Current.Priority = 5;
	Current.Reason = TEXT("manual");
	Current.StartT = T;
	Current.Cam = INDEX_NONE; // picked on the next update
}

void FRaceDirector::ClearManual(double T)
{
	bManual = false;
	bHasShot = false; // the next update cuts to the director's choice (not counted)
}

bool FRaceDirector::Update(const FDirectorInput& In)
{
	if (In.bJumped)
	{
		Served.Reset(); // the clock moved: every window may be shown again
	}
	const bool bCut = Decide(In);
	MarkServed(In);
	return bCut;
}

bool FRaceDirector::Decide(const FDirectorInput& In)
{
	if (bManual)
	{
		// The viewer's car and camera; only the rig follows the car around the lap.
		if (Current.Kind == ECamKind::Trackside && In.CarS.IsValidIndex(Current.Car)
			&& (Current.Cam == INDEX_NONE || RigLost(Current.Cam, In.CarS[Current.Car])))
		{
			Current.Cam = PickRig(In.CarS[Current.Car]);
		}
		return false;
	}
	const FWant W = Desire(In);
	if (!bHasShot || In.bJumped)
	{
		// The viewer moved the clock (or the run started): a fresh shot, not a director cut.
		const bool bHad = bHasShot;
		Cut(In, W, KindFor(W.Priority, false), false);
		return bHad;
	}
	const double Age = In.T - Current.StartT;
	if (Age < MinShotS)
	{
		return false;
	}
	const int32 Live = LivePriority(In);
	Current.Priority = Live;
	if (W.Car != Current.Car && W.Priority > Live)
	{
		Cut(In, W, KindFor(W.Priority, false), true);
		return true;
	}
	if (Age >= MaxShotS)
	{
		// Same story from a new angle, or the new desire if it differs.
		const bool bSame = W.Car == Current.Car;
		Cut(In, bSame ? FWant{Current.Car, Live, Current.Reason} : W, KindFor(W.Priority, bSame), true);
		return true;
	}
	if (Current.Kind == ECamKind::Trackside && In.CarS.IsValidIndex(Current.Car) && RigLost(Current.Cam, In.CarS[Current.Car]))
	{
		// Passes: hand the car on to the next rig down the road. Battles and the leader: a new angle.
		const FWant Same{Current.Car, Current.Priority, Current.Reason};
		Cut(In, Same, Current.Priority >= 3 ? ECamKind::Trackside : KindFor(Current.Priority, true), true);
		return true;
	}
	return false;
}

#include "RaceDirectorV1.h"
#include "RaceCameraStabilizer.h"
#include "sim_ffi.h"

// Scripted checks of director v1's cut rules (docs/director-v1.md A12, `-SimAppDirectorTest`).
// Candidates are given directly (FRaceDirectorV1::UpdateWith); no rigs, no cars on track.

namespace
{
	using FCand = FRaceDirectorV1::FCandidate;
	using EStory = FRaceDirectorV1::EStory;

	FCand Cand(EStory Kind, const TCHAR* Story, int32 Car, double Base, bool bUrgent = false)
	{
		FCand C;
		C.Kind = Kind;
		C.Story = Story;
		C.Car = Car;
		C.Base = Base;
		C.bUrgent = bUrgent;
		C.bNoFatigue = bUrgent;
		C.Reason = Story;
		return C;
	}

	struct FRun
	{
		FRaceDirectorV1 D;
		bool Step(double T, const TArray<FCand>& C, bool bJumped = false)
		{
			FDirectorInput In;
			In.T = T;
			In.bJumped = bJumped;
			return D.UpdateWith(In, C);
		}
		// Steps at 60 Hz over [From, To) with the same candidates; true if any cut happened.
		bool Run(double From, double To, const TArray<FCand>& C)
		{
			bool bAny = false;
			for (int32 I = 0; From + I / 60.0 < To - 1e-9; ++I)
			{
				bAny |= Step(From + I / 60.0, C);
			}
			return bAny;
		}
	};
}

TArray<TPair<FString, bool>> RunDirectorSelfTest()
{
	TArray<TPair<FString, bool>> R;
	const FCand Leader = Cand(EStory::Leader, TEXT("leader"), 0, 15.0);

	// 1. A challenger 11 above the story on air does not cut it; 12 above does (it is a car not
	//    on air for 90 s: +6 on its base).
	{
		FRun X;
		X.Step(0.0, {Leader});
		X.Run(1.0 / 60.0, 6.0, {Leader});
		const bool bNo = !X.Step(6.0, {Leader, Cand(EStory::Battle, TEXT("battle:1-2"), 2, 20.0)});
		const bool bYes = X.Step(6.5, {Leader, Cand(EStory::Battle, TEXT("battle:1-2"), 2, 21.0)}) && X.D.Shot().Story == TEXT("battle:1-2");
		R.Add({TEXT("margin_12"), bNo && bYes});
	}
	// 2. An urgent pass cuts at 3.0 s and not at 2.9 s.
	{
		FRun X;
		X.Step(0.0, {Leader});
		X.Run(1.0 / 60.0, 2.9, {Leader});
		const FCand Pass = Cand(EStory::Pass, TEXT("pass:0"), 3, 70.0, true);
		const bool bNo = !X.Step(2.9, {Leader, Pass});
		const bool bYes = X.Step(3.0, {Leader, Pass}) && X.D.Shot().Story == TEXT("pass:0");
		R.Add({TEXT("urgent_3s"), bNo && bYes});
	}
	// 3. No ping-pong: a story that went off air 9.9 s ago is not taken back; 10.1 s is.
	{
		FRun X;
		X.Step(0.0, {Leader});
		X.Run(1.0 / 60.0, 6.0, {Leader});
		const FCand B = Cand(EStory::Battle, TEXT("battle:4-5"), 5, 40.0);
		X.Step(6.0, {Leader, B});
		const bool bOnB = X.D.Shot().Story == TEXT("battle:4-5");
		X.Run(6.0 + 1.0 / 60.0, 15.9, {Leader, B});
		const FCand Back = Cand(EStory::Leader, TEXT("leader"), 0, 100.0);
		const bool bNo = !X.Step(15.9, {Back, B});
		const bool bYes = X.Step(16.1, {Back, B}) && X.D.Shot().Story == TEXT("leader");
		R.Add({TEXT("no_pingpong_10s"), bOnB && bNo && bYes});
	}
	// 4. No onboard while a pass swap window is open (through several angle changes).
	{
		FRun X;
		FCand Pass = Cand(EStory::Pass, TEXT("pass:1"), 6, 70.0, true);
		Pass.bSwapWindow = true;
		bool bOk = true;
		for (int32 I = 0; I < 60 * 40; ++I)
		{
			X.Step(I / 60.0, {Pass});
			bOk &= X.D.Shot().Kind != ECamKind::Onboard;
		}
		R.Add({TEXT("no_onboard_in_swap"), bOk});
	}
	// 5. A shot of the same story lasts at most 12 s, then the angle changes.
	{
		FRun X;
		const FCand B = Cand(EStory::Battle, TEXT("battle:7-8"), 8, 40.0);
		X.Step(0.0, {B});
		const ECamKind K0 = X.D.Shot().Kind;
		const bool bNoEarly = !X.Run(1.0 / 60.0, 12.0 - 1e-6, {B});
		const bool bCut = X.Step(12.0, {B});
		R.Add({TEXT("max_shot_12s"), bNoEarly && bCut && X.D.Shot().Story == TEXT("battle:7-8") && X.D.Shot().Kind != K0});
	}
	// 6. A seek clears the memory: the story just shown may be taken at once.
	{
		FRun X;
		X.Step(0.0, {Leader});
		X.Run(1.0 / 60.0, 6.0, {Leader});
		const FCand B = Cand(EStory::Battle, TEXT("battle:4-5"), 5, 40.0);
		X.Step(6.0, {Leader, B});
		const FCand Back = Cand(EStory::Leader, TEXT("leader"), 0, 100.0);
		X.Step(8.0, {Back, B}, true);
		R.Add({TEXT("seek_clears_memory"), X.D.Shot().Story == TEXT("leader")});
	}
	// Recorded geometry opens a real battle even with no pass event; a later pass
	// never previews itself or causes a cut away from the already framed pair.
	{
		FRaceDirectorV1 D;
		D.SetRigs({100., 330., 560.}, 1200.);
		FDirectorInput In;
		In.Order = {0, 1};
		In.CarS = {40., 26.};
		In.RunningByPos = {true, true};
		In.IntervalByPos = {NAN, .65};
		In.IntervalAgoByPos = {NAN, .95};
		In.Traffic.SetNum(2);
		In.Traffic[0] = {40., 0., 31., 1, SIM_PIT_RACING, SIM_PIT_RACING, true};
		In.Traffic[1] = {26., 0., 34., 2, SIM_PIT_RACING, SIM_PIT_RACING, true};
		In.T = 1.0;
		In.bPreGreen = true;
		D.Update(In);
		const bool bGrid = D.Shot().BroadcastRig == EBroadcastRig::Grid;
		In.bPreGreen = false;
		In.T = 12.;
		In.bJumped = true;
		D.Update(In);
		In.bJumped = false;
		const bool bClosing = D.Shot().BroadcastFocus == EBroadcastFocus::Closing;
		const double Started = D.Shot().StartT;
		In.T = 16.;
		In.Traffic[1].ProgressM = 38.;
		In.Traffic[1].LateralM = 2.5;
		D.Update(In);
		const bool bSide = D.Shot().BroadcastFocus == EBroadcastFocus::SideBySide;
		TArray<FDirectorPass> Actual{{17., 18., 1, 0}};
		In.Passes = Actual;
		In.T = 17.2;
		In.Order = {1, 0};
		In.Traffic[1].ProgressM = 44.;
		D.Update(In);
		const bool bStayed = D.Shot().StartT == Started && D.Shot().Car2 != INDEX_NONE;
		D.SetManual(0, ECamKind::Onboard, In.T);
		D.Update(In);
		const bool bManual = D.Shot().BroadcastFocus == EBroadcastFocus::None && D.Shot().Kind == ECamKind::Onboard;
		R.Add({TEXT("real_battle_pair_continuity"), bGrid && bClosing && bSide && bStayed && bManual});
	}
	{
		FRaceDirectorV1 D;
		D.SetRigs({100., 330., 560.}, 1200.);
		FDirectorInput In;
		In.Order = {0, 1};
		In.CarS = {90., 73.};
		In.RunningByPos = {true, true};
		In.IntervalByPos = {NAN, .9};
		In.Traffic.SetNum(2);
		In.Traffic[0] = {90., 15., 16., 1, SIM_PIT_IN_LANE, SIM_PIT_RACING, true};
		In.Traffic[1] = {73., 0., 45., 2, SIM_PIT_RACING, SIM_PIT_RACING, true};
		In.T = 25.;
		D.Update(In);
		const bool bEntry = D.Shot().BroadcastFocus == EBroadcastFocus::PitEntry && D.Shot().FocusRival == 1;
		In.Traffic[0].bPitCrewReady = true;
		In.T = 28.6;
		D.Update(In);
		const bool bStaged = D.Shot().BroadcastRig == EBroadcastRig::PitService && D.Shot().Car == 0;
		In.Traffic[0].Pit = SIM_PIT_STATIONARY;
		In.T = 29.6;
		D.Update(In);
		const bool bWork = D.Shot().BroadcastRig == EBroadcastRig::PitService && D.Shot().BroadcastFocus == EBroadcastFocus::PitBox;
		In.Traffic[0].bPitCrewReady = false;
		In.T = 32.0;
		D.Update(In);
		const bool bRival = D.Shot().BroadcastFocus == EBroadcastFocus::PitRival && D.Shot().Car == 1;
		In.Traffic[0].Pit = SIM_PIT_RACING;
		In.Traffic[0].PitAgo = SIM_PIT_RELEASED;
		In.T = 35.1;
		D.Update(In);
		const bool bRejoin = D.Shot().BroadcastFocus == EBroadcastFocus::PitRejoin && D.Shot().Car == 0
			&& D.Shot().FocusRival == 1;
		R.Add({TEXT("pit_entry_rival_rejoin"), bEntry && bStaged && bWork && bRival && bRejoin});
	}
    {
        FRaceDirectorV1 D;
        D.SetRigs({100., 330., 560.}, 1200.);
        FDirectorInput In;
        In.Order={0,1,2};
        In.CarS={130.,110.,105.};
        In.RunningByPos={true,true,true};
        In.IntervalByPos={NAN,2.5,2.5};
        In.Traffic.SetNum(3);
        In.Traffic[0]={130.,0.,31.,1,SIM_PIT_RACING,SIM_PIT_RACING,true};
        In.Traffic[1]={110.,0.,32.,2,SIM_PIT_RACING,SIM_PIT_RACING,true};
        In.Traffic[2]={105.,0.,32.,3,SIM_PIT_RACING,SIM_PIT_RACING,true};
        In.ComparePitA=2; In.ComparePitB=1; In.ComparePitStage=3;
        In.bComparePitALeads=false;
        In.T=52.;
        D.Update(In);
        const bool bReview=D.Shot().BroadcastFocus==EBroadcastFocus::PitReview &&
            D.Shot().Car==1 && D.Shot().Car2==2 && D.Shot().BroadcastRig==EBroadcastRig::LongLens;
        In.T=59.;
        TArray<FDirectorPass> OtherPass{{59.,64.,0,2}};
        In.Passes=OtherPass;
        In.bJumped=true;
        D.Update(In);
        const bool bLiveWins=D.Shot().BroadcastFocus!=EBroadcastFocus::PitReview && D.Shot().Car==0;
        R.Add({TEXT("pit_result_subject_and_urgent_live_priority"), bReview && bLiveWins});
    }
	// 7. Tactical aerial: no auto Heli before HeliAfterS, none inside a swap
	//    window or within HeliMinGapS of the previous one; the first new-story
	//    opening past the gap opens from the air, for at most HeliMaxS.
	{
		FRun X;
		const FCand Lead15 = Cand(EStory::Leader, TEXT("leader"), 0, 15.0);
		const FCand Back100 = Cand(EStory::Leader, TEXT("leader"), 0, 100.0);
		const FCand Back130 = Cand(EStory::Leader, TEXT("leader"), 0, 130.0);
		const FCand Battle75 = Cand(EStory::Battle, TEXT("battle:4-5"), 5, 75.0);
		const FCand Battle130 = Cand(EStory::Battle, TEXT("battle:4-5"), 5, 130.0);
		FCand Swap100 = Cand(EStory::Battle, TEXT("battle:9-10"), 9, 100.0);
		Swap100.bSwapWindow = true;
		bool bOk = true;
		X.Step(0.0, {Lead15});
		bOk &= X.D.Shot().Kind != ECamKind::Heli;
		X.Run(1.0 / 60.0, 58.0, {Lead15});
		bool bSwitched = false;
		double SwitchT = 58.0;
		for (double T = 58.0; T < FRaceDirectorV1::HeliAfterS && !bSwitched; T += 0.5)
		{
			bSwitched = X.Step(T, {Lead15, Battle75});
			SwitchT = T;
		}
		bOk &= bSwitched && X.D.Shot().Story == TEXT("battle:4-5")
			&& X.D.Shot().Kind != ECamKind::Heli; // new story, but before HeliAfterS
		X.Run(SwitchT + 1.0 / 60.0, 70.0, {Lead15, Battle75});
		bOk &= X.Step(70.0, {Back100, Battle75}) && X.D.Shot().Story == TEXT("leader")
			&& X.D.Shot().Kind == ECamKind::Heli; // first eligible opening
		const bool bEarly = !X.Run(70.0 + 1.0 / 60.0, 70.0 + FRaceDirectorV1::HeliMaxS - 1e-6, {Back100});
		const bool bCut = X.Step(70.0 + FRaceDirectorV1::HeliMaxS, {Back100});
		bOk &= bEarly && bCut && X.D.Shot().Kind != ECamKind::Heli;
		X.Run(78.0 + 1.0 / 60.0, 84.0, {Back100});
		bOk &= X.Step(84.0, {Back100, Battle130}) && X.D.Shot().Story == TEXT("battle:4-5")
			&& X.D.Shot().Kind != ECamKind::Heli; // inside the gap
		X.Run(84.0 + 1.0 / 60.0, 190.0, {Lead15, Battle130});
		bOk &= X.Step(190.0, {Lead15, Battle130, Swap100}) && X.D.Shot().Story == TEXT("battle:9-10")
			&& X.D.Shot().Kind != ECamKind::Heli; // eligible by time, but swap window
		X.Run(190.0 + 1.0 / 60.0, 196.0, {Lead15, Battle130, Swap100});
		bOk &= X.Step(196.0, {Back130, Battle130, Swap100}) && X.D.Shot().Story == TEXT("leader")
			&& X.D.Shot().Kind == ECamKind::Heli; // gap elapsed (126 s), new story
		R.Add({TEXT("heli_interval_gate"), bOk});
	}
	// Screen match (docs/screen-match.md): commentary requests and the sentence lock.
	{
		const auto Step = [](FRun& X, double At, const TArray<FCand>& C, const FDirectorLock& Lock)
		{
			FDirectorInput In;
			In.T = At;
			In.Lock = Lock;
			return X.D.UpdateWith(In, C);
		};
		FDirectorInput Ask;
		Ask.Request = {7, INDEX_NONE, INDEX_NONE, 75.0, true, 1};
		FRaceDirectorV1 Builder;
		const auto Built = Builder.BuildCandidates(Ask);
		const FCand* Call = Built.FindByPredicate([](const FCand& C) { return C.Kind == EStory::Call; });
		FRun X;
		X.Step(0.0, {Leader});
		X.Run(1.0 / 60.0, 2.9, {Leader});
		const bool bNo = Call && !X.Step(2.9, {Leader, *Call});
		const bool bYes = Call && X.Step(3.0, {Leader, *Call}) && X.D.Shot().Car == 7;
		R.Add({TEXT("call_min_shot"), bNo && bYes});

		const FCand Pass = Cand(EStory::Pass, TEXT("pass:0"), 3, 70.0, true);
		const FDirectorLock Lock{0, INDEX_NONE, INDEX_NONE, 20.0};
		FRun Y;
		Y.Step(0.0, {Leader});
		bool bCutAway = false;
		for (double At = 0.5; At < 11.9; At += 0.5) { bCutAway |= Step(Y, At, {Leader, Pass}, Lock); }
		R.Add({TEXT("lock_holds"), !bCutAway && Y.D.Shot().Car == 0});
		const bool bAtMax = Step(Y, FRaceDirectorV1::MaxShotS, {Pass}, Lock);
		R.Add({TEXT("lock_max_shot_keeps_car"), bAtMax && Y.D.Shot().Car == 0 && Y.D.Shot().Story == TEXT("leader")});
		const bool bAfter = Step(Y, 24.0, {Leader, Pass}, Lock);
		R.Add({TEXT("lock_expires"), bAfter && Y.D.Shot().Car == 3});

		FRun M;
		M.Step(0.0, {Leader});
		M.D.SetManual(2, ECamKind::Chase, 1.0);
		const bool bManualCut = Call && M.Step(5.0, {Leader, *Call});
		R.Add({TEXT("call_ignored_manual"), !bManualCut && M.D.Shot().Car == 2});

		// Revision 1: a due cut goes to an open battle call, except away from urgent or locked pictures.
		FCand Battle = Cand(EStory::Call, TEXT("call:2"), 8, 20.0);
		const auto AtMax = [&Step](FRun& X, const FCand& On, const FCand& Asked, const FDirectorLock& Held)
		{
			X.Step(0.0, {On});
			X.Run(1.0 / 60.0, FRaceDirectorV1::MaxShotS, {On});
			Step(X, FRaceDirectorV1::MaxShotS, {On, Asked}, Held);
			return X.D.Shot().Story;
		};
		FRun P;
		R.Add({TEXT("call_takes_due_cut"), AtMax(P, Leader, Battle, {0, INDEX_NONE, INDEX_NONE, 0.0}) == TEXT("call:2")});
		FRun Q;
		R.Add({TEXT("call_waits_for_urgent"), AtMax(Q, Cand(EStory::Battle, TEXT("battle:1-2"), 2, 70.0, true), Battle, {0, INDEX_NONE, INDEX_NONE, 0.0}) == TEXT("battle:1-2")});
		FRun S;
		FCand Swap = Cand(EStory::Pass, TEXT("pass:1"), 3, 30.0);
		Swap.bSwapWindow = true;
		R.Add({TEXT("call_waits_for_swap"), AtMax(S, Swap, Battle, {0, INDEX_NONE, INDEX_NONE, 0.0}) == TEXT("pass:1")});
		FRun L;
		R.Add({TEXT("call_waits_for_lock"), AtMax(L, Leader, Battle, {0, INDEX_NONE, INDEX_NONE, 20.0}) == TEXT("leader")});
		FRun A;
		A.Step(0.0, {Cand(EStory::Battle, TEXT("battle:7-8"), 8, 30.0)});
		A.Run(1.0 / 60.0, 5.0, {Cand(EStory::Battle, TEXT("battle:7-8"), 8, 30.0)});
		A.Step(5.0, {Cand(EStory::Battle, TEXT("battle:1-2"), 2, 60.0)}); // car 8 goes off air
		A.Run(5.0 + 1.0 / 60.0, 10.0, {Leader, Cand(EStory::Battle, TEXT("battle:1-2"), 2, 60.0)});
		const FCand Held = Cand(EStory::Battle, TEXT("battle:1-2"), 2, 60.0);
		A.Run(10.0, 17.0 - 1e-6, {Held});
		const bool bRecent = A.D.Shot().Story == TEXT("battle:1-2");
		A.Step(14.9, {Held, Battle});
		R.Add({TEXT("call_respects_pingpong"), bRecent && A.D.Shot().Story == TEXT("battle:1-2")});
	}
	// Revision 3: low calls yield to protected pictures; a swap beats a battle elsewhere.
	{
		// A side-by-side pair (cars 0, 1) on air, then one more candidate at 3.5 s; true if it is taken.
		const auto Takes = [](const FCand& On, const FCand& Next, const FDirectorLock& Held)
		{
			FRaceDirectorV1 D;
			D.SetRigs({100., 330., 560.}, 1200.);
			FDirectorInput In;
			In.CarS = {90., 87., 70., 60., 50., 40., 30., 20.};
			In.Order = {0, 1, 2, 3, 4, 5, 6, 7};
			In.Traffic.SetNum(8);
			for (int32 I = 0; I < 8; ++I) { In.Traffic[I] = {In.CarS[I], 0., 30., I + 1, SIM_PIT_RACING, SIM_PIT_RACING, true}; }
			In.T = 0.0;
			D.UpdateWith(In, {On});
			In.Lock = Held;
			for (int32 I = 1; I < 210; ++I) { In.T = I / 60.0; D.UpdateWith(In, {On}); }
			In.T = 3.5;
			D.UpdateWith(In, {On, Next});
			return D.Shot().Story == Next.Story;
		};
		FCand Pair = Cand(EStory::Battle, TEXT("battle:1-2"), 0, 60.0, true);
		Pair.Car2 = 1;
		Pair.Focus = EBroadcastFocus::SideBySide;
		const FCand OnPass = Cand(EStory::Pass, TEXT("pass:2"), 2, 60.0, true);
		const FCand Low = Cand(EStory::Call, TEXT("call:5"), 7, 74.0, true);
		const FCand Weighty = Cand(EStory::Call, TEXT("call:6"), 7, 75.0, true);
		R.Add({TEXT("low_call_keeps_pair"), !Takes(Pair, Low, {0, INDEX_NONE, INDEX_NONE, 0.0}) && Takes(Pair, Weighty, {0, INDEX_NONE, INDEX_NONE, 0.0})});
		R.Add({TEXT("low_call_keeps_pass"), !Takes(OnPass, Low, {0, INDEX_NONE, INDEX_NONE, 0.0}) && Takes(OnPass, Weighty, {0, INDEX_NONE, INDEX_NONE, 0.0})});
		FCand Swapping = Cand(EStory::Pass, TEXT("pass:3"), 3, 70.0, true);
		Swapping.Car2 = 4;
		Swapping.bSwapWindow = true;
		R.Add({TEXT("swap_beats_pair"), Takes(Pair, Swapping, {0, INDEX_NONE, INDEX_NONE, 0.0}) && !Takes(Pair, Swapping, {0, 1, INDEX_NONE, 20.0})
			&& !Takes(Cand(EStory::Incident, TEXT("inc:0"), 2, 90.0, true), Swapping, {0, INDEX_NONE, INDEX_NONE, 0.0})});
	}
	// Sightline (docs/camera-sightline.md): rig choice looks at the wall/hill sight query when one is installed.
	{
		// The first shot of `Story` with car 0 at s=90 and rigs at 130 (40 m ahead), 300 (210 m) and 560 (470 m,
		// outside the 30-400 m window). Lift[rig][0] is the lift for a low rig, [1] for any other kind.
		struct FSightOut { int32 Rig; EBroadcastRig Kind; double Lift; bool bInboard; };
		const auto Shoot = [](EStory Story, const double (&Lift)[3][2], bool bSight)
		{
			FRaceDirectorV1 D;
			D.SetRigs({130., 300., 560.}, 1200.);
			if (bSight)
			{
				D.SetRigSight([Lift](int32 Rig, EBroadcastRig Kind, int32, int32, double) -> double
				{
					return Lift[Rig][Kind == EBroadcastRig::LowFixed ? 0 : 1];
				});
			}
			FDirectorInput In;
			In.CarS = {90., 70., 50.};
			In.Order = {0, 1, 2};
			In.Traffic.SetNum(3);
			for (int32 I = 0; I < 3; ++I) { In.Traffic[I] = {In.CarS[I], 0., 30., I + 1, SIM_PIT_RACING, SIM_PIT_RACING, true}; }
			In.T = 0.0;
			D.UpdateWith(In, {Cand(Story, TEXT("s"), 0, 40.0)});
			return FSightOut{D.Shot().Cam, D.Shot().BroadcastRig, D.Shot().SightLiftCm, D.Shot().bInboardEye};
		};
		const double Clear[3][2] = {{0, 0}, {0, 0}, {0, 0}};
		const double Walled[3][2] = {{800, 800}, {0, 0}, {0, 0}};
		const double Soft[3][2] = {{100, 100}, {90, 90}, {0, 0}};
		const double Shut[3][2] = {{2000, 2000}, {2500, 2500}, {0, 0}};
		const double LowTall[3][2] = {{400, 0}, {500, 0}, {0, 0}};
		const FSightOut Plain = Shoot(EStory::Leader, Clear, false);
		const FSightOut Seen = Shoot(EStory::Leader, Clear, true);
		R.Add({TEXT("sight_clear_pick_unchanged"), Plain.Rig == 0 && Seen.Rig == 0 && Plain.Kind == EBroadcastRig::LongLens
			&& Seen.Kind == EBroadcastRig::LongLens && Seen.Lift == 0.0});
		const FSightOut Wall = Shoot(EStory::Leader, Walled, true);
		R.Add({TEXT("sight_walled_rig_replaced_by_clear_rig"), Wall.Rig == 1 && Wall.Kind == EBroadcastRig::LongLens && Wall.Lift == 0.0});
		const FSightOut Near = Shoot(EStory::Leader, Soft, true);
		R.Add({TEXT("sight_near_tie_keeps_arc_length_rig"), Near.Rig == 0 && Near.Lift == 100.0});
		const FSightOut Out = Shoot(EStory::Leader, Shut, true);
		R.Add({TEXT("sight_no_liftable_rig_falls_back_to_traditional"), Out.Rig == 0 && Out.Kind == EBroadcastRig::Traditional && Out.Lift == 0.0 && Out.bInboard
			&& !Wall.bInboard && !Seen.bInboard});
		const FSightOut Low = Shoot(EStory::Pack, LowTall, true);
		const FSightOut LowOk = Shoot(EStory::Pack, Soft, true);
		R.Add({TEXT("sight_tall_low_rig_becomes_long_lens"), Low.Kind == EBroadcastRig::LongLens && Low.Lift == 0.0
			&& LowOk.Kind == EBroadcastRig::LowFixed && LowOk.Lift == 100.0});
		FShot A, B;
		A.Kind = B.Kind = ECamKind::Trackside;
		A.BroadcastRig = B.BroadcastRig = EBroadcastRig::LongLens;
		A.Cam = B.Cam = 3;
		A.Car = 1;
		B.Car = 2;
		const bool bSameLow = RaceCameraStabilizer::SameEye(A, B);
		B.SightLiftCm = 200.0;
		const bool bNeedsHigher = !RaceCameraStabilizer::SameEye(A, B);
		A.SightLiftCm = 300.0;
		R.Add({TEXT("sight_tripod_moves_only_when_subject_needs_higher_eye"), bSameLow && bNeedsHigher && RaceCameraStabilizer::SameEye(A, B)});
	}
	return R;
}

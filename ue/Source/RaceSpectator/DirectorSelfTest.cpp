#include "RaceDirectorV1.h"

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
	return R;
}

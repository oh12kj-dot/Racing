#include "RaceQualifying.h"
#include "FormulaRoster.h"
#include "GT3Roster.h"
#include "RaceLineup.h"
#include "RaceQualifyingBoard.h"
#include "RaceRoster.h"
#include "RaceSpectator.h"
#include "RaceSpectatorGameMode.h"
#include "RaceText.h"
#include "SimWorker.h"
#include "RoadSportRoster.h"
#include "SimAppOptions.h"

#include "Async/Async.h"
#include "CoreGlobals.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "GameFramework/PlayerController.h"
#include "HAL/PlatformMisc.h"
#include "HAL/PlatformTime.h"
#include "UnrealClient.h"
#include <atomic>

/** A qualifying being run: what the threads read, and what they write. */
struct FRaceQualifyingRun
{
	FSimRaceInputs Inputs; // not changed while the threads run
	int32 Cars = 0;
	std::atomic<int32> Next{0}, Done{0}, Error{SIM_OK};
	std::atomic<bool> Cancel{false};
	SimQualifyingAttack Attacks[SimMaxCars] = {};
	std::atomic<bool> Ready[SimMaxCars] = {}; // set after Attacks[car] is written
	TArray<TFuture<void>> Threads;
	double Started = 0.0;

	void Work()
	{
		for (int32 Car = Next++; Car < Cars && !Cancel; Car = Next++)
		{
			const char* const Venue = Inputs.VenueJson.empty() ? nullptr : Inputs.VenueJson.c_str();
			const SimCourse Course{Inputs.CatalogJson.c_str(), Inputs.TrackId.c_str(), Inputs.RulesJson.c_str()};
			const int32 Rc = Inputs.TrackId.empty()
				? sim_qualifying_attack(Inputs.TrackJson.c_str(), Inputs.SpecJson.c_str(), Inputs.PitJson.c_str(),
					Venue, &Inputs.Chosen, Inputs.bPersona ? 1 : 0, Inputs.RosterSeed, static_cast<uint32>(Car), &Attacks[Car])
				: sim_qualifying_attack_on_course(&Course, Inputs.TrackJson.c_str(), Inputs.SpecJson.c_str(), Inputs.PitJson.c_str(),
					Venue, &Inputs.Chosen, Inputs.bPersona ? 1 : 0, Inputs.RosterSeed, static_cast<uint32>(Car), &Attacks[Car]);
			if (Rc != SIM_OK) { Error = Rc; }
			Ready[Car].store(true, std::memory_order_release);
			++Done;
		}
	}
	void Join()
	{
		Cancel = true;
		for (TFuture<void>& Thread : Threads) { Thread.Wait(); }
		Threads.Reset();
	}
};

namespace
{
	FString TimeWords(uint64 Ticks) { return Ticks ? RaceText::LapClock(static_cast<double>(Ticks) / SimFrameHz) : FString(TEXT("NO TIME")); }

	FString ModelWords(ERaceClass Class, int32 Car)
	{
		const int32 Model = RaceLineup::ModelOf(Car);
		if (Class == ERaceClass::Formula)
		{
			const FormulaRoster::FTeam* Team = FormulaRoster::Find(Car);
			return FString::Printf(TEXT("F1  /  %s"), Team ? Team->Name : FormulaRoster::FictionalCar);
		}
		if (Class == ERaceClass::Road)
		{
			return FString::Printf(TEXT("ROAD  /  %s"), Model >= 0 && Model < RoadSportRoster::FamilyCount ? RoadSportRoster::DisplayNames[Model] : TEXT("Road Sport"));
		}
		return FString::Printf(TEXT("GT3  /  %s"), Model >= 0 && Model < UE_ARRAY_COUNT(GT3Roster::DisplayNames) ? GT3Roster::DisplayNames[Model] : TEXT("GT3"));
	}

	FQualifyingBoardData::FRow RowOf(ERaceClass Class, int32 Car)
	{
		FQualifyingBoardData::FRow Row;
		const FormulaRoster::FTeam* Team = Class == ERaceClass::Formula ? FormulaRoster::Find(Car) : nullptr;
		Row.Colour = Team ? Team->Colour : RaceRoster::LiveryOf(Car).Body;
		Row.Name = RaceRoster::Label(Car);
		Row.Model = ModelWords(Class, Car);
		return Row;
	}
}

FRaceQualifying::FRaceQualifying(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

FRaceQualifying::~FRaceQualifying()
{
	if (Run) { Run->Join(); }
}

bool FRaceQualifying::Begin(FSimRaceInputs& Inputs)
{
	bRan = bSkipped = bResult = bCaptured = false;
	Lines.Reset();
	Said = INDEX_NONE;
	if (Run) { return true; }
	const bool bAsked = Inputs.bFromSetup ? Host.Setup.Chosen.Qualifying != 0 : FSimAppOptions::Get().Qualifying.Get(FString()) == TEXT("on");
	if (!bAsked || Inputs.bPlayerDrive || Host.Run.bGarage) { return false; }
	if (!Inputs.bFromSetup)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP qualifying skipped: needs a configured race (the start menu or -SimAppRaceSetup=)"));
		return false;
	}
	Run = MakeUnique<FRaceQualifyingRun>();
	Run->Inputs = MoveTemp(Inputs);
	Run->Inputs.Chosen.conditions = &Run->Inputs.Conditions;
	Run->Cars = FMath::Min(RaceLineup::Num(), static_cast<int32>(SimMaxCars));
	Run->Started = FPlatformTime::Seconds();

	BoardSeconds = FMath::Clamp(FSimAppOptions::Get().QualifyingBoard.Get(10), 0, 60);
	ResultShownAt = 0.0;
	BoardFrame = ResultFrame = 0;
	ShownCount = -1;
	UGameViewportClient* Viewport = GetWorld() ? GetWorld()->GetGameViewport() : nullptr;
	// Unattended runs without the opening card have nobody to show a table to.
	if (Viewport && FSlateApplication::IsInitialized() && (Host.Screen.BroadcastIntro || FSimAppOptions::Get().QualifyingBoard.IsSet()))
	{
		SAssignNew(Board, SRaceQualifyingBoard).Visibility(EVisibility::HitTestInvisible);
		Viewport->AddViewportWidgetContent(Board.ToSharedRef(), 35);
		FSlateApplication::Get().SetAllUserFocusToGameViewport();
		ShowTimes();
	}

	const int32 Threads = FMath::Clamp(FPlatformMisc::NumberOfCoresIncludingHyperthreads() - 2, 1, Run->Cars);
	FRaceQualifyingRun* Job = Run.Get();
	for (int32 I = 0; I < Threads; ++I) { Run->Threads.Add(AsyncThread([Job]() { Job->Work(); }, 4 * 1024 * 1024)); }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying start cars=%d threads=%d board_s=%.0f"), Run->Cars, Threads, BoardSeconds);
	return true;
}

/** True once for an Enter meant for the table: pressed after it first appeared, and not Alt+Enter. */
bool FRaceQualifying::EnterPressed(const TCHAR* Stage)
{
	const APlayerController* PC = GetWorld() ? GetWorld()->GetFirstPlayerController() : nullptr;
	if (Board && !BoardFrame && Board->HasPainted()) { BoardFrame = GFrameCounter; }
	const bool bShown = !Board || (BoardFrame && GFrameCounter > BoardFrame);
	if (!bShown || Host.Screen.SettingsPanel || Host.Screen.StartMenuPrompt) { return false; }
	const bool bKey = PC && PC->WasInputKeyJustPressed(EKeys::Enter)
		&& !PC->IsInputKeyDown(EKeys::LeftAlt) && !PC->IsInputKeyDown(EKeys::RightAlt);
	const bool bAsIf = AsIfEnter == Stage;
	if (!bKey && !bAsIf) { return false; }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying enter stage=%s key=%d"), Stage, bKey ? 1 : 0);
	return true;
}

FRaceQualifying::EStep FRaceQualifying::TickRun()
{
	if (!Run) { return EStep::Idle; }
	if (!bResult)
	{
		if (!bSkipped && EnterPressed(TEXT("compute")))
		{
			bSkipped = true;
			TakeDown();
		}
		if (Board && ShownCount != Run->Done.load()) { ShowTimes(); }
		if (Run->Done.load() < Run->Cars) { return EStep::Busy; }
		for (TFuture<void>& Thread : Run->Threads) { Thread.Wait(); }
		Run->Threads.Reset();

		uint64 Ticks[SimMaxCars] = {};
		for (int32 Car = 0; Car < Run->Cars; ++Car) { Ticks[Car] = Run->Attacks[Car].lap_ticks; }
		uint8 Places[SimMaxCars] = {};
		uint32 Written = 0;
		SimRaceSetupV2& Race = Run->Inputs.Chosen;
		int32 Rc = Run->Error.load();
		if (Rc == SIM_OK) { Rc = sim_qualifying_grid(&Race, Ticks, static_cast<uint32>(Run->Cars), Places, SimMaxCars, &Written); }
		if (Rc != SIM_OK || Written != static_cast<uint32>(Run->Cars))
		{
			Run.Reset();
			TakeDown();
			Host.Fail(FString::Printf(TEXT("qualifying failed (%d)"), Rc), 3);
			return EStep::Busy;
		}
		Race.qualifying = 1;
		Race.grid_count = Written;
		FMemory::Memcpy(Race.grid_places, Places, Written);
		bRan = true;
		for (int32 Car = 0; Car < Run->Cars; ++Car)
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying car=%d lap_ticks=%llu grid=%d"), Car + 1, Ticks[Car], int32(Places[Car]) + 1);
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying done seconds=%.2f"), FPlatformTime::Seconds() - Run->Started);
		if (Board && BoardSeconds > 0.0 && !bSkipped)
		{
			ShowResult();
			bResult = true;
			ResultFrame = GFrameCounter;
			return EStep::Busy;
		}
		TakeDown();
	}
	// The result is on the screen before the race is built, which holds the picture for some seconds.
	else if (Board && GFrameCounter <= ResultFrame + 1) { return EStep::Busy; }
	return EStep::Ready;
}

FSimRaceInputs FRaceQualifying::TakeInputs()
{
	const TUniquePtr<FRaceQualifyingRun> Finished = MoveTemp(Run);
	return MoveTemp(Finished->Inputs);
}

bool FRaceQualifying::HoldsStart()
{
	if (!bResult || !Board) { return false; }
	const double Now = FPlatformTime::Seconds();
	if (ResultShownAt == 0.0) { ResultShownAt = Now; }
	Say(Now - ResultShownAt);
	if (!bCaptured && !CapturePath.IsEmpty() && Now - ResultShownAt >= 1.0)
	{
		FScreenshotRequest::RequestScreenshot(CapturePath, true, false);
		bCaptured = true;
		return true;
	}
	if (!bSkipped && EnterPressed(TEXT("board")))
	{
		bSkipped = true;
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying board closed by=enter after=%.2f"), Now - ResultShownAt);
		TakeDown();
		// One more frame: the press that closed the table is not the grid's "any key".
		return true;
	}
	if (Now - ResultShownAt < BoardSeconds) { return true; }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying board closed by=time after=%.2f"), Now - ResultShownAt);
	TakeDown();
	return false;
}

/** While the times come in: the cars in the order of their numbers. */
void FRaceQualifying::ShowTimes()
{
	ShownCount = Run->Done.load();
	FQualifyingBoardData Data;
	Data.Title = TEXT("QUALIFYING");
	Data.Footer = FString::Printf(TEXT("Timed laps  %d / %d          Enter: skip to the grid"), ShownCount, Run->Cars);
	for (int32 Car = 0; Car < Run->Cars; ++Car)
	{
		FQualifyingBoardData::FRow Row = RowOf(Host.Run.ClassOf(Car), Car);
		Row.Time = Run->Ready[Car].load(std::memory_order_acquire) ? TimeWords(Run->Attacks[Car].lap_ticks) : FString(TEXT("..."));
		Data.Rows.Add(MoveTemp(Row));
	}
	Board->Show(Data);
}

/** In grid order; position and gap are those inside the class. */
void FRaceQualifying::ShowResult()
{
	const SimRaceSetupV2& Race = Run->Inputs.Chosen;
	TArray<int32> ByPlace;
	ByPlace.Init(0, Run->Cars);
	for (int32 Car = 0; Car < Run->Cars; ++Car) { if (ByPlace.IsValidIndex(Race.grid_places[Car])) { ByPlace[Race.grid_places[Car]] = Car; } }
	TMap<ERaceClass, uint64> Best;
	for (int32 Car = 0; Car < Run->Cars; ++Car)
	{
		const uint64 Ticks = Run->Attacks[Car].lap_ticks;
		uint64& Fastest = Best.FindOrAdd(Host.Run.ClassOf(Car), 0);
		if (Ticks && (!Fastest || Ticks < Fastest)) { Fastest = Ticks; }
	}
	FQualifyingBoardData Data;
	Data.Title = TEXT("QUALIFYING RESULT");
	Data.Footer = TEXT("Enter: continue");
	TMap<ERaceClass, int32> Placed;
	for (const int32 Car : ByPlace)
	{
		const ERaceClass Class = Host.Run.ClassOf(Car);
		const uint64 Ticks = Run->Attacks[Car].lap_ticks;
		const int32 Place = ++Placed.FindOrAdd(Class, 0);
		FQualifyingBoardData::FRow Row = RowOf(Class, Car);
		Row.Place = FString::FromInt(Place);
		Row.Time = TimeWords(Ticks);
		if (Ticks && Place > 1) { Row.Gap = FString::Printf(TEXT("+%.3f"), static_cast<double>(Ticks - Best[Class]) / SimFrameHz); }
		if (Data.Rows.IsEmpty())
		{
			Data.Pole = FString::Printf(TEXT("POLE POSITION     %s     %s     %s"), *Row.Name, *Row.Model, *Row.Time);
		}
		Data.Rows.Add(MoveTemp(Row));
	}
	Board->Show(Data);
	WriteCommentary(ByPlace);
}

/** At most four lines, as subtitles only: there are no recorded voices for them yet. */
void FRaceQualifying::WriteCommentary(const TArray<int32>& ByPlace)
{
	Lines.Reset();
	if (FSimAppOptions::Get().bNoQualifyingCommentary || ByPlace.IsEmpty()) { return; }
	const ERaceClass Class = Host.Run.ClassOf(ByPlace[0]);
	TArray<int32> Field; // the class of the pole, in grid order
	for (const int32 Car : ByPlace) { if (Host.Run.ClassOf(Car) == Class) { Field.Add(Car); } }
	const uint64 Pole = Run->Attacks[Field[0]].lap_ticks;
	const auto Add = [this](FString English, FString Japanese) { Lines.Emplace(MoveTemp(English), MoveTemp(Japanese)); };
	if (Pole)
	{
		Add(FString::Printf(TEXT("Pole position for %s, a %s."), *RaceRoster::SubtitleEn(Field[0]), *TimeWords(Pole)),
			FString::Printf(TEXT("ポールポジションは%s。タイムは%s。"), *RaceRoster::SubtitleJa(Field[0]), *TimeWords(Pole)));
	}
	if (Field.Num() > 2 && Run->Attacks[Field[2]].lap_ticks)
	{
		Add(FString::Printf(TEXT("%s starts second, with %s third."), *RaceRoster::SubtitleEn(Field[1]), *RaceRoster::SubtitleEn(Field[2])),
			FString::Printf(TEXT("2番手は%s、3番手は%s。"), *RaceRoster::SubtitleJa(Field[1]), *RaceRoster::SubtitleJa(Field[2])));
	}
	const uint64 Second = Field.Num() > 1 ? Run->Attacks[Field[1]].lap_ticks : 0;
	if (Pole && Second && Second - Pole <= SimFrameHz / 10)
	{
		const double Gap = static_cast<double>(Second - Pole) / SimFrameHz;
		Add(FString::Printf(TEXT("Only %.3f of a second covers the front two."), Gap),
			FString::Printf(TEXT("上位2台の差はわずか%.3f秒。"), Gap));
	}
	for (const int32 Car : ByPlace)
	{
		if (Run->Attacks[Car].lap_ticks) { continue; }
		Add(FString::Printf(TEXT("No time on the board for %s."), *RaceRoster::SubtitleEn(Car)),
			FString::Printf(TEXT("%sはタイムを残せませんでした。"), *RaceRoster::SubtitleJa(Car)));
		break;
	}
}

/** The lines share the time the table is up. */
void FRaceQualifying::Say(double Since)
{
	if (Lines.IsEmpty() || BoardSeconds <= 0.0) { return; }
	const int32 Now = FMath::Min(Lines.Num() - 1, static_cast<int32>(Since / BoardSeconds * Lines.Num()));
	if (Now == Said) { return; }
	Said = Now;
	const bool bEnglish = Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English);
	const bool bJapanese = Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
	Board->Caption(bEnglish ? Lines[Now].Key : FString(), bJapanese ? Lines[Now].Value : FString());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP qualifying line=%d %s"), Now + 1, *Lines[Now].Key);
}

void FRaceQualifying::TakeDown()
{
	if (Board && GetWorld() && GetWorld()->GetGameViewport())
	{
		GetWorld()->GetGameViewport()->RemoveViewportWidgetContent(Board.ToSharedRef());
	}
	Board.Reset();
}

void FRaceQualifying::Stop()
{
	if (Run) { Run->Join(); Run.Reset(); }
	TakeDown();
}

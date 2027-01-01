#include "RaceSetupScreen.h"
#include "RaceSettingsWidgets.h"

#include "Framework/Application/SlateApplication.h"
#include "Input/Events.h"
#include "InputCoreTypes.h"
#include "Widgets/Input/SEditableTextBox.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/Layout/SScrollBox.h"
#include "Widgets/SBoxPanel.h"

using namespace RaceSettingsWidgets;

namespace
{
	const FLinearColor Gold(1.f, .72f, .36f);
	const FSlateColorBrush Marked(FLinearColor(.09f, .135f, .18f)), Unmarked(FLinearColor(0.f, 0.f, 0.f, 0.f));
	constexpr float NameWidth = 160.f;

	enum class EGroup : uint8
	{
#define RACE_ROW_GROUP(Id, Name) Id,
#include "RaceSetupTable.inl"
	};
	const TCHAR* const GroupNames[] = {
#define RACE_ROW_GROUP(Id, Name) TEXT(Name),
#include "RaceSetupTable.inl"
	};
	const TCHAR* const SlotActionNames[] = {TEXT("Load"), TEXT("Save"), TEXT("Rename"), TEXT("Delete")};

	TSharedRef<STextBlock> Words(TFunction<FString()> Text, TFunction<FLinearColor()> Color, int32 Size = 12)
	{
		return SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular", Size))
			.ColorAndOpacity_Lambda([Color = MoveTemp(Color)]() { return FSlateColor(Color()); })
			.Text_Lambda([Text = MoveTemp(Text)]() { return FText::FromString(Text()); });
	}
}

struct SRaceSetupScreen::FRow
{
	const TCHAR* Id;
	EKind Kind;
	EGroup Group;
	const TCHAR* Name;
	const TCHAR* Values;
	uint32 FRaceSetup::* Value; // null for the seed
	uint32 Min, Max;
};

TConstArrayView<SRaceSetupScreen::FRow> SRaceSetupScreen::Rows()
{
	static const FRow Table[] = {
#define RACE_ROW_CHOICE(Member, Group, Name, Values) {TEXT(#Member), EKind::Choice, EGroup::Group, TEXT(Name), TEXT(Values), &FRaceSetup::Member, 0, 0},
#define RACE_ROW_STEPPER(Member, Group, Name, Min, Max) {TEXT(#Member), EKind::Stepper, EGroup::Group, TEXT(Name), TEXT(""), &FRaceSetup::Member, Min, Max},
#define RACE_ROW_COUNTS(Member, Group, Name) {TEXT("Counts"), EKind::Counts, EGroup::Group, TEXT(Name), TEXT(""), &FRaceSetup::Member, 0, 0},
#define RACE_ROW_TOGGLE(Member, Group, Name) {TEXT(#Member), EKind::Toggle, EGroup::Group, TEXT(Name), TEXT("Off|On"), &FRaceSetup::Member, 0, 0},
#define RACE_ROW_FEATURE(Member, Group, Name, Persona) {TEXT(#Member), EKind::Feature, EGroup::Group, TEXT(Name), TEXT(""), nullptr, Persona, 0},
#define RACE_ROW_SERIES_ACTION(Member, Group, Name) {TEXT(#Member), EKind::SeriesAction, EGroup::Group, TEXT(Name), TEXT(""), nullptr, 0, 0},
#define RACE_ROW_TEXT(Member, Group, Name) {TEXT(#Member), EKind::Text, EGroup::Group, TEXT(Name), TEXT(""), nullptr, 0, 0},
#include "RaceSetupTable.inl"
	};
	return Table;
}

// ---- The setup

bool SRaceSetupScreen::IsShown(const FRow& Row) const
{
	if (Row.Kind == EKind::Counts) { return Setup().LineUp == FRaceSetup::ByModel; }
	if (Row.Value == &FRaceSetup::Mix) { return Setup().Class == FRaceSetup::Mixed; }
	return Row.Value != &FRaceSetup::LineUp || Setup().NumModels() > 0; // Formula cars are all the same
}

bool SRaceSetupScreen::IsOffered(const FRow& Row, int32 Value) const
{
	return Row.Value != &FRaceSetup::LineUp || Value != FRaceSetup::AutoThree || Setup().Class == FRaceSetup::GT3;
}

/** 0 when Next may be chosen: it can run, only its counts are unfinished, or the trouble was there before. */
uint32 SRaceSetupScreen::WhyNot(const FRaceSetup& Next) const
{
	const uint32 Why = RaceSetupRules::Reason(Next);
	return Why == RaceSetupRules::CountsDoNotAddUp || Why == Reason ? 0 : Why;
}

void SRaceSetupScreen::Change(TFunctionRef<void(FRaceSetup&)> Edit)
{
	PassingNote.Reset();
	bConfirmRestart = bConfirmNewSeries = false;
	AskedSlot = INDEX_NONE;
	const FRaceSetup Before = Setup();
	Edit(Setup());
	RaceSetupRules::Fit(Setup(), Before);
	Refresh();
}

void SRaceSetupScreen::Refresh()
{
	if (!(Shown == Setup())) { bConfirmRestart = bConfirmNewSeries = false; }
	Shown = Setup();
	Reason = RaceSetupRules::Reason(Shown);
	SummaryText = RaceSetupRules::Summary(Shown);
	WarningText = Reason ? RaceSetupRules::Words(Reason) : FString();
	SeriesRaces = Shown.Series && Actions.SeriesProgress ? Actions.SeriesProgress(SeriesText) : 0;
	if (!Shown.Series) SeriesText = TEXT("One independent race, with new drivers each time.");
	SimRaceSetupFacts Facts;
	const bool bFacts = RaceSetupRules::Facts(Shown, Facts);
	const auto Table = Rows();
	States.SetNum(Table.Num());
	for (int32 R = 0; R < Table.Num(); ++R)
	{
		const FRow& Row = Table[R];
		FState& State = States[R];
		State = FState();
		if (Row.Kind == EKind::Choice || Row.Kind == EKind::Toggle)
		{
			TArray<FString> Values;
			FString(Row.Values).ParseIntoArray(Values, TEXT("|"));
			for (int32 V = 0; V < Values.Num(); ++V)
			{
				FRaceSetup Next = Shown;
				Next.*Row.Value = V;
				RaceSetupRules::Fit(Next, Shown);
				// What the row's own choice puts right again (Fit) is not a choice here: ask for the value itself.
				Next.*Row.Value = V;
				const uint32 Why = Shown.*Row.Value == uint32(V) || !IsOffered(Row, V) ? 0 : WhyNot(Next);
				State.Reasons.Add(Why);
				if (Why && !State.bWarning)
				{
					State.bWarning = true;
					State.Note = Values[V] + TEXT(":  ") + RaceSetupRules::Words(Why);
				}
			}
		}
		if (Row.Kind == EKind::Feature)
			State.Note = Row.Min ? TEXT("Individual driving styles and ability; spectator only.") : TEXT("Incident reviews and official results; spectator only.");
		if (Row.Value == &FRaceSetup::MixedGrid)
		{
			const uint32 Why = Shown.Class != FRaceSetup::Mixed ? RaceSetupRules::MixedRacesOnly : !Shown.Qualifying ? RaceSetupRules::NeedsQualifying : 0;
			if (Why)
			{
				State.Reasons.Init(Why, State.Reasons.Num());
				State.Note = RaceSetupRules::Words(Why);
			}
		}
		if (Row.Value == &FRaceSetup::Qualifying) { State.Note = TEXT("One timed lap each sets the grid."); }
		if (Row.Value == &FRaceSetup::Abilities)
		{
			State.Note = TEXT("Each driver is strong at one thing and weak at another.");
			if (!Actions.FeatureRequested(true))
			{
				State.Reasons.Init(RaceSetupRules::NeedsQualifying, State.Reasons.Num()); // any reason: the row is dark
				State.Note = TEXT("Needs personality");
			}
		}
		if (State.bWarning || !bFacts) { continue; }
		if (Row.Value == &FRaceSetup::Track)
		{
			// The kind is left out: the names already fill most of the row.
			State.Note = RaceSetupRules::TrackNote(Shown.Track);
			const int32 Cut = State.Note.Find(TEXT(" \u00B7 "));
			if (Cut != INDEX_NONE) { State.Note.RightChopInline(Cut + 3); }
		}
		if (Row.Value == &FRaceSetup::Pit) { State.Note = RaceSetupRules::PitWords(Shown); }
        if (Row.Value == &FRaceSetup::Strategy)
        {
            if (!Shown.Strategy) State.Note = TEXT("Optional compound choices and team tactics. Off by default.");
            else
            {
                State.Note = RaceSetupRules::PitWords(Shown);
                if (Facts.pit == FRaceSetup::MandatoryStop && Shown.Laps >= 15 && !Shown.Weather && Shown.Class != FRaceSetup::Road)
                    State.Note += Shown.Class == FRaceSetup::Mixed ? TEXT(" / two compounds where required by class") : TEXT(" / two compounds");
                if (Facts.pit != FRaceSetup::NoStops && Shown.Laps >= 10) State.Note += TEXT(" / extra stops when beneficial");
                if (Shown.Weather || Shown.Class == FRaceSetup::Road) State.Note += TEXT(" / fixed tyre type");
            }
        }
		if (Row.Value == &FRaceSetup::Laps)
		{
			State.Note = Facts.fuel_plan ? TEXT("Tyres wear out, and cars start with different amounts of fuel") : Facts.tyre_wear ? TEXT("Tyres wear out during the race") : TEXT("");
		}
	}
}

void SRaceSetupScreen::Choose(int32 Row, uint32 Value)
{
	if (IsDark(Row, Value) || !IsOffered(Rows()[Row], Value)) { return; }
	Change([&](FRaceSetup& S) { S.*Rows()[Row].Value = Value; });
}

void SRaceSetupScreen::Step(int32 Row, int32 By)
{
	const FRow& R = Rows()[Row];
	FRaceSetup Next = Setup();
	Next.*R.Value = uint32(FMath::Clamp<int32>(int32(Next.*R.Value) + By, int32(R.Min), int32(R.Max)));
	const uint32 Why = WhyNot(Next);
	if (Why) { PassingNote = RaceSetupRules::Words(Why); return; }
	Change([&](FRaceSetup& S) { S.*R.Value = Next.*R.Value; });
}

void SRaceSetupScreen::StepCount(int32 Model, int32 By)
{
	Change([&](FRaceSetup& S)
	{
		if (Model >= S.NumModels()) { return; }
		uint8& Cars = S.Count(Model);
		// The last car stays: a line-up without any cars would be filled with the usual one again.
		if (By < 0 && S.CountedCars() <= 1) { return; }
		Cars = uint8(FMath::Clamp<int32>(Cars + By, 0, FRaceSetup::MostCars));
	});
}

void SRaceSetupScreen::SetSeedFixed(bool bFixed)
{
	if (bFixed == (Setup().Seed != 0)) { return; }
	Change([&](FRaceSetup& S) { S.Seed = bFixed ? uint64(FMath::RandRange(1, 999999)) : 0; });
}

void SRaceSetupScreen::ResetAll()
{
	Change([](FRaceSetup& S)
	{
		const TSharedPtr<FJsonObject> Source = S.Source;
		S = FRaceSetup();
		S.Source = Source;
	});
}

bool SRaceSetupScreen::CanActOnSlot(int32 Slot, int32 Action) const
{
	return Action == Save ? Reason == 0 : Actions.Kept(Slot).IsSet();
}

void SRaceSetupScreen::ActOnSlot(int32 Slot, int32 Action)
{
	if (!CanActOnSlot(Slot, Action)) { return; }
	bConfirmRestart = bConfirmNewSeries = false;
	PassingNote.Reset();
	const bool bKept = Actions.Kept(Slot).IsSet();
	const bool bAsk = Action == Delete || (Action == Save && bKept);
	if (bAsk && (AskedSlot != Slot || AskedAction != Action))
	{
		AskedSlot = Slot;
		AskedAction = Action;
		return;
	}
	AskedSlot = INDEX_NONE;
	switch (Action)
	{
	case Load: Actions.Take(Slot); Refresh(); break;
	case Save: Actions.Keep(Slot, bKept ? Actions.Kept(Slot)->Name : FString::Printf(TEXT("Race %d"), Slot + 1)); break;
	case Rename:
		RenamedSlot = Slot;
		if (NameBoxes[Slot]) { FSlateApplication::Get().SetKeyboardFocus(NameBoxes[Slot], EFocusCause::SetDirectly); NameBoxes[Slot]->SelectAllText(); }
		break;
	case Delete: Actions.Forget(Slot); break;
	default: break;
	}
}

bool SRaceSetupScreen::IsTyping() const
{
	const TSharedPtr<SWidget> Focused = FSlateApplication::Get().GetKeyboardFocusedWidget();
	return Focused && Focused->GetType() == TEXT("SEditableText");
}

/** Takes the keyboard back from a text field, which commits its text then. */
void SRaceSetupScreen::StopTyping(bool bKeepText)
{
	bDropText = !bKeepText;
	FSlateApplication::Get().SetKeyboardFocus(SharedThis(this), EFocusCause::SetDirectly);
	bDropText = false;
	RenamedSlot = INDEX_NONE;
}

// ---- The keyboard

void SRaceSetupScreen::StepStop(const FStop& At, int32 By)
{
	const auto Table = Rows();
	switch (At.Kind)
	{
	case EKind::Choice:
	case EKind::Toggle:
	{
		const int32 Num = States[At.Row].Reasons.Num();
		for (int32 V = int32(Setup().*Table[At.Row].Value) + By; V >= 0 && V < Num; V += By)
		{
			if (IsOffered(Table[At.Row], V) && !IsDark(At.Row, V)) { Choose(At.Row, V); return; }
		}
		break;
	}
	case EKind::Feature: ChooseFeature(Table[At.Row], By > 0); break;
	case EKind::Stepper: Step(At.Row, By); break;
	case EKind::Counts: StepCount(At.Item, By); break;
	case EKind::Text: SetSeedFixed(By > 0); break;
	case EKind::Slot: SlotAction = FMath::Clamp(SlotAction + By, 0, SlotActions - 1); AskedSlot = INDEX_NONE; break;
	default: break;
	}
}

void SRaceSetupScreen::ChooseFeature(const FRow& Row, bool bOn)
{
    bConfirmRestart = bConfirmNewSeries = false;
    if (Actions.SetFeature) Actions.SetFeature(Row.Min != 0,bOn);
    Refresh();
}

void SRaceSetupScreen::StartNewSeries()
{
    if (!Setup().Series || SeriesRaces<=0) return;
    if (!bConfirmNewSeries) { bConfirmNewSeries=true; return; }
    bConfirmNewSeries=false;
    if (Actions.NewSeries) Actions.NewSeries();
    Refresh();
}

void SRaceSetupScreen::ScrollSelected()
{
    if (!ScrollArea || !StopWidgets.IsValidIndex(Stop) || !StopWidgets[Stop] || !Stops.IsValidIndex(Stop)) return;
    const EKind Kind=Stops[Stop].Kind;
    if (Kind!=EKind::Start && Kind!=EKind::Back && Kind!=EKind::Reset)
        ScrollArea->ScrollDescendantIntoView(StopWidgets[Stop],true);
}

void SRaceSetupScreen::ShowSavedSetups()
{
    const int32 At=Stops.IndexOfByPredicate([](const FStop& S){ return S.Kind==EKind::Slot && S.Item==0; });
    if (At!=INDEX_NONE) { Stop=At; ScrollSelected(); }
}

void SRaceSetupScreen::StartSelected()
{
    Refresh(); // Re-check the actual chosen setup, not stale button state.
    if (Reason || !Actions.Start) { return; }
    if (Setup().Series && Actions.SeriesNeedsRestart && Actions.SeriesNeedsRestart() && !bConfirmRestart)
    {
        bConfirmRestart = true; // A second press is only for this exact choice.
        return;
    }
    bConfirmRestart = false;
    Actions.Start();
}

void SRaceSetupScreen::PressStop(const FStop& At)
{
	switch (At.Kind)
	{
	case EKind::Toggle: Choose(At.Row, Setup().*Rows()[At.Row].Value ? 0 : 1); break;
	case EKind::Feature: ChooseFeature(Rows()[At.Row], !Actions.FeatureRequested(Rows()[At.Row].Min != 0)); break;
	case EKind::SeriesAction: StartNewSeries(); break;
	case EKind::Text:
		SetSeedFixed(true);
		if (SeedBox) { FSlateApplication::Get().SetKeyboardFocus(SeedBox, EFocusCause::SetDirectly); SeedBox->SelectAllText(); }
		break;
	case EKind::Slot: ActOnSlot(At.Item, SlotAction); break;
	case EKind::Reset: ResetAll(); break;
	case EKind::Back: Actions.Close(); break;
	case EKind::Start: StartSelected(); break;
	default: break;
	}
}

FReply SRaceSetupScreen::OnKeyDown(const FGeometry&, const FKeyEvent& Event)
{
	if (Built != RowSet()) { RowBox->SetContent(MakeRows()); }
	const FKey Key = Event.GetKey();
	auto Hold = SharedThis(this); // Close lets go of the screen
	if (IsTyping())
	{
		if (Key == EKeys::Escape) { StopTyping(false); }
		return FReply::Handled();
	}
	if (Key == EKeys::Up || Key == EKeys::Down)
	{
		Stop = (Stop + (Key == EKeys::Up ? Stops.Num() - 1 : 1)) % Stops.Num();
		AskedSlot = INDEX_NONE;
		bConfirmRestart = bConfirmNewSeries = false;
		PassingNote.Reset();
		ScrollSelected();
		return FReply::Handled();
	}
    if (Key == EKeys::Home || Key == EKeys::End)
    {
        Stop = Key == EKeys::Home ? 0 : Stops.Num()-1;
        ScrollSelected();
        return FReply::Handled();
    }
	if (Key == EKeys::Left || Key == EKeys::Right) { StepStop(Stops[Stop], Key == EKeys::Left ? -1 : 1); return FReply::Handled(); }
	if (Event.IsRepeat()) { return FReply::Handled(); }
	if (Key == EKeys::Enter) { PressStop(Stops[Stop]); return FReply::Handled(); }
	if (Key == EKeys::Escape || Key == EKeys::C) { Actions.Close(); return FReply::Handled(); }
	return FReply::Unhandled();
}

void SRaceSetupScreen::Tick(const FGeometry& Geometry, double Now, float Delta)
{
	SCompoundWidget::Tick(Geometry, Now, Delta);
	if (!(Shown == Setup())) { Refresh(); }
	if (Built != RowSet()) { RowBox->SetContent(MakeRows()); }
}

// ---- The widgets

bool SRaceSetupScreen::IsOn(EKind Kind, int32 Row, int32 Item) const
{
	return Stops.IsValidIndex(Stop) && Stops[Stop].Kind == Kind && Stops[Stop].Row == Row && Stops[Stop].Item == Item;
}

TSharedRef<SWidget> SRaceSetupScreen::MakeStop(EKind Kind, int32 Row, int32 Item, TSharedRef<SWidget> Content)
{
	const TSharedRef<SBorder> Widget = SNew(SBorder).Padding(FMargin(8, 2))
		.BorderImage_Lambda([this, Kind, Row, Item]() -> const FSlateBrush* { return IsOn(Kind, Row, Item) ? &Marked : &Unmarked; })
		[Content];
	StopWidgets.SetNum(Stops.Num());
	StopWidgets.Last() = Widget;
	return Widget;
}

TSharedRef<SButton> SRaceSetupScreen::Button(const FString& Id, TFunction<FString()> Text, TFunction<bool()> On, TFunction<bool()> Usable, TFunction<void()> Click)
{
	const TSharedRef<SButton> Made = TextButton(10.f, MoveTemp(Text), MoveTemp(On), Usable,
		[this, Click = MoveTemp(Click)]() { if (IsTyping()) { StopTyping(true); } Click(); }, false, Lime);
	Buttons.Add(Id, {Made, Usable});
	return Made;
}

void SRaceSetupScreen::AddControls(int32 R, SHorizontalBox& Line)
{
	const FRow& Row = Rows()[R];
	const FString Id = Row.Id;
	const auto Always = []() { return true; };
	const auto Never = []() { return false; };
	const auto Add = [&Line](TSharedRef<SWidget> W, float After = 6.f) { Line.AddSlot().AutoWidth().VAlign(VAlign_Center).Padding(0, 0, After, 0)[W]; };
	if (Row.Kind == EKind::Choice)
	{
		TArray<FString> Values;
		FString(Row.Values).ParseIntoArray(Values, TEXT("|"));
		for (int32 V = 0; V < Values.Num(); ++V)
		{
			if (!IsOffered(Row, V)) { continue; }
			TFunction<FString()> Text = [Name = Values[V]]() { return Name; };
			if (Row.Value == &FRaceSetup::Pit && V == FRaceSetup::ByLaps)
			{
				Text = [this]() { return FString(Setup().Laps <= 5 ? TEXT("Default: none") : TEXT("Default: 1 stop")); };
			}
			Add(Button(Id + FString::FromInt(V), MoveTemp(Text), [this, &Row, V]() { return Setup().*Row.Value == uint32(V); },
				[this, R, V]() { return !IsDark(R, V); }, [this, R, V]() { Choose(R, V); }));
		}
	}
	else if (Row.Kind == EKind::Stepper)
	{
		Add(Button(Id + TEXT("-"), []() { return FString(TEXT("<")); }, Never, [this, &Row]() { return Setup().*Row.Value > Row.Min; }, [this, R]() { Step(R, -1); }));
		Add(SNew(SBox).WidthOverride(36).HAlign(HAlign_Center)[Words([this, &Row]() { return FString::FromInt(Setup().*Row.Value); }, []() { return Lime; }, 15)]);
		Add(Button(Id + TEXT("+"), []() { return FString(TEXT(">")); }, Never, [this, &Row]() { return Setup().*Row.Value < Row.Max; }, [this, R]() { Step(R, 1); }));
	}
	else if (Row.Kind == EKind::Toggle)
	{
		Add(Button(Id, [this, &Row]() { return FString(Setup().*Row.Value ? TEXT("On") : TEXT("Off")); }, [this, &Row]() { return Setup().*Row.Value != 0; },
			Always, [this, R, &Row]() { Choose(R, Setup().*Row.Value ? 0 : 1); }));
	}
	else if (Row.Kind == EKind::Feature)
	{
		const bool bPersona = Row.Min != 0;
		Add(Button(Id, [this,bPersona]() { return FString(Actions.FeatureRequested(bPersona) ? TEXT("On") : TEXT("Off")); },
			[this,bPersona]() { return Actions.FeatureRequested(bPersona); }, Always, [this,R,bPersona]() { ChooseFeature(Rows()[R],!Actions.FeatureRequested(bPersona)); }));
	}
	else if (Row.Kind == EKind::SeriesAction)
	{
		Add(Button(Id,[this]() { return FString(bConfirmNewSeries ? TEXT("Confirm reset") : TEXT("New series")); }, Never,
			[this]() { return Setup().Series && SeriesRaces > 0; }, [this]() { StartNewSeries(); }));
		Add(Words([this]() { return SeriesText; }, []() { return Muted; }));
	}
	else if (Row.Kind == EKind::Text)
	{
		Add(Button(Id + TEXT("0"), []() { return FString(TEXT("Random")); }, [this]() { return Setup().Seed == 0; }, Always, [this]() { SetSeedFixed(false); }));
		Add(Button(Id + TEXT("1"), []() { return FString(TEXT("Fixed")); }, [this]() { return Setup().Seed != 0; }, Always, [this]() { SetSeedFixed(true); }));
		SAssignNew(SeedBox, SEditableTextBox).MinDesiredWidth(200).Font(FCoreStyle::GetDefaultFontStyle("Regular", 13))
			.Visibility_Lambda([this]() { return Setup().Seed ? EVisibility::Visible : EVisibility::Hidden; })
			.Text_Lambda([this]() { return FText::FromString(FString::Printf(TEXT("%llu"), Setup().Seed)); })
			.OnTextCommitted_Lambda([this](const FText& Text, ETextCommit::Type How)
			{
				uint64 Seed = 0;
				if (How != ETextCommit::OnCleared && !bDropText)
				{
					if (FRaceSetup::SeedFromText(Text.ToString().TrimStartAndEnd(), Seed) && Seed) { Change([Seed](FRaceSetup& S) { S.Seed = Seed; }); }
					else { PassingNote = TEXT("A seed is a whole number from 1"); }
				}
				if (How == ETextCommit::OnEnter) { StopTyping(true); }
			});
		Add(SeedBox.ToSharedRef());
	}
}

TSharedRef<SWidget> SRaceSetupScreen::MakeCounts(int32 Row)
{
	const int32 Num = Setup().NumModels(), Columns = Num > 8 ? 3 : 2, Lines = FMath::DivideAndRoundUp(Num, Columns);
	const TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
	for (int32 C = 0; C < Columns; ++C)
	{
		const TSharedRef<SVerticalBox> Column = SNew(SVerticalBox);
		for (int32 M = C * Lines; M < FMath::Min(Num, (C + 1) * Lines); ++M)
		{
			Stops.Add({EKind::Counts, Row, M});
			const FString Id = FString::Printf(TEXT("Model%d"), M);
			const auto Never = []() { return false; };
			Column->AddSlot().AutoHeight()[MakeStop(EKind::Counts, Row, M, SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Label(Setup().ModelName(M), 12, Muted)]
				+ SHorizontalBox::Slot().AutoWidth()[Button(Id + TEXT("-"), []() { return FString(TEXT("<")); }, Never, [this, M]() { return CarsOf(M) > 0; }, [this, M]() { StepCount(M, -1); })]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(32).HAlign(HAlign_Center)
					[Words([this, M]() { return FString::FromInt(CarsOf(M)); }, []() { return Lime; }, 14)]]
				+ SHorizontalBox::Slot().AutoWidth()[Button(Id + TEXT("+"), []() { return FString(TEXT(">")); }, Never, []() { return true; }, [this, M]() { StepCount(M, 1); })])];
		}
		if (C == Columns - 1)
		{
			Column->AddSlot().AutoHeight().HAlign(HAlign_Right).Padding(0, 8, 8, 0)
				[Words([this]()
				{
					const int32 Rest = Setup().RestCars();
					return (Setup().Class == FRaceSetup::Mixed && Setup().Has(ERaceClass::Formula) ? FString::Printf(TEXT("F1: the other %d      "), Rest) : FString())
						+ FString::Printf(TEXT("total %d / %u"), Setup().CountedCars() + Rest, Setup().Cars);
				}, [this]() { return Reason == RaceSetupRules::CountsDoNotAddUp ? Gold : Lime; }, 13)];
		}
		Box->AddSlot().FillWidth(1.f).Padding(0, 0, 10, 0)[Column];
	}
	return Box;
}

TSharedRef<SWidget> SRaceSetupScreen::MakeSlot(int32 Slot)
{
	Stops.Add({EKind::Slot, INDEX_NONE, Slot});
	const TSharedRef<SHorizontalBox> Line = SNew(SHorizontalBox);
	Line->AddSlot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(22)[Label(*FString::FromInt(Slot + 1), 13, Muted, true)]];
	Line->AddSlot().AutoWidth().VAlign(VAlign_Center).Padding(0, 0, 10, 0)
	[
		SNew(SBox).WidthOverride(190)
		[
			SAssignNew(NameBoxes[Slot], SEditableTextBox).Font(FCoreStyle::GetDefaultFontStyle("Regular", 13))
			.IsReadOnly_Lambda([this, Slot]() { return RenamedSlot != Slot; })
			.Visibility_Lambda([this, Slot]() { return RenamedSlot == Slot ? EVisibility::Visible : EVisibility::HitTestInvisible; })
			.Text_Lambda([this, Slot]() { return FText::FromString(Actions.Kept(Slot) ? Actions.Kept(Slot)->Name : TEXT("empty")); })
			.OnTextCommitted_Lambda([this, Slot](const FText& Text, ETextCommit::Type How)
			{
				const FString Name = Text.ToString().TrimStartAndEnd().Left(40);
				if (RenamedSlot != Slot) { return; }
				if (How != ETextCommit::OnCleared && !bDropText && !Name.IsEmpty()) { Actions.Rename(Slot, Name); }
				RenamedSlot = INDEX_NONE;
				if (How == ETextCommit::OnEnter) { StopTyping(true); }
			})
		]
	];
	Line->AddSlot().FillWidth(1.f).VAlign(VAlign_Center)
		[Words([this, Slot]() { return Actions.Kept(Slot) ? RaceSetupRules::Summary(Actions.Kept(Slot)->Setup) : FString(); }, []() { return Muted; })];
	for (int32 A = 0; A < SlotActions; ++A)
	{
		Line->AddSlot().AutoWidth().Padding(6, 0, 0, 0)[Button(FString::Printf(TEXT("Slot%d%s"), Slot, SlotActionNames[A]),
			[this, Slot, A]() { return FString(AskedSlot == Slot && AskedAction == A ? TEXT("Press again") : SlotActionNames[A]); },
			[this, Slot, A]() { return IsOn(EKind::Slot, INDEX_NONE, Slot) && SlotAction == A; },
			[this, Slot, A]() { return CanActOnSlot(Slot, A); }, [this, Slot, A]() { ActOnSlot(Slot, A); })];
	}
	return MakeStop(EKind::Slot, INDEX_NONE, Slot, Line);
}

TSharedRef<SWidget> SRaceSetupScreen::MakeFooter()
{
	Stops.Add({EKind::Reset, INDEX_NONE, 0});
	Stops.Add({EKind::Back, INDEX_NONE, 0});
	Stops.Add({EKind::Start, INDEX_NONE, 0});
	const auto Always = []() { return true; };
	return SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Label(TEXT("Scroll / Up Down   |   Left Right: value   |   Enter: choose"), 12, Muted)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(0, 0, 8, 0)[Button(TEXT("SavedJump"), []() { return FString(TEXT("Saved setups")); },
			[]() { return false; }, Always, [this]() { ShowSavedSetups(); })]
		+ SHorizontalBox::Slot().AutoWidth().Padding(0, 0, 8, 0)[Button(TEXT("Reset"), []() { return FString(TEXT("Reset to default")); },
			[this]() { return IsOn(EKind::Reset, INDEX_NONE, 0); }, Always, [this]() { ResetAll(); })]
		+ SHorizontalBox::Slot().AutoWidth().Padding(0, 0, 8, 0)[Button(TEXT("Back"), []() { return FString(TEXT("Back")); },
			[this]() { return IsOn(EKind::Back, INDEX_NONE, 0); }, Always, [this]() { Actions.Close(); })]
		+ SHorizontalBox::Slot().AutoWidth()
		[MakeStop(EKind::Start, INDEX_NONE, 0, Button(TEXT("Start"),
			[this]() { return FString(bConfirmRestart ? TEXT("CONFIRM NEW SERIES") : TEXT("START RACE")); },
			[this]() { return Reason == 0; }, [this]() { return Reason == 0 && bool(Actions.Start); },
			[this]() { StartSelected(); }))];
}

TSharedRef<SWidget> SRaceSetupScreen::MakeRows()
{
	// The keyboard stays on its row when others come or go.
	const TOptional<FStop> Was = Stops.IsValidIndex(Stop) ? TOptional<FStop>(Stops[Stop]) : TOptional<FStop>();
	Stops.Reset();
	StopWidgets.Reset();
	Buttons.Reset();
	const TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	const auto Table = Rows();
	int32 Group = INDEX_NONE;
	const auto Head = [&Box](const TCHAR* Name) { Box->AddSlot().AutoHeight().Padding(8, 7, 0, 1)[Label(Name, 13, Lime, true)]; };
	for (int32 R = 0; R < Table.Num(); ++R)
	{
		const FRow& Row = Table[R];
		if (int32(Row.Group) != Group) { Group = int32(Row.Group); Head(GroupNames[Group]); }
		if (!IsShown(Row)) { continue; }
		if (Row.Kind == EKind::Counts)
		{
			Box->AddSlot().AutoHeight().Padding(24, 0, 0, 2)[MakeCounts(R)];
			continue;
		}
		Stops.Add({Row.Kind, R, 0});
		const TSharedRef<SHorizontalBox> Line = SNew(SHorizontalBox);
		Line->AddSlot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(NameWidth)[Label(Row.Name, 14, Paper)]];
		AddControls(R, *Line);
		Line->AddSlot().FillWidth(1.f).VAlign(VAlign_Center).Padding(8, 0, 0, 0)
			[Words([this, R]() { return States[R].Note; }, [this, R]() { return States[R].bWarning ? Gold : Muted; })];
		Box->AddSlot().AutoHeight()[MakeStop(Row.Kind, R, 0, Line)];
	}
	Head(TEXT("SAVED"));
	for (int32 S = 0; S < FRaceSetupFile::SlotCount; ++S) { Box->AddSlot().AutoHeight()[MakeSlot(S)]; }
	const TSharedRef<SWidget> Footer = MakeFooter();
	Stop = Was ? FMath::Max(0, Stops.IndexOfByPredicate([&Was](const FStop& S) { return S.Kind == Was->Kind && S.Row == Was->Row && S.Item == Was->Item; })) : 0;
	Built = RowSet();
	const TSharedRef<SVerticalBox> Frame = SNew(SVerticalBox)
		+ SVerticalBox::Slot().FillHeight(1.f).Padding(0,0,4,0)
		[SAssignNew(ScrollArea,SScrollBox).ScrollBarAlwaysVisible(true).ConsumeMouseWheel(EConsumeMouseWheel::Always)
			+ SScrollBox::Slot()[Box]]
		+ SVerticalBox::Slot().AutoHeight().Padding(8,9,0,0)[Footer];
	ScrollSelected();
	return Frame;
}

void SRaceSetupScreen::Construct(const FArguments&, FRaceSetupActions InActions)
{
	Actions = MoveTemp(InActions);
	Refresh();
	ChildSlot
	[
		SNew(SBorder).BorderImage(&Shade).Padding(20).HAlign(HAlign_Center).VAlign(VAlign_Center)
		[
			SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
			[
				SNew(SBox).WidthOverride(1440).HeightOverride(960)
				[
					SNew(SBorder).BorderImage(&Card).Padding(FMargin(20, 14))
					[
						SNew(SVerticalBox)
						+ SVerticalBox::Slot().AutoHeight().Padding(8, 0, 0, 0)
						[
							SNew(SHorizontalBox)
							+ SHorizontalBox::Slot().AutoWidth()[Label(TEXT("Race setup"), 28, Paper, true)]
							+ SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Right).VAlign(VAlign_Center)
							[Words([this]() { return SummaryText; }, []() { return Paper; }, 14)]
						]
						+ SVerticalBox::Slot().AutoHeight().Padding(8, 0, 0, 0)
						[Words([this]()
                        {
                            if (!WarningText.IsEmpty()) return WarningText;
                            if (bConfirmRestart) return FString(TEXT("This changes the series grid. Press again to keep the old points aside and start a new series."));
                            return !PassingNote.IsEmpty() ? PassingNote : Actions.Notice();
                        }, []() { return Gold; }, 13)]
						+ SVerticalBox::Slot().FillHeight(1.f).Padding(0,6,0,0)[SAssignNew(RowBox, SBox)[MakeRows()]]
					]
				]
			]
		]
	];
}

bool SRaceSetupScreen::RunFeatureInputCheck()
{
    const auto Click = [this](const TCHAR* Id)
    {
        const FButton* Found=Buttons.Find(Id);
        if (!Found || !Found->Usable()) return false;
        const auto Hold=Found->Widget;
        const FGeometry& G=Hold->GetCachedGeometry();
        const FVector2D Point=G.LocalToAbsolute(G.GetLocalSize()*.5f);
        return Hold->OnMouseButtonDown(G,FPointerEvent(0,Point,Point,TSet<FKey>{EKeys::LeftMouseButton},
            EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
    };
    const bool Persona=Actions.FeatureRequested(true), Penalty=Actions.FeatureRequested(false);
    const bool bEveryCombination=Click(TEXT("DriverPersonality")) && Actions.FeatureRequested(true)!=Persona && Actions.FeatureRequested(false)==Penalty
        && Click(TEXT("Penalties")) && Actions.FeatureRequested(true)!=Persona && Actions.FeatureRequested(false)!=Penalty
        && Click(TEXT("DriverPersonality")) && Actions.FeatureRequested(true)==Persona && Actions.FeatureRequested(false)!=Penalty
        && Click(TEXT("Penalties")) && Actions.FeatureRequested(true)==Persona && Actions.FeatureRequested(false)==Penalty;
    return bEveryCombination && (!Actions.FeatureRequested(true) || Click(TEXT("DriverPersonality")))
        && (Actions.FeatureRequested(false) || Click(TEXT("Penalties"))) && !Actions.FeatureRequested(true) && Actions.FeatureRequested(false);
}

bool SRaceSetupScreen::RunShowRulesCheck()
{
    const int32 At=Stops.IndexOfByPredicate([](const FStop& S){ return S.Kind==EKind::Feature; });
    if (At==INDEX_NONE) return false;
    Stop=At;
    if (ScrollArea && StopWidgets.IsValidIndex(At)) ScrollArea->ScrollDescendantIntoView(StopWidgets[At],true,EDescendantScrollDestination::TopOrLeft);
    return true;
}

FString SRaceSetupScreen::RunCheck()
{
	FString Wrong;
	const auto Expect = [&Wrong](bool bOk, const TCHAR* What) { if (!bOk) { Wrong += FString(Wrong.IsEmpty() ? TEXT("") : TEXT(", ")) + What; } };
	const auto Press = [this](const FKey& Key)
	{
		OnKeyDown(GetCachedGeometry(), FKeyEvent(Key, FModifierKeysState(), 0, false, 0, 0));
		if (Built != RowSet()) { RowBox->SetContent(MakeRows()); } // as the next Tick does
	};
	const auto Click = [this](const TCHAR* Id)
	{
		const FButton* Found = Buttons.Find(Id);
		if (!Found || !Found->Usable()) { return false; }
		const TSharedPtr<SButton> Hold = Found->Widget;
		const FGeometry& G = Hold->GetCachedGeometry();
		const FVector2D At = G.LocalToAbsolute(G.GetLocalSize() * .5f);
		const FPointerEvent Down(0, At, At, TSet<FKey>{EKeys::LeftMouseButton}, EKeys::LeftMouseButton, 0.f, FModifierKeysState());
		const bool bHandled = Hold->OnMouseButtonDown(G, Down).IsEventHandled();
		if (Built != RowSet()) { RowBox->SetContent(MakeRows()); }
		return bHandled;
	};
	const auto GoTo = [this, &Press](EKind Kind, const TCHAR* Id, int32 Item = 0)
	{
		for (int32 I = 0; I < Stops.Num(); ++I)
		{
			const FStop& S = Stops[Stop];
			if (S.Kind == Kind && S.Item == Item && (S.Row == INDEX_NONE || FCString::Strcmp(Rows()[S.Row].Id, Id) == 0)) { return true; }
			Press(EKeys::Down);
		}
		return false;
	};

	ResetAll();
	Expect(Setup() == FRaceSetup() && Reason == 0, TEXT("reset"));
	Expect(GoTo(EKind::Choice, TEXT("Class")), TEXT("reach class"));
	Press(EKeys::Right); Press(EKeys::Right);
	Expect(Setup().Class == FRaceSetup::Road, TEXT("class by key"));
	Press(EKeys::Right);
	Expect(Setup().Class == FRaceSetup::Mixed && Reason == 0 && !Click(TEXT("Series1")), TEXT("mixed by key, never a series"));
	Expect(Click(TEXT("LineUp2")) && Buttons.Contains(TEXT("Model21+")) && Setup().CountedCars() == 24 && Reason == 0, TEXT("both classes are counted"));
	Expect(Click(TEXT("Mix1")) && Setup().NumModels() == FRaceSetup::GT3Models && Setup().RestCars() == 12 && Reason == 0, TEXT("Formula takes the rest of the grid"));
	Expect(Click(TEXT("Class0")) && Setup().CountedCars() == 24 && Reason == 0, TEXT("counts are filled anew for another class"));
	Expect(Click(TEXT("LineUp0")) && Click(TEXT("Class2")), TEXT("back to road"));
	Expect(Click(TEXT("LineUp2")) && Setup().LineUp == FRaceSetup::ByModel && Setup().CountedCars() == 24 && Reason == 0, TEXT("own line-up starts from the usual cars"));
	Expect(Buttons.Contains(TEXT("Model16+")), TEXT("a row for every model"));
	Expect(GoTo(EKind::Counts, TEXT("Counts"), 0), TEXT("reach a count"));
	Press(EKeys::Right);
	Expect(Setup().CountedCars() == 25 && Reason == RaceSetupRules::CountsDoNotAddUp && !CanActOnSlot(0, Save) && !Click(TEXT("Start")), TEXT("invalid counts cannot be saved or started"));
	Press(EKeys::Left);
	Expect(Reason == 0, TEXT("counts add up again"));
	Expect(Click(TEXT("LineUp0")), TEXT("line-up auto"));
	Expect(GoTo(EKind::Stepper, TEXT("Cars")), TEXT("reach cars"));
	for (int32 I = 0; I < 30; ++I) { Press(EKeys::Left); }
	Expect(Setup().Cars == 1, TEXT("one car is the least"));
	for (int32 I = 0; I < 11; ++I) { Press(EKeys::Right); }
	Expect(Setup().Cars == 12, TEXT("twelve cars"));
	Expect(GoTo(EKind::Stepper, TEXT("Laps")), TEXT("reach laps"));
	for (int32 I = 0; I < 7; ++I) { Press(EKeys::Right); }
	Expect(Setup().Laps == 12 && RaceSetupRules::PitWords(Setup()).StartsWith(TEXT("One required stop")), TEXT("twelve laps have a stop"));
	Expect(Click(TEXT("Pit1")) && Setup().Pit == FRaceSetup::NoStops, TEXT("no stops"));
	Expect(Click(TEXT("Time3")) && Setup().Time == 3 && !Click(TEXT("Time4")), TEXT("time of day, night dark"));
	Expect(Click(TEXT("Weather1")) && Setup().Weather == 1, TEXT("rain"));
	Expect(Click(TEXT("Damage")) && Setup().Damage == 1, TEXT("damage"));
	Expect(Click(TEXT("Seed1")) && Setup().Seed != 0, TEXT("fixed seed"));
	Expect(Click(TEXT("SavedJump")) && Stops[Stop].Kind==EKind::Slot, TEXT("saved setups jump"));
	Expect(Click(TEXT("Slot0Save")) && Actions.Kept(0).IsSet() && Actions.Kept(0)->Setup == Setup(), TEXT("save"));
	const FRaceSetup Kept = Setup();
	Expect(Click(TEXT("Reset")) && !(Setup() == Kept), TEXT("reset by button"));
	Expect(Click(TEXT("Slot0Load")) && Setup() == Kept, TEXT("load"));
	Expect(Click(TEXT("Slot0Save")) && AskedSlot == 0, TEXT("saving over a kept race asks"));
	Expect(GoTo(EKind::Slot, TEXT(""), 0), TEXT("reach slot"));
	Press(EKeys::Right); Press(EKeys::Right); Press(EKeys::Right);
	Press(EKeys::Enter);
	Expect(Actions.Kept(0).IsSet(), TEXT("delete asks"));
	Press(EKeys::Enter);
	Expect(!Actions.Kept(0).IsSet(), TEXT("delete"));
	return Wrong;
}

bool SRaceSetupScreen::RunInvalidStartCheck()
{
    Refresh();
    const FButton* Start = Buttons.Find(TEXT("Start"));
    if (!Reason || !Start || Start->Usable() || Start->Widget->IsEnabled()) return false;
    const FRaceSetup Before = Setup();
    // Exercise the Enter handler too, not just the disabled mouse button.
    const int32 SavedStop = Stop;
    Stop = Stops.IndexOfByPredicate([](const FStop& S) { return S.Kind == EKind::Start; });
    if (!Stops.IsValidIndex(Stop)) { Stop = SavedStop; return false; }
    const bool bHandled = OnKeyDown(GetCachedGeometry(), FKeyEvent(EKeys::Enter,FModifierKeysState(),0,false,0,0)).IsEventHandled();
    Stop = SavedStop;
    return bHandled && Reason && Setup() == Before;
}

bool SRaceSetupScreen::RunStartInputCheck(uint32 Laps, bool bMouse, bool bRain, bool bDamage, uint32 Class)
{
    if (Laps < FRaceSetup::FewestLaps || Laps > FRaceSetup::MostLaps || Class > FRaceSetup::Road) return false;
    const auto Rebuild = [this]()
    {
        if (Built != RowSet()) { RowBox->SetContent(MakeRows()); }
    };
    const auto Press = [this, &Rebuild](const FKey& Key)
    {
        const bool bHandled = OnKeyDown(GetCachedGeometry(), FKeyEvent(Key,FModifierKeysState(),0,false,0,0)).IsEventHandled();
        Rebuild();
        return bHandled;
    };
    const auto Click = [this, &Rebuild](const FString& Id)
    {
        const FButton* Found = Buttons.Find(Id);
        if (!Found || !Found->Usable() || !Found->Widget->IsEnabled()) return false;
        const TSharedPtr<SButton> Hold = Found->Widget;
        const FGeometry& G = Hold->GetCachedGeometry();
        const FVector2D At = G.LocalToAbsolute(G.GetLocalSize()*.5f);
        const bool bHandled = Hold->OnMouseButtonDown(G,FPointerEvent(0,At,At,TSet<FKey>{EKeys::LeftMouseButton},
            EKeys::LeftMouseButton,0.f,FModifierKeysState())).IsEventHandled();
        Rebuild();
        return bHandled;
    };
    const auto GoTo = [this, &Press](EKind Kind, const TCHAR* Id)
    {
        for (int32 I=0; I<Stops.Num(); ++I)
        {
            const FStop& S = Stops[Stop];
            if (S.Kind==Kind && (S.Row==INDEX_NONE || FCString::Strcmp(Rows()[S.Row].Id,Id)==0)) return true;
            if (!Press(EKeys::Down)) return false;
        }
        return false;
    };
    if (bMouse)
    {
        if (!Click(FString(TEXT("Class"))+FString::FromInt(Class))) return false;
        for (int32 I=0; I<int32(FRaceSetup::MostLaps) && Setup().Laps!=Laps; ++I)
            if (!Click(Setup().Laps<Laps ? TEXT("Laps+") : TEXT("Laps-"))) return false;
        if (!Click(bRain ? TEXT("Weather1") : TEXT("Weather0"))) return false;
        if ((Setup().Damage!=0)!=bDamage && !Click(TEXT("Damage"))) return false;
    }
    else
    {
        if (!GoTo(EKind::Choice,TEXT("Class"))) return false;
        for (int32 I=0; I<4 && Setup().Class!=Class; ++I)
            if (!Press(Setup().Class<Class ? EKeys::Right : EKeys::Left)) return false;
        if (!GoTo(EKind::Stepper,TEXT("Laps"))) return false;
        for (int32 I=0; I<int32(FRaceSetup::MostLaps) && Setup().Laps!=Laps; ++I)
            if (!Press(Setup().Laps<Laps ? EKeys::Right : EKeys::Left)) return false;
        if (!GoTo(EKind::Choice,TEXT("Weather"))) return false;
        if ((Setup().Weather!=0)!=bRain && !Press(bRain ? EKeys::Right : EKeys::Left)) return false;
        if (!GoTo(EKind::Toggle,TEXT("Damage"))) return false;
        if ((Setup().Damage!=0)!=bDamage && !Press(EKeys::Enter)) return false;
    }
    if (Setup().Class!=Class || Setup().Laps!=Laps || (Setup().Weather!=0)!=bRain
        || (Setup().Damage!=0)!=bDamage || Reason) return false;
    return bMouse ? Click(TEXT("Start")) : GoTo(EKind::Start,TEXT("")) && Press(EKeys::Enter);
}

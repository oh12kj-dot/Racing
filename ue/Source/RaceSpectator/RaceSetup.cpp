#include "RaceSetup.h"
#include "RaceFiles.h"
#include "RaceSpectator.h"
#include "SimRecording.h"
#include "SimAppOptions.h"

#include "Dom/JsonObject.h"
#include "HAL/FileManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	const TCHAR* const ClassKeys[] = {TEXT("gt3"), TEXT("formula"), TEXT("road"), TEXT("mixed")};
	const TCHAR* const MixKeys[] = {TEXT("gt3_road"), TEXT("formula_gt3"), TEXT("formula_road"), TEXT("formula_gt3_road")};
	const TCHAR* const LineUpKeys[] = {TEXT("auto"), TEXT("auto_three"), TEXT("counts")};
	const TCHAR* const OrderKeys[] = {TEXT("usual"), TEXT("shuffled")};
	const TCHAR* const MixedGridKeys[] = {TEXT("qualifying"), TEXT("slow_first")};
	const TCHAR* const PitKeys[] = {TEXT("auto"), TEXT("none"), TEXT("optional"), TEXT("mandatory")};
	const TCHAR* const WeatherKeys[] = {TEXT("clear"), TEXT("rain")};
	const TCHAR* const GT3Keys[] = {TEXT("gt3_crest"), TEXT("gt3_flare"), TEXT("gt3_ridge"), TEXT("gt3_mesa"), TEXT("gt3_ion")};
	static_assert(UE_ARRAY_COUNT(GT3Keys) == FRaceSetup::GT3Models);

	const TCHAR* const WeatherKey = TEXT("conditions.weather_plan");
	const TCHAR* const TimeKey = TEXT("conditions.start_time");

	/** What the library reads of a circuit other than the default one; loaded once, the screen asks for every value it shows. */
	struct FCourseText
	{
		std::string Catalog, Id, Track, Rules;
		bool bLoaded = false;
		SimCourse Course() const { return {Catalog.c_str(), Id.c_str(), Rules.c_str()}; }
	};
	const FCourseText* CourseText(uint32 Index)
	{
		static FCourseText Texts[UE_ARRAY_COUNT(RaceFiles::Tracks)];
		// An older library has no check for a circuit: the delay-loaded call would not return.
		if (Index >= UE_ARRAY_COUNT(Texts) || sim_ffi_abi_version() < 14) { return nullptr; }
		FCourseText& Text = Texts[Index];
		if (!Text.bLoaded)
		{
			const FString Tracks = RaceFiles::SimAssetsDir() / TEXT("tracks");
			const FString Id = RaceFiles::Tracks[Index].Id;
			Text.Id = TCHAR_TO_UTF8(*Id);
			Text.bLoaded = RaceFiles::LoadUtf8(Tracks / TEXT("tracks.json"), Text.Catalog)
				&& RaceFiles::LoadUtf8(Tracks / (Id + TEXT(".track.json")), Text.Track)
				&& RaceFiles::LoadUtf8(Tracks / (Id + TEXT(".rules.json")), Text.Rules);
			if (!Text.bLoaded) { UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP race_setup: cannot read the files of circuit %s"), *Id); }
		}
		return Text.bLoaded ? &Text : nullptr;
	}

	// A missing key keeps the default; a value that is not in the list is an error.
	bool ReadWord(const FJsonObject& Json, const TCHAR* Key, TConstArrayView<const TCHAR*> Words, uint32& Out)
	{
		if (!Json.HasField(Key)) { return true; }
		FString Word;
		if (!Json.TryGetStringField(Key, Word)) { return false; }
		for (int32 I = 0; I < Words.Num(); ++I)
			if (Word == Words[I]) { Out = I; return true; }
		return false;
	}

	bool ReadNumber(const FJsonObject& Json, const TCHAR* Key, uint32 Least, uint32 Most, uint32& Out)
	{
		if (!Json.HasField(Key)) { return true; }
		double Value = 0.;
		if (!Json.TryGetNumberField(Key, Value) || Value != FMath::FloorToDouble(Value) || Value < Least || Value > Most) { return false; }
		Out = static_cast<uint32>(Value);
		return true;
	}

	bool ReadFlag(const FJsonObject& Json, const TCHAR* Key, uint32& Out)
	{
		if (!Json.HasField(Key)) { return true; }
		bool bValue = false;
		if (!Json.TryGetBoolField(Key, bValue)) { return false; }
		Out = bValue;
		return true;
	}

	bool ReadOptionalFlag(const FJsonObject& Json, const TCHAR* Key, TOptional<bool>& Out)
	{
		if (!Json.HasField(Key)) { return true; }
		bool Value = false;
		if (!Json.HasTypedField<EJson::Boolean>(Key) || !Json.TryGetBoolField(Key, Value)) { return false; }
		Out = Value;
		return true;
	}

	void WriteOptionalFlag(FJsonObject& Json, const TCHAR* Key, const TOptional<bool>& Value)
	{
		if (Value.IsSet()) { Json.SetBoolField(Key, Value.GetValue()); }
		else { Json.RemoveField(Key); }
	}

	bool ReadSeed(const FJsonObject& Json, uint64& Out)
	{
		if (!Json.HasField(TEXT("seed")) || Json.HasTypedField<EJson::Null>(TEXT("seed"))) { return true; }
		// A string: a JSON number cannot hold every seed.
		FString Text;
		return Json.TryGetStringField(TEXT("seed"), Text) && FRaceSetup::SeedFromText(Text, Out);
	}

	bool ReadCounts(const FJsonObject& Json, FRaceSetup& Out)
	{
		const TSharedPtr<FJsonObject>* Counts = nullptr;
		if (!Json.HasField(TEXT("counts"))) { return true; }
		if (!Json.TryGetObjectField(TEXT("counts"), Counts)) { return false; }
		for (const auto& Row : (*Counts)->Values)
		{
			const FString Model(Row.Key);
			uint32 Cars = 0;
			if (!ReadNumber(**Counts, *Model, 0, FRaceSetup::MostCars, Cars)) { return false; }
			uint8* Place = nullptr;
			for (int32 I = 0; I < FRaceSetup::GT3Models; ++I) { if (Model == GT3Keys[I]) { Place = &Out.GT3Counts[I]; } }
			for (int32 I = 0; I < FRaceSetup::RoadModels; ++I) { if (Model == RoadSportRoster::SpecNames[I]) { Place = &Out.RoadCounts[I]; } }
			if (!Place && Cars > 0) { return false; } // a car that this version does not have
			if (Place) { *Place = static_cast<uint8>(Cars); }
		}
		return true;
	}

	TSharedPtr<FJsonObject> Parse(const FString& Text)
	{
		TSharedPtr<FJsonObject> Json;
		return FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Json) ? Json : nullptr;
	}
}

bool FRaceSetup::SeedFromText(const FString& Text, uint64& Out)
{
	if (Text.IsEmpty() || Text.Len() > 20) { return false; }
	for (const TCHAR C : Text) { if (!FChar::IsDigit(C)) { return false; } }
	const uint64 Value = FCString::Strtoui64(*Text, nullptr, 10);
	if (FString::Printf(TEXT("%llu"), Value) != Text) { return false; }
	Out = Value;
	return true;
}

TConstArrayView<FRaceSetup::FTime> FRaceSetup::Times()
{
	static const FTime Table[] = {
		{TEXT("default"), MAX_uint32, TEXT("")},
		{TEXT("09:00"), 9 * 60, TEXT("morning")},
		{TEXT("13:00"), 13 * 60, TEXT("noon")},
		{TEXT("17:00"), 17 * 60, TEXT("sunset")},
		{TEXT("19:30"), 19 * 60 + 30, TEXT("")},
	};
	return Table;
}

bool FRaceSetup::Has(ERaceClass Of) const
{
	switch (Of)
	{
	case ERaceClass::GT3: return Class == GT3 || (Class == Mixed && Mix != FormulaRoad);
	case ERaceClass::Formula: return Class == Formula || (Class == Mixed && Mix != GT3Road);
	default: return Class == Road || (Class == Mixed && Mix != FormulaGT3);
	}
}

ERaceClass FRaceSetup::FirstClass() const
{
	return Has(ERaceClass::Formula) ? ERaceClass::Formula : Has(ERaceClass::GT3) ? ERaceClass::GT3 : ERaceClass::Road;
}

const TCHAR* FRaceSetup::ModelName(int32 Model) const
{
	return Model < GT3Rows() ? GT3Roster::DisplayNames[Model] : RoadSportRoster::DisplayNames[Model - GT3Rows()];
}

int32 FRaceSetup::CountedCars() const
{
	int32 Sum = 0;
	for (int32 I = 0; I < NumModels(); ++I) { Sum += Count(I); }
	return Sum;
}

void FRaceSetup::FitToClass()
{
	if (LineUp == AutoThree && Class != GT3) { LineUp = Auto; }
	if (Class == Mixed) { Cars = FMath::Max(Cars, Mix == FormulaGT3Road ? 3u : 2u); }
	if (Class != Formula) { return; }
	LineUp = Auto;
	Order = 0;
}

bool FRaceSetup::SameGrid(const FRaceSetup& O) const
{
	if (Track != O.Track || Class != O.Class || (Class == Mixed && Mix != O.Mix) || Cars != O.Cars || LineUp != O.LineUp || Order != O.Order) { return false; }
	for (int32 I = 0; LineUp == ByModel && I < NumModels(); ++I) { if (Count(I) != O.Count(I)) { return false; } }
	return true;
}

bool FRaceSetup::operator==(const FRaceSetup& O) const
{
	return SameGrid(O) && Laps == O.Laps && Pit == O.Pit && Weather == O.Weather && Time == O.Time && Damage == O.Damage && Strategy == O.Strategy && Abilities == O.Abilities
		&& Series == O.Series && Qualifying == O.Qualifying && MixedGrid == O.MixedGrid && Seed == O.Seed && DriverPersonality == O.DriverPersonality && Penalties == O.Penalties;
}

TSharedRef<FJsonObject> FRaceSetup::ToJson() const
{
	const TSharedRef<FJsonObject> Json = Source ? MakeShared<FJsonObject>(*Source) : MakeShared<FJsonObject>();
	Json->SetStringField(TEXT("class"), ClassKeys[Class]);
	// The default circuit is not written, so that its saved files stay as before.
	if (Track) { Json->SetStringField(TEXT("track"), RaceFiles::Tracks[Track].Id); }
	else { Json->RemoveField(TEXT("track")); }
	if (Class == Mixed) { Json->SetStringField(TEXT("mix"), MixKeys[Mix]); }
	Json->SetNumberField(TEXT("field_size"), Cars);
	Json->SetStringField(TEXT("lineup"), LineUpKeys[LineUp]);
	const TSharedRef<FJsonObject> Models = MakeShared<FJsonObject>();
	for (int32 I = 0; I < GT3Models; ++I) { if (GT3Counts[I]) { Models->SetNumberField(GT3Keys[I], GT3Counts[I]); } }
	for (int32 I = 0; I < RoadModels; ++I) { if (RoadCounts[I]) { Models->SetNumberField(RoadSportRoster::SpecNames[I], RoadCounts[I]); } }
	Json->SetObjectField(TEXT("counts"), Models);
	Json->SetStringField(TEXT("grid"), OrderKeys[Order]);
	Json->SetNumberField(TEXT("laps"), Laps);
	Json->SetStringField(TEXT("pit"), PitKeys[Pit]);
	const TSharedPtr<FJsonObject>* Before = nullptr;
	const TSharedRef<FJsonObject> Conditions = Source && Source->TryGetObjectField(TEXT("conditions"), Before)
		? MakeShared<FJsonObject>(**Before) : MakeShared<FJsonObject>();
	Conditions->SetStringField(WeatherKey, WeatherKeys[Weather]);
	Conditions->SetStringField(TimeKey, Times()[Time].Key);
	Json->SetObjectField(TEXT("conditions"), Conditions);
	Json->SetBoolField(TEXT("contact_damage"), Damage != 0);
	Json->SetBoolField(TEXT("strategy_v2"), Strategy != 0);
	Json->SetBoolField(TEXT("abilities"), Abilities != 0);
	if (Seed) { Json->SetStringField(TEXT("seed"), FString::Printf(TEXT("%llu"), Seed)); }
	else { Json->SetField(TEXT("seed"), MakeShared<FJsonValueNull>()); }
	Json->SetBoolField(TEXT("series"), Series != 0);
	Json->SetBoolField(TEXT("qualifying"), Qualifying != 0);
	Json->SetStringField(TEXT("mixed_grid"), MixedGridKeys[MixedGrid]);
	WriteOptionalFlag(*Json, TEXT("driver_personality"), DriverPersonality);
	WriteOptionalFlag(*Json, TEXT("penalties"), Penalties);
	return Json;
}

bool FRaceSetup::FromJson(const TSharedPtr<FJsonObject>& Json, FRaceSetup& Out)
{
	Out = FRaceSetup();
	if (!Json) { return false; }
	Out.Source = Json;
	if (Json->HasField(TEXT("track")))
	{
		FString Id;
		if (!Json->TryGetStringField(TEXT("track"), Id)) { return false; }
		Out.Track = UE_ARRAY_COUNT(RaceFiles::Tracks);
		for (uint32 I = 0; I < UE_ARRAY_COUNT(RaceFiles::Tracks); ++I) { if (Id == RaceFiles::Tracks[I].Id) { Out.Track = I; } }
		if (Out.Track == UE_ARRAY_COUNT(RaceFiles::Tracks)) { Out.Track = 0; return false; }
	}
	bool bOk = ReadWord(*Json, TEXT("class"), ClassKeys, Out.Class) && ReadWord(*Json, TEXT("mix"), MixKeys, Out.Mix)
		&& ReadNumber(*Json, TEXT("field_size"), 1, MostCars, Out.Cars)
		&& ReadWord(*Json, TEXT("lineup"), LineUpKeys, Out.LineUp) && ReadCounts(*Json, Out)
		&& ReadWord(*Json, TEXT("grid"), OrderKeys, Out.Order) && ReadNumber(*Json, TEXT("laps"), FewestLaps, MostLaps, Out.Laps)
		&& ReadWord(*Json, TEXT("pit"), PitKeys, Out.Pit) && ReadFlag(*Json, TEXT("contact_damage"), Out.Damage)
		&& ReadSeed(*Json, Out.Seed) && ReadFlag(*Json, TEXT("series"), Out.Series)
		&& ReadFlag(*Json, TEXT("qualifying"), Out.Qualifying) && ReadWord(*Json, TEXT("mixed_grid"), MixedGridKeys, Out.MixedGrid)
		&& ReadOptionalFlag(*Json, TEXT("driver_personality"), Out.DriverPersonality)
		&& ReadOptionalFlag(*Json, TEXT("penalties"), Out.Penalties)
		&& (!Json->HasField(TEXT("strategy_v2")) || (Json->HasTypedField<EJson::Boolean>(TEXT("strategy_v2")) && ReadFlag(*Json, TEXT("strategy_v2"), Out.Strategy)))
		&& (!Json->HasField(TEXT("abilities")) || (Json->HasTypedField<EJson::Boolean>(TEXT("abilities")) && ReadFlag(*Json, TEXT("abilities"), Out.Abilities)));
	const TSharedPtr<FJsonObject>* Conditions = nullptr;
	if (!bOk || !Json->HasField(TEXT("conditions"))) { return bOk; }
	if (!Json->TryGetObjectField(TEXT("conditions"), Conditions)) { return false; }
	TArray<const TCHAR*> TimeKeys;
	for (const FTime& T : Times()) { TimeKeys.Add(T.Key); }
	return ReadWord(**Conditions, WeatherKey, WeatherKeys, Out.Weather) && ReadWord(**Conditions, TimeKey, TimeKeys, Out.Time);
}

SimRaceSetupV2 RaceSetupRules::Native(const FRaceSetup& Setup, uint64 Seed, SimRaceConditions& Conditions)
{
	Conditions = {};
	Conditions.size = sizeof(Conditions);
	Conditions.weather = Setup.Weather;
	Conditions.start_minute = FRaceSetup::Times()[Setup.Time].Minute;
	SimRaceSetupV2 Out{};
	Out.size = sizeof(Out);
	Out.klass = Setup.Class;
	Out.mix = Setup.Mix;
	Out.field_size = Setup.Cars;
	Out.lineup = Setup.LineUp;
	Out.grid = Setup.Order;
	Out.total_laps = Setup.Laps;
	Out.pit = Setup.Pit;
	Out.contact_damage = Setup.Damage;
	Out.series = Setup.Series;
	Out.mixed_grid = Setup.MixedGrid;
	Out.arm = SIM_ARM_ALL;
	Out.follow_gap_dr = Out.follow_gap_geom = 1;
	Out.seed = Seed;
	static_assert(FRaceSetup::GT3Models <= UE_ARRAY_COUNT(Out.gt3_counts) && FRaceSetup::RoadModels <= UE_ARRAY_COUNT(Out.road_counts));
	// Counts of a class that does not race are kept on the screen, but are not part of this race.
	if (Setup.Has(ERaceClass::GT3)) { FMemory::Memcpy(Out.gt3_counts, Setup.GT3Counts, FRaceSetup::GT3Models); }
	if (Setup.Has(ERaceClass::Road)) { FMemory::Memcpy(Out.road_counts, Setup.RoadCounts, FRaceSetup::RoadModels); }
	Out.conditions = &Conditions;
	return Out;
}

bool RaceSetupRules::AbilitiesRequested(bool bSetupAsks)
{
	FString Forced;
	if (!FSimAppOptions::Get().Abilities.Read(Forced)) { return bSetupAsks; }
	return Forced.Equals(TEXT("on"), ESearchCase::IgnoreCase);
}

uint32 RaceSetupRules::Reason(const FRaceSetup& Setup)
{
	constexpr uint32 OutOfRange = 7;
	SimRaceConditions Conditions;
	const SimRaceSetupV2 Race = Native(Setup, Setup.Seed, Conditions);
	uint32 Why = 0;
	// Another circuit burns its own fuel: what fits on the default one may not fit there.
	if (Setup.Track == 0) { return sim_race_setup_check(&Race, sizeof(FSimFrame), &Why) == SIM_OK ? Why : OutOfRange; }
	const FCourseText* Text = CourseText(Setup.Track);
	if (!Text) { return OutOfRange; }
	const SimCourse Course = Text->Course();
	return sim_race_setup_check_on_course(&Course, Text->Track.c_str(), &Race, sizeof(FSimFrame), &Why) == SIM_OK ? Why : OutOfRange;
}

FString RaceSetupRules::Words(uint32 Why)
{
	if (Why == NeedsQualifying) { return TEXT("Needs qualifying"); }
	if (Why == MixedRacesOnly) { return TEXT("Mixed races only"); }
	return UTF8_TO_TCHAR(sim_race_setup_reason(Why));
}

bool RaceSetupRules::Facts(const FRaceSetup& Setup, SimRaceSetupFacts& Out)
{
	SimRaceConditions Conditions;
	const SimRaceSetupV2 Race = Native(Setup, Setup.Seed, Conditions);
	Out = {};
	if (Setup.Track == 0) { return sim_race_setup_facts(&Race, &Out) == SIM_OK; }
	const FCourseText* Text = CourseText(Setup.Track);
	if (!Text) { return false; }
	const SimCourse Course = Text->Course();
	return sim_race_setup_facts_on_course(&Course, Text->Track.c_str(), &Race, &Out) == SIM_OK;
}

TArray<RaceSetupRules::FCar> RaceSetupRules::Grid(const FRaceSetup& Setup, uint64 Seed)
{
	SimRaceConditions Conditions;
	const SimRaceSetupV2 Race = Native(Setup, Seed, Conditions);
	SimFieldSlot Slots[SimMaxCars];
	uint32 Written = 0;
	TArray<FCar> Out;
	if (sim_race_setup_field(&Race, Slots, SimMaxCars, &Written) != SIM_OK || Written > static_cast<uint32>(SimMaxCars)) { return Out; }
	for (uint32 I = 0; I < Written; ++I) { Out.Add({static_cast<ERaceClass>(Slots[I].klass), static_cast<int32>(Slots[I].model)}); }
	return Out;
}

void RaceSetupRules::FillCounts(FRaceSetup& Setup)
{
	if (Setup.CountedCars() > 0) { return; }
	FRaceSetup Usual = Setup;
	Usual.LineUp = FRaceSetup::Auto;
	Usual.Order = 0;
	for (const FCar& Car : Grid(Usual, 1))
	{
		const int32 Model = Setup.ModelIndex(Car.Class, Car.Model);
		if (Model >= 0 && Model < Setup.NumModels()) { ++Setup.Count(Model); }
	}
}

void RaceSetupRules::Fit(FRaceSetup& Setup, const FRaceSetup& Before)
{
	Setup.FitToClass();
	// Mixed classes share the grid, so the counts of one do not fit the other: they start anew. Between two single classes
	// each keeps its own counts, also unfinished ones.
	if ((Setup.Class == FRaceSetup::Mixed || Before.Class == FRaceSetup::Mixed) && (Setup.Class != Before.Class || Setup.Mix != Before.Mix))
	{
		FMemory::Memzero(Setup.GT3Counts);
		FMemory::Memzero(Setup.RoadCounts);
	}
	if (Setup.LineUp == FRaceSetup::ByModel) { FillCounts(Setup); }
}

FString RaceSetupRules::CarsTitle(uint32 Cars)
{
	return Cars == 1 ? FString(TEXT("1 CAR")) : FString::Printf(TEXT("%u CARS"), Cars);
}

FString RaceSetupRules::PitTitle(const FRaceSetup& Setup)
{
	SimRaceSetupFacts F;
	if (!Facts(Setup, F) || F.pit == FRaceSetup::NoStops) { return TEXT("NO PIT STOPS"); }
	// The window follows from the laps a class drives: two classes, two windows.
	if (Setup.Class == FRaceSetup::Mixed) { return F.pit == FRaceSetup::MandatoryStop ? TEXT("MANDATORY STOP   /   EACH CLASS IN ITS OWN WINDOW") : TEXT("OPTIONAL STOP"); }
	return FString::Printf(TEXT("%s   /   LAPS %u–%u"), F.pit == FRaceSetup::MandatoryStop ? TEXT("MANDATORY STOP") : TEXT("OPTIONAL STOP"), F.window_first, F.window_last);
}

FString RaceSetupRules::PitWords(const FRaceSetup& Setup)
{
	SimRaceSetupFacts F;
	if (!Facts(Setup, F)) { return FString(); }
	if (F.pit == FRaceSetup::NoStops) { return Setup.Laps <= 5 ? TEXT("Sprint  /  no pit stops") : TEXT("No pit stops"); }
	if (Setup.Class == FRaceSetup::Mixed) { return F.pit == FRaceSetup::MandatoryStop ? TEXT("One required stop  /  each class in its own window") : TEXT("Optional stop"); }
	return FString::Printf(TEXT("%s  /  laps %u-%u"), F.pit == FRaceSetup::MandatoryStop ? TEXT("One required stop") : TEXT("Optional stop"),
		F.window_first, F.window_last);
}

FString RaceSetupRules::TrackNote(uint32 Track)
{
	FString Text, Note;
	TSharedPtr<FJsonObject> Rules;
	if (FFileHelper::LoadFileToString(Text, *(RaceFiles::SimAssetsDir() / FString::Printf(TEXT("tracks/%s.rules.json"), RaceFiles::Tracks[Track].Id)))
		&& FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Rules) && Rules)
	{
		Rules->TryGetStringField(TEXT("description"), Note);
	}
	return Note;
}

FString RaceSetupRules::Summary(const FRaceSetup& Setup)
{
	static const TCHAR* const Classes[] = {TEXT("GT3"), TEXT("F1"), TEXT("ROAD SPORT")};
	static const TCHAR* const Pairs[] = {TEXT("GT3 + ROAD SPORT"), TEXT("F1 + GT3"), TEXT("F1 + ROAD SPORT"), TEXT("F1 + GT3 + ROAD SPORT")};
	FString Out = Setup.Class == FRaceSetup::Mixed ? Pairs[Setup.Mix] : Classes[Setup.Class];
	const auto Add = [&Out](const FString& Text) { Out += TEXT("  /  ") + Text; };
	if (Setup.Track) { Out = FString(RaceFiles::Tracks[Setup.Track].Name).ToUpper() + TEXT("  /  ") + Out; }
	if (Setup.Cars != FRaceSetup::MostCars) { Add(CarsTitle(Setup.Cars)); }
	if (Setup.LineUp == FRaceSetup::AutoThree) { Add(TEXT("THREE MODELS")); }
	if (Setup.LineUp == FRaceSetup::ByModel) { Add(TEXT("OWN LINE-UP")); }
	if (Setup.Order) { Add(TEXT("SHUFFLED")); }
	if (Setup.Qualifying) { Add(Setup.Class == FRaceSetup::Mixed && Setup.MixedGrid ? TEXT("QUALIFYING, SLOW CLASS FIRST") : TEXT("QUALIFYING")); }
	Add(FString::Printf(TEXT("%u LAPS"), Setup.Laps));
	if (Setup.Pit == FRaceSetup::NoStops) { Add(TEXT("NO STOPS")); }
	if (Setup.Pit == FRaceSetup::OptionalStops) { Add(TEXT("OPTIONAL STOP")); }
	if (Setup.Pit == FRaceSetup::MandatoryStop) { Add(TEXT("1 STOP")); }
	Add(Setup.Weather ? TEXT("LIGHT RAIN") : TEXT("CLEAR"));
	if (Setup.Time) { Add(FRaceSetup::Times()[Setup.Time].Key); }
	return Out;
}

bool FRaceSetupFile::KeepAside(const FString& Path)
{
	FString Text;
	if (!FFileHelper::LoadFileToString(Text, *Path)) { return false; }
	for (int32 N = 1; N < 1000; ++N)
	{
		const FString Aside = Path + (N == 1 ? FString(TEXT(".bad")) : FString::Printf(TEXT(".bad%d"), N));
		FString Kept;
		if (FFileHelper::LoadFileToString(Kept, *Aside, FFileHelper::EHashOptions::None, FILEREAD_Silent)) { if (Kept == Text) { return true; } continue; }
		return IFileManager::Get().Copy(*Aside, *Path, false) == COPY_OK;
	}
	return false;
}

void FRaceSetupFile::KeepOrProtect(const FString& Path)
{
	if (KeepAside(Path)) { return; }
	bOnlyCopy = true;
	Notice = TEXT("The saved race setup could not be read or copied. It is left as it is, and nothing is saved this time.");
}

FRaceSetupFile::ERead FRaceSetupFile::Read(const FString& Path, bool bKeepAside)
{
	*this = FRaceSetupFile();
	if (!IFileManager::Get().FileExists(*Path)) { return ERead::Missing; }
	FString Text;
	FFileHelper::LoadFileToString(Text, *Path);
	const TSharedPtr<FJsonObject> Json = Parse(Text);
	double Written = 0.;
	if (!Json || !Json->TryGetNumberField(TEXT("version"), Written) || Written < 1. || Written > Version)
	{
		Notice = Written > Version ? TEXT("The saved race setup is from a newer version. It was kept aside and the usual race is shown.")
			: TEXT("The saved race setup could not be read. It was kept aside and the usual race is shown.");
		if (bKeepAside) { KeepOrProtect(Path); }
		return ERead::Unreadable;
	}
	bool bWhole = true;
	const auto Take = [&bWhole](const TSharedPtr<FJsonObject>& From, FRaceSetup& To)
	{
		if (FRaceSetup::FromJson(From, To) && RaceSetupRules::Reason(To) == 0) { return true; }
		To = FRaceSetup();
		return bWhole = false;
	};
	const TSharedPtr<FJsonObject>* Object = nullptr;
	if (Json->HasField(TEXT("last"))) { Take(Json->TryGetObjectField(TEXT("last"), Object) ? *Object : nullptr, Last); }
	const TArray<TSharedPtr<FJsonValue>>* Rows = nullptr;
	if (Json->HasField(TEXT("slots")) && !Json->TryGetArrayField(TEXT("slots"), Rows)) { bWhole = false; }
	for (int32 I = 0; Rows && I < FMath::Min(Rows->Num(), SlotCount); ++I)
	{
		if (!(*Rows)[I] || (*Rows)[I]->IsNull()) { continue; }
		FSlot Slot;
		const TSharedPtr<FJsonObject>* Setup = nullptr;
		if (!(*Rows)[I]->TryGetObject(Object)) { bWhole = false; continue; }
		(*Object)->TryGetStringField(TEXT("name"), Slot.Name);
		if (Take((*Object)->TryGetObjectField(TEXT("setup"), Setup) ? *Setup : nullptr, Slot.Setup)) { Slots[I] = MoveTemp(Slot); }
	}
	if (bWhole) { return ERead::Whole; }
	Notice = TEXT("Part of the saved race setup is not available any more. A copy was kept and the usual race is shown there.");
	if (bKeepAside) { KeepOrProtect(Path); }
	return ERead::Partly;
}

bool FRaceSetupFile::Replace(const FString& Path, const FString& Text)
{
	const FString Draft = Path + TEXT(".tmp");
	IFileManager& Files = IFileManager::Get();
	Files.MakeDirectory(*FPaths::GetPath(Path), true);
	if (FFileHelper::SaveStringToFile(Text, *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM) && Files.Move(*Path, *Draft, true, true)) { return true; }
	Files.Delete(*Draft, false, false, true);
	UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP could not save %s"), *Path);
	return false;
}

TSharedPtr<FJsonObject> FRaceSetupFile::ObjectIn(const FString& Path)
{
	FString Text;
	return FFileHelper::LoadFileToString(Text, *Path, FFileHelper::EHashOptions::None, FILEREAD_Silent) ? Parse(Text) : nullptr;
}

FString FRaceSetupFile::OneLine(const FRaceSetup& Setup)
{
	const TSharedRef<FJsonObject> Json = MakeShared<FJsonObject>();
	Json->SetNumberField(TEXT("version"), Version);
	Json->SetObjectField(TEXT("last"), Setup.ToJson());
	FString Text;
	FJsonSerializer::Serialize(Json, TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Text));
	return Text;
}

bool FRaceSetupFile::Write(const FString& Path) const
{
	const TSharedRef<FJsonObject> Json = MakeShared<FJsonObject>();
	Json->SetNumberField(TEXT("version"), Version);
	Json->SetObjectField(TEXT("last"), Last.ToJson());
	TArray<TSharedPtr<FJsonValue>> Rows;
	for (const TOptional<FSlot>& Slot : Slots)
	{
		if (!Slot) { Rows.Add(MakeShared<FJsonValueNull>()); continue; }
		const TSharedRef<FJsonObject> Row = MakeShared<FJsonObject>();
		Row->SetStringField(TEXT("name"), Slot->Name);
		Row->SetObjectField(TEXT("setup"), Slot->Setup.ToJson());
		Rows.Add(MakeShared<FJsonValueObject>(Row));
	}
	Json->SetArrayField(TEXT("slots"), Rows);
	FString Text;
	return FJsonSerializer::Serialize(Json, TJsonWriterFactory<>::Create(&Text)) && Replace(Path, Text);
}

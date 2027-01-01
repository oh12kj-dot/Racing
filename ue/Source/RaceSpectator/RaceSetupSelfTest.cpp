#include "RaceSetupSelfTest.h"
#include "RaceSetup.h"
#include "RaceHud.h"

#include "Dom/JsonObject.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformFileManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"

FString RunRaceSetupSelfTest(const FString& Folder)
{
	using ERead = FRaceSetupFile::ERead;
	FString Wrong;
	const auto Expect = [&Wrong](bool bOk, const TCHAR* What) { if (!bOk) { Wrong += What; Wrong += TEXT("; "); } };
	const FString Dir = FPaths::Combine(Folder, TEXT("race_setup_test")), Path = FPaths::Combine(Dir, TEXT("RaceSetup.json"));
	IFileManager& Files = IFileManager::Get();
	Files.DeleteDirectory(*Dir, false, true);
	const auto Put = [&Path](const FString& Text) { FFileHelper::SaveStringToFile(Text, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM); };
	const auto Text = [](const FString& From) { FString Out; FFileHelper::LoadFileToString(Out, *From, FFileHelper::EHashOptions::None, FILEREAD_Silent); return Out; };
	const auto Has = [&Files](const FString& Name) { return Files.FileExists(*Name); };

	const FRaceSetup Usual;
	Expect(RaceSetupRules::Reason(Usual) == 0 && RaceSetupRules::Summary(Usual) == TEXT("GT3  /  5 LAPS  /  CLEAR"), TEXT("usual race"));
	Expect(RaceSetupRules::PitWords(Usual) == TEXT("Sprint  /  no pit stops"), TEXT("usual pit words"));
	FRaceSetup Eight = Usual;
	Eight.Laps = 8;
	Expect(RaceSetupRules::PitWords(Eight) == TEXT("One required stop  /  laps 3-5"), TEXT("eight laps pit words"));
	Expect(RaceSetupRules::PitTitle(Eight) == TEXT("MANDATORY STOP   /   LAPS 3–5"), TEXT("eight laps pit title"));
	Expect(RaceSetupRules::Grid(Usual, 1).Num() == 24, TEXT("usual grid"));

	// A circuit is checked with its own fuel burn: F1 for 30 laps fits the default one and not Hayakaze.
	FRaceSetup Long = Usual;
	Long.Class = FRaceSetup::Formula;
	Long.Laps = 30;
	Expect(RaceSetupRules::Reason(Long) == 0, TEXT("F1 for thirty laps on the default circuit"));
	Long.Track = 1;
	SimRaceSetupFacts LongFacts;
	Expect(RaceSetupRules::Reason(Long) == 6 && !RaceSetupRules::Facts(Long, LongFacts), TEXT("no F1 for thirty laps on Hayakaze"));
	Long.Laps = 5;
	Expect(RaceSetupRules::Reason(Long) == 0 && RaceSetupRules::Facts(Long, LongFacts), TEXT("F1 for five laps on Hayakaze"));

	// Everything different from the usual race, with the largest seed.
	FRaceSetup Own;
	Own.Class = FRaceSetup::Road;
	Own.Cars = 3;
	Own.LineUp = FRaceSetup::ByModel;
	Own.RoadCounts[RoadSportRoster::Zr1] = 1;
	Own.RoadCounts[RoadSportRoster::Charger] = 2;
	Own.Order = 1;
	Own.Laps = 15;
	Own.Pit = FRaceSetup::OptionalStops;
	Own.Weather = Own.Damage = Own.Series = 1;
	Own.Time = 3;
	Own.Seed = MAX_uint64;
	Expect(RaceSetupRules::Reason(Own) == 0, TEXT("own race can be run"));
	TArray<int32> Grid;
	for (const RaceSetupRules::FCar& Car : RaceSetupRules::Grid(Own, 7)) { Grid.Add(Car.Class == ERaceClass::Road ? Car.Model : INDEX_NONE); }
	Grid.Sort();
	Expect(Grid == TArray<int32>{RoadSportRoster::Zr1, RoadSportRoster::Charger, RoadSportRoster::Charger}, TEXT("own grid"));

	// Two classes: the faster one in front, both counts used, Formula as the rest.
	FRaceSetup Two;
	Two.Class = FRaceSetup::Mixed;
	Expect(RaceSetupRules::Reason(Two) == 0 && RaceSetupRules::Summary(Two) == TEXT("GT3 + ROAD SPORT  /  5 LAPS  /  CLEAR"), TEXT("mixed race"));
	const auto Pair = RaceSetupRules::Grid(Two, 1);
	Expect(Pair.Num() == 24 && Pair[0].Class == ERaceClass::GT3 && Pair[11].Class == ERaceClass::GT3 && Pair[12].Class == ERaceClass::Road, TEXT("mixed grid"));
	Two.Mix = FRaceSetup::FormulaRoad;
	Two.Cars = 4;
	Two.LineUp = FRaceSetup::ByModel;
	Two.RoadCounts[RoadSportRoster::Zr1] = 1;
	Expect(RaceSetupRules::Reason(Two) == 0 && Two.RestCars() == 3 && Two.FirstClass() == ERaceClass::Formula
		&& RaceSetupRules::Grid(Two, 1).Last() == RaceSetupRules::FCar{ERaceClass::Road, RoadSportRoster::Zr1}, TEXT("Formula and one road car"));
	FRaceSetup Three;
	Three.Class = FRaceSetup::Mixed;
	Three.Mix = FRaceSetup::FormulaGT3Road;
	const auto All = RaceSetupRules::Grid(Three, 1);
	Expect(RaceSetupRules::Reason(Three) == 0 && RaceSetupRules::Summary(Three) == TEXT("F1 + GT3 + ROAD SPORT  /  5 LAPS  /  CLEAR")
		&& All.Num() == 24 && All[0].Class == ERaceClass::Formula && All[7].Class == ERaceClass::Formula && All[8].Class == ERaceClass::GT3
		&& All[15].Class == ERaceClass::GT3 && All[16].Class == ERaceClass::Road, TEXT("three classes"));
	Three.Cars = 2;
	Three.FitToClass();
	Expect(Three.Cars == 3, TEXT("three classes need three cars"));
	FRaceSetup InSeries = Two;
	InSeries.Series = 1;
	Expect(RaceSetupRules::Reason(InSeries) == 2, TEXT("no series for two classes"));

	FRaceSetupFile File;
	Expect(File.Read(Path, true) == ERead::Missing && File.Last == Usual, TEXT("no file"));
	Expect(Usual.PersonaRequested(true) && Usual.PenaltiesRequested(true) && !Usual.PersonaRequested(false) && !Usual.PenaltiesRequested(false), TEXT("old setup uses launch defaults"));
	for (int32 Bits=0; Bits<8; ++Bits)
	{
		FRaceSetup Flags=Usual, Read;
		Flags.DriverPersonality=(Bits&1)!=0; Flags.Penalties=(Bits&2)!=0; Flags.Strategy=(Bits&4)!=0;
		Expect(FRaceSetup::FromJson(Flags.ToJson(), Read) && Read==Flags
			&& Read.PersonaRequested(true)==((Bits&1)!=0) && Read.PenaltiesRequested(true)==((Bits&2)!=0)
			&& Read.PersonaRequested(false)==((Bits&1)!=0) && Read.PenaltiesRequested(false)==((Bits&2)!=0), TEXT("independent explicit flags over launch defaults"));
	}
	for (uint32 Abilities=0; Abilities<2; ++Abilities)
	{
		FRaceSetup Flags=Usual, Read;
		Flags.Abilities=Abilities;
		Expect(FRaceSetup::FromJson(Flags.ToJson(), Read) && Read==Flags && Read.Abilities==Abilities, TEXT("abilities on and off"));
	}
	for (int32 Bits=0; Bits<4; ++Bits)
	{
		FRaceSetup Flags=Usual, Read;
		Flags.Qualifying=Bits&1; Flags.MixedGrid=(Bits>>1)&1;
		Expect(FRaceSetup::FromJson(Flags.ToJson(), Read) && Read==Flags && Read.Qualifying==Flags.Qualifying && Read.MixedGrid==Flags.MixedGrid, TEXT("qualifying on and off"));
	}
	{
		auto Old=Usual.ToJson(); Old->RemoveField(TEXT("qualifying")); Old->RemoveField(TEXT("mixed_grid"));
		FRaceSetup Read;
		Expect(FRaceSetup::FromJson(Old, Read) && Read.Qualifying==0 && Read.MixedGrid==0, TEXT("old setup qualifying off"));
	}
	// The names in the file are fixed: a saved race must stay the same race.
	const TCHAR* const Names[] = {TEXT("gt3_road"), TEXT("formula_gt3"), TEXT("formula_road"), TEXT("formula_gt3_road")};
	for (uint32 Mix=0; Mix<4; ++Mix)
	{
		FRaceSetup Mixed, Read;
		Mixed.Class=FRaceSetup::Mixed; Mixed.Mix=Mix;
		const auto Json=Mixed.ToJson();
		Expect(Json->GetStringField(TEXT("mix"))==Names[Mix] && FRaceSetup::FromJson(Json, Read) && Read.Mix==Mix, TEXT("mix names"));
		Json->RemoveField(TEXT("mix"));
		FRaceSetup Bare;
		Expect(FRaceSetup::FromJson(Json, Bare) && Bare.Mix==FRaceSetup::GT3Road, TEXT("no mix is GT3 and road"));
	}
	{
		// G: all, F1, GT3, road, all.
		const TArray<int32> Present={1, 0, 2};
		int32 Only=INDEX_NONE;
		TArray<int32> Seen;
		for (int32 I=0; I<4; ++I) { Only=RaceTower::NextClass(Present, Only); Seen.Add(Only); }
		Expect(Seen==TArray<int32>{1, 0, 2, INDEX_NONE}, TEXT("class filter goes round"));
	}
	auto Invalid=Usual.ToJson(); Invalid->SetStringField(TEXT("penalties"),TEXT("false"));
	FRaceSetup Unusable;
	Expect(!FRaceSetup::FromJson(Invalid,Unusable),TEXT("invalid optional flag"));
    auto Legacy=Usual.ToJson(); Legacy->RemoveField(TEXT("strategy_v2"));
    Expect(FRaceSetup::FromJson(Legacy,Unusable)&&Unusable.Strategy==0,TEXT("old setup strategy off"));
    Legacy->SetStringField(TEXT("strategy_v2"),TEXT("true"));
    Expect(!FRaceSetup::FromJson(Legacy,Unusable),TEXT("invalid strategy setting"));
	Own.DriverPersonality=false; Own.Penalties=true;
	File.Last = Own;
	File.Slots[1] = FRaceSetupFile::FSlot{TEXT("Two"), Two};
	File.Slots[2] = FRaceSetupFile::FSlot{TEXT("Évening 夜"), Usual};
	Expect(File.Write(Path), TEXT("write"));
	FRaceSetupFile Again;
	Expect(Again.Read(Path, true) == ERead::Whole && Again.Last == Own && !Again.Slots[0] && Again.Slots[1] && Again.Slots[1]->Setup == Two && Again.Slots[2] && Again.Slots[2]->Name == TEXT("Évening 夜")
		&& Again.Slots[2]->Setup == Usual && Again.Notice.IsEmpty(), TEXT("read back"));
	const FString Good = Text(Path);
	Expect(!Has(Path + TEXT(".tmp")) && !Has(Path + TEXT(".bad")), TEXT("no leftovers"));

	// Keys of later versions of the app go through this one.
	Put(Good.Replace(TEXT("\"conditions.weather_plan\""), TEXT("\"conditions.fog\": 3, \"conditions.weather_plan\"")).Replace(TEXT("\"field_size\": 3"), TEXT("\"field_size\": 3, \"drivers\": [1, 2]")));
	Expect(Again.Read(Path, true) == ERead::Whole && Again.Last == Own, TEXT("unknown keys are read over"));
	Again.Write(Path);
	Expect(Text(Path).Contains(TEXT("conditions.fog")) && Text(Path).Contains(TEXT("\"drivers\"")), TEXT("unknown keys are kept"));

	// A file cut short, one of a newer version, and one with a model that is gone.
	const FString Cut = Good.Left(Good.Len() / 2);
	Put(Cut);
	Expect(Again.Read(Path, true) == ERead::Unreadable && Again.Last == Usual && !Again.Notice.IsEmpty() && Text(Path + TEXT(".bad")) == Cut, TEXT("cut file"));
	Again.Read(Path, true);
	Expect(!Has(Path + TEXT(".bad2")), TEXT("the same file is kept aside once"));
	const FString Newer = Good.Replace(TEXT("\"version\": 1"), TEXT("\"version\": 2"));
	Put(Newer);
	Expect(Again.Read(Path, true) == ERead::Unreadable && Again.Notice.Contains(TEXT("newer")) && Text(Path + TEXT(".bad2")) == Newer
		&& Text(Path + TEXT(".bad")) == Cut, TEXT("newer file"));
	Put(Good.Replace(TEXT("road_charger70"), TEXT("road_gone")));
	Expect(Again.Read(Path, false) == ERead::Partly && Again.Last == Usual && Again.Slots[2] && !Has(Path + TEXT(".bad3")), TEXT("a gone model costs only its own race"));
	Put(Good.Replace(TEXT("\"laps\": 15"), TEXT("\"laps\": 31")));
	Expect(Again.Read(Path, false) == ERead::Partly && Again.Last == Usual, TEXT("laps out of range"));

	// Held by another program: neither read nor copied, so it must not be written over.
	Put(Good);
	{
		const TUniquePtr<IFileHandle> Held(FPlatformFileManager::Get().GetPlatformFile().OpenWrite(*Path, true, false));
		Expect(Held && Again.Read(Path, true) == ERead::Unreadable && Again.bOnlyCopy && Again.Last == Usual, TEXT("a file that cannot be opened"));
	}
	Expect(Again.Read(Path, true) == ERead::Whole && !Again.bOnlyCopy, TEXT("and is whole afterwards"));

	uint64 Seed = 5;
	Expect(!FRaceSetup::SeedFromText(TEXT("18446744073709551616"), Seed) && !FRaceSetup::SeedFromText(TEXT("-1"), Seed) && !FRaceSetup::SeedFromText(TEXT("007"), Seed)
		&& Seed == 5 && FRaceSetup::SeedFromText(TEXT("18446744073709551615"), Seed) && Seed == MAX_uint64, TEXT("seed text"));
	// The line of LastRaceSetup.txt is itself a setup file.
	Put(FRaceSetupFile::OneLine(Own));
	Expect(Again.Read(Path, false) == ERead::Whole && Again.Last == Own, TEXT("one line"));
	if (Wrong.IsEmpty()) { Files.DeleteDirectory(*Dir, false, true); } // otherwise the files show what happened
	return Wrong;
}

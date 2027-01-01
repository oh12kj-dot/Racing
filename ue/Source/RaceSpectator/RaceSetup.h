#pragma once
#include "CoreMinimal.h"
#include "sim_ffi.h"
#include "GT3Roster.h"
#include "RaceLineup.h"
#include "RoadSportRoster.h"

class FJsonObject;

/** The shape of a race as the viewer chooses it (docs/race-setup/2026-12-27/DESIGN-CONTRACT.md, chapter 1). The values are
 *  the ones of SimRaceSetupV2; what can be chosen together is asked of the simulation (RaceSetupRules), not written here. */
struct FRaceSetup
{
	enum EClass : uint32 { GT3, Formula, Road, Mixed };
	enum EMix : uint32 { GT3Road, FormulaGT3, FormulaRoad, FormulaGT3Road }; // the faster class first
	enum ELineUp : uint32 { Auto, AutoThree, ByModel };
	enum EPit : uint32 { ByLaps, NoStops, OptionalStops, MandatoryStop };
	static constexpr int32 GT3Models = UE_ARRAY_COUNT(GT3Roster::DisplayNames), RoadModels = RoadSportRoster::FamilyCount;
	static constexpr uint32 MostCars = 24, FewestLaps = 3, MostLaps = 30;

	uint32 Track = 0;       // RaceFiles::Tracks; missing in an older file: the default circuit
	uint32 Class = GT3;
	uint32 Mix = GT3Road;   // the classes of Mixed
	uint32 Cars = MostCars;
	uint32 LineUp = Auto;
	uint32 Order = 0;       // 1: shuffled by the seed
	uint32 Laps = 5;
	uint32 Pit = ByLaps;
	uint32 Weather = 0;     // 1: light rain
	uint32 Time = 0;        // row of Times()
	uint32 Damage = 0;
	uint32 Strategy = 0; // opt-in; missing old setups remain OFF
	uint32 Abilities = 0; // strong and weak abilities; missing in an older file: off
	uint32 Series = 0;
	uint32 Qualifying = 0; // 1: qualifying sets the grid; missing in an older file: off
	uint32 MixedGrid = 0;  // with qualifying and two classes: 1 the slower class in front
	// Missing in an older v1 setup: use the launch default; explicit false wins.
	TOptional<bool> DriverPersonality, Penalties;
	bool PersonaRequested(bool LaunchDefault) const { return DriverPersonality.IsSet() ? DriverPersonality.GetValue() : LaunchDefault; }
	bool PenaltiesRequested(bool LaunchDefault) const { return Penalties.IsSet() ? Penalties.GetValue() : LaunchDefault; }
	uint64 Seed = 0;        // 0: another race every time
	uint8 GT3Counts[GT3Models] = {};
	uint8 RoadCounts[RoadModels] = {};
	/** The object this was read from: keys that this version does not know go back into the file. */
	TSharedPtr<FJsonObject> Source;

	struct FTime
	{
		const TCHAR* Key;   // in the file
		uint32 Minute;      // SimRaceConditions::start_minute
		const TCHAR* Sun;   // -SimAppSunPath= of the same light, empty for the usual one
	};
	static TConstArrayView<FTime> Times();

	bool Has(ERaceClass Of) const;
	/** The faster class of two, or the only one. */
	ERaceClass FirstClass() const;
	/** The models that can be counted, the GT3 cars before the road cars. Formula cars are all the same. */
	int32 NumModels() const { return GT3Rows() + (Has(ERaceClass::Road) ? RoadModels : 0); }
	uint8& Count(int32 Model) { return Model < GT3Rows() ? GT3Counts[Model] : RoadCounts[Model - GT3Rows()]; }
	uint8 Count(int32 Model) const { return const_cast<FRaceSetup*>(this)->Count(Model); }
	const TCHAR* ModelName(int32 Model) const;
	/** Where Count finds a car of the grid; INDEX_NONE for a Formula car. */
	int32 ModelIndex(ERaceClass Of, int32 Model) const { return Of == ERaceClass::Formula ? INDEX_NONE : Of == ERaceClass::GT3 ? Model : GT3Rows() + Model; }
	int32 CountedCars() const;
	/** The Formula cars beside counted ones: the rest of the grid. */
	int32 RestCars() const { return Class == Mixed && Has(ERaceClass::Formula) ? FMath::Max(0, int32(Cars) - CountedCars()) : 0; }
	/** After the class has changed: the choices the new class does not have go back to the usual ones. */
	void FitToClass();
	/** Same cars on the same places: a series goes on only with those. */
	bool SameGrid(const FRaceSetup& Other) const;
	bool operator==(const FRaceSetup& Other) const;

	TSharedRef<FJsonObject> ToJson() const;
	/** False when a value is missing its meaning in this version (a model that is gone); Out is then not to be used. */
	static bool FromJson(const TSharedPtr<FJsonObject>& Json, FRaceSetup& Out);
	/** Digits only, without leading zeros. */
	static bool SeedFromText(const FString& Text, uint64& Out);

private:
	int32 GT3Rows() const { return Has(ERaceClass::GT3) ? GT3Models : 0; }
};

/** The simulation's answers about a setup. SimLibrary::Load() must have succeeded. */
namespace RaceSetupRules
{
	/** The native form. Conditions belongs to the caller and must live as long as the setup is used. */
	/** `-SimAppAbilities=on|off` for this run, else what the setup asks. */
	bool AbilitiesRequested(bool bSetupAsks);
	SimRaceSetupV2 Native(const FRaceSetup& Setup, uint64 Seed, SimRaceConditions& Conditions);
	/** 0 when the race can be started, or the number of the reason. */
	uint32 Reason(const FRaceSetup& Setup);
	FString Words(uint32 Reason);
	/** The usual cars as counts, for a class whose counts are still empty: the viewer changes them from there. */
	void FillCounts(FRaceSetup& Setup);
	/** After Setup was changed from Before: what the new class does not have goes back to the usual, and counts that
	 *  belong to the classes before are filled anew. */
	void Fit(FRaceSetup& Setup, const FRaceSetup& Before);
	/** False when the race cannot be started. */
	bool Facts(const FRaceSetup& Setup, SimRaceSetupFacts& Out);
	struct FCar { ERaceClass Class; int32 Model; bool operator==(const FCar&) const = default; };
	/** The cars of the grid, pole first. Empty when the race cannot be started. */
	TArray<FCar> Grid(const FRaceSetup& Setup, uint64 Seed);

	constexpr uint32 CountsDoNotAddUp = 3; // the one reason that is still being worked on, not a wrong choice
	// The screen's own reasons, for choices that have no meaning yet.
	constexpr uint32 NeedsQualifying = 1000, MixedRacesOnly = 1001;

	/** "GT3  /  12 LAPS  /  1 STOP  /  CLEAR": what is usual is left out, so today's races read as before. */
	/** One line on what the circuit is like (its rules file); empty if it cannot be read. */
	FString TrackNote(uint32 Track);
	FString Summary(const FRaceSetup& Setup);
	/** "One required stop  /  laps 3-5". */
	FString PitWords(const FRaceSetup& Setup);
	/** "MANDATORY STOP   /   LAPS 3-5", for the opening card. */
	FString PitTitle(const FRaceSetup& Setup);
	/** "24 CARS". */
	FString CarsTitle(uint32 Cars);
}

/** Saved/RaceSetup.json: the last race and five kept ones. */
struct FRaceSetupFile
{
	static constexpr int32 Version = 1, SlotCount = 5;
	struct FSlot { FString Name; FRaceSetup Setup; };

	FRaceSetup Last;
	TOptional<FSlot> Slots[SlotCount];
	FString Notice;         // a line for the screen when something could not be read
	bool bOnlyCopy = false; // what was not understood exists only in the file itself: writing over it would lose it

	enum class ERead : uint8 { Missing, Whole, Partly, Unreadable };
	/** Reads Path. What cannot be used is left at its default; bKeepAside keeps the file (or a copy) as .bad first. */
	ERead Read(const FString& Path, bool bKeepAside);
	/** Written beside the file and then put in its place. */
	bool Write(const FString& Path) const;
	/** Setup as the file of a single race, on one line. */
	static FString OneLine(const FRaceSetup& Setup);
	/** The object in the file at Path, or null. */
	static TSharedPtr<FJsonObject> ObjectIn(const FString& Path);
	/** Writes Text to Path by way of a draft, so a crash leaves the old file or the new one. */
	static bool Replace(const FString& Path, const FString& Text);
	/** Path.bad, .bad2, ...: never over an older one, and none when the same text is kept already. False: could not write. */
	static bool KeepAside(const FString& Path);

private:
	void KeepOrProtect(const FString& Path);
};

/** How the app was started, which decides where the setup of the race comes from (contract, chapter 7). */
enum class ERaceLaunch : uint8 { Garage, MenuTest, SetupFile, Menu, Direct };

constexpr ERaceLaunch RaceLaunchOf(bool bGarage, bool bMenuTest, bool bSetupFile, bool bMenu)
{
	return bGarage ? ERaceLaunch::Garage : bMenuTest ? ERaceLaunch::MenuTest : bSetupFile ? ERaceLaunch::SetupFile
		: bMenu ? ERaceLaunch::Menu : ERaceLaunch::Direct;
}
static_assert(RaceLaunchOf(true, true, true, true) == ERaceLaunch::Garage);
static_assert(RaceLaunchOf(false, true, true, true) == ERaceLaunch::MenuTest);
static_assert(RaceLaunchOf(false, false, true, true) == ERaceLaunch::SetupFile);
static_assert(RaceLaunchOf(false, false, false, true) == ERaceLaunch::Menu);
static_assert(RaceLaunchOf(false, false, false, false) == ERaceLaunch::Direct);

#include "RaceSetupDesk.h"
#include "RaceFiles.h"
#include "RaceSpectator.h"
#include "SimAppOptions.h"

#include "Misc/ConfigCacheIni.h"
#include "Misc/Paths.h"

void FRaceSetupDesk::Use(bool bUse)
{
	// Measurements with another preset keep the old way in; a setup is a race of the product.
	uint32 Preset = SIM_PRESET_APP;
	FSimAppOptions::Get().Preset.Read(Preset);
	bInUse = bUse && Preset == SIM_PRESET_APP;
}

bool FRaceSetupDesk::Open(ERaceLaunch InLaunch, bool bGiven, const FString& TestFile, FString& Error)
{
	const FSimAppOptions& Options = FSimAppOptions::Get();
	Launch = InLaunch;
	bInUse = false;
	FString Given;
	if (bGiven && Launch != ERaceLaunch::Menu && Options.RaceSetup.Read(Given))
	{
		// Somebody else's file: read only, and never a different race than the one that was asked for.
		const FRaceSetupFile::ERead Read = File.Read(Given, false);
		if (Read != FRaceSetupFile::ERead::Whole)
		{
			Error = FString::Printf(TEXT("the race setup %s %s"), *Given,
				Read == FRaceSetupFile::ERead::Missing ? TEXT("was not found") : TEXT("cannot be used"));
			return false;
		}
	}
	if (Launch == ERaceLaunch::MenuTest) { Path = TestFile; }
	if (Launch == ERaceLaunch::Menu)
	{
		Path = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("RaceSetup.json"));
		if (File.Read(Path, true) == FRaceSetupFile::ERead::Missing && GConfig)
		{
			// The first time: whether races count for a series was kept in the settings until now.
			bool bSeries = false;
			GConfig->GetBool(TEXT("RaceSpectator.Series"), TEXT("On"), bSeries, GGameUserSettingsIni);
			File.Last.Series = bSeries;
		}
	}
	if (File.bOnlyCopy) { Path.Reset(); }
	Chosen = File.Last;
	ApplyOptions();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP race_setup launch=%d file=%s setup=%s"), int32(Launch), Given.IsEmpty() ? *Path : *Given, *RaceSetupRules::Summary(Chosen));
	return true;
}

void FRaceSetupDesk::ApplyOptions()
{
	const FSimAppOptions& Options = FSimAppOptions::Get();
	bGivenSeed = Options.Seed.Read(Chosen.Seed);
	if ((bGivenSeries = Options.Series.IsSet())) { Chosen.Series = 1; }
	if (Launch == ERaceLaunch::MenuTest) { return; }
	FString Word;
	if ((bGivenQualifying = Options.Qualifying.Read(Word) && (Word == TEXT("on") || Word == TEXT("off")))) { Chosen.Qualifying = Word == TEXT("on"); }
	if ((bGivenMixedGrid = Options.MixedGrid.Read(Word) && (Word == TEXT("qualifying") || Word == TEXT("slow_first")))) { Chosen.MixedGrid = Word == TEXT("slow_first"); }
	if (Options.Track.Read(Word))
	{
		for (uint32 I = 0; I < UE_ARRAY_COUNT(RaceFiles::Tracks); ++I) { if (Word == RaceFiles::Tracks[I].Id) { Chosen.Track = I; bGivenTrack = true; } }
		if (!bGivenTrack) { UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP SimAppTrack: no circuit %s"), *Word); }
	}
	if ((bGivenRain = Options.bLightRain)) { Chosen.Weather = 1; }
	if ((bGivenDamage = Options.bContactDamage)) { Chosen.Damage = 1; }
	uint32 Mixed = 0;
	if (Options.Mixed.Read(Mixed) && Chosen.Class == FRaceSetup::GT3 && (Mixed == 2 || Mixed == 3))
	{
		bGivenLineUp = true;
		Chosen.LineUp = Mixed == 2 ? FRaceSetup::AutoThree : FRaceSetup::Auto;
	}
	FString Sun;
	if (Options.SunPath.Read(Sun))
	{
		bGivenTime = true;
		Chosen.Time = 0;
		for (int32 I = 1; I < FRaceSetup::Times().Num(); ++I) { if (Sun.Equals(FRaceSetup::Times()[I].Sun, ESearchCase::IgnoreCase)) { Chosen.Time = I; } }
	}
	if (Launch == ERaceLaunch::SetupFile) { Options.Laps.Read(Chosen.Laps); }
}

void FRaceSetupDesk::Remember()
{
	if (!bInUse) { return; }
	FRaceSetup Kept = Chosen;
	if (bGivenTrack) { Kept.Track = File.Last.Track; }
	if (bGivenRain) { Kept.Weather = File.Last.Weather; }
	if (bGivenDamage) { Kept.Damage = File.Last.Damage; }
	if (bGivenSeed) { Kept.Seed = File.Last.Seed; }
	if (bGivenSeries) { Kept.Series = File.Last.Series; }
	if (bGivenQualifying) { Kept.Qualifying = File.Last.Qualifying; }
	if (bGivenMixedGrid) { Kept.MixedGrid = File.Last.MixedGrid; }
	if (bGivenTime) { Kept.Time = File.Last.Time; }
	if (bGivenLineUp && File.Last.Class == Kept.Class)
	{
		// The saved line-up may not fit the cars chosen since: then the one just started stays.
		FRaceSetup Before = Kept;
		Before.LineUp = File.Last.LineUp;
		if (RaceSetupRules::Reason(Before) == 0) { Kept = Before; }
	}
	File.Last = Kept;
	Save();
}

bool FRaceSetupDesk::FeatureRequested(bool bPersonality) const
{
	const FSimAppOptions& Options = FSimAppOptions::Get();
	return bPersonality ? Chosen.PersonaRequested(Options.bPersona) : Chosen.PenaltiesRequested(Options.bPenalties);
}

void FRaceSetupDesk::SetFeature(bool bPersonality, bool bOn)
{
	if (bPersonality) { Chosen.DriverPersonality = File.Last.DriverPersonality = bOn; }
	else { Chosen.Penalties = File.Last.Penalties = bOn; }
	Save();
}

void FRaceSetupDesk::Save()
{
	if (Path.IsEmpty()) { return; }
	File.Notice = File.Write(Path) ? FString() : FString(TEXT("The race setup could not be saved."));
}

void FRaceSetupDesk::KeepAs(int32 Slot, const FString& Name)
{
	File.Slots[Slot] = FRaceSetupFile::FSlot{Name, Chosen};
	Save();
}

void FRaceSetupDesk::TakeFrom(int32 Slot)
{
	if (File.Slots[Slot])
	{
		const auto Persona = Chosen.DriverPersonality, Penalty = Chosen.Penalties;
		Chosen = File.Slots[Slot]->Setup;
		if (!Chosen.DriverPersonality.IsSet()) { Chosen.DriverPersonality = Persona; }
		if (!Chosen.Penalties.IsSet()) { Chosen.Penalties = Penalty; }
	}
}

void FRaceSetupDesk::Rename(int32 Slot, const FString& Name)
{
	if (!File.Slots[Slot]) { return; }
	File.Slots[Slot]->Name = Name;
	Save();
}

void FRaceSetupDesk::Forget(int32 Slot)
{
	File.Slots[Slot].Reset();
	Save();
}

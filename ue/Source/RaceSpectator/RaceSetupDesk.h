#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceSetup.h"

/** Holds the setup of the next race: read when the app starts, changed by the start menu and the setup screen, saved when
 *  the race is started. The races of scripts, the garage and the test drive are not made from it (contract, chapter 7). */
class FRaceSetupDesk : public FRacePart
{
public:
	explicit FRaceSetupDesk(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	/** Reads what this way of starting asks for; bGiven: take the file of -SimAppRaceSetup=;
	 *  a menu test saves to TestFile. False: the given setup file cannot be used; Error says why. */
	bool Open(ERaceLaunch InLaunch, bool bGiven, const FString& TestFile, FString& Error);
	/** The race about to start is made from Chosen (or, with false, the old way). */
	void Use(bool bUse);
	bool InUse() const { return bInUse; }
	/** The viewer has started Chosen: it is what the menu shows next time. */
	void Remember();
	/** Save just the explicitly changed feature immediately; leave other choices and slots intact. */
	void SetFeature(bool bPersonality, bool bOn);
	bool FeatureRequested(bool bPersonality) const;
	/** This race counts for the series in Saved/Series.txt. */
	bool WantsSeries() const { return Chosen.Series != 0 && (Launch == ERaceLaunch::Menu || bGivenSeries); }
	/** False for the races made from the command line alone: Chosen says nothing about them. */
	bool IsOpen() const { return Launch != ERaceLaunch::Direct && Launch != ERaceLaunch::Garage; }

	// The five kept setups. They are saved at once; the race shown next time stays the last one started.
	void KeepAs(int32 Slot, const FString& Name);
	void TakeFrom(int32 Slot);
	void Rename(int32 Slot, const FString& Name);
	void Forget(int32 Slot);
	const TOptional<FRaceSetupFile::FSlot>& Kept(int32 Slot) const { return File.Slots[Slot]; }
	const FString& Notice() const { return File.Notice; }

	FRaceSetup Chosen;

private:
	void ApplyOptions();
	void Save();

	FRaceSetupFile File;
	FString Path;                  // empty: nothing is saved
	ERaceLaunch Launch = ERaceLaunch::Direct;
	bool bInUse = false;
	// Given on the command line: for this run only, so the saved value stays.
	bool bGivenRain = false, bGivenDamage = false, bGivenSeed = false, bGivenTime = false, bGivenLineUp = false, bGivenSeries = false;
	bool bGivenQualifying = false, bGivenMixedGrid = false, bGivenTrack = false;
};

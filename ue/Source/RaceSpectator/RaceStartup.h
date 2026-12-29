#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include <string>
#include "SimWorker.h"

/** The race to run, as decided before the simulation is loaded. */
struct FRacePlan
{
	uint32 Preset = 0, Mixed = 0, FollowGap = 0, Laps = 0;
	bool bWetOrDamage = false; // rain and contact damage exist for this race
};

/** The order in which a race is prepared. */
class FRaceStartup : public FRacePart
{
public:
	explicit FRaceStartup(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	/** Every frame: the start held for qualifying. True while the race cannot start yet. */
	bool TickQualifying();
	/** The rest of StartRace: the worker, the venue, the audio. */
	void FinishStart(const FRacePlan& Plan, FSimRaceInputs&& Inputs);

	/** Prepares the race and starts its worker: the steps below, in this order. */
	void StartRace(uint32 MenuLaps = 0);
	bool DecideRace(uint32 MenuLaps, FRacePlan& Plan);
	void DecideFromSetup(FRacePlan& Plan);
	void DecideFromOptions(uint32 MenuLaps, FRacePlan& Plan);
	bool ReadScript();
	bool ReadReportOptions();
	bool LoadSimulation();
	bool FillRaceInputs(FRacePlan& Plan, FSimRaceInputs& Inputs);
	bool FillFromSetup(const FRacePlan& Plan, FSimRaceInputs& Inputs);
	bool FillFromOptions(FRacePlan& Plan, FSimRaceInputs& Inputs);
	bool ReadRaceFiles(FSimRaceInputs& Inputs);
	bool PrepareCars(const std::string& SpecJson, uint32 Mixed);
	void ResetViews();
	bool DrawNames(FSimRaceInputs& Inputs);
	void StartRaceAudio();
	bool StartWorker(FSimRaceInputs&& Inputs);
	void SaveLastRaceSetup(const FRacePlan& Plan) const;
	void ReadSavedSettings();
	void ReadCommandLine();
	void ReadGarageTravel();
	bool WantsStartMenu() const;
	/** Finds out how the app was started and opens the setup that goes with it. False: Fail() has been called. */
	bool OpenSetup();
	// Cameras and director (M4).
	/** Circuit, venue, pit crew, rigs, cameras and map, in this order. False: Fail() has been called. */
	bool SetupTrackAndRigs();

	bool bCmdRaceReport = false;
	bool bCmdSeconds = false;
	double CmdSecondsValue = 0.0;
	FRacePlan HeldPlan; // the race that waits for its grid
};

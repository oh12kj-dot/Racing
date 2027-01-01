#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceLineup.h"
#include "GaragePhotoCamera.h"

/** What this race is: class, laps, weather, seed, and whether a script or a test drives the app. Decided before the start, read after it. */
class FRaceRunConfig : public FRacePart
{
public:
	explicit FRaceRunConfig(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	FString SettingsTest;
	uint32 StartMenuTestLaps = 0;
	bool bRaceContactDamage = false;
	bool bRacePersona = false, bRacePenalties = false, bRaceStrategy = false, bRaceAbilities = false; // resolved for this race, not global launch requests
	bool bDriverFigureV2 = false; // resolved optional rendering input export
	bool bRaceRain = false;
	bool bFormulaRace = false, bRoadRace = false; // the race's class; with two classes, the faster one's (both false: GT3)
	ERaceClass RaceClass() const { return bRoadRace ? ERaceClass::Road : bFormulaRace ? ERaceClass::Formula : ERaceClass::GT3; }
	/** What belongs to one car asks for the class of that car; what the race has once goes by RaceClass. */
	ERaceClass ClassOf(int32 Car) const { return RaceLineup::ClassOf(Car, RaceClass()); }
	bool Has(ERaceClass Class) const { return RaceLineup::IsMixed() ? RaceLineup::Classes.Contains(Class) : Class == RaceClass(); }
	double RunSeconds = 0.0;    // -SimAppSeconds (0 = no auto exit)
	// Command-line values parsed once in BeginPlay (the command line is immutable
	// for the process; re-parsing at every consumer was the old pattern).
	bool bCmdVenueWalls = true; // off only with -SimAppNoVenueWalls (decided once in BeginPlay)
	bool bCmdRenderOffscreen = false;
	double PrerollSeconds = 10.0;
	// Race seed. Unless -SimAppSeed=N is given (reproducible runs, the scripted checks), BeginPlay
	// picks a new random seed so every launch is a different race (user 2026-12-09).
	uint64 Seed = 0;
	uint32 TotalLaps = 0;
	bool bPitStops = false;     // decided with the laps: the cars may stop, or have to
	bool bMustStop = false;
	/** A race with pit stops to compare: road cars get a crew and the pit comparison runs. */
	bool IsPitComparisonRace() const { return bPitStops; }
	double CgHeightM = 0.42;    // read from the vehicle spec; body pose is the CG, the mesh origin is on the ground
	bool bNoHud = false;
	bool bScripted = false;
	// Cameras and director (M4).
	bool bUseDirector = true;
	FString VenueOverview;
	bool bRoadPhotoIsolate = false;
	// Garage: a paused grid with one car shown at a time and an orbit camera (360 degrees).
	// Display only; the race session behind it is never advanced.
	bool bGarage = false;
	int32 GarageStartIndex = 0;      // -SimAppGarageCar=
	FGaragePhotoCamera GaragePhotoCamera;
	// Enter: drive the shown car yourself (a fresh solo session in real time, see docs/test-drive.md).
	bool bTestDrive = false;
	int32 DriveSlot = 0;
};

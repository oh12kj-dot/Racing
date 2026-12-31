#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceHud.h"
#include "SeriesStore.h"

struct FRaceSetup;

/** Points of a series and the file that keeps them. */
class FRaceSeriesDesk : public FRacePart
{
public:
	explicit FRaceSeriesDesk(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	// The series (RaceSpectatorGameModeSeries.cpp). Series is empty when the race stands on its own.
	struct FSeriesRace
	{
		RaceSeries::FStore Before, After;   // the results without and, once bSaved, with this race
		RaceSeries::FRace Now;              // the order at the shown frame, from the leader's finish on
		bool bFinished = false, bTopTen = false, bAll = false, bSaved = false, bSaveAttempted = false;
		bool bPersona = false, bAbilities = false, bFresh = false;
	};

	void RestartSeries();
	/** A series is under way with other cars than Next has. */
	bool NeedsRestart(const FRaceSetup& Next) const;
	int32 SeriesProgress(FString& Text) const; // races done in the saved series
	uint64 BeginSeriesRace(bool bPersona, bool bAbilities);
	void ReadSeriesOrder(int64 Frame, RaceSeries::FRace& Out, bool& bTopTen, bool& bAll) const;
	void UpdateSeries();
	void LeaveSeries();
	void SaveSeries(int64 Frame);
	void UpdateSeriesHud(FHudModel& M) const;

	TUniquePtr<FSeriesRace> Series;
};

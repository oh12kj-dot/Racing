#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

/** What the recording adds up to at the end of a run. */
struct FRaceTotals
{
	int64 HashFrames = 0, NonFinite = 0;
	uint64 Digest = 0;
	uint32 Cars = 0;
};

/** What a run writes when it ends: digest, times, reports. */
class FRaceRunSummary : public FRacePart
{
public:
	explicit FRaceRunSummary(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void FinishRun();
	FRaceTotals HashRecording() const;
	void LogTotals(const FRaceTotals& Totals, double PlayWall) const;
	void LogPasses(uint64 LastTick) const;
	void WriteSceneReports();
	void WriteRaceReport(const FRaceTotals& Totals, int64 FinishFrame, const FString& DustLine) const;
	void WriteCameraReports() const;
	void Quit();
};

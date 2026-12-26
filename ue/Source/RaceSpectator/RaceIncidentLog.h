#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "RaceAudio.h"
#include "RaceDirector.h"
#include "RaceYellowFlags.h"
#include "SimRecording.h"

/** Cars off the road, stopped or touching, and the yellow flags, found in the recording. */
class FRaceIncidentLog : public FRacePart
{
public:
	explicit FRaceIncidentLog(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	struct FRefBin { TArray<double> Samples; int32 Next = 0; int32 Count = 0; double Median = 0.0; };

	void ResetIncidents();
	void ScanIncidents();
	void NoteContactsAndYellows(const FSimFrame& F, int32 N); // common gaps item 3

	static constexpr double RefBinM = 10.0;
	// Director v1 inputs and evidence (docs/director-v1.md).
	TArray<FDirectorIncident> Incidents;
	int64 IncidentScanned = 0;
	double GreenT = -1.0;
	TArray<int32> OffRun;
	TArray<int32> LastIncident; // per car: index into Incidents, INDEX_NONE
	TArray<bool> IncidentOpen;
	TArray<FRaceIncidentNote> IncidentNotes; // for the commentary; append-only, frame order
	TArray<uint8> IncidentNoted;             // per car: what the open incident has already noted
	TMap<int32, int64> ContactNoted;         // common gaps item 3: car pair -> frame of the last touch noted
	uint32 YellowNoted = 0;                  // cars the yellow-flag scan showed as stopped on the frame before
	TArray<FRaceYellowFlags::FHazard> YellowScratch;
	TArray<uint32> LastRunState;
	TArray<int32> SlowRun;
	TArray<int32> RefLastBin;
	TArray<FRefBin> RefBins;
	int32 RefBinsReady = 0;
	double RefReadyT = -1.0;
};

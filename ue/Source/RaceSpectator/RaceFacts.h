#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "PitComparison.h"
#include "SimRecording.h"

struct FRaceLapMark { int64 Frame = -1; float Seconds = 0.f; };

struct FRaceSectorEvent { int64 Frame = -1; int32 Completed = INDEX_NONE; float Seconds = 0.f; };

/** Flags, finishing order, lap and sector times: read from the recording only. */
class FRaceFacts : public FRacePart
{
public:
	explicit FRaceFacts(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ResetFacts();
	void UpdatePitCompare();
	void ReportPitCompare();
	int64 FindFinishFrame() const;
	void LogFlagFrames() const;
	double CurrentLapAt(int32 PanelCar, int64 FrameIdx) const;
	FString BestSectorsText(int32 PanelCar, int64 FrameIdx) const;
	void ScanFlags();
	double TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const;
	void FindSectorBounds();
	TArray<uint32> FinishOrderAt(int64 FrameIdx) const;
	void ScanLaps();
	static bool HasCar(int32 Car, int64 Frame) { return Car >= 0 && Car < SimMaxCars && Frame >= 0; }
	float LastLapAt(int32 Car, int64 Frame) const;
	float BestLapAt(int32 Car, int64 Frame) const;
	float BestSectorAt(int32 Car, int64 Frame, int32 Sector) const;

	FPitComparison PitComparison;
	FPitComparison::FView PitCompareView;
	int64 LastPitCompareKey=-1;
	// Lap/sector facts derived from the recording (seek-safe absolute frame marks,
	// the same shape as FlagFrame): completed-lap values and sector boundary events.
	TArray<FRaceLapMark> LapHist[SimMaxCars];
	TArray<FRaceSectorEvent> SectorEvents[SimMaxCars];
	int64 LapScanFrame = 0;
	float PrevLastLap[SimMaxCars] = {};
	bool bPrevLapInit[SimMaxCars] = {};
	TArray<double> LapSectorBounds; // absolute s of every bound incl. S/F, ascending
	int32 LapSectorSfIdx = INDEX_NONE;
	int32 LapSectorCount = 0;
	double SecU[SimMaxCars] = {};
	double SecPrevRaw[SimMaxCars] = {};
	double SecNextBoundU[SimMaxCars] = {};
	int32 SecNextIdx[SimMaxCars] = {};
	int32 SecCur[SimMaxCars] = {};
	int64 SecBoundFrame[SimMaxCars] = {};
	bool SecInit[SimMaxCars] = {};
	bool SecHonest[SimMaxCars] = {};
	// Chequered flag, derived from the recording only (so rewinding shows the same result).
	int64 LeaderFinishFrame = -1;
	TArray<int64> FlagFrame;       // per car: frame in which it took the flag, -1 = not yet
	TArray<uint32> FlagLaps;       // per car: laps completed when flagged
	TArray<uint32> LapsAtFinish;   // per car: laps at the leader's finish frame
	int64 ScannedFrames = 0;
};

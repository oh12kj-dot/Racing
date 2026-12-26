#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

struct FRaceFrameRow
{
	double RaceT = 0.0;
	int32 Frame = -1, Published = 0;
	int32 Camera = -1, Rig = -1, Car = -1;
	bool bCut = false, bWaiting = false, bPaused = false;
	float Wall = 0.f, Game = 0.f, Render = 0.f, GPU = 0.f;
	float Scan = 0.f, Parts = 0.f, Director = 0.f, Effects = 0.f, Audio = 0.f, HUD = 0.f;
};

/** Writes how long each stage of a frame took into its row. */
struct FRaceFrameTimer
{
	explicit FRaceFrameTimer(FRaceFrameRow* InRow) : Row(InRow), Start(FPlatformTime::Seconds()) {}
	void Mark(float& Into)
	{
		const double T = FPlatformTime::Seconds();
		Into = static_cast<float>((T - Start) * 1000.0);
		Start = T;
	}
	FRaceFrameRow* Row;
	double Start;
};

/** Where measurements go and the rows collected so far. */
class FRaceReports : public FRacePart
{
public:
	explicit FRaceReports(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void StartFrameClock();
	FRaceFrameRow* AddFrameStats();
	void WriteTimingReport() const;

	FString BroadcastIntroCapturePath;
	FString BroadcastIntroReportPath;
	FString PitCompareReport;
	FString FinishReviewReport;
	FString InstantReplayReportPath;
	FString InstantReplaySamples;
	FString CmdRaceReportPath;
	FString CmdGT3ReportPath;
	// Metrics over the playback phase.
	FString TimingReportPath;
	TArray<FRaceFrameRow> PlaybackTiming;
	bool bCollectFrameStats = false;
	TArray<float> FrameMs, GameMs, RenderMs, GpuMs;
	double LastFrameWall = 0.0;
	double PlayWallStart = 0.0;
	FString ControlsLogPath;
	FString SightReportPath;       // -SimAppSightReport=: per-frame line of sight of the shot on air
	FString SightReportRows;
	FString SightQueryRows;
	double SightMsTotal = 0.0, SightMsMax = 0.0; // cost of the sight queries at the cuts (-SimAppSightReport)
	int32 SightQueries = 0;
	FString LiveCameraReportPath;
	FString LiveCameraReportRows;
	int32 LiveCameraSamples = 0;
	FString BroadcastReportPath;
	FString BroadcastReportRows;
};

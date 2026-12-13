#pragma once

#include "CoreMinimal.h"

class AActor;
class UWorld;
class USceneComponent;
class FSimRecording;
struct FTrackGeometry;

/**
 * Local yellow flags (immersion idea 8, 2026-12-13). When a car stops on or beside the road, the marshal
 * post before it waves a yellow flag and the timing tower shows a YELLOW strip.
 *
 * Display only. Everything is decided from the recorded frames (seek-safe, no state carried between
 * frames), and nothing reaches the sim, so race results and lap times cannot change. There is no
 * full-course yellow and no slowing of the field: the cars drive exactly as recorded.
 *
 * -SimAppNoYellowFlags turns it off.
 */
class FRaceYellowFlags
{
public:
	struct FHazard
	{
		int32 Car = INDEX_NONE;
		int32 Post = INDEX_NONE; // index into the marshal posts, in lap order
		double S = 0.0;
	};

	void Bind(UWorld* World, const FTrackGeometry& Track);
	bool IsBound() const { return Geometry != nullptr; }

	// Cars stopped on track at Frame and the post that shows yellow for each. FinishFrame < 0 = not finished.
	void Scan(const FSimRecording& Rec, int64 Frame, int64 FinishFrame, TArray<FHazard>& Out) const;

	// Shows and waves the flags for the picture frame.
	void Update(const FSimRecording& Rec, int64 Frame, int64 FinishFrame, double Seconds);

	// "YELLOW   POST 4   |   #14 SAGIRI", or empty.
	FString HudText(const FSimRecording& Rec, int64 Frame, int64 FinishFrame) const;

	void WriteReport(const FString& Path) const;

	// Same spacing as the flag poles and marshals in VenueRoadDetail.cpp.
	static constexpr double FirstPostS = 330.0, PostSpacing = 260.0, PitComplexS = 3190.0;

private:
	struct FPost
	{
		double S = 0.0;
		int32 Number = 0; // as counted by VenueRoadDetail (1-based, including skipped slots)
		TWeakObjectPtr<AActor> Actor;
		TWeakObjectPtr<USceneComponent> Flag;
	};
	int32 UpstreamPost(double S) const;

	const FTrackGeometry* Geometry = nullptr;
	TArray<FPost> Posts;
	bool bDisabled = false;
	int64 WavingFrames = 0;
	int32 MaxWaving = 0;
	int32 HazardCars = 0;
	TSet<int32> SeenHazards;
};

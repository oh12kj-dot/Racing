#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include <string>
#include "BrakeLockSmoke.h"
#include "CourseHeatShimmer.h"
#include "CourseLensDrops.h"
#include "CourseSmoke.h"
#include "FormulaGrid.h"
#include "GT3Cockpit.h"
#include "GT3Effects.h"
#include "GT3RearView.h"
#include "PitCrewPlayback.h"
#include "RaceDust.h"
#include "RaceImpactFx.h"
#include "RaceSurfaceEffects.h"
#include "RaceWetVisuals.h"
#include "RaceWheels.h"
#include "RaceYellowFlags.h"
#include "RoadCarGrid.h"
#include "SimRecording.h"

class ACameraActor;

/** The shown moment and what the shot is like: the effects read this instead of the camera's state. */
struct FPictureMoment
{
	double Seconds = 0.0, Motion = 0.0;      // the picture's race time; the clock of what moves by itself
	int64 Frame = -1, FinishFrame = -1;
	const ACameraActor* View = nullptr;
	float Focal = 0.f;
	int32 Rig = INDEX_NONE, Cabin = INDEX_NONE; // trackside rig; car whose cabin the picture is in
	bool bCloseUp = false, bTrackside = false;
};

/** The cars and what belongs to them - cabins, tyre marks, smoke, spray, pit crews - at the shown moment. */
class FRaceField : public FRacePart
{
public:
	explicit FRaceField(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ReadCarHeights(const std::string& SpecJson);
	bool BindCarModels();
	void BindCarEffects();
	bool ReadModelProfiles(uint32 Mixed);
	void BindRenderParts();
	void ReleaseWheels();
	void UpdateEffects(const FPictureMoment& P);
	void FindCarActors();
	void ApplyLiveries();
	void ApplyPlayback(double PlaySeconds);
	RaceWheels::FCarPlacing PlaceCar(int32 C, const FSimFrame& A, const FSimFrame& B, double Alpha);
	RaceWheels::FWheelVisualPose WheelPoseAt(int32 Car, const RaceWheels::FWheelPartBinding& Binding, const RaceWheels::FCarPlacing& P,
		const FSimFrame& A, const FSimFrame& B, double Alpha) const;
	void MoveCarParts(int32 C, const RaceWheels::FCarPlacing& P, const FSimFrame& A, const FSimFrame& B, double Alpha);
	void LogCoordSample(int64 FrameIndex);
	void WriteCarReports();
	void WriteModelReport() const;
	void WriteBrakeReport() const;
	FString CountDust();
	uint64 PoseHash() const;
	bool PreparePitCrew(const FString& PitJson);
	bool BuildPitCrew(FPitCrewPlayback& Crew, ERaceClass Class, const FString& PitJson);
	void ShowOnlyCar(int32 Slot);

	FBrakeLockSmoke BrakeLockSmoke;
	TWeakObjectPtr<class ULineBatchComponent> RainStreaks;
	FRaceWetVisuals WetVisuals;
	FGT3Effects GT3Effects;
	// Tyre marks of the classes without GT3Effects (Formula, Road Sport).
	FRaceSurfaceEffects ClassMarks;
	FRaceDust RaceDust;
	FCourseSmoke CourseSmoke; // docs/course-vfx, stage 3
	FCourseHeatShimmer HeatShimmer;
	FCourseLensDrops LensDrops;
	FRaceYellowFlags YellowFlags; // immersion idea 8: local yellow, display only
	FRaceImpactFx ImpactFx; // immersion idea 12: brake glow, sparks, debris, display only
	FGT3Cockpit GT3Cockpit;
	FFormulaGrid FormulaGrid;
	FRoadCarGrid RoadGrid;
	FGT3RearView GT3RearView;
	FPitCrewPlayback PitCrew;
	TArray<TArray<TWeakObjectPtr<AActor>>> CarActors; // level actors, owned by the level
	TArray<FTransform> CarTransforms; // last applied, per car
	TUniquePtr<RaceWheels::FWheelPlayback> Wheels; // made when a race is prepared
	int32 NumCarGroups = 0;
	int32 NextCoordSample = 0;
	int32 OnlyCar = INDEX_NONE; // the garage shows one car
};

#pragma once
#include "CoreMinimal.h"
#include "SimRecording.h"

class UProceduralMeshComponent;
class UMaterialInterface;
class UWorld;
struct FTrackGeometry;

// Vertex streams for one displayed frame of dust and smoke.
struct FRaceDustPuffs
{
	TArray<FVector> Positions, Normals;
	TArray<FVector2D> UV;
	TArray<FLinearColor> Colours;
	TArray<int32> Triangles;
	int32 Dust = 0, Smoke = 0;
	int32 Num() const { return Dust + Smoke; }
};

/**
 * Spectator-only run-off dust and tyre smoke. Read-only on the recording: puffs are derived from
 * the recorded history of each car (position, heading, speed, lateral offset), so seeking and
 * rewinding reproduce the same smoke and nothing is written back to the simulation.
 *  - dust: a car whose centre is well beyond the asphalt edge and moving fast kicks up tan dust;
 *  - smoke: a car sliding sideways (angle between heading and velocity) on the asphalt shows white
 *    tyre smoke at the rear wheels. Ordinary racing does not slide that far, so it is rare.
 */
class FRaceDust
{
public:
	// bVenueSurfaces: the race runs on the venue run-off, so wheels on its gravel raise dust.
	void Bind(UWorld* World, bool bVenueSurfaces);
	void Update(const FSimRecording& Recording, int64 Frame, const FTrackGeometry& Track, const FVector& Eye);
	// Pure function of the recorded frames up to Frame. Widths returns the asphalt half widths at s.
	void Build(const FSimRecording& Recording, int64 Frame, TFunctionRef<FVector2D(double)> Widths,
		const FVector& Eye, FRaceDustPuffs& Out);
	void ResetCounters();
	double DustLoggedGravelShare() const { return DustSamples ? double(DustLogged) / DustSamples : 0.; }
	int32 PuffsLast() const { return LastPuffs; }
	int32 PuffPeak() const { return PeakPuffs; }
	int32 SmokePuffsSeen() const { return SmokeSeen; }
	int32 DustPuffsSeen() const { return DustSeen; }
	int64 FirstDustFrame() const { return FirstDust; }
	int64 FirstSmokeFrame() const { return FirstSmoke; }
	FVector2D FirstDustST() const { return DustST; }
	FVector2D FirstSmokeST() const { return SmokeST; }
	bool IsBound() const { return Mesh.IsValid() && Material != nullptr; }

private:
	TWeakObjectPtr<UProceduralMeshComponent> Mesh;
	UMaterialInterface* Material = nullptr;
	int32 LastPuffs = 0, PeakPuffs = 0, SmokeSeen = 0, DustSeen = 0;
	int64 DustSamples = 0, DustLogged = 0;
	FVector2D DustST = FVector2D::ZeroVector, SmokeST = FVector2D::ZeroVector;
	int64 LastFrame = INDEX_NONE, FirstDust = INDEX_NONE, FirstSmoke = INDEX_NONE;
};

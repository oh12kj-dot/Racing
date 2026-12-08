#pragma once

#include "CoreMinimal.h"

class UWorld;
class AActor;

/** One station of the sim's own track frame table (sim-track `frame_at`), sim world units. */
struct FTrackStation
{
	double S = 0.0;
	FVector3d Pos;     // sim world (x, y up, z), metres
	FVector3d Lateral; // unit, left of travel
	FVector3d Normal;  // unit, road normal
	double WidthLeft = 0.0;
	double WidthRight = 0.0;
	double Curvature = 0.0; // 1/m, left positive
};

/** The track geometry the app draws and aims cameras with (assets/tracks/<name>.frames.json). */
struct FTrackGeometry
{
	double Length = 0.0;
	TArray<FTrackStation> Stations;

	bool Load(const FString& Path, FString& Error);
	/** Linear interpolation between stations, the same as sim-track's frame table. */
	FTrackStation At(double S) const;
	/** UE location (cm) of track coordinate (s, t), `Up` metres along the road normal. */
	FVector ToUe(double S, double T, double Up = 0.0) const;
	/** Signed shortest arc distance from A to B in (-L/2, L/2]. */
	double Delta(double A, double B) const;
};

/**
 * APP1 M4: spawns the full-lap track (road, kerbs, verges, barriers) as one procedural mesh
 * built from the sim's track frames, so the drawn surface is the surface the cars drive on.
 * Hides the L_Spike 600 m slice (plain Plane/Cube static mesh actors) it replaces.
 * Returns the actor, or nullptr with Error set.
 */
AActor* SpawnTrackMesh(UWorld* World, const FTrackGeometry& Track, FString& Error);

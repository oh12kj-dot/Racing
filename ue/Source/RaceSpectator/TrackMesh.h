#pragma once

#include "CoreMinimal.h"

class UWorld;
class AActor;
class UMaterialInstanceDynamic;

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

/** Baked wall face shared with the Rust collision prototype. */
struct FVenueWallPoint
{
    FVector3d Bottom;
    FVector3d Top;
    FVector3d Inward;
    double S = 0.0;
};

struct FVenueWall
{
    FString Id; // presentation theme key, not used by the simulator
    bool bLeft = false;
    bool bKeepLegacyBoards = false;
    TArray<FVenueWallPoint> Points;
};

/** Shared wheel-surface geometry exported by sim-track. */
struct FVenueSurfaceQuad
{
    FVector3d P[4];
    FVector3d N[4];
    uint8 Material = 0; // 0 kerb red, 1 kerb white, 2 gravel, 3 paved run-off, 4 pit asphalt, 5 pit line, 6 pit verge
};

struct FVenueSurfaceStrip
{
    bool bLeft = false;
    bool bOverlay = false;
    double Start = 0.0;
    double End = 0.0;
    TArray<FVenueSurfaceQuad> Quads;
};

/** The track geometry the app draws and aims cameras with (assets/tracks/<name>.frames.json). */
struct FTrackGeometry
{
	double Length = 0.0;
	double StartFinishS = 0.0;
	/** Sector split fractions of a lap from the track definition ([0,1)); empty when unavailable. */
	TArray<double> SectorSplits;
	TArray<FTrackStation> Stations;
	TArray<FVenueWall> VenueWalls;
	TArray<FVenueSurfaceStrip> VenueSurfaces;
	struct FPitMouth
	{
		double Begin=0., End=0., JoinT=0., LaneT=0., HalfWidth=0.;
		bool Valid() const { return End>Begin && HalfWidth>0.; }
		double Centre(double S) const
		{
			const double U=FMath::Clamp((S-Begin)/(End-Begin),0.,1.);
			return FMath::Lerp(JoinT,LaneT,U*U*U*(10.+U*(-15.+6.*U)));
		}
	} PitEntry;

	bool Load(const FString& Path, FString& Error);
	/** Linear interpolation between stations, the same as sim-track's frame table. */
	FTrackStation At(double S) const;
	/** UE location (cm) of track coordinate (s, t), `Up` metres along the road normal. */
	FVector ToUe(double S, double T, double Up = 0.0) const;
	/** Foot of the venue wall at `S` on one side, sim world metres; false where there is no wall. */
	bool WallFoot(bool bLeft, double S, FVector3d& Out) const;
	/** Signed shortest arc distance from A to B in (-L/2, L/2]. */
	double Delta(double A, double B) const;
	/** The app's own course (4139.087 m, line at 0): only it has the hand-placed buildings, banks and grid show. */
	bool IsAoyamaRing() const { return FMath::Abs(Length - 4139.087) < 1. && FMath::Abs(StartFinishS) < .1; }
};

/**
 * APP1 M4: spawns the full-lap track (road, kerbs, verges, barriers) as one procedural mesh
 * built from the sim's track frames, so the drawn surface is the surface the cars drive on.
 * Hides the L_Spike 600 m slice (plain Plane/Cube static mesh actors) it replaces.
 * bVenueSurfaces also builds the venue run-off, kerbs and walls (the game mode decides).
 * Returns the actor, or nullptr with Error set.
 */
// The wet paving, whose rings of rain move with the picture time.
TArray<TWeakObjectPtr<UMaterialInstanceDynamic>>& WetPavingMaterials();
AActor* SpawnTrackMesh(UWorld* World, const FTrackGeometry& Track, FString& Error, bool bWet, bool bVenueSurfaces);

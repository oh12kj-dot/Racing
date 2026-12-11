#pragma once

#include "CoreMinimal.h"

class UWorld;
struct FTrackGeometry;

// Presentation only. No mesh is registered for physics or scene collision.
struct FVenueScene
{
    bool Build(UWorld* World, const FTrackGeometry& Track,bool bPolish);
    double RequiredLift(const FVector& Eye, const FVector& Aim) const;
    bool IsReady() const { return !Heights.IsEmpty(); }
    double Height(double X, double Y) const;
    static bool RunSightTest();
    void AddSightBarrier(const FVector& A,const FVector& B);

private:
    struct FWallEdge { FVector A, B; };
    static double WallLift(const FWallEdge& Wall, const FVector& Eye, const FVector& Aim);
    void BuildSight(const FTrackGeometry& Track);

    TArray<float> Heights; // cm, row-major
    FVector2D Origin = FVector2D::ZeroVector;
    int32 NX = 0, NY = 0;
    double TerrainStep = 1400.0;
    TArray<FWallEdge> WallEdges;
    TMap<FIntPoint, TArray<int32>> WallCells;
};

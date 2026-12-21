#pragma once

#include "CoreMinimal.h"

class UMaterialInstanceDynamic;
class UWorld;
class UProceduralMeshComponent;
struct FSimFrame;
struct FTrackGeometry;
struct FVenueScene;

struct FVenueFacilities
{
    bool Build(UWorld* World, const FTrackGeometry& Track, FVenueScene& Scene, const FString& PitJson,bool bPolish);
    void PaintGrid(const FTrackGeometry& Track,const FSimFrame& Initial);
    void UpdateStartLights(uint64 Tick, uint64 GreenTick);
    static int32 RedCount(uint64 Tick, uint64 GreenTick);
    static bool RunSelfTest();

private:
    TArray<TWeakObjectPtr<UMaterialInstanceDynamic>> LightMaterials;
    TWeakObjectPtr<UProceduralMeshComponent> GridSurface;
    int32 LastRedCount = INDEX_NONE;
};

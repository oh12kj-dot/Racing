#pragma once

#include "CoreMinimal.h"

class UMaterialInstanceDynamic;
class UWorld;
class UVenueCrowdAnimation;
class UVenueCrowdMesh;
class UVenuePaddockActivity;
struct FTrackGeometry;
struct FVenueScene;
struct FVenueCrowdStimulus;
struct FVenueFlagCloth;

struct FVenueFacilities
{
    bool Build(UWorld* World, const FTrackGeometry& Track, FVenueScene& Scene, const FString& PitJson,bool bPolish);
    void UpdateStartLights(uint64 Tick, uint64 GreenTick);
    void UpdateCrowd(double PictureSeconds, const FVenueCrowdStimulus& Stimulus);
    static int32 RedCount(uint64 Tick, uint64 GreenTick);
    static bool RunSelfTest();

private:
    TArray<TWeakObjectPtr<UMaterialInstanceDynamic>> LightMaterials;
    int32 LastRedCount = INDEX_NONE;
    TWeakObjectPtr<UVenueCrowdAnimation> CrowdAnimation;
    TWeakObjectPtr<UVenuePaddockActivity> PaddockActivity;
    struct FTracksideCrowd
    {
        TWeakObjectPtr<UVenueCrowdAnimation> Animation;
        TWeakObjectPtr<UVenueCrowdMesh> Mesh;
        bool bPosed = false;
    };
    TArray<FTracksideCrowd> TracksideCrowds;
    TSharedPtr<FVenueFlagCloth> FlagCloth;
    TWeakObjectPtr<UVenueCrowdMesh> FlagMesh;
    bool bFlagsPosed = false;
    double LastFlagSeconds = 0.0;
};

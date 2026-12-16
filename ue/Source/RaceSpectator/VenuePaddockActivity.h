#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "VenueCrowdMesh.h"
#include "VenuePaddockActivity.generated.h"

struct FTrackGeometry;
struct FVenueScene;
class UMaterialInterface;

// Staff and trolleys working in the paddock yard behind bays 3..6 (display only).
// Routes live in track coordinates and every pose is a pure function of the picture time.
namespace PaddockPlan
{
    constexpr int32 People = 8, Trolleys = 2;
    struct FAgent
    {
        FVector2D At;       // (s, t) in metres
        FVector2D Facing;   // unit, (s, t)
        double Walked = 0.; // metres along the route, for planted feet
        double Stride = 0.; // 0 standing .. 1 walking
        double Work = 0.;   // stationary task cycle -1..1
    };
    // People first (0..1 push the trolleys), then nothing else: trolleys follow their pushers.
    FAgent Person(int32 Index, double Seconds);
    FVector2D TrolleyCentre(int32 Trolley, double Seconds);
    // Solid things already standing in the yard, as (s, t) rectangles.
    TArray<FBox2D> Obstacles();
}

UCLASS()
class UVenuePaddockActivity : public UActorComponent
{
    GENERATED_BODY()
public:
    UVenuePaddockActivity() { PrimaryComponentTick.bCanEverTick = false; }
    // Ground height comes from the scene once, when built.
    void Build(const FTrackGeometry& Track, const FVenueScene& Scene, USceneComponent* Parent, UMaterialInterface* Master);
    void ApplyPictureTime(double Seconds);

private:
    struct FGround
    {
        FVector Origin, Along, Across; // UE frame at s=Base, t=0 (the yard is on a straight)
        TArray<double> Height;         // cm on a grid over the yard
        FVector At(double S, double T) const;
    };
    void Emit(double Seconds, TArray<FVenueCrowdSectionPose>& Sections, TArray<TArray<int32>>* Indices) const;
    FGround Ground;
    UPROPERTY() TObjectPtr<UVenueCrowdMesh> Mesh;
    double LastSeconds = 0.;
    bool bPosed = false;
    bool bFrozen = false;
};

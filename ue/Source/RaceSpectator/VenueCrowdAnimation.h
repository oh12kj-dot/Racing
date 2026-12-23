#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "VenueCrowdMesh.h"
#include "VenueCrowdAnimation.generated.h"

class FSimRecording;

// Where the cars were in the displayed picture, a short moment ago. Each delay bucket
// lets a part of the stand react a little later than the rest.
struct FVenueCrowdStimulus
{
    static constexpr int32 Buckets = 3;
    static constexpr double DelaySeconds[Buckets] = {0.10, 0.22, 0.35};
    struct FCar
    {
        FVector Position = FVector::ZeroVector; // UE cm
        double Weight = 0.0;                    // 0 = no reaction (stopped or withdrawn)
        bool operator==(const FCar& O) const { return Position == O.Position && Weight == O.Weight; }
    };
    TArray<FCar> Cars[Buckets];
    bool operator==(const FVenueCrowdStimulus& O) const
    {
        for (int32 I = 0; I < Buckets; ++I) if (Cars[I] != O.Cars[I]) return false;
        return true;
    }
    // Pure function of the recording and the picture time: pause, seek and replay agree.
    static FVenueCrowdStimulus FromRecording(const FSimRecording& Recording, double PictureSeconds);
    // The crowd is posed on a 20 Hz grid of picture time (-SimAppNoCrowdThrottle: every frame). The grid is
    // part of the pose's definition, so pause, seek and replay at the same picture time still agree.
    static double PoseSeconds(double PictureSeconds)
    {
        static const bool bEvery = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoCrowdThrottle"));
        return bEvery || !FMath::IsFinite(PictureSeconds) ? PictureSeconds : FMath::FloorToDouble(PictureSeconds * 20.0) / 20.0;
    }
};

UCLASS()
class UVenueCrowdAnimation : public UActorComponent
{
    GENERATED_BODY()
public:
    UVenueCrowdAnimation();
    // Part: 0 torso or arm (arms are marked by Arm != 0), 1 head, which turns about Neck.
    struct FMotion { FVector Hip, Shoulder, Along, Across; float Phase; int8 Arm; FVector Neck = FVector::ZeroVector; int32 Person = INDEX_NONE; int8 Part = 0; };
    // RiseScale: how far a cheering person rises (1 = up from a seat; 0 = already standing, only the arms go up).
    struct FPerson { FVector Hip, Along, Across; uint8 Delay = 0; float Gain = 1.f, CheerThreshold = 0.7f; bool bCheers = false; float RiseScale = 1.f; };
    void SetPeople(const TArray<FPerson>& InPeople) { People = InPeople; }
    void SetReactionEnabled(bool bEnabled) { bReaction = bEnabled; bHasPictureTime = false; }
    void AddSection(int32 Section, const TArray<FVector>& Vertices, const TArray<FVector>& Normals, const TArray<FMotion>& Motions);
    void SetMesh(UVenueCrowdMesh* InMesh);
    void ApplyPictureTime(double Seconds, const FVenueCrowdStimulus& Stimulus = FVenueCrowdStimulus());
    // Encloses all poses, including arm rotation followed by body rotation.
    FBox GetConservativeLocalBounds() const;
private:
    struct FMotionRange { int32 Begin, End; FMotion Motion; };
    struct FSection { int32 Index; TArray<FVector> Base, Normals; TArray<FMotionRange> Ranges; };
    TArray<FSection> Sections;
    UPROPERTY() TObjectPtr<UVenueCrowdMesh> Mesh;
    struct FReaction { double TorsoYaw = 0.0, HeadYaw = 0.0, Cheer = 0.0, RaiseSign = 1.0, Rise = 1.0; };
    FReaction React(const FPerson& Person, const FVenueCrowdStimulus& Stimulus) const;
    TArray<FPerson> People;
    FVenueCrowdStimulus LastStimulus;
    double LastPictureTime = 0.0;
    bool bHasPictureTime = false;
    bool bReaction = true;
    bool bFrozen = false;
};

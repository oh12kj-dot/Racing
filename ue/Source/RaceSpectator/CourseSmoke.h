#pragma once

#include "CoreMinimal.h"
#include "SimRecording.h"

class AActor;
class UMaterialInstanceDynamic;
class UProceduralMeshComponent;
class UWorld;
struct FTrackGeometry;
struct FVenueSurfaceQuad;

// Camera-facing streaks that may be brighter than white: sparks, stones, turf. Shared with RaceImpactFx.
struct FCourseStreaks
{
    TArray<FVector> P,N;
    TArray<FVector2D> UV,Bright;
    TArray<FLinearColor> C;
    TArray<int32> I;
    int32 Num() const { return P.Num()/4; }
    // Color is 0..1; Gain multiplies it. Width in centimetres.
    void Add(const FVector& Eye,const FVector& Tail,const FVector& Head,double Width,const FLinearColor& Color,float Gain);
    void Show(UProceduralMeshComponent* Mesh,int32 Section) const;
    static UProceduralMeshComponent* Make(AActor* Owner,const TCHAR* Name);
};

enum class ECourseCar : uint8 { GT3, Formula, Road };

/**
 * Tyre smoke, run-off dust and flying stones, lit by the sun and the sky (docs/course-vfx/design-contract.md, C1-C3).
 *
 * What every wheel throws up in one recorded frame is a pure function of that frame, so the picture at a moment
 * is the same after a pause, a seek or a replay. Frames already read are kept only to save reading them again.
 * Display only: nothing reaches the simulation, the tyre marks or the sound.
 */
class FCourseSmoke
{
public:
    enum EKind : uint8 { Lock, Slide, Spin, Gravel, Grass, Knock, Spray, Wake, KindCount };
    struct FEvent
    {
        FVector3f Point,Velocity; // UE centimetres, centimetres per second
        float Level=0.f;
        uint8 Car=0,Wheel=0;
        EKind Kind=Lock;
    };

    // The lock smoke, the wheelspin smoke and the dust each have a switch; bWet leaves only stones and turf, and
    // adds the water the wheels throw up and the mist that hangs behind the cars.
    void Bind(UWorld* World,ECourseCar Class,bool bVenueSurfaces,bool bWet,const FVector& WindTowards);
    void Update(const FSimRecording& Rec,int64 Frame,const FTrackGeometry& Track,const FVector& Eye);
    // What frame F throws up. Pure function of the recording.
    void Events(const FSimRecording& Rec,int64 F,TArray<FEvent>& Out) const;
    // How many fresh puffs one of this age stands for, and how much of a puff about to be left out still shows.
    static float Spread(int64 Frame,double Age,float& Shown);
    static float Thin(int64 Frame,double Age,TConstArrayView<double> Until,float& Shown);
    bool IsBound() const { return Mesh.IsValid(); }
    FString Report() const;

private:
    struct FPuff { FVector At; double R,Far; float A; float Seed,Thin; EKind Kind; double Flat=1.; FVector Along=FVector::ZeroVector; };
    void Water(const FSimRecording& Rec,int64 Frame,const FVector& Eye,TArray<FPuff>& Out) const;
    struct FQuadGrid
    {
        TMap<FIntPoint,TArray<const FVenueSurfaceQuad*>> Cells;
        void Build(const FTrackGeometry& Track);
        // Material of the venue surface nearest in height below the hub, or -1; GroundCm is its height.
        int32 At(const FVector& HubCm,double RadiusCm,double& GroundCm) const;
    };
    const TArray<FEvent>& Cached(const FSimRecording& Rec,int64 F);

    TWeakObjectPtr<UProceduralMeshComponent> Mesh,Stones;
    TWeakObjectPtr<UMaterialInstanceDynamic> Look;
    ECourseCar Class=ECourseCar::GT3;
    bool bLock=false,bSpin=false,bDust=false,bWater=false,bWetRace=false,bVenue=false;
    FVector Wind=FVector::ZeroVector;
    FLinearColor Sunlight=FLinearColor::White;
    FQuadGrid Grid;
    const FTrackGeometry* Source=nullptr;

    static constexpr int32 Keep=512;
    TArray<TArray<FEvent>> Ring;
    TArray<int64> RingFrame;
    int64 LastFrame=INDEX_NONE;
    FVector LastEye=FVector::ZeroVector;
    int32 PeakPuffs=0,PeakStones=0;
    int64 Drawn[KindCount]={};
};

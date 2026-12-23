#pragma once

#include "CoreMinimal.h"
#include "Engine/TextureRenderTarget2D.h"
#include "UObject/StrongObjectPtr.h"

class UMaterialInstanceDynamic;
class UWorld;
struct FTrackGeometry;
struct FVenueScene;

// Information screens for the spectators (venue-liveliness-2, M): the lap and the top ten, in front of the
// main stand, the first-bend terrace and the two grass banks (VenueBackdropSites.h). All screens share one
// picture. It is a function of the shown second of the recording, so it stops with a pause and is the same
// after a seek or in a replay. Presentation only: no collision, nothing reaches the simulator.
// -SimAppNoVenueScreens removes them; -SimAppVenueScreenTrace=<csv> writes every picture drawn.
struct FVenueScreenRow
{
    int32 Position=0, Car=INDEX_NONE;
    FString Number, Name, Gap, State;
    FLinearColor Colour=FLinearColor::White;
};

struct FVenueScreenModel
{
    static constexpr int32 MaxRows=10;
    FString Header;
    TArray<FVenueScreenRow> Rows;
};

struct FVenueScreens
{
    bool Build(UWorld* World,const FTrackGeometry& Track,FVenueScene& Scene);
    // True when the picture for this second has to be drawn: it is new and a screen is in view.
    bool WantsPicture(int64 Second,const FVector& Eye,const FVector& Forward,double HalfAngle) const;
    void Draw(int64 Second,const FVenueScreenModel& Model);

private:
    struct FPanel { FVector Centre, Normal; TWeakObjectPtr<class UProceduralMeshComponent> Face; };
    TArray<FPanel> Panels;
    TStrongObjectPtr<UTextureRenderTarget2D> Picture;
    TWeakObjectPtr<UWorld> Owner;
    int64 DrawnSecond=INDEX_NONE;
    bool bTrace=false;
};

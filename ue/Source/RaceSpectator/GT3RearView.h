#pragma once
#include "CoreMinimal.h"
class AActor;
class ASceneCapture2D;
class SWidget;
class UWorld;
struct FGT3MirrorPanel;

class FGT3RearView
{
public:
    void Update(UWorld*,int32,const TArray<FTransform>&,const TArray<TArray<TWeakObjectPtr<AActor>>>&,
        FVector Anchor,FVector Eye,FRotator Look,double HorizontalFov,int64 ReplayFrame,bool bRefresh=false);
    void Hide();
    void Stop(UWorld*);
    FString Report() const;
private:
    bool Create(UWorld*);
    TWeakObjectPtr<ASceneCapture2D> Capture;
    TSharedPtr<FGT3MirrorPanel> Panel;
    TSharedPtr<SWidget> Widget;
    double LastCapture=-100.;
    int32 LastCar=INDEX_NONE,Captures=0,NearbyMax=0;
    int64 LastFrame=INDEX_NONE;
    bool bCmdChecked=false, bCmdDisabled=false;
};

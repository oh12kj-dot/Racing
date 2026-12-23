#include "GT3RearView.h"
#include "Brushes/SlateColorBrush.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/GameViewportClient.h"
#include "Engine/SceneCapture2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/World.h"
#include "Slate/SceneViewport.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SConstraintCanvas.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

struct FGT3MirrorPanel
{
    FSlateBrush Frame;
    FAnchors Corners;
    bool bVisible=false;
};

bool FGT3RearView::Create(UWorld* World)
{
    auto* Viewport=World?World->GetGameViewport():nullptr;
    // Update calls Create every frame while it fails: read the (unchanging) command line once.
    if(!bCmdChecked)
    {
        bCmdChecked=true;
        bCmdDisabled=FParse::Param(FCommandLine::Get(),TEXT("nullrhi")) || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRearView"));
    }
    if(!Viewport || IsRunningDedicatedServer() || bCmdDisabled) return false;
    auto* Rig=World->SpawnActor<ASceneCapture2D>();
    auto* Camera=Rig?Rig->GetCaptureComponent2D():nullptr;
    if(!Camera) return false;
    Camera->bCaptureEveryFrame=false;
    Camera->bCaptureOnMovement=false;
    Camera->bAlwaysPersistRenderingState=false;
    Camera->PrimitiveRenderMode=ESceneCapturePrimitiveRenderMode::PRM_RenderScenePrimitives;
    Camera->MaxViewDistanceOverride=6500.f;
    Camera->LODDistanceFactor=2.f;
    Camera->FOVAngle=82.f;
    Camera->CaptureSource=SCS_FinalColorLDR;
    Camera->ShowFlags.SetDynamicShadows(false);
    Camera->ShowFlags.SetMotionBlur(false);
    Camera->ShowFlags.SetEyeAdaptation(false);
    Camera->ShowFlags.SetBloom(false);
    Camera->ShowFlags.SetScreenSpaceReflections(false);
    Camera->ShowFlags.SetAmbientOcclusion(false);
    Camera->ShowFlags.SetVolumetricFog(false);
    Camera->PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod=true;
    Camera->PostProcessSettings.DynamicGlobalIlluminationMethod=EDynamicGlobalIlluminationMethod::None;
    Camera->PostProcessSettings.bOverride_ReflectionMethod=true;
    Camera->PostProcessSettings.ReflectionMethod=EReflectionMethod::None;
    Camera->PostProcessBlendWeight=1.f;
    auto* RT=NewObject<UTextureRenderTarget2D>(Rig,TEXT("GT3RearVideo"));
    RT->ClearColor=FLinearColor(.031f,.046f,.056f,1.f);
    RT->InitCustomFormat(384,96,PF_B8G8R8A8,false);
    RT->UpdateResourceImmediate(true);
    Camera->TextureTarget=RT;
    Capture=Rig;
    Panel=MakeShared<FGT3MirrorPanel>();
    Panel->Frame.DrawAs=ESlateBrushDrawType::Image;
    Panel->Frame.SetImageSize(FVector2D(384.,96.));
    Panel->Frame.SetResourceObject(RT);
    Panel->Frame.Mirroring=ESlateBrushMirrorType::Horizontal;
    static const FSlateColorBrush Bezel(FLinearColor(.012f,.016f,.019f,1.f));
    Widget=SNew(SConstraintCanvas)
        .Visibility_Lambda([Model=Panel](){return Model->bVisible?EVisibility::HitTestInvisible:EVisibility::Collapsed;})
        + SConstraintCanvas::Slot().Anchors_Lambda([Model=Panel](){return Model->Corners;}).Offset(FMargin(0))
        [SNew(SBorder).BorderImage(&Bezel).Padding(FMargin(3,2))[SNew(SImage).Image(&Panel->Frame)]];
    Viewport->AddViewportWidgetContent(Widget.ToSharedRef(),8);
    return true;
}

void FGT3RearView::Update(UWorld* World,int32 Car,const TArray<FTransform>& Cars,
    const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,FVector Anchor,FVector Eye,FRotator Look,double HorizontalFov,int64 ReplayFrame,bool bRefresh)
{
    auto* V=World?World->GetGameViewport():nullptr;
    if(!V || !V->Viewport || !Cars.IsValidIndex(Car)) {Hide();return;}
    const auto Size=V->Viewport->GetSizeXY();
    if(Size.X<300 || Size.Y<200) {Hide();return;}
    const auto& Body=Cars[Car];
    const FQuat Viewing=Look.Quaternion();
    const double Scale=.5/FMath::Tan(FMath::DegreesToRadians(HorizontalFov*.5));
    const auto Point=[&](FVector Local)
    {
        const FVector D=Viewing.UnrotateVector(Body.TransformPosition(Local)-Eye);
        if(D.X<25.) return FVector2D(-1.,-1.);
        return FVector2D(.5+D.Y/D.X*Scale,.5-D.Z/D.X*Scale*double(Size.X)/Size.Y);
    };
    const FVector2D Center=Point(Anchor), Edge=Point(Anchor+FVector(0.,13.5,0.));
    const double W=FMath::Clamp(FMath::Abs(Edge.X-Center.X)*2.,.095,.245);
    const double H=W*double(Size.X)/Size.Y*.265;
    if(Center.X-W*.53<.05 || Center.X+W*.53>.95 || Center.Y-H*.53<.035 || Center.Y+H*.53>.73)
    {Hide();return;}
    if(!Capture.IsValid() && !Create(World)) return;
    auto* Camera=Capture->GetCaptureComponent2D();
    Panel->Corners=FAnchors(Center.X-W*.5,Center.Y-H*.5,Center.X+W*.5,Center.Y+H*.5);
    Panel->bVisible=true;
    const double Wall=FPlatformTime::Seconds();
    const bool bChangedCar=LastCar!=Car;
    if(!bChangedCar && (!bRefresh && (Wall-LastCapture<.100 || ReplayFrame==LastFrame))) return;
    if(bChangedCar)
    {
        Camera->HiddenActors.Reset();
        if(Actors.IsValidIndex(Car))
            for(const auto& Entry:Actors[Car]) if(auto* A=Entry.Get()) Camera->HiddenActors.Add(A);
    }
    const FVector Mount=Body.TransformPosition(FVector(-265.,0.,105.));
    const FQuat Rotation=Body.TransformRotation(FRotator(-7.,180.,0.).Quaternion());
    Capture->SetActorLocationAndRotation(Mount,Rotation);
    Camera->CaptureScene();
    int32 Nearby=0;
    for(int32 Other=0;Other<Cars.Num();++Other)
    {
        if(Other==Car) continue;
        const FVector Relative=Rotation.UnrotateVector(Cars[Other].GetLocation()-Mount);
        if(Relative.X>100. && Relative.X<6200. && FMath::Abs(Relative.Y)<Relative.X*.85) ++Nearby;
    }
    NearbyMax=FMath::Max(NearbyMax,Nearby);
    ++Captures; LastCapture=Wall; LastFrame=ReplayFrame; LastCar=Car;
}

void FGT3RearView::Hide()
{
    if(Panel) Panel->bVisible=false;
}

void FGT3RearView::Stop(UWorld* World)
{
    if(World && World->GetGameViewport() && Widget)
        World->GetGameViewport()->RemoveViewportWidgetContent(Widget.ToSharedRef());
    Widget.Reset(); Panel.Reset();
    if(auto* A=Capture.Get()) A->Destroy();
    Capture.Reset(); LastCar=INDEX_NONE; LastFrame=INDEX_NONE;
}

FString FGT3RearView::Report() const
{
    return FString::Printf(TEXT("rear_captures=%d rear_nearby_max=%d rear_visible=%d"),
        Captures,NearbyMax,Panel && Panel->bVisible);
}

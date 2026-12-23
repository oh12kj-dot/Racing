#include "VenueScreens.h"

#include "RaceSpectator.h"
#include "TrackMesh.h"
#include "VenueBackdropSites.h"
#include "VenueScene.h"

#include "CanvasItem.h"
#include "CanvasTypes.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
#include "Fonts/FontCache.h"
#include "Fonts/FontMeasure.h"
#include "Framework/Application/SlateApplication.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"
#include "Styling/CoreStyle.h"
#include "TextureResource.h"

namespace
{
    constexpr int32 PictureW=1024, PictureH=576;

    struct FSolid
    {
        TArray<FVector> V, N;
        TArray<int32> I;
        // Outward faces of a box spanned by three axes from its centre (half extents in cm).
        void Box(const FVector& C,const FVector& X,const FVector& Y,const FVector& Z)
        {
            const FVector Axis[3]={X,Y,Z};
            for (int32 A=0; A<3; ++A)
                for (const double Side : {-1.0,1.0})
                {
                    const FVector Out=Axis[A]*Side, U=Axis[(A+1)%3], W=Axis[(A+2)%3];
                    const FVector Normal=Out.GetSafeNormal();
                    const int32 K=V.Num();
                    V.Append({C+Out-U-W,C+Out+U-W,C+Out+U+W,C+Out-U+W});
                    N.Append({Normal,Normal,Normal,Normal});
                    // Unreal's front faces wind clockwise seen from outside.
                    if (FVector::DotProduct(FVector::CrossProduct(U,W),Out)>0.0) { I.Append({K,K+2,K+1,K,K+3,K+2}); }
                    else { I.Append({K,K+1,K+2,K,K+2,K+3}); }
                }
        }
        void Bar(const FVector& A,const FVector& B,double Half)
        {
            const FVector Axis=(B-A)*0.5, D=Axis.GetSafeNormal();
            const FVector Side=FVector::CrossProduct(D,FMath::Abs(D.Z)>0.9 ? FVector::ForwardVector : FVector::UpVector).GetSafeNormal();
            Box((A+B)*0.5,Axis,Side*Half,FVector::CrossProduct(D,Side)*Half);
        }
    };
}

bool FVenueScreens::Build(UWorld* World,const FTrackGeometry& Track,FVenueScene& Scene)
{
    using namespace VenueBackdrop;
    Panels.Reset();
    DrawnSecond=INDEX_NONE;
    Owner=World;
    if (FParse::Param(FCommandLine::Get(),TEXT("SimAppNoVenueScreens"))) { return true; }
    UMaterialInterface* Screen=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VenueScreen.M_VenueScreen"));
    UMaterialInterface* Master=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    if (!World || !Screen || !Master)
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP venue screens unavailable: material missing"));
        return true;
    }
    UTextureRenderTarget2D* Target=NewObject<UTextureRenderTarget2D>(GetTransientPackage(),TEXT("VenueScreenPicture"));
    Target->RenderTargetFormat=RTF_RGBA8_SRGB;
    Target->ClearColor=FLinearColor::Black;
    Target->bAutoGenerateMips=true;     // the panels are often small in the picture
    Target->MipsSamplerFilter=TF_Bilinear;
    Target->Filter=TF_Trilinear;
    Target->InitAutoFormat(PictureW,PictureH);
    Target->UpdateResourceImmediate(true);
    Picture.Reset(Target);

    AActor* Actor=World->SpawnActor<AActor>();
    if (!Actor) { return false; }
    USceneComponent* Root=NewObject<USceneComponent>(Actor,TEXT("VenueScreens"));
    Actor->SetRootComponent(Root);
    Root->RegisterComponent();
    int32 Triangles=0;
    for (const FScreen& Site : Screens)
    {
        FVector Foot=Track.ToUe(Site.S,Site.T);
        const FVector Normal=(Track.ToUe(Site.AimS,Site.AimT)-Foot).GetSafeNormal2D();
        const FVector Side=FVector::CrossProduct(FVector::UpVector,Normal);
        double Low=TNumericLimits<double>::Max(), High=-Low;
        for (const double X : {-400.0,400.0})
            for (const double Y : {-180.0,0.0})
            {
                const FVector P=Foot+Side*X+Normal*Y;
                const double Z=Scene.Height(P.X,P.Y);
                Low=FMath::Min(Low,Z); High=FMath::Max(High,Z);
            }
        if (Low<-1.0e8 || High-Low>150.0)
        {
            UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP venue screen %s skipped: uneven ground"),Site.For);
            continue;
        }
        Foot.Z=High;
        const double HalfW=50.0*ScreenWideM, HalfH=50.0*ScreenTallM, Base=100.0*Site.Foot;
        const FVector Up=FVector::UpVector, Centre=Foot+Up*(Base+HalfH);
        FSolid Frame;
        Frame.Box(Centre-Normal*14.0,Side*(HalfW+18.0),Normal*12.0,Up*(HalfH+18.0));   // cabinet, front at -2 cm
        // Bezel around the picture, then two posts with raked legs, cross ties and a service gantry behind.
        for (const double E : {-1.0,1.0})
        {
            Frame.Box(Centre+Side*E*(HalfW+9.0),Side*9.0,Normal*5.0,Up*(HalfH+18.0));
            Frame.Box(Centre+Up*E*(HalfH+9.0),Side*HalfW,Normal*5.0,Up*9.0);
            const FVector Post=Foot+Side*E*HalfW*0.62-Normal*42.0, Top=Post+Up*(Base+2.0*HalfH-30.0);
            Frame.Bar(Post-Up*(High-Low+30.0),Top,13.0);
            const FVector Leg=Post-Normal*125.0;
            Frame.Bar(Leg-Up*(High-Low+30.0),Post+Up*(Base+HalfH*1.2),8.0);
            Frame.Box(Post-Normal*60.0+Up*6.0,Side*38.0,Normal*90.0,Up*(12.0+High-Low)); // ballast footing
            for (const double Z : {Base*0.45,Base+HalfH*0.6}) { Frame.Bar(Post+Up*Z,Leg+Normal*125.0*Z/(Base+HalfH*1.2)+Up*Z,5.0); }
        }
        for (const double Z : {Base*0.5,Base+HalfH*0.4,Base+HalfH*1.6})
            Frame.Bar(Foot-Side*HalfW*0.62-Normal*42.0+Up*Z,Foot+Side*HalfW*0.62-Normal*42.0+Up*Z,7.0);
        for (double X=-0.75; X<=0.76; X+=0.5)
            Frame.Box(Centre-Normal*28.0+Side*X*HalfW,Side*42.0,Normal*3.0,Up*HalfH*0.82); // rear service doors
        UProceduralMeshComponent* Mesh=NewObject<UProceduralMeshComponent>(Actor,*FString::Printf(TEXT("Screen_%s"),Site.For));
        Mesh->SetupAttachment(Root);
        Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Mesh->SetCullDistance(90000.0f);
        Mesh->RegisterComponent();
        Mesh->CreateMeshSection_LinearColor(0,Frame.V,Frame.I,Frame.N,{},{},{},false);
        UMaterialInstanceDynamic* Steel=UMaterialInstanceDynamic::Create(Master,Mesh);
        Steel->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(0.17f,0.18f,0.19f));
        Steel->SetScalarParameterValue(TEXT("Roughness"),0.62f);
        Steel->SetScalarParameterValue(TEXT("Metallic"),0.0f);
        Mesh->SetMaterial(0,Steel);

        UProceduralMeshComponent* Face=NewObject<UProceduralMeshComponent>(Actor,*FString::Printf(TEXT("ScreenFace_%s"),Site.For));
        Face->SetupAttachment(Root);
        Face->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Face->SetCastShadow(false);
        Face->SetCullDistance(90000.0f);
        Face->RegisterComponent();
        // Seen from the front (looking along -Normal) the viewer's right is -Side.
        const TArray<FVector> V={Centre+Side*HalfW+Up*HalfH,Centre-Side*HalfW+Up*HalfH,Centre-Side*HalfW-Up*HalfH,Centre+Side*HalfW-Up*HalfH};
        const TArray<FVector2D> UV={{0.0,0.0},{1.0,0.0},{1.0,1.0},{0.0,1.0}};
        const bool bFlip=FVector::DotProduct(FVector::CrossProduct(V[1]-V[0],V[2]-V[0]),Normal)>0.0;
        const TArray<int32> Tri=bFlip ? TArray<int32>{0,2,1,0,3,2} : TArray<int32>{0,1,2,0,2,3};
        Face->CreateMeshSection_LinearColor(0,V,Tri,{Normal,Normal,Normal,Normal},UV,{},{},false);
        UMaterialInstanceDynamic* Lit=UMaterialInstanceDynamic::Create(Screen,Face);
        Lit->SetTextureParameterValue(TEXT("Picture"),Target);
        float Brightness=3.0f;
        FParse::Value(FCommandLine::Get(),TEXT("SimAppVenueScreenBrightness="),Brightness);
        Lit->SetScalarParameterValue(TEXT("Brightness"),Brightness);
        Face->SetMaterial(0,Lit);
        Scene.AddSightBarrier(Centre-Side*(HalfW+18.0)+Up*(HalfH+18.0),Centre+Side*(HalfW+18.0)+Up*(HalfH+18.0));
        Panels.Add({Centre,Normal,Face});
        Triangles+=Frame.I.Num()/3+2;
    }
    FString Path;
    bTrace=FParse::Value(FCommandLine::Get(),TEXT("SimAppVenueScreenTrace="),Path) && !Path.IsEmpty();
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP venue screens=%d triangles=%d picture=%dx%d"),Panels.Num(),Triangles,PictureW,PictureH);
    return true;
}

bool FVenueScreens::WantsPicture(int64 Second,const FVector& Eye,const FVector& Forward,double HalfAngle) const
{
    if (Panels.IsEmpty() || Second==DrawnSecond) { return false; }
    if (bTrace) { return true; } // the check compares every second of the race
    for (const FPanel& P : Panels)
    {
        const FVector To=P.Centre-Eye;
        const double Range=To.Size();
        if (FVector::DotProduct(To,P.Normal)>=0.0 || Range>90000.0) { continue; }
        const double Off=FMath::Acos(FMath::Clamp(FVector::DotProduct(To,Forward)/FMath::Max(Range,1.0),-1.0,1.0));
        if (Off<HalfAngle+FMath::Atan2(500.0,Range)) { return true; }
    }
    // Other views of the scene (the mirror, the picture-in-picture).
    return Panels.ContainsByPredicate([](const FPanel& P) { return P.Face.IsValid() && P.Face->WasRecentlyRendered(0.1f); });
}

void FVenueScreens::Draw(int64 Second,const FVenueScreenModel& Model)
{
    UWorld* World=Owner.Get();
    FTextureRenderTargetResource* Resource=Picture.IsValid() ? Picture->GameThread_GetRenderTargetResource() : nullptr;
    if (!World || !Resource) { return; }
    DrawnSecond=Second;
    FCanvas Canvas(Resource,nullptr,World,World->GetFeatureLevel());
    Canvas.Clear(FLinearColor(0.004f,0.006f,0.010f));
    const auto Fill=[&](double X,double Y,double W,double H,const FLinearColor& Colour)
    {
        FCanvasTileItem Tile(FVector2D(X,Y),FVector2D(W,H),Colour);
        Tile.BlendMode=SE_BLEND_Opaque;
        Canvas.DrawItem(Tile);
    };
    const auto Font=[](int32 Size) { return FCoreStyle::GetDefaultFontStyle("Bold",Size); };
    const TSharedRef<FSlateFontMeasure> Measure=FSlateApplication::Get().GetRenderer()->GetFontMeasureService();
    // Align: 0 left, 1 right. Wide text is set smaller, never cut.
    const auto Text=[&](double X,double Y,const FString& Line,int32 Size,const FLinearColor& Colour,int32 Align,double Room)
    {
        if (Line.IsEmpty()) { return; }
        const double Full=Measure->Measure(Line,Font(Size)).X;
        const int32 Fit=Full>Room ? FMath::Max(8,FMath::FloorToInt32(Size*Room/Full)) : Size;
        const FVector2D Extent(Measure->Measure(Line,Font(Fit)));
        FCanvasTextItem Item(FVector2D(Align ? X-Extent.X : X,Y-Extent.Y*0.5),FText::FromString(Line),Font(Fit),Colour);
        Item.Font=GEngine->GetSmallFont(); // the item draws nothing without a font asset; Font(Fit) is what is used
        Canvas.DrawItem(Item);
    };
    const FLinearColor White(0.86f,0.88f,0.90f), Amber(1.0f,0.55f,0.06f), Red(0.85f,0.06f,0.05f);
    Fill(0,0,PictureW,72,FLinearColor(0.012f,0.055f,0.090f));
    Fill(0,72,PictureW,4,Amber);
    Text(28,36,Model.Header,34,White,0,960);
    constexpr double RowH=50.0;
    for (int32 I=0; I<Model.Rows.Num() && I<FVenueScreenModel::MaxRows; ++I)
    {
        const FVenueScreenRow& R=Model.Rows[I];
        const double Y=76.0+RowH*I, Mid=Y+RowH*0.5;
        if (I%2) { Fill(0,Y,PictureW,RowH,FLinearColor(0.012f,0.016f,0.022f)); }
        const bool bOut=R.State==TEXT("DNF");
        const FLinearColor Ink=bOut ? White*0.35f : White;
        Text(76,Mid,FString::FromInt(R.Position),27,Ink,1,60);
        Fill(94,Y+7,12,RowH-14,R.Colour);
        Text(204,Mid,R.Number,27,Ink,1,90);
        Text(226,Mid,R.Name,27,Ink,0,430);
        if (R.State==TEXT("PIT"))
        {
            Fill(676,Y+8,84,RowH-16,Amber);
            Text(688,Mid,R.State,22,FLinearColor(0.01f,0.01f,0.01f),0,66);
        }
        if (bOut) { Text(1000,Mid,TEXT("OUT"),27,Red,1,220); }
        else { Text(1000,Mid,R.Gap,27,I==0 ? Amber : White,1,226); }
    }
    // Letters used for the first time are only in the CPU copy of the font atlas until Slate's next tick. A paused
    // picture is drawn once, so send them to the GPU now.
    FSlateApplication::Get().GetRenderer()->GetFontCache()->UpdateCache();
    Canvas.Flush_GameThread(true);
    Picture->UpdateResourceImmediate(false); // resolve and rebuild the mips, keeping the picture
}

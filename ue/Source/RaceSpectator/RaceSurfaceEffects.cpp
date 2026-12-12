#include "RaceSurfaceEffects.h"
#include "RaceSpectator.h"
#include "Components/DecalComponent.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"

void FRaceSurfaceEffects::Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors)
{
    auto Destroy=[](const FLayer& L) { if (auto* C=L.Component.Get()) { C->DestroyComponent(); } };
    for (const auto& C:Cars)
    {
        Destroy(C.Nose); Destroy(C.Scuff);
        for(int32 S=0;S<2;++S) { Destroy(C.Soil[S]); Destroy(C.Dust[S]); }
    }
    Cars.Reset();
    if (auto* A=RoadActor.Get()) { A->Destroy(); }
    RoadActor.Reset(); Road[0].Reset(); Road[1].Reset();
    LastFrame=INDEX_NONE; MarkFrames[0].Reset(); MarkFrames[1].Reset(); Seeks=0;
    if (!World || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoSurfaceWear"))) { return; }

    auto* Decal=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceGrime.M_RaceGrime"));
    auto* Plane=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Plane.Plane"));
    UMaterialInterface* Materials[2]={
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceRubberDeposit.M_RaceRubberDeposit")),
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceRubberMarbles.M_RaceRubberMarbles"))};
    UE_LOG(LogRaceSpectator,Display,TEXT("SURFACE_WEAR_MATERIALS grime=%d rubber=%d marble=%d plane=%d"),
        Decal!=nullptr,Materials[0]!=nullptr,Materials[1]!=nullptr,Plane!=nullptr);
    if (Plane && (Materials[0] || Materials[1]))
    {
        auto* Actor=World->SpawnActor<AActor>();
        if (Actor)
        {
            RoadActor=Actor;
            auto* Anchor=NewObject<USceneComponent>(Actor);
            Actor->AddInstanceComponent(Anchor); Actor->SetRootComponent(Anchor); Anchor->RegisterComponent();
            for(int32 I=0;I<2;++I)
            {
                if (!Materials[I]) { continue; }
                auto* Mesh=NewObject<UInstancedStaticMeshComponent>(Actor);
                Actor->AddInstanceComponent(Mesh); Mesh->SetupAttachment(Anchor);
                Mesh->SetMobility(EComponentMobility::Movable); Mesh->SetStaticMesh(Plane);
                Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
                Mesh->SetCastShadow(false); Mesh->SetCanEverAffectNavigation(false);
                Mesh->SetReceivesDecals(false); Mesh->SetCollisionResponseToAllChannels(ECR_Ignore);
                Mesh->SetCullDistances(6500,10500); Mesh->SetMaterial(0,Materials[I]);
                Mesh->RegisterComponent(); Road[I]=Mesh;
            }
        }
    }
    if (!Decal) { return; }
    Cars.SetNum(Actors.Num());
    for(int32 Id=0; Id<Actors.Num(); ++Id)
    {
        auto& Car=Cars[Id];
        for(const auto& Weak:Actors[Id])
        {
            auto* A=Cast<AStaticMeshActor>(Weak.Get());
            auto* C=A ? A->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* Shape=C ? C->GetStaticMesh() : nullptr;
            if (!Shape || Shape->GetFName()!=TEXT("body")) { continue; }
            Car.Body=A; Car.Box=Shape->GetBoundingBox();
            if(!Car.Box.IsValid) { break; }
            const auto& B=Car.Box;
            auto New=[&](const FVector& Pos,const FRotator& Rot,const FVector& HalfBox,FLinearColor Tint,float Pattern) -> FLayer
            {
                auto* D=NewObject<UDecalComponent>(A);
                A->AddInstanceComponent(D); D->SetupAttachment(C);
                D->SetMobility(EComponentMobility::Movable);
                D->SetRelativeLocationAndRotation(Pos,Rot); D->DecalSize=HalfBox;
                D->SetVisibility(false); D->FadeScreenSize=.008f;
                auto* MID=UMaterialInstanceDynamic::Create(Decal,D);
                MID->SetScalarParameterValue(TEXT("Coverage"),0.f);
                MID->SetScalarParameterValue(TEXT("Pattern"),Pattern);
                MID->SetScalarParameterValue(TEXT("Seed"),float(Id)*17.57f);
                MID->SetVectorParameterValue(TEXT("DirtTint"),Tint);
                D->SetDecalMaterial(MID); D->RegisterComponent();
                return {D,MID,0};
            };
            const double Front=B.Max.X,Rear=B.Min.X,L=Front-Rear;
            // Nose film, not a brown blanket on the whole car. The underbody
            // streaks are low and lateral like tyre fling on actual sprint cars.
            Car.Nose=New(FVector(Front-L*.17,0.,B.Min.Z+49.),FRotator(-90.,0.,0.),
                FVector(47.,(B.Max.Y-B.Min.Y)*.40,L*.14),FLinearColor(.040f,.025f,.014f),0.f);
            for(int32 I=0;I<2;++I)
            {
                const double Sign=I==0?-1.:1.;
                const double Wall=I==0? B.Min.Y:B.Max.Y;
                const FRotator Rot(0.,Sign*-90.,0.);
                Car.Soil[I]=New(FVector(Rear+L*.43,Wall,B.Min.Z+21.),Rot,
                    FVector(38.,L*.39,21.),FLinearColor(.105f,.075f,.034f),1.f);
                Car.Dust[I]=New(FVector(Front-L*.22,Wall,B.Min.Z+29.),Rot,
                    FVector(46.,L*.23,29.),FLinearColor(.038f,.036f,.031f),2.f);
            }
            Car.Scuff=New(FVector::ZeroVector,FRotator::ZeroRotator,FVector(54.,39.,18.),
                          FLinearColor(.042f,.037f,.032f),3.f);
            if(auto* D=Car.Scuff.Component.Get()) { D->SortOrder=6; }
            break;
        }
    }
}

void FRaceSurfaceEffects::Apply(const FSimRecording& Recording,int64 Frame)
{
    if (Frame==LastFrame || Frame<0 || Frame>=Recording.NumPublished()) { return; }
    const auto& F=Recording.Get(Frame);
    auto Set=[](FLayer& L,uint8 Amount)
    {
        if(Amount==L.Last) { return; }
        L.Last=Amount;
        if(auto* M=L.Material.Get()) { M->SetScalarParameterValue(TEXT("Coverage"),Amount/255.f); }
    };
    for(int32 C=0; C<Cars.Num() && C<int32(F.CarCount); ++C)
    {
        auto& Car=Cars[C]; const auto& D=F.Grime[C];
        Set(Car.Nose,D.Nose);
        Set(Car.Soil[0],D.SoilLeft); Set(Car.Soil[1],D.SoilRight);
        Set(Car.Dust[0],D.BrakeDust); Set(Car.Dust[1],D.BrakeDust);
        Set(Car.Scuff,D.Scuff);
        const FIntVector P(D.ContactX,D.ContactY,D.ContactZ);
        if(D.Scuff && P!=Car.ScuffPoint)
        {
            Car.ScuffPoint=P;
            if(auto* Decal=Car.Scuff.Component.Get())
            {
                const auto& B=Car.Box;
                FVector Pt(P.X,P.Y,FMath::Clamp<double>(P.Z,B.Min.Z+11.,B.Max.Z-13.));
                FRotator Rot;
                // The penalty solver uses a box; project outward to actual
                // sheet metal around its measured contact instead of drawing
                // a disconnected sticker at the OBB intersection.
                const double X=Pt.X>=0. ? B.Max.X : B.Min.X;
                const double Y=Pt.Y>=0. ? B.Max.Y : B.Min.Y;
                if(FMath::Abs(Pt.X-X)<FMath::Abs(Pt.Y-Y))
                {
                    Pt.X=X; Pt.Y=FMath::Clamp(Pt.Y,B.Min.Y+12.,B.Max.Y-12.);
                    Rot=FRotator(0.,X>0.?180.:0.,0.);
                }
                else
                {
                    Pt.Y=Y; Pt.X=FMath::Clamp(Pt.X,B.Min.X+12.,B.Max.X-12.);
                    Rot=FRotator(0.,Y>0.?-90.:90.,0.);
                }
                Decal->SetRelativeLocationAndRotation(Pt,Rot);
            }
        }
    }
    if (Road[0].IsValid() || Road[1].IsValid())
    {
        const bool bSeek=Frame<LastFrame;
        if(bSeek)
        {
            // Remove only the future suffix. Reverse scrubbing does not
            // rebuild thousands of unchanged instances each input step.
            for (int32 I=0;I<2;++I)
            {
                auto& History=MarkFrames[I];
                int32 End=History.Num();
                while (End>0 && History[End-1]>Frame) { --End; }
                if (End<History.Num())
                {
                    TArray<int32> Remove;
                    Remove.Reserve(History.Num()-End);
                    for(int32 J=History.Num()-1;J>=End;--J) { Remove.Add(J); }
                    if(auto* R=Road[I].Get()) { R->RemoveInstances(Remove,true); }
                    History.SetNum(End,EAllowShrinking::No);
                }
            }
            ++Seeks;
        }
        TArray<FTransform> Poses[2];
        TArray<int64> NewFrames[2];
        // Only cadence-bearing frames contain events. First slot has sim tick 0.
        const int64 First=bSeek?Frame+1:FMath::Max<int64>(0,LastFrame+1);
        const int64 Aligned=((First+SimMarkCadence-1)/SimMarkCadence)*SimMarkCadence;
        for (int64 K=Aligned;K<=Frame;K+=SimMarkCadence)
        {
            const auto& Sample=Recording.Get(K);
            for (int32 J=0;J<Sample.SurfaceMarkCount;++J)
            {
                const auto& Mark=Sample.SurfaceMarks[J];
                const int32 Kind=int32(Mark.Kind)-1;
                if(Kind<0 || Kind>1 || MarkFrames[Kind].Num()+Poses[Kind].Num()>=SimMarkLimit) { continue; }
                const FVector N=FVector(Mark.Normal).GetSafeNormal();
                if(N.Z<.48) { continue; }
                const FVector Fwd=(FVector(Mark.Direction)-N*FVector::DotProduct(FVector(Mark.Direction),N)).GetSafeNormal();
                if(Fwd.IsNearlyZero()) { continue; }
                const float Strength=Mark.Strength/255.f;
                const FVector Size=Kind==0 ? FVector(.35+.62*Strength,.14+.10*Strength,1.)
                    : FVector(.27+.20*Strength,.24+.10*Strength,1.);
                Poses[Kind].Emplace(FRotationMatrix::MakeFromXZ(Fwd,N).ToQuat(),
                    FVector(Mark.Point)+N*(Kind==0?1.15:1.25),Size);
                NewFrames[Kind].Add(K);
            }
        }
        for (int32 I=0;I<2;++I)
        {
            if(auto* R=Road[I].Get(); R && !Poses[I].IsEmpty())
            {
                R->AddInstances(Poses[I],false,true,false);
                MarkFrames[I].Append(NewFrames[I]);
            }
        }
    }
    LastFrame=Frame;
}

void FRaceSurfaceEffects::UpdateEye(const FVector& Eye)
{
    const auto Near=[&](const FLayer& L,bool bClose)
    {
        if(auto* D=L.Component.Get())
        {
            const bool Show=bClose && L.Last>=8;
            if(D->IsVisible()!=Show) { D->SetVisibility(Show); }
        }
    };
    for(const auto& C:Cars)
    {
        const auto* A=C.Body.Get();
        if(!A) { continue; }
        const bool bNear=FVector::DistSquared(A->GetActorLocation(),Eye)<49000000.;
        Near(C.Nose,bNear); Near(C.Scuff,bNear);
        for(int32 I=0;I<2;++I) { Near(C.Soil[I],bNear); Near(C.Dust[I],bNear); }
    }
}

void FRaceSurfaceEffects::WriteReport(const FString& Path) const
{
    int32 Bound=0,Visible=0,Dirty=0,Soiled=0,Scuffed=0;
    for(const auto& C:Cars) {
        Bound+=C.Nose.Material.IsValid();
        const FLayer* Layers[]={&C.Nose,&C.Scuff,&C.Soil[0],&C.Soil[1],&C.Dust[0],&C.Dust[1]};
        for (const auto* L:Layers) { if(const auto* D=L->Component.Get()) { Visible+=D->IsVisible(); } }
        Dirty+=C.Nose.Last>=8 || C.Dust[0].Last>=8;
        Soiled+=C.Soil[0].Last>=8 || C.Soil[1].Last>=8; Scuffed+=C.Scuff.Last>=8; }
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("frame=%lld\nbound_cars=%d\nvisible_decals=%d\nwear_cars=%d\nsoil_cars=%d\nscuffed_cars=%d\nrubber=%d\nmarbles=%d\nrewinds=%d\n"),
        LastFrame,Bound,Visible,Dirty,Soiled,Scuffed,MarkFrames[0].Num(),MarkFrames[1].Num(),Seeks),*Path);
}

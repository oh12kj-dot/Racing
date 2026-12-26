#include "RaceGarageStudio.h"
#include "GaragePhotoCamera.h"
#include "SimAppOptions.h"

#include "Components/DirectionalLightComponent.h"
#include "Components/PointLightComponent.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "ProceduralMeshComponent.h"
#include "SpectatorBodyMesh.h"

namespace
{
constexpr double HX = 1700., HY = 1500., H = 780.; // half length, half width and height, cm

void AddShell(AActor* Room, bool bPhoto)
{
    using namespace SpectatorBody;
    // Local frame: +X car forward, +Y right, +Z up, origin on the floor under the car.
    FMesh Shell;
    const auto Quad = [&Shell](FVector A, FVector B, FVector C, FVector D, FVector N, FColor Col)
    {
        const int32 F = Shell.P.Num();
        for (const FVector& V : {A, B, C, D}) Shell.Vertex(V, N, Col);
        Shell.Tri(F, F+1, F+2); Shell.Tri(F, F+2, F+3);
    };
    const FColor Floor = bPhoto ? FColor(184,184,184,74) : FColor(150,152,156,74);
    const FColor Wall = bPhoto ? Floor : FColor(96,99,104,74);
    const FColor Ceil = bPhoto ? Floor : FColor(118,120,124,74);
    const FColor Band = bPhoto ? Floor : FColor(38,40,44,74);
    Quad({-HX,-HY,0},{HX,-HY,0},{HX,HY,0},{-HX,HY,0},FVector::UpVector,Floor);
    Quad({-HX,-HY,H},{-HX,HY,H},{HX,HY,H},{HX,-HY,H},-FVector::UpVector,Ceil);
    Quad({HX,-HY,0},{HX,-HY,H},{HX,HY,H},{HX,HY,0},-FVector::ForwardVector,Wall);
    Quad({-HX,-HY,0},{-HX,HY,0},{-HX,HY,H},{-HX,-HY,H},FVector::ForwardVector,Wall);
    Quad({-HX,HY,0},{HX,HY,0},{HX,HY,H},{-HX,HY,H},-FVector::RightVector,Wall);
    Quad({-HX,-HY,0},{-HX,-HY,H},{HX,-HY,H},{HX,-HY,0},FVector::RightVector,Wall);
    // Dark skirting band and a turntable disc under the car.
    Quad({HX-1,-HY,0},{HX-1,-HY,60},{HX-1,HY,60},{HX-1,HY,0},-FVector::ForwardVector,Band);
    Quad({-HX+1,-HY,0},{-HX+1,HY,0},{-HX+1,HY,60},{-HX+1,-HY,60},FVector::ForwardVector,Band);
    Quad({-HX,HY-1,0},{HX,HY-1,0},{HX,HY-1,60},{-HX,HY-1,60},-FVector::RightVector,Band);
    Quad({-HX,-HY+1,0},{-HX,-HY+1,60},{HX,-HY+1,60},{HX,-HY+1,0},FVector::RightVector,Band);
    if (!bPhoto)
    {
        const int32 C0 = Shell.P.Num();
        Shell.Vertex({0,0,1.2},FVector::UpVector,FColor(60,62,66,74));
        for (int32 K=0;K<48;++K)
        {
            const double A = 2.*PI*K/48.;
            Shell.Vertex({620.*FMath::Cos(A),620.*FMath::Sin(A),1.2},FVector::UpVector,FColor(60,62,66,74));
        }
        for (int32 K=0;K<48;++K) Shell.Tri(C0, C0+1+K, C0+1+(K+1)%48);
    }
    if (auto* Material = LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable")))
    {
        if (auto* Mesh = Shell.Install(Room, Material))
        {
            Mesh->SetCastShadow(true);
            if (bPhoto) Mesh->SetVisibleInRayTracing(false);
        }
    }
}

void AddBackdrop(AActor* Room, const FVector& Eye)
{
    using namespace SpectatorBody;
        // Keep a neutral backdrop inside the fixed camera's depth range.
        const FVector Front = Eye.GetSafeNormal2D();
        const FVector Across = FVector::CrossProduct(FVector::UpVector, Front)*1350.;
        const FVector Up(0.,0.,1100.);
        const FVector Center = -470.*Front + FVector(0.,0.,70.);
        FMesh Backdrop;
        for (const FVector& V : {Center-Across-Up,Center+Across-Up,Center+Across+Up,Center-Across+Up})
            Backdrop.Vertex(V,Front,FColor::White);
        Backdrop.Tri(0,1,2);
        Backdrop.Tri(0,2,3);
        if (auto* Material = LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Engine/EngineMaterials/EmissiveMeshMaterial.EmissiveMeshMaterial")))
        {
            auto* Neutral = UMaterialInstanceDynamic::Create(Material, Room);
            Neutral->SetVectorParameterValue(TEXT("Color"), FLinearColor(.38f,.38f,.38f,1.f));
            if (auto* Mesh = Backdrop.Install(Room, Neutral))
            {
                Mesh->SetCastShadow(false);
                Mesh->SetVisibleInRayTracing(false);
                Mesh->SetAffectDistanceFieldLighting(false);
            }
        }
}

void AddLamps(AActor* Room, bool bPhoto, const FVector& Eye)
{
    USceneComponent* Root = Room->GetRootComponent();
    float StudioCd = bPhoto ? 5.f : 300.f;
    FSimAppOptions::Get().StudioCd.Read(StudioCd);
    const FVector Lamps[] = {{-700,-650,H-40},{700,-650,H-40},{-700,650,H-40},{700,650,H-40},{0,0,H-40}};
    const auto AddLamp = [&](const FVector& At, float Intensity, float Radius, bool bShadow)
    {
        auto* L = NewObject<UPointLightComponent>(Room);
        L->SetupAttachment(Root);
        L->SetMobility(EComponentMobility::Movable);
        L->SetRelativeLocation(At);
        L->SetIntensityUnits(ELightUnits::Candelas);
        L->SetIntensity(Intensity);
        L->SetAttenuationRadius(3600.f);
        L->SetSourceRadius(Radius);
        L->SetLightColor(bPhoto ? FLinearColor::White : FLinearColor(1.f,.97f,.92f));
        L->SetCastShadows(bShadow);
        if (bPhoto) L->SetSpecularScale(.35f);
        Room->AddInstanceComponent(L);
        L->RegisterComponent();
    };
    for (const FVector& At : Lamps)
        AddLamp(At, StudioCd * (At.X==0. ? 1.5f : 1.f), bPhoto ? 175.f : 60.f, true);
    if (bPhoto)
    {
        // Keep the grille, rocker and diffuser readable from each fixed view.
        for (double S : {-1., 1.})
        {
            AddLamp({S*470.,0.,195.}, StudioCd*2.5f, 155.f, false);
            AddLamp({0.,S*480.,220.}, StudioCd*2.5f, 170.f, false);
        }
        auto* Fill = NewObject<UDirectionalLightComponent>(Room);
        Fill->SetupAttachment(Root);
        Fill->SetMobility(EComponentMobility::Movable);
        Fill->SetRelativeRotation(FRotator(-24.f, (-Eye).Rotation().Yaw + 4.f, 0.f));
        Fill->SetIntensity(2.5f);
        Fill->SetCastShadows(false);
        Fill->SetSpecularScale(.35f);
        Room->AddInstanceComponent(Fill);
        Fill->RegisterComponent();
    }
}
}

AActor* RaceGarageStudio::BuildRoom(UWorld* World, const FGaragePhotoCamera& Photo)
{
    auto* Room = World->SpawnActor<AActor>();
    auto* Root = NewObject<USceneComponent>(Room);
    Room->SetRootComponent(Root);
    Root->SetMobility(EComponentMobility::Movable);
    Root->RegisterComponent();
    AddShell(Room, Photo.bEnabled);
    if (Photo.bEnabled) AddBackdrop(Room, Photo.Eye);
    AddLamps(Room, Photo.bEnabled, Photo.Eye);
    return Room;
}

#include "BrakeLockSmoke.h"
#include "SimRecording.h"
#include "GameFramework/Actor.h"
#include "Engine/World.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"

float FBrakeLockSmoke::Strength(float Speed,float Pedal,float Load,float Slip)
{
    if (!(Speed > 13.f && Pedal >= .32f && Load >= 650.f && Slip >= .23f)) return 0.f;
    const float SlipStrength=FMath::Clamp((Slip-.21f)/.47f,0.f,1.f);
    return SlipStrength * FMath::Clamp(Load/3500.f,.24f,1.f) * FMath::Clamp((Speed-10.f)/22.f,.19f,1.f);
}

void FBrakeLockSmoke::Bind(AActor* Owner)
{
    if (!Owner || Component.IsValid()) return;
    auto* Material=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceSoftPuff.M_RaceSoftPuff"));
    if (!Material) return;
    AActor* Visible=Owner->GetWorld()->SpawnActor<AActor>();
    if (!Visible) return;
    auto* Mesh=NewObject<UProceduralMeshComponent>(Visible,TEXT("BrakeLockSmoke"));
    Visible->AddInstanceComponent(Mesh);
    Visible->SetRootComponent(Mesh);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->SetCastShadow(false);
    Mesh->SetVisibleInRayTracing(false);
    Mesh->RegisterComponent();
    Mesh->SetMaterial(0,Material);
    Component=Mesh;
}

void FBrakeLockSmoke::Update(const FSimRecording& Tape,int64 Frame,const FVector& Eye)
{
    auto* Mesh=Component.Get();
    if (!Mesh || Frame<0 || Frame>=Tape.NumPublished() || (Frame==LastPicture && Eye.Equals(LastEye,.20))) return;
    LastPicture=Frame;
    LastEye=Eye;
    TArray<FVector> V,Normals;
    TArray<FVector2D> Uv;
    TArray<FLinearColor> Colors;
    TArray<int32> Indices;
    Puffs=0;
    const int64 Recent=Frame-Frame%SimLockCadence;
    constexpr double Life=.78;
    for (int64 K=Recent; K>=0 && double(Frame-K)/SimFrameHz<Life && Puffs<64; K-=SimLockCadence)
    {
        const auto& Read=Tape.Get(K);
        const double Age=double(Frame-K)/SimFrameHz;
        for (int32 I=0; I<Read.LockCount && Puffs<64; ++I)
        {
            const auto& Hit=Read.LockSmoke[I];
            if (FVector::DistSquared(Eye,FVector(Hit.Point))>FMath::Square(10500.)) continue;
            const FVector P=FVector(Hit.Point)+FVector(Hit.Velocity)*(.24*(1.-FMath::Exp(-4.*Age)))
                + FVector(0,0,12.+52.*Age);
            const FVector Face=(Eye-P).GetSafeNormal();
            const FVector Right=FVector::CrossProduct(FVector::UpVector,Face).GetSafeNormal();
            if (Right.IsNearlyZero()) continue;
            const FVector Up=FVector::CrossProduct(Face,Right);
            const double Radius=17.+63.*Age;
            const float Fade=FMath::Square(float(1.-Age/Life));
            const FLinearColor Tint(.80f,.82f,.84f,FMath::Clamp(Hit.Level*1.15f,0.f,.43f)*Fade);
            const int32 Base=V.Num();
            V.Append({P-Right*Radius-Up*Radius,P+Right*Radius-Up*Radius,P-Right*Radius+Up*Radius,P+Right*Radius+Up*Radius});
            Normals.Append({Face,Face,Face,Face});
            Uv.Append({{0,0},{1,0},{0,1},{1,1}});
            Colors.Append({Tint,Tint,Tint,Tint});
            Indices.Append({Base,Base+2,Base+1,Base+1,Base+2,Base+3});
            ++Puffs;
        }
    }
    if (Puffs) Mesh->CreateMeshSection_LinearColor(0,V,Indices,Normals,Uv,Colors,{},false);
    else if (Mesh->GetNumSections()) Mesh->ClearMeshSection(0);
}

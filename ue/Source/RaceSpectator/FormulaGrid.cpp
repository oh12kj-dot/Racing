#include "FormulaGrid.h"
#include "PitCrewPlayback.h"

#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "SimCoords.h"
#include "DriverPlayback.h"
#include "FormulaAx26Body.h"
#include "FormulaTeamBody.h"
#include "FormulaW17.h"

bool FFormulaGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint)
{
    using namespace FormulaArt;
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    if (!World || !Material || Cars.Num()) return false;
    const FMesh Wheels[]={MakeWheel(true,-1),MakeWheel(true,1),MakeWheel(false,-1),MakeWheel(false,1)};
    Cars.Reserve(SimMaxCars);
    for (int32 J=0;J<SimMaxCars;++J)
    {
        auto* Owner=World->SpawnActor<AActor>();
        if (!Owner) return false;
        FColor Livery=Paint.IsValidIndex(J) ? Paint[J].ToFColor(true) : White;
        Livery.A=74;
        const FColor Trim=J%3==0 ? Flash : J%3==1 ? White : FColor(76,231,208,88);
        auto& Car=Cars.AddDefaulted_GetRef();
        Car.OriginalPaint=Livery;
        Car.Tub=Chassis(Livery,Trim,J+1).Install(Owner,Material);
        Car.Helm=RaceDriver::ShellHelmet(Livery,Trim,false).Install(Owner,Material);
        Car.Controls=Controls(Trim).Install(Owner,Material);
        for(int K=0;K<2;++K) Car.Arms[K].Bind(Owner,Material,K?1.:-1.,Trim,true);
        Car.Panel=Instruments(0,0).Install(Owner,Material);
        Car.Panel->SetCastShadow(false);
        Car.Panel->AttachToComponent(Car.Controls.Get(),FAttachmentTransformRules::SnapToTargetNotIncludingScale);
        for (int32 W=0;W<4;++W) Car.Wheel[W]=Wheels[W].Install(Owner,Material);
        Owner->SetActorHiddenInGame(true);
    }
    return true;
}

UProceduralMeshComponent* FFormulaGrid::CreatePitWheel(AActor* Owner,bool bFront)
{
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    // The +Y face is always turned towards the handler by FormulaService.
    return Owner && Material ? FormulaArt::MakeWheel(bFront,1).Install(Owner,Material) : nullptr;
}

void FFormulaGrid::SetGaragePaint(int32 Index, const FLinearColor* Color)
{
    if (!Cars.IsValidIndex(Index) || !Cars[Index].Tub.IsValid()) return;
    FColor Paint = Color ? Color->ToFColor(true) : Cars[Index].OriginalPaint;
    Paint.A=74;
    const FColor Trim=Index%3==0 ? FormulaArt::Flash : Index%3==1 ? FormulaArt::White : FColor(76,231,208,88);
    const auto Mesh=FormulaArt::Chassis(Paint,Trim,Index+1);
    Cars[Index].Tub->UpdateMeshSection_LinearColor(0,Mesh.P,Mesh.N,Mesh.UV,Mesh.C,{},false);
}

void FFormulaGrid::SetSubject(int32 Index)
{
    Subject=Index;
    for(int32 Slot=0;Slot<Cars.Num();++Slot)
        if(auto* Tub=Cars[Slot].Tub.Get())
            if(auto* Owner=Tub->GetOwner())
            {
                const bool bHidden=Subject!=INDEX_NONE && Slot!=Subject;
                if(Owner->IsHidden()!=bHidden) Owner->SetActorHiddenInGame(bHidden);
            }
}

void FFormulaGrid::Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew)
{
    if (!Cars.IsValidIndex(Index)) return;
    const auto& A=Recording.Get(Frame);
    const auto& B=Recording.Get(Next);
    if (Index>=int32(A.CarCount) || Index>=int32(B.CarCount)) return; // per-car arrays hold CarCount entries
    auto& Car=Cars[Index];
    auto* Root=Car.Tub.Get();
    if (!Root) return;
    auto* Owner=Root->GetOwner();
    const bool bHidden=A.Status[Index].run_state==SIM_RUN_WITHDRAWN || (Subject!=INDEX_NONE && Index!=Subject);
    if (Owner->IsHidden()!=bHidden) Owner->SetActorHiddenInGame(bHidden);
    if (bHidden) return;
    Root->SetWorldTransform(Body);
    double Steer=0.;
    for(int32 K=0;K<4;++K)
    {
        const SimPose& U=A.Wheel[4*Index+K];
        const SimPose& V=B.Wheel[4*Index+K];
        const FVector Hub=FMath::Lerp(SimCoords::ToUeLocation(U.position),SimCoords::ToUeLocation(V.position),Alpha);
        const FQuat Q=FQuat::Slerp(SimCoords::ToUeRotation(U.orientation),SimCoords::ToUeRotation(V.orientation),Alpha);
        if (auto* Wheel=Car.Wheel[K].Get())
        {
            Wheel->SetWorldLocationAndRotation(Hub+FVector(0.,0.,PitCrew.HubLiftCm(Index)),Q);
            const bool bInstalled=!PitCrew.WheelOff(Index,K);
            if (Wheel->IsVisible()!=bInstalled) Wheel->SetVisibility(bInstalled);
        }
        if(K<2)
        {
            // The wheel's spin axis is invariant to rotation about the axle.
            const FVector Axis=Body.InverseTransformVectorNoScale(Q.GetRightVector());
            Steer+=.5*FMath::Atan2(-Axis.X,Axis.Y);
        }
    }
    const int32 Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int32 Lit=FMath::Clamp(FMath::RoundToInt((FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha)-7850.)/315.),0,13);
    const int32 State=Gear*16+Lit;
    if (State!=Car.LastPanel && Car.Panel.IsValid())
    {
        const auto M=FormulaArt::Instruments(Gear,Lit);
        Car.Panel->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastPanel=State;
    }
    const auto Cue=RaceDriver::Helmet(Recording,Frame,Next,Alpha,Index,true);
    if(auto* Helm=Car.Helm.Get())
        Helm->SetRelativeLocationAndRotation(FVector(-14.,0.,66.)+Cue.Shift,Cue.Look);
    const FTransform Grip(FRotator(9.,0.,FMath::Clamp(Steer*415.,-66.,66.)),FVector(34.,0.,56.8));
    if(auto* Steering=Car.Controls.Get()) Steering->SetRelativeTransform(Grip);
    const auto Shift=RaceDriver::Paddle(Recording,Frame,Alpha,Index);
    for(int K=0;K<2;++K)
    {
        const double S=K?1.:-1.;
        const FVector Shoulder=FVector(-10.,13.1*S,49.6)+Cue.Shift*.26;
        Car.Arms[K].Pose(Grip,{0.,14.*S,-.65},Shoulder,{-.22,.17*S,-1.},S,
            26.,22.65,K==Shift.Side?Shift.Pull:0.,K==Shift.Side?Shift.Curl:0.);
    }
}

bool FFormulaGrid::View(FVector& Eye,FVector& Target)
{
    // Slightly off axis as with an eye camera, clear of the helmet and brow.
    Eye=FVector(4.,4.1,69.5);
    Target=FVector(320.,4.1,39.);
    return true;
}

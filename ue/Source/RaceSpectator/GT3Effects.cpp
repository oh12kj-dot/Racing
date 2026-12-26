#include "GT3Effects.h"
#include "GT3Afterfire.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Math/RotationMatrix.h"
#include "Algo/BinarySearch.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"

namespace
{
    constexpr float TailLevel=0.48f, BrakeLevel=7.6f;

    bool PedalLights(double Brake)
    {
        return FMath::IsFinite(Brake) && Brake>=0.05;
    }

    UProceduralMeshComponent* MakeFxCard(USceneComponent* Parent,UMaterialInterface* Source,
                                          UMaterialInstanceDynamic*& OutMaterial)
    {
        AActor* Actor=Parent->GetOwner();
        auto* Mesh=NewObject<UProceduralMeshComponent>(Actor);
        Actor->AddInstanceComponent(Mesh);
        Mesh->SetupAttachment(Parent);
        Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Mesh->SetCastShadow(false);
        Mesh->SetVisibility(false);
        Mesh->RegisterComponent();
        const TArray<FVector> V={{0,-50,-50},{0,50,-50},{0,-50,50},{0,50,50}};
        const TArray<int32> I={0,2,1,1,2,3};
        const TArray<FVector> N={FVector::ForwardVector,FVector::ForwardVector,FVector::ForwardVector,FVector::ForwardVector};
        const TArray<FVector2D> UV={{0,0},{1,0},{0,1},{1,1}};
        Mesh->CreateMeshSection_LinearColor(0,V,I,N,UV,{}, {},false);
        OutMaterial=UMaterialInstanceDynamic::Create(Source,Mesh);
        Mesh->SetMaterial(0,OutMaterial);
        return Mesh;
    }
}

bool FGT3Effects::RunSelfTest()
{
    return !PedalLights(0.0) && !PedalLights(0.0499) && PedalLights(0.05)
        && PedalLights(0.72) && PedalLights(1.0) && !PedalLights(-1.0);
}

bool FGT3Effects::IsBrake(const FSimRecording& Recording,int64 Frame,int32 Car)
{
    const FSimFrame& K=Recording.Get(Frame);
    return Car>=0 && Car<int32(K.CarCount)
        && K.Status[Car].run_state!=SIM_RUN_WITHDRAWN && PedalLights(K.Pedals[Car].brake);
}

void FGT3Effects::Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* Track)
{
    if (!World || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGT3Effects"))) { return; }
    SurfaceWear.Bind(World,Actors,Track);
    UMaterialInterface* Lamp=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/CarEffects/M_GT3TailLens.M_GT3TailLens"));
    UMaterialInterface* Heat=FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGT3Heat")) ? nullptr :
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3ExhaustHaze.M_GT3ExhaustHaze"));
    UMaterialInterface* Flame=FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGT3Afterfire")) ? nullptr :
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Afterfire/M_GT3Afterfire.M_GT3Afterfire"));
    Bindings.SetNum(Actors.Num());
    for(int32 C=0; C<Actors.Num(); ++C)
    {
        FCar& Car=Bindings[C];
        const bool bFlame=Flame && RaceAfterfire::State::Enabled(C);
        bool bBoundFlame=false, bBoundHeat=false;
        for (const auto& Weak:Actors[C])
        {
            const AStaticMeshActor* A=Cast<AStaticMeshActor>(Weak.Get());
            auto* Comp=A ? A->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* Part=Comp ? Comp->GetStaticMesh() : nullptr;
            if(!Part) { continue; }
            if(Lamp && Part->GetFName()==TEXT("rear_lamps"))
            {
                const auto& Slots=Part->GetStaticMaterials();
                for(int32 I=0; I<Slots.Num(); ++I)
                {
                    if(Slots[I].MaterialSlotName!=TEXT("M_GridTaillight") && Slots.Num()!=1) { continue; }
                    auto* Tint=UMaterialInstanceDynamic::Create(Lamp,Comp);
                    Tint->SetScalarParameterValue(TEXT("LampEmission"),TailLevel);
                    Comp->SetMaterial(I,Tint);
                    Car.Lenses.Add(Tint);
                }
            }
            if((Heat || bFlame) && Part->GetFName()==TEXT("exhaust_outlets"))
            {
                const FBox Box=Part->GetBoundingBox();
                FVector Port=Box.GetCenter();
                if(!Box.IsValid || Port.X<-450. || Port.X>180. || Port.Z<0. || Port.Z>120.) { continue; }
                const double Span=Box.Max.Y-Box.Min.Y;
                // Match physical outlet geometry, not where along the wheelbase
                // the exit sits: the AMG side exit is now aft of car centre.
                const bool bSide=Span>125. || (Port.X>-190. && FMath::Abs(Port.Y)>45.);
                const bool bTwin=bSide ? Span>125. : Span>16.;
                const int32 Count=bTwin ? 2 : 1;
                for(int32 I=0; I<Count; ++I)
                {
                    FVector Flow(-1.,0.,0.);
                    if(bSide)
                    {
                        const double Side=bTwin ? (I==0?-1.:1.) : FMath::Sign(Port.Y);
                        Port.Y=Side<0. ? Box.Min.Y : Box.Max.Y;
                        Flow=FVector(-.20,Side,0.).GetSafeNormal();
                    }
                    else
                    {
                        Port.X=Box.Min.X;
                        const double Mid=(Box.Max.Y+Box.Min.Y)*.5;
                        if(bTwin) Port.Y=Mid+(I==0?-1.:1.)*(Span>34.? Span*.5-5.:Span*.265);
                    }
                    UMaterialInstanceDynamic* Instance=nullptr;
                    auto* Card=Heat ? MakeFxCard(Comp,Heat,Instance) : nullptr;
                    UMaterialInstanceDynamic* FlameInstance=nullptr;
                    auto* FlameCard=bFlame ? MakeFxCard(Comp,Flame,FlameInstance) : nullptr;
                    Car.Outlets.Add({Port,Flow,Card,Instance,FlameCard,FlameInstance});
                    bBoundHeat |= Card!=nullptr;
                    bBoundFlame |= FlameCard!=nullptr;
                    FlameCards += FlameCard!=nullptr;
                    ++NumOutlets;
                }
            }
        }
        CarsWithLights+=!Car.Lenses.IsEmpty();
        CarsWithHaze+=bBoundHeat;
        FlameCars+=bBoundFlame;
    }
}

void FGT3Effects::BindPipes(TConstArrayView<FPipe> Pipes)
{
    UMaterialInterface* Heat=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3ExhaustHaze.M_GT3ExhaustHaze"));
    UMaterialInterface* Flame=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Afterfire/M_GT3Afterfire.M_GT3Afterfire"));
    for(const FPipe& Pipe:Pipes)
    {
        if(!Pipe.On || Pipe.Car<0 || Pipe.Car>=SimMaxCars) { continue; }
        if(Bindings.Num()<=Pipe.Car) { Bindings.SetNum(Pipe.Car+1); Pops.SetNum(Pipe.Car+1); }
        FCar& Car=Bindings[Pipe.Car];
        UMaterialInstanceDynamic *HazeLook=nullptr,*FlameLook=nullptr;
        auto* Card=Heat ? MakeFxCard(Pipe.On,Heat,HazeLook) : nullptr;
        auto* Torch=Flame && Pipe.Pops>=0 ? MakeFxCard(Pipe.On,Flame,FlameLook) : nullptr;
        CarsWithHaze+=Card && Car.Outlets.IsEmpty();
        FlameCars+=Torch && Pops[Pipe.Car].Slot<0;
        if(Torch) { Pops[Pipe.Car].Slot=Pipe.Pops; ++FlameCards; }
        Car.Outlets.Add({Pipe.Port,FVector(-1.,0.,0.),Card,HazeLook,Torch,FlameLook});
        ++NumOutlets;
    }
    UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx class_exhaust=%d haze_cars=%d outlets=%d flame_cars=%d"),CarsWithHaze>0?1:0,CarsWithHaze,NumOutlets,FlameCars);
}

// The lifts that crackle, by the same rule as the GT3 cars. Read once, in order, so a seek finds the same ones.
void FGT3Effects::ReadPops(const FSimRecording& Recording)
{
    if(Pops.IsEmpty()) { return; }
    for(const int64 End=Recording.NumPublished();PopsRead<End;++PopsRead)
    {
        const FSimFrame& K=Recording.Get(PopsRead);
        for(int32 C=0;C<Pops.Num() && C<int32(K.CarCount);++C)
        {
            FPops& P=Pops[C];
            if(P.Slot<0) { continue; }
            uint8 Age=0; float Power=0.f;
            P.State.Step(uint32(P.Slot),K.SimTick,K.SimTick>=K.GreenTick && K.Status[C].run_state==SIM_RUN_RUNNING,
                K.Status[C].speed_mps,K.EngineRpm[C],K.Pedals[C].throttle,Age,Power);
            if(Age==1)
            {
                P.Start.Add(PopsRead); P.Power.Add(Power);
                UE_LOG(LogTemp,Verbose,TEXT("SIMAPP course_pop car=%d t=%.2f"),C+1,double(PopsRead)/SimFrameHz);
            }
        }
    }
}

void FGT3Effects::ApplyLamps(const FSimRecording& Recording,int64 Frame)
{
    if (Frame==LastFrame) { return; }
    SurfaceWear.Apply(Recording,Frame);
    LastFrame=Frame;
    const FSimFrame& K=Recording.Get(Frame);
    bool bMovingBrake=false;
    for(int32 C=0; C<Bindings.Num() && C<int32(K.CarCount); ++C)
    {
        FCar& Car=Bindings[C];
        const bool bBrake=IsBrake(Recording,Frame,C);
        const bool bWithdrawn=K.Status[C].run_state==SIM_RUN_WITHDRAWN;
        if (!Car.Lenses.IsEmpty() && bBrake && K.Status[C].speed_mps>3.0) { bMovingBrake=true; }
        if (Car.bLit==bBrake && Car.bHidden==bWithdrawn) { continue; }
        if(!Car.Lenses.IsEmpty() && bBrake!=Car.bLit) { ++BrakeFlips; }
        Car.bLit=bBrake; Car.bHidden=bWithdrawn;
        for(const auto& Lens:Car.Lenses)
            if(auto* MID=Lens.Get())
                MID->SetScalarParameterValue(TEXT("LampEmission"),bWithdrawn ? 0.f : (bBrake ? BrakeLevel : TailLevel));
    }
    MovingBrakeFrames+=bMovingBrake;
}

void FGT3Effects::UpdateHeat(const FSimRecording& Recording,int64 Frame,double Seconds,const TArray<FTransform>& Cars,const FVector& Eye)
{
    SurfaceWear.UpdateEye(Eye);
    ReadPops(Recording);
    const FSimFrame& K=Recording.Get(Frame);
    int32 Visible=0, VisibleFlames=0;
    for(int32 C=0; C<Bindings.Num() && C<Cars.Num() && C<int32(K.CarCount); ++C)
    {
        const FCar& Car=Bindings[C];
        if(Car.Outlets.IsEmpty()) { continue; }
        uint8 PopAge=K.AfterfireAge[C];
        float PopPower=K.AfterfirePower[C];
        if(Pops.IsValidIndex(C))
        {
            PopAge=0; PopPower=0.f;
            const int32 At=Algo::UpperBound(Pops[C].Start,Frame)-1;
            if(At>=0 && Frame-Pops[C].Start[At]<RaceAfterfire::BurstTicks)
            { PopAge=uint8(Frame-Pops[C].Start[At]+1); PopPower=Pops[C].Power[At]; }
        }
        const auto& Body=Cars[C];
        const FVector Up=Body.GetRotation().GetUpVector();
        const FVector ToEye=(Eye-Body.GetLocation()).GetSafeNormal();
        const double Range=FVector::Dist(Body.GetLocation(),Eye);
        const float RangeFade=FMath::Clamp((2700.0-Range)/1500.0,0.0,1.0);
        const double Speed=FMath::Clamp(K.Status[C].speed_mps,0.0,100.0);
        const float Throttle=float(FMath::Clamp(K.Pedals[C].throttle,0.0,1.0));
        const float Heat=RangeFade*FMath::Lerp(0.43f,0.83f,Throttle)*FMath::Lerp(1.0f,0.58f,float(Speed/100.0));
        for(int32 I=0; I<Car.Outlets.Num(); ++I)
        {
            const FOutlet& Outlet=Car.Outlets[I];
            const FVector Exit=Body.TransformVectorNoScale(Outlet.Flow);
            const double View=FVector::DotProduct(Exit,ToEye);
            const float Haze=Heat*FMath::Clamp((View+.08)/.53,0.,1.);
            if (auto* Torch=Outlet.FlameCard.Get())
            {
                auto* FlameMaterial=Outlet.FlameMaterial.Get();
                const uint8 Age=PopAge;
                const FVector Port=Body.TransformPosition(Outlet.Local);
                const FVector Facing=(Eye-Port).GetSafeNormal();
                const float Power=PopPower * FMath::Clamp(float((12000.0-Range)/4000.0),0.f,1.f);
                const bool bFlame=FlameMaterial && Age && Power>0.04f && View>-0.31 &&
                    !Facing.IsNearlyZero() && K.Status[C].run_state==SIM_RUN_RUNNING;
                if(Torch->IsVisible()!=bFlame) { Torch->SetVisibility(bFlame); }
                if(bFlame)
                {
                    const float Life=FMath::Clamp(float(Seconds*SimFrameHz-double(Frame)+double(Age-1))/
                        RaceAfterfire::BurstTicks,0.f,1.f);
                    const FVector Flow=(Exit+Up*0.17).GetSafeNormal();
                    FVector Axis=FVector::VectorPlaneProject(Flow,Facing).GetSafeNormal();
                    if(Axis.IsNearlyZero()) { Axis=FVector::VectorPlaneProject(Up,Facing).GetSafeNormal(); }
                    const float Length=FMath::Lerp(34.f,16.f,Life)*FMath::Lerp(0.85f,1.13f,Power);
                    // Keep the base at the outlet even when the viewing angle foreshortens the flame.
                    const float Projected=FMath::Clamp(float(FVector::CrossProduct(Flow,Facing).Size()),0.32f,1.f);
                    const FVector Centre=Port+Exit*4.5+Axis*(0.49*Length*Projected);
                    Torch->SetWorldTransform(FTransform(FRotationMatrix::MakeFromXZ(Facing,Axis).ToQuat(),
                        Centre,FVector(1.0,FMath::Lerp(0.18,0.10,double(Life)),Length*Projected/100.0)));
                    FlameMaterial->SetScalarParameterValue(TEXT("Life"),Life);
                    FlameMaterial->SetScalarParameterValue(TEXT("Power"),Power);
                    FlameMaterial->SetScalarParameterValue(TEXT("Phase"),float(FMath::Fmod(double(K.SimTick-Age+1)*1.618+C*0.7+I*0.31,6.283185)));
                    ++VisibleFlames;
                }
            }
            auto* Card=Outlet.Card.Get();
            auto* Material=Outlet.Material.Get();
            if(!Card || !Material) { continue; }
            const bool bShow=Haze>0.025f && K.Status[C].run_state!=SIM_RUN_WITHDRAWN;
            if(Card->IsVisible()!=bShow) { Card->SetVisibility(bShow); }
            if(!bShow) { continue; }
            const FVector Centre=Body.TransformPosition(Outlet.Local)+Exit*(34.0+0.24*Speed)+Up*13.0;
            const FVector Facing=(Eye-Centre).GetSafeNormal();
            const FVector Direction=Exit+Up*0.60;
            if(Facing.IsNearlyZero()) { Card->SetVisibility(false); continue; }
            const FVector Axis=FVector::VectorPlaneProject(Direction,Facing).GetSafeNormal();
            if(Axis.IsNearlyZero()) { Card->SetVisibility(false); continue; }
            const FQuat Rot=FRotationMatrix::MakeFromXZ(Facing,Axis).ToQuat();
            Card->SetWorldTransform(FTransform(Rot,Centre,FVector(1.0,0.29,0.68+0.003*Speed)));
            Material->SetScalarParameterValue(TEXT("ReplayTime"),float(Seconds+C*0.139+I*0.091));
            Material->SetScalarParameterValue(TEXT("HeatAmount"),Heat);
            ++Visible;
        }
    }
    FlameVisibleFrames+=VisibleFlames>0;
    FlameVisiblePeak=FMath::Max(FlameVisiblePeak,VisibleFlames);
    HeatVisibleFrames+=Visible>0;
    HeatVisiblePeak=FMath::Max(HeatVisiblePeak,Visible);
}

void FGT3Effects::WriteReport(const FString& Path) const
{
    SurfaceWear.WriteReport(Path+TEXT(".surface"));
    if(Path.IsEmpty()) { return; }
    const FString Report=FString::Printf(TEXT(
        "lamp_cars=%d\nheat_cars=%d\noutlets=%d\nbrake_flips=%d\nmoving_brake_frames=%d\nheat_visible_frames=%d\nmax_heat_cards=%d\npedal_source=sim_race_pedals\nself_test=%d\nflame_cars=%d\nflame_cards=%d\nflame_visible_frames=%d\nmax_flame_cards=%d\nafterfire_self_test=%d\n"),
        CarsWithLights,CarsWithHaze,NumOutlets,BrakeFlips,MovingBrakeFrames,HeatVisibleFrames,HeatVisiblePeak,RunSelfTest() ? 1 : 0,
        FlameCars,FlameCards,FlameVisibleFrames,FlameVisiblePeak,RaceAfterfire::SelfTest() ? 1 : 0);
    FFileHelper::SaveStringToFile(Report,*Path);
}

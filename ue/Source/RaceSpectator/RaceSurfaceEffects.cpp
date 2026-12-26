#include "RaceSurfaceEffects.h"
#include "SimAppOptions.h"
#include "CourseLook.h"
#include "RaceSpectator.h"
#include "TrackMesh.h"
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

namespace
{
    constexpr int32 MarbleLimit=2400;

    uint32 MarbleHash(uint32 Sample,uint32 Car)
    {
        uint32 N=Sample*0x9e3779b1u+Car*0x85ebca6bu;
        N^=N>>16; N*=0x7feb352du; N^=N>>15; N*=0x846ca68bu; N^=N>>16;
        return N;
    }
}

uint64 FMarbleLog::Key(double S,double T)
{
    return (uint64(uint32(FMath::FloorToInt32(S/2.5)))<<32)|uint32(FMath::FloorToInt32(T/.8));
}

bool FMarbleLog::Add(uint64 InKey,int64 Frame)
{
    if(Num()>=MarbleLimit || Keys.Contains(InKey)) { return false; }
    Keys.Add(InKey); Order.Add(InKey); Frames.Add(Frame);
    return true;
}

int32 FMarbleLog::Rewind(int64 Frame)
{
    int32 Removed=0;
    while(Num()>0 && Frames.Last()>Frame)
    {
        Keys.Remove(Order.Pop(EAllowShrinking::No));
        Frames.Pop(EAllowShrinking::No);
        ++Removed;
    }
    return Removed;
}

float FRaceSurfaceEffects::CoverageParam(uint8 Amount,int32 Layer)
{
    // The recorded values alone gave only 5-15 % opacity, lost at broadcast range.
    constexpr float Gain[4]={2.6f,2.4f,1.8f,1.5f};
    return Amount/255.f*Gain[FMath::Clamp(Layer,0,3)];
}

bool FRaceSurfaceEffects::PlaceMarble(const SimCarStatus& Status,const FTrackStation& Station,uint32 Hash,double& OutT)
{
    if(Status.run_state!=SIM_RUN_RUNNING || Status.pit_phase!=SIM_PIT_RACING || !(Status.speed_mps>15.)
        || !FMath::IsFinite(Status.s) || !FMath::IsFinite(Status.t)
        || FMath::Abs(Station.Curvature)<.0045 || (Hash&0xFFFFu)>=2294u) { return false; }
    // Thrown to the outside of the corner; +t and positive curvature are both left.
    const double Outside=Station.Curvature>0. ? -1. : 1.;
    const double T=Status.t+Outside*(1.7+1.3*((Hash>>16)/65535.));
    OutT=FMath::Clamp(T,-Station.WidthRight+.5,Station.WidthLeft-.5);
    return (OutT-Status.t)*Outside>=1.2;
}

void FRaceSurfaceEffects::Bind(UWorld* World,const TArray<TArray<TWeakObjectPtr<AActor>>>& Actors,const FTrackGeometry* InTrack,
    const FTyreMarkStyle& InStyle)
{
    Style=InStyle; bSoftStreaks=false; Track=InTrack; Marbles.Reset();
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
    if (!World || FSimAppOptions::Get().bNoSurfaceWear) { return; }

    auto* Decal=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceGrime.M_RaceGrime"));
    auto* Plane=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Plane.Plane"));
    UMaterialInterface* Materials[2]={
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceRubberDeposit.M_RaceRubberDeposit")),
        LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceRubberMarbles.M_RaceRubberMarbles"))};
    if (CourseLook::ClassTyreMarks())
        if (auto* Soft=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceRubberStreak.M_RaceRubberStreak")))
        { Materials[0]=Soft; bSoftStreaks=true; }
    if (!Style.bMarbles) { Materials[1]=nullptr; }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP course_vfx tyre_marks=%d"),bSoftStreaks ? 2 : 1);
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
                Mesh->SetCullDistances(20000,28000); Mesh->SetMaterial(0,Materials[I]);
                if (I==0 && bSoftStreaks) { Mesh->SetNumCustomDataFloats(1); }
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
    auto Set=[](FLayer& L,uint8 Amount,int32 Layer)
    {
        if(Amount==L.Last) { return; }
        L.Last=Amount;
        if(auto* M=L.Material.Get()) { M->SetScalarParameterValue(TEXT("Coverage"),CoverageParam(Amount,Layer)); }
    };
    for(int32 C=0; C<Cars.Num() && C<int32(F.CarCount); ++C)
    {
        auto& Car=Cars[C]; const auto& D=F.Grime[C];
        Set(Car.Nose,D.Nose,0);
        Set(Car.Soil[0],D.SoilLeft,2); Set(Car.Soil[1],D.SoilRight,2);
        Set(Car.Dust[0],D.BrakeDust,1); Set(Car.Dust[1],D.BrakeDust,1);
        Set(Car.Scuff,D.Scuff,3);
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
            const auto Trim=[&](int32 I,int32 Old,int32 End)
            {
                if (End>=Old) { return; }
                TArray<int32> Remove;
                Remove.Reserve(Old-End);
                for(int32 J=Old-1;J>=End;--J) { Remove.Add(J); }
                if(auto* R=Road[I].Get()) { R->RemoveInstances(Remove,true); }
            };
            int32 End=MarkFrames[0].Num();
            while (End>0 && MarkFrames[0][End-1]>Frame) { --End; }
            Trim(0,MarkFrames[0].Num(),End);
            MarkFrames[0].SetNum(End,EAllowShrinking::No);
            const int32 Old=Marbles.Num();
            Trim(1,Old,Old-Marbles.Rewind(Frame));
            ++Seeks;
        }
        TArray<FTransform> Poses[2];
        TArray<int64> NewFrames;
        TArray<float> Darkness;
        // Only cadence-bearing frames contain events. First slot has sim tick 0.
        const int64 First=bSeek?Frame+1:FMath::Max<int64>(0,LastFrame+1);
        const int64 Aligned=((First+SimMarkCadence-1)/SimMarkCadence)*SimMarkCadence;
        for (int64 K=Aligned;K<=Frame;K+=SimMarkCadence)
        {
            const auto& Sample=Recording.Get(K);
            for (int32 J=0;J<Sample.SurfaceMarkCount;++J)
            {
                const auto& Mark=Sample.SurfaceMarks[J];
                // Recorded marble events sit on the racing line, so only rubber is drawn.
                if(Mark.Kind!=1 || MarkFrames[0].Num()+Poses[0].Num()>=SimMarkLimit) { continue; }
                const FVector N=FVector(Mark.Normal).GetSafeNormal();
                if(N.Z<.48) { continue; }
                const FVector Fwd=(FVector(Mark.Direction)-N*FVector::DotProduct(FVector(Mark.Direction),N)).GetSafeNormal();
                if(Fwd.IsNearlyZero()) { continue; }
                const float Strength=Mark.Strength/255.f;
                // Long enough to join ten samples a second into a streak.
                if (bSoftStreaks)
                {
                    Poses[0].Emplace(FRotationMatrix::MakeFromXZ(Fwd,N).ToQuat(),FVector(Mark.Point)+N*1.15,
                        FVector(StreakLength(Mark.Speed),(Mark.Wheel<2 ? Style.FrontM : Style.RearM)*1.12,1.));
                    Darkness.Add(Strength);
                }
                else Poses[0].Emplace(FRotationMatrix::MakeFromXZ(Fwd,N).ToQuat(),
                    FVector(Mark.Point)+N*1.15,FVector(.9+2.4*Strength,.20+.06*Strength,1.));
                NewFrames.Add(K);
            }
            for (int32 C=0; Track && Road[1].IsValid() && C<int32(Sample.CarCount) && C<SimMaxCars; ++C)
            {
                const auto& Status=Sample.Status[C];
                if(!FMath::IsFinite(Status.s)) { continue; }
                const uint32 Hash=MarbleHash(uint32(K/SimMarkCadence),uint32(C));
                const FTrackStation Station=Track->At(Status.s);
                double T=0.;
                if(!PlaceMarble(Status,Station,Hash,T) || !Marbles.Add(FMarbleLog::Key(Status.s,T),K)) { continue; }
                const FVector Point=Track->ToUe(Status.s,T,.0125);
                const FVector N=FVector(Station.Normal.X,Station.Normal.Z,Station.Normal.Y).GetSafeNormal();
                const FVector Fwd=Track->ToUe(Status.s+1.,T,.0125)-Point;
                const double U=((Hash>>8)&0xFFu)/255.;
                Poses[1].Emplace(FRotationMatrix::MakeFromXZ(Fwd,N).ToQuat(),Point,FVector(1.2+.6*U,.7+.3*U,1.));
            }
        }
        for (int32 I=0;I<2;++I)
        {
            if(auto* R=Road[I].Get(); R && !Poses[I].IsEmpty())
            {
                const int32 Before=R->GetInstanceCount();
                R->AddInstances(Poses[I],false,true,false);
                if (I==0 && bSoftStreaks)
                    for (int32 J=0;J<Darkness.Num();++J) { R->SetCustomDataValue(Before+J,0,Darkness[J],J==Darkness.Num()-1); }
                if(I==0) { MarkFrames[0].Append(NewFrames); }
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
        const bool bNear=DecalInRange(FVector::DistSquared(A->GetActorLocation(),Eye));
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
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("frame=%lld\nbound_cars=%d\nvisible_decals=%d\nwear_cars=%d\nsoil_cars=%d\nscuffed_cars=%d\nrubber=%d\nmarbles=%d\nmarble_keys=%d\nrewinds=%d\n"),
        LastFrame,Bound,Visible,Dirty,Soiled,Scuffed,MarkFrames[0].Num(),Marbles.Num(),Marbles.Keys.Num(),Seeks),*Path);
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FRaceSurfaceWearTest, "RaceSpectator.SurfaceWear.Readability",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FRaceSurfaceWearTest::RunTest(const FString&)
{
    TestTrue(TEXT("Saturated nose"), FMath::IsNearlyEqual(FRaceSurfaceEffects::CoverageParam(255,0),2.6f));
    for(int32 L=0;L<4;++L) { TestEqual(TEXT("Clean car stays clean"), FRaceSurfaceEffects::CoverageParam(0,L), 0.f); }
    TestTrue(TEXT("More grime, more coverage"), FRaceSurfaceEffects::CoverageParam(100,1)<FRaceSurfaceEffects::CoverageParam(101,1));
    TestTrue(TEXT("Long lens range"), FRaceSurfaceEffects::DecalInRange(15000.*15000.));
    TestFalse(TEXT("Beyond range"), FRaceSurfaceEffects::DecalInRange(30001.*30001.));

    TestTrue(TEXT("Streaks reach the next sample at speed"), FRaceSurfaceEffects::StreakLength(40)>=4. && FRaceSurfaceEffects::StreakLength(40)<=8.);
    TestTrue(TEXT("A slow slide leaves a short one"), FRaceSurfaceEffects::StreakLength(5)<1.5);

    SimCarStatus St{};
    St.run_state=SIM_RUN_RUNNING; St.pit_phase=SIM_PIT_RACING; St.speed_mps=40.; St.s=100.; St.t=0.;
    FTrackStation Left; Left.WidthLeft=Left.WidthRight=7.; Left.Curvature=.01;
    double T=0., Again=0.;
    TestTrue(TEXT("Corner sheds a marble"), FRaceSurfaceEffects::PlaceMarble(St,Left,0,T));
    TestTrue(TEXT("Outside of a left corner, on the road"), T<=-1.2 && T>=-6.5);
    TestTrue(TEXT("Repeatable"), FRaceSurfaceEffects::PlaceMarble(St,Left,0,Again) && T==Again);
    FTrackStation Right=Left; Right.Curvature=-.01;
    TestTrue(TEXT("Outside of a right corner"), FRaceSurfaceEffects::PlaceMarble(St,Right,0,T) && T>=1.2);
    FTrackStation Straight=Left; Straight.Curvature=.003;
    TestFalse(TEXT("No marbles on a straight"), FRaceSurfaceEffects::PlaceMarble(St,Straight,0,T));
    TestFalse(TEXT("Most samples shed nothing"), FRaceSurfaceEffects::PlaceMarble(St,Left,60000,T));
    SimCarStatus Edge=St; Edge.t=-6.;
    TestFalse(TEXT("No room outside a car at the edge"), FRaceSurfaceEffects::PlaceMarble(Edge,Left,0,T));
    SimCarStatus Pit=St; Pit.pit_phase=SIM_PIT_RACING+1;
    TestFalse(TEXT("No marbles from the pit lane"), FRaceSurfaceEffects::PlaceMarble(Pit,Left,0,T));

    FMarbleLog Log;
    TestTrue(TEXT("First marble"), Log.Add(FMarbleLog::Key(100.,-2.),60));
    TestFalse(TEXT("Same cell once"), Log.Add(FMarbleLog::Key(101.,-2.1),66));
    TestTrue(TEXT("Next cell"), Log.Add(FMarbleLog::Key(104.,-2.),120));
    TestEqual(TEXT("Seeking back removes the later one"), Log.Rewind(90), 1);
    TestEqual(TEXT("Its cell is free again"), Log.Keys.Num(), 1);
    TestTrue(TEXT("Replaying lays it again"), Log.Add(FMarbleLog::Key(104.,-2.),120) && Log.Num()==2);
    return true;
}
#endif

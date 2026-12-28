#include "RaceWetVisuals.h"
#include "SimAppOptions.h"
#include "SimRecording.h"
#include "SimCoords.h"
#include "CourseLook.h"
#include "RoadCarGrid.h"
#include "RoadSportRoster.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/FileHelper.h"
#include "ProceduralMeshComponent.h"
#include "StaticMeshResources.h"

namespace
{
    constexpr int32 SprayLimit=144,BeadLimit=144,BladeLimit=14,AirLimit=260;
    // Seen from outside: drops are only a few millimetres, the arms can be read from much further away.
    constexpr int32 OutsideDrops=3,OutsideArms=8;
    constexpr double DropRange=1500.,ArmRange=6500.;
    constexpr double A0=.41,A1=2.62,Period=1.55;
    constexpr float Missing=-10000.f;

    UProceduralMeshComponent* Create(AActor* Owner,const TCHAR* Name,UMaterialInterface* Material,
        int32 Capacity,int32 Priority)
    {
        if(!Material) return nullptr;
        auto* P=NewObject<UProceduralMeshComponent>(Owner,Name);
        Owner->AddInstanceComponent(P);
        P->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        P->SetCastShadow(false);
        P->SetVisibleInRayTracing(false);
        P->SetReceivesDecals(false);
        P->SetTranslucentSortPriority(Priority);
        P->RegisterComponent();
        TArray<FVector> V; V.Init(FVector::ZeroVector,Capacity*4);
        TArray<FLinearColor> C; C.Init(FLinearColor::Transparent,V.Num());
        TArray<int32> Tris; Tris.Reserve(Capacity*6);
        TArray<FVector2D> UV; UV.Reserve(V.Num());
        for(int32 I=0;I<V.Num();I+=4)
        {
            Tris.Append({I,I+2,I+1,I+1,I+2,I+3});
            UV.Append({{0.,0.},{1.,0.},{0.,1.},{1.,1.}});
        }
        P->CreateMeshSection_LinearColor(0,V,Tris,{},UV,C,{},false,false);
        P->SetMaterial(0,Material);
        P->SetVisibility(false);
        return P;
    }

    struct FMist
    {
        FVector Center;
        double Radius,Height,Roll,Depth;
        FLinearColor Color;
    };
    // One arm: hub and length on the pane (in pane widths, from the driver's rest side), inner radius, swept angles.
    struct FWiper { double U,V,Length,Hub,A0,A1; };
    constexpr FWiper OneArm[]={{.483,.105,.45,.15,A0,A1}};
    constexpr FWiper TwoArms[]={{.135,.055,.44,.10,.05,1.62},{.515,.055,.385,.09,.07,1.70}};
    double Cycle(double T) { return T-FMath::FloorToDouble(T); }
    double Ease(double T) { return T*T*(3.-2.*T); }
}

struct FRaceWetVisuals::FCards
{
    TArray<FVector> V;
    TArray<FLinearColor> C;
    int32 Count=0;
    FCards(int32 Size,const FVector& Empty)
    {
        V.Init(Empty,Size*4); C.Init(FLinearColor::Transparent,Size*4);
    }
    void Quad(const FVector& A,const FVector& B,const FVector& D,const FVector& E,
        const FLinearColor& Color)
    {
        if(Count*4>=V.Num()) return;
        const int32 I=4*Count++;
        V[I]=A; V[I+1]=B; V[I+2]=D; V[I+3]=E;
        C[I]=C[I+1]=C[I+2]=C[I+3]=Color;
    }
    void Draw(UProceduralMeshComponent* M) const
    {
        if(!M) return;
        if(Count) M->UpdateMeshSection_LinearColor(0,V,{}, {},C,{},false);
        M->SetVisibility(Count>0);
    }
};

bool FRaceWetVisuals::FGlass::Project(double U,double V,FVector& Position) const
{
    if(!Bounds.IsValid || Depth.Num()!=NY*NZ || U<0. || U>1. || V<0. || V>1.) return false;
    const double Y=U*(NY-1),Z=V*(NZ-1);
    const int32 I=FMath::Min(NY-2,FMath::FloorToInt(Y)),J=FMath::Min(NZ-2,FMath::FloorToInt(Z));
    const int32 K=J*NY+I;
    const double A=Depth[K],B=Depth[K+1],C=Depth[K+NY],D=Depth[K+NY+1];
    if(FMath::Min(FMath::Min(A,B),FMath::Min(C,D))<Missing*.5) return false;
    if(FMath::Max(FMath::Max(A,B),FMath::Max(C,D))-FMath::Min(FMath::Min(A,B),FMath::Min(C,D))>40.) return false;
    Position=FVector(FMath::Lerp(FMath::Lerp(A,B,Y-I),FMath::Lerp(C,D,Y-I),Z-J),
        FMath::Lerp(Bounds.Min.Y,Bounds.Max.Y,U),FMath::Lerp(Bounds.Min.Z,Bounds.Max.Z,V));
    return true;
}

// Height field of the windscreen, looking along the car.
void FRaceWetVisuals::FGlass::Trace(const TArray<FVector>& Points,const TArray<int32>& Triangles,double FromX)
{
    Depth.Init(Missing,NY*NZ);
    for(int32 K=0;K+2<Triangles.Num();K+=3)
    {
        const FVector TriA=Points[Triangles[K]],B=Points[Triangles[K+1]],C=Points[Triangles[K+2]];
        const FVector E=B-TriA,F=C-TriA;
        const double Det=E.Y*F.Z-E.Z*F.Y;
        if(FMath::Abs(Det)<.1 || FMath::Abs(FVector::CrossProduct(E,F).GetSafeNormal().X)<.24) continue;
        if(FMath::Max(TriA.X,FMath::Max(B.X,C.X))<FromX) continue;
        for(int32 J=0;J<NZ;++J)
        {
            const double V=double(J)/(NZ-1);
            const double Z=FMath::Lerp(Bounds.Min.Z,Bounds.Max.Z,V)-TriA.Z;
            for(int32 I=0;I<NY;++I)
            {
                const double U=double(I)/(NY-1);
                const double Y=FMath::Lerp(Bounds.Min.Y,Bounds.Max.Y,U)-TriA.Y;
                const double M=(Y*F.Z-Z*F.Y)/Det, N=(E.Y*Z-E.Z*Y)/Det;
                if(M<-.001 || N<-.001 || M+N>1.001) continue;
                const float X=float(TriA.X+M*E.X+N*F.X);
                float& Cell=Depth[I+J*NY];
                Cell=FMath::Max(Cell,X);
            }
        }
    }
}

void FRaceWetVisuals::Bind(AActor* Owner,const TArray<TArray<TWeakObjectPtr<AActor>>>& Cars,bool bUseWindscreens,const FRoadCarGrid* Road)
{
    if(!Owner) return;
    auto* Soft=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RaceSoftPuff.M_RaceSoftPuff"));
    if(!Soft) return; // a package without the optional visual layer still races in rain
    // AGameModeBase derives from AInfo and is hidden in game. Registering
    // geometry on it silently culls every primitive regardless of component visibility.
    UWorld* World=Owner->GetWorld();
    if(!World) return;
    FActorSpawnParameters Spawn;
    Spawn.ObjectFlags|=RF_Transient;
    auto* RenderActor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Spawn);
    if(!RenderActor) return;
    RenderActor->SetActorHiddenInGame(false);
    Owner=RenderActor;
    Spray=Create(Owner,TEXT("RoadSpray"),Soft,SprayLimit,1);
    auto* AirM=UMaterialInstanceDynamic::Create(Soft,Owner);
    AirM->SetScalarParameterValue(TEXT("GlassBead"),3.f);
    Air=Create(Owner,TEXT("AirRainCards"),AirM,AirLimit,4);
    auto* Bead=UMaterialInstanceDynamic::Create(Soft,Owner);
    Bead->SetScalarParameterValue(TEXT("GlassBead"),1.f);
    Beads=Create(Owner,TEXT("WindscreenBeads"),Bead,BeadLimit*(1+OutsideDrops),6);
    auto* Rubber=UMaterialInstanceDynamic::Create(Soft,Owner);
    Rubber->SetScalarParameterValue(TEXT("GlassBead"),2.f);
    Blade=Create(Owner,TEXT("WindshieldWiperBlade"),Rubber,BladeLimit*2*(1+OutsideArms),7);
    if(CourseLook::ScreenWater())
        if(auto* Look=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_CourseScreenWater.M_CourseScreenWater")))
        {
            auto* Live=UMaterialInstanceDynamic::Create(Look,Owner);
            Water=Create(Owner,TEXT("WindscreenWater"),Live,1,5);
            WaterLook=Live;
        }
    UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx screen_water=%d"),Water.IsValid()?1:0);
    if(Road && CourseLook::WetGlass())
    {
        TMap<int32,int32> ByFamily;
        GlassComponents.SetNum(Road->Num());
        GlassIndex.Init(INDEX_NONE,Road->Num());
        for(int32 Id=0;Id<Road->Num();++Id)
        {
            auto* Component=Road->Glass(Id);
            const auto* Section=Component ? Component->GetProcMeshSection(0) : nullptr;
            if(!Section) continue;
            GlassComponents[Id]=Component;
            const int32 Family=RoadSportRoster::FamilyBySlot(Id);
            if(const int32* Found=ByFamily.Find(Family)) { GlassIndex[Id]=*Found; continue; }
            const int32 Index=Glass.AddDefaulted();
            GlassIndex[Id]=Index;
            ByFamily.Add(Family,Index);
            TArray<FVector> Points; Points.Reserve(Section->ProcVertexBuffer.Num());
            for(const auto& P:Section->ProcVertexBuffer) Points.Add(P.Position);
            TArray<int32> Tris; Tris.Reserve(Section->ProcIndexBuffer.Num());
            for(uint32 K:Section->ProcIndexBuffer) Tris.Add(int32(K));
            // The mesh also holds the side and rear glass: frame the forward-facing pane alone.
            FBox All(Points),Front(ForceInit);
            for(int32 K=0;K+2<Tris.Num();K+=3)
            {
                const FVector A=Points[Tris[K]],B=Points[Tris[K+1]],C=Points[Tris[K+2]];
                const FVector N=FVector::CrossProduct(B-A,C-A).GetSafeNormal();
                if(FMath::Abs(N.X)<.24 || FMath::Abs(N.Y)>.75 || FMath::Max3(A.X,B.X,C.X)<All.GetCenter().X+8.) continue;
                Front+=A; Front+=B; Front+=C;
            }
            auto& Pane=Glass[Index];
            Pane.Wipers=2;
            Pane.bRightHand=RoadSportRoster::IsRightHandDrive(Family);
            Pane.Bounds=Front.IsValid ? Front : All;
            Pane.Trace(Points,Tris,All.GetCenter().X+8.);
            FVector Low,High;
            if(Pane.Project(.5,.12,Low) && Pane.Project(.5,.88,High))
                Pane.Aspect=FVector::Dist(Low,High)/.76/FMath::Max(1.,Pane.Bounds.GetSize().Y);
            UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx wet_glass family=%d width=%.0f aspect=%.2f centre=%d"),
                Family,Pane.Bounds.GetSize().Y,Pane.Aspect,Low.IsZero()?0:1);
        }
    }
    if(!bUseWindscreens) return;
    TMap<UStaticMesh*,int32> ByMesh;
    // The road cars of a mixed race have theirs already.
    GlassComponents.SetNum(FMath::Max(GlassComponents.Num(),Cars.Num()));
    while(GlassIndex.Num()<GlassComponents.Num()) GlassIndex.Add(INDEX_NONE);
    for(int32 Id=0;Id<Cars.Num();++Id)
    {
        for(const auto& Weak:Cars[Id])
        {
            const auto* A=Cast<AStaticMeshActor>(Weak.Get());
            auto* Component=A?A->GetStaticMeshComponent():nullptr;
            UStaticMesh* Mesh=Component ? Component->GetStaticMesh() : nullptr;
            if(!Mesh || Mesh->GetFName()!=TEXT("glass") || !Mesh->bAllowCPUAccess) continue;
            if(!Mesh->GetRenderData() || Mesh->GetRenderData()->LODResources.IsEmpty()) continue;
            GlassComponents[Id]=Component;
            if(const int32* Found=ByMesh.Find(Mesh)) { GlassIndex[Id]=*Found; break; }
            const int32 Index=Glass.AddDefaulted();
            GlassIndex[Id]=Index;
            ByMesh.Add(Mesh,Index);
            FGlass& Cloud=Glass[Index];
            Cloud.Bounds=Mesh->GetBoundingBox();
            const auto& L=Mesh->GetRenderData()->LODResources[0];
            const auto& Vert=L.VertexBuffers.PositionVertexBuffer;
            const FIndexArrayView Ind=L.IndexBuffer.GetArrayView();
            TArray<FVector> Points; Points.Reserve(Vert.GetNumVertices());
            for(uint32 K=0;K<Vert.GetNumVertices();++K) Points.Add(FVector(Vert.VertexPosition(K)));
            TArray<int32> Tris; Tris.Reserve(Ind.Num());
            for(int32 K=0;K<Ind.Num();++K) Tris.Add(int32(Ind[K]));
            Cloud.Trace(Points,Tris,Cloud.Bounds.GetCenter().X+8.);
            break;
        }
    }
}

bool FRaceWetVisuals::HasCabinGlass(int32 CabinCar) const
{
    return GlassIndex.IsValidIndex(CabinCar) && Glass.IsValidIndex(GlassIndex[CabinCar])
        && GlassComponents[CabinCar].IsValid();
}

void FRaceWetVisuals::Draw(const FSimRecording& R,int64 Frame,double Seconds,const FTransform& View,int32 CabinCar)
{
    if(!Spray.IsValid() || Frame<0 || Frame>=R.NumPublished()) return;
    ++Frames;
    const FVector Cam=View.GetLocation(), Right=View.GetUnitAxis(EAxis::Y);
    const FVector ViewUp=View.GetUnitAxis(EAxis::Z), Forward=View.GetUnitAxis(EAxis::X);
    const bool bCabinGlass = HasCabinGlass(CabinCar);
    // Formula is open. Procedural car glazing cannot use the static mesh
    // windscreen projection yet; keep the actual rain outside instead.
    if(!bCabinGlass && Air.IsValid())
    {
        FCards Drops(AirLimit,Cam);
        // A world-tiled shallow rain volume around the active camera. Individual
        // streaks stay behind actual scene geometry rather than over the HUD.
        constexpr double Cell=435., Layer=560.;
        const int32 IX=FMath::FloorToInt(Cam.X/Cell),IY=FMath::FloorToInt(Cam.Y/Cell);
        const int32 IZ=FMath::FloorToInt(Cam.Z/Layer);
        for(int32 Z=IZ-2;Z<=IZ+3;++Z)
            for(int32 Y=IY-5;Y<=IY+5;++Y)
                for(int32 X=IX-5;X<=IX+5;++X)
                {
                    const uint32 Grid=uint32(X)*73856093u ^ uint32(Y)*19349663u ^ uint32(Z)*83492791u;
                    FRandomStream Seed{int32(Grid)};
                    for(int32 I=0;I<2;++I)
                    {
                        const double FX=Seed.FRand(),FY=Seed.FRand(),Phase=Seed.FRand();
                        const double Fall=Seed.FRandRange(625.f,990.f);
                        const double F=Cycle(Phase-Seconds*Fall/Layer);
                        const FVector P((X+FX)*Cell+F*46.,(Y+FY)*Cell-F*26.,(Z+F)*Layer);
                        const FVector Relative=P-Cam;
                        const double Depth=FVector::DotProduct(Relative,Forward);
                        if(Depth<290. || Depth>2430. || FMath::Abs(FVector::DotProduct(Relative,Right))>Depth*1.02 ||
                            FMath::Abs(FVector::DotProduct(Relative,ViewUp))>Depth*.63) continue;
                        const double Width=FMath::Lerp(.9,2.1,Depth/2430.);
                        const double H=16.+10.*FX;
                        const FVector A=Right*Width, B(-H*.085,H*.047,-H);
                        const float Alpha=float(FMath::Lerp(.55,.13,Depth/2430.)*(.62+.38*FY)*
                            FMath::Clamp(FMath::Min(F,1.-F)*14.,0.,1.));
                        Drops.Quad(P-A,P+A,P+B-A*.64,P+B+A*.64,
                            FLinearColor(.53f,.62f,.67f,Alpha));
                    }
                }
        Drops.Draw(Air.Get());
        AirPeak=FMath::Max(AirPeak,Drops.Count);
    }
    else if(Air.IsValid()) Air->SetVisibility(false);

    FCards Fog(SprayLimit,Cam);
    TArray<FMist,TInlineAllocator<SprayLimit>> Mist;
    static const bool bTireSpray=!FSimAppOptions::Get().bNoTireSpray && !CourseLook::RoosterTail(); // CourseSmoke draws it
    if(bTireSpray && R.Get(Frame).bWheelAudio)
    {
        struct FNear { int32 Car; double D; };
        TArray<FNear,TInlineAllocator<SimMaxCars>> Nearest;
        const FSimFrame& Now=R.Get(Frame);
        for(int32 C=0;C<int32(Now.CarCount);++C)
        {
            if(C==CabinCar) continue;
            const FVector P=SimCoords::ToUeLocation(Now.Body[C].position);
            const double D=FVector::DistSquared(P,Cam);
            if(D<FMath::Square(8800.) && FVector::DotProduct(P-Cam,Forward)>-650.) Nearest.Add({C,D});
        }
        Nearest.Sort([](const FNear& A,const FNear& B){return A.D<B.D;});
        constexpr int32 Stride=2, Events=4, MaxCars=6, DropsPerEvent=3;
        static_assert(2*MaxCars*Events*DropsPerEvent<=SprayLimit);
        const int64 Latest=Frame-(Frame%Stride);
        for(int32 I=0;I<FMath::Min(MaxCars,Nearest.Num());++I)
        {
            const int32 Car=Nearest[I].Car;
            for(int32 W:{2,3})
                for(int32 K=0;K<Events;++K)
                {
                    const int64 J=Latest-K*Stride;
                    if(J<0) break;
                    const FSimFrame& Old=R.Get(J);
                    const uint16 Code=Old.bWheelAudio ? Old.WheelAudio[Car][W] : 0;
                    const uint32 Surface=Code&7u, Load=(Code>>3)&63u;
                    const double Speed=Old.Status[Car].speed_mps;
                    if(!(Speed>7.) || !Load || (Surface!=1 && Surface!=2 && Surface!=5)) continue;
                    const double Age=FMath::Max(0.,Seconds-double(J)/SimFrameHz);
                    const double Life=FMath::Min(.13,2.65/(.90*Speed));
                    if(Age>=Life) continue;
                    const double F=Age/Life, Strength=FMath::Clamp((Speed-7.)/43.,0.,1.);
                    const FQuat Q=SimCoords::ToUeRotation(Old.Body[Car].orientation);
                    const FVector Along=Q.GetForwardVector().GetSafeNormal2D(),Side=Q.GetRightVector().GetSafeNormal2D();
                    const FVector Hub=SimCoords::ToUeLocation(Old.Wheel[Car*4+W].position);
                    FRandomStream RNG{int32(uint32(J)*12478931u ^ uint32(Car*4+W)*2246822519u)};
                    // Spherical/ovoid cross sections in a short 3-D cloud. Do not
                    // draw a sheet, street decal, straight tube or bright lower spine.
                    // This matches the irregular low water immediately behind the
                    // arches in the real rear-quarter and side-panning shots.
                    for(int32 N=0;N<DropsPerEvent;++N)
                    {
                        const double A=RNG.FRand(),B=RNG.FRand(),C=RNG.FRand(),D=RNG.FRand();
                        const double Flank=W==2?-1.:1.;
                        const double Behind=19.+43.*A+Age*(49.+C*35.)-Age*Speed*8.;
                        const double Across=(2.*B-1.)*(18.+23.*F)+Flank*(9.-13.*F);
                        const double Above=8.+16.*C+F*(9.+18.*D);
                        const FVector P=Hub-Along*Behind+Side*Across+FVector::UpVector*(Above-31.5);
                        const double Range=FMath::Clamp((7800.-FVector::Dist(P,Cam))/4400.,0.,1.);
                        const double Birth=FMath::Clamp(.10+F*3.8,0.,1.);
                        const double Volume=(.039+.089*Strength)*Range*Birth*(1.-F)*(1.-F)*
                            (.67+.33*B)*FMath::Clamp(double(Load)/33.,.3,1.);
                        if(Volume<.0025) continue;
                        const double Radius=7.+13.*D+F*12.;
                        // Cool-neutral clear-water scatter; never emissive-looking white.
                        Mist.Add({P,Radius,Radius*(.58+.44*C),.74*(D-.5),FVector::DistSquared(P,Cam),
                            FLinearColor(.29f,.30f,.30f,float(Volume))});
                    }
                }
        }
    }
    Mist.Sort([](const FMist& A,const FMist& B){return A.Depth>B.Depth;});
    for(const auto& P:Mist)
    {
        const double C=FMath::Cos(P.Roll),S=FMath::Sin(P.Roll);
        const FVector X=(Right*C+ViewUp*S)*P.Radius,Z=(ViewUp*C-Right*S)*P.Height;
        Fog.Quad(P.Center-X-Z,P.Center+X-Z,P.Center-X+Z,P.Center+X+Z,P.Color);
    }
    Fog.Draw(Spray.Get());
    SprayPeak=FMath::Max(SprayPeak,Fog.Count);
    FCards Drops(BeadLimit*(1+OutsideDrops),Cam),Arm(BladeLimit*2*(1+OutsideArms),Cam);
    if(CourseLook::WetGlass())
    {
        struct FNear { int32 Car; double D; };
        TArray<FNear,TInlineAllocator<SimMaxCars>> Seen;
        for(int32 C=0;C<GlassIndex.Num();++C)
        {
            if(C==CabinCar || !HasCabinGlass(C)) continue;
            const auto* Part=GlassComponents[C].Get();
            if(!Part->IsVisible() || (Part->GetOwner() && Part->GetOwner()->IsHidden())) continue;
            const FTransform& T=Part->GetComponentTransform();
            const FVector Pane=T.TransformPosition(Glass[GlassIndex[C]].Bounds.GetCenter());
            const double D=FVector::Dist(Pane,Cam);
            // Only the outer face of the glass, and only in front of the camera.
            const FVector Out=T.TransformVectorNoScale(FVector(.5,0.,.87));
            if(D<ArmRange && FVector::DotProduct(Pane-Cam,Forward)>-150. && FVector::DotProduct(Cam-Pane,Out)>0.) Seen.Add({C,D});
        }
        Seen.Sort([](const FNear& A,const FNear& B){return A.D<B.D || (A.D==B.D && A.Car<B.Car);});
        FCards None(0,Cam);
        // Far to near, so that translucent cards of the nearer car lie on top.
        for(int32 I=FMath::Min(OutsideArms,Seen.Num())-1;I>=0;--I)
            DrawPane(R,Frame,Seconds,Seen[I].Car,true,I<OutsideDrops && Seen[I].D<DropRange ? Drops : None,Arm);
    }
    if(!bCabinGlass && Water.IsValid()) Water->SetVisibility(false);
    if(bCabinGlass) DrawCabinPane(R,Frame,Seconds,CabinCar,Cam,Drops,Arm);
    // Look around freely: both windscreen geometry and blade are anchored in
    // the car glass, so side/rear view does not drag a mask across the screen.
    Drops.Draw(Beads.Get());
    Arm.Draw(Blade.Get());
    BeadPeak=FMath::Max(BeadPeak,Drops.Count);
    BladePeak=FMath::Max(BladePeak,Arm.Count);
}

void FRaceWetVisuals::DrawCabinPane(const FSimRecording& R,int64 Frame,double Seconds,int32 Car,const FVector& Cam,FCards& Drops,FCards& Arm)
{
    FCards None(0,Cam);
    const double Speed=R.Get(Frame).Status[Car].speed_mps;
    const bool bSheet=ShowScreenWater(Seconds,Speed,Car);
    DrawPane(R,Frame,Seconds,Car,false,bSheet ? None : Drops,Arm);
    Parked+=(Speed<.5);
}

// The drops live in the material; here only the pane itself, the arms that wipe it and the race clock.
bool FRaceWetVisuals::ShowScreenWater(double Seconds,double Speed,int32 Car)
{
    if(!Water.IsValid() || !WaterLook.IsValid()) return false;
    const FGlass& G=Glass[GlassIndex[Car]];
    const double Width=G.Bounds.GetSize().Y;
    const bool bRaked=G.Wipers==2;
    auto* Look=WaterLook.Get();
    if(WaterPane!=GlassIndex[Car])
    {
        WaterPane=GlassIndex[Car];
        // The traced height field stops short of the slanted edges. Carry the glass on under the roof and the pillars,
        // which hide the rest, so that the water does not end in a straight line.
        constexpr int32 Rim=1,WY=FGlass::NY+2*Rim,WZ=FGlass::NZ+2*Rim;
        TArray<float> X; X.Init(Missing,WY*WZ);
        for(int32 J=0;J<FGlass::NZ;++J)
            for(int32 I=0;I<FGlass::NY;++I) X[(J+Rim)*WY+I+Rim]=G.Depth[J*FGlass::NY+I];
        for(int32 Pass=0;Pass<5;++Pass)
        {
            const TArray<float> Was=X;
            for(int32 J=0;J<WZ;++J)
                for(int32 I=0;I<WY;++I)
                {
                    if(Was[J*WY+I]>Missing*.5f) continue;
                    float Sum=0.f; int32 N=0;
                    for(const FIntPoint D:{FIntPoint(1,0),FIntPoint(-1,0),FIntPoint(0,1),FIntPoint(0,-1)})
                    {
                        const int32 I2=I+2*D.X,J2=J+2*D.Y;
                        if(I2<0 || I2>=WY || J2<0 || J2>=WZ) continue;
                        const float Near=Was[(J+D.Y)*WY+I+D.X],Far=Was[J2*WY+I2];
                        if(Near>Missing*.5f && Far>Missing*.5f && FMath::Abs(Near-Far)<25.f) { Sum+=2.f*Near-Far; ++N; }
                    }
                    if(N) X[J*WY+I]=Sum/N;
                }
        }
        TArray<FVector> V; TArray<FVector2D> UV; TArray<int32> Tris;
        for(int32 J=0;J<WZ;++J)
            for(int32 I=0;I<WY;++I)
            {
                const double A=double(I-Rim)/(FGlass::NY-1),B=double(J-Rim)/(FGlass::NZ-1);
                const FVector P(X[J*WY+I],FMath::Lerp(G.Bounds.Min.Y,G.Bounds.Max.Y,A),FMath::Lerp(G.Bounds.Min.Z,G.Bounds.Max.Z,B));
                V.Add(P+(bRaked ? FVector(-.36,0.,-.71) : FVector(-.38,0.,0.))); // just inside the glass
                UV.Add(FVector2D(A*Width,B*G.Aspect*Width));
            }
        for(int32 J=0;J+1<WZ;++J)
            for(int32 I=0;I+1<WY;++I)
            {
                const int32 K=J*WY+I,L=K+WY;
                const float Lo=FMath::Min(FMath::Min(X[K],X[K+1]),FMath::Min(X[L],X[L+1])),Hi=FMath::Max(FMath::Max(X[K],X[K+1]),FMath::Max(X[L],X[L+1]));
                if(Lo>Missing*.5f && Hi-Lo<40.f) Tris.Append({K,L,K+1,K+1,L,L+1});
            }
        for(auto& P:V) if(P.X<Missing*.5) P=G.Bounds.GetCenter(); // unused corners must not stretch the bounds
        Water->CreateMeshSection_LinearColor(0,V,Tris,{},UV,{},{},false,false);
        const FWiper* Set=bRaked ? TwoArms : OneArm;
        const auto Arc=[&](const FWiper& W){return FLinearColor(W.U*Width,W.V*G.Aspect*Width,W.A0,W.A1);};
        const FWiper& Last=Set[G.Wipers-1];
        Look->SetVectorParameterValue(TEXT("WipeA"),Arc(Set[0]));
        Look->SetVectorParameterValue(TEXT("WipeB"),Arc(Last));
        Look->SetVectorParameterValue(TEXT("Reach"),FLinearColor(Set[0].Hub*Width,Set[0].Length*Width,
            bRaked ? Last.Hub*Width : 0.,bRaked ? Last.Length*Width : 0.));
        Look->SetVectorParameterValue(TEXT("Pane"),FLinearColor(bRaked && G.bRightHand ? 1.f : 0.f,Width,0.f,0.f));
        Look->SetScalarParameterValue(TEXT("WipePeriod"),Period);
        Look->SetScalarParameterValue(TEXT("Grow"),bRaked ? 1.f : 1.9f); // the racing screen is further from the seat
    }
    Water->SetWorldTransform(GlassComponents[Car]->GetComponentTransform());
    const double WetTime=FMath::Max(0.,Seconds);
    Look->SetScalarParameterValue(TEXT("RainTime"),float(WetTime));
    Look->SetScalarParameterValue(TEXT("WipeBeat"),float(WetTime/Period+Cycle(Car*.381966))); // the phase DrawPane gives the arm
    Look->SetScalarParameterValue(TEXT("SpeedMps"),float(Speed));
    Look->SetScalarParameterValue(TEXT("Seed"),float(Car*3));
    Water->SetVisibility(true);
    return true;
}

void FRaceWetVisuals::DrawPane(const FSimRecording& R,int64 Frame,double Seconds,int32 Car,bool bOutside,FCards& Drops,FCards& Arm)
{
    const FGlass& G=Glass[GlassIndex[Car]];
    // From the seat the cards sit just inside the pane, from the road just outside it.
    const double Face=bOutside?-1.:1.;
    const FTransform T=GlassComponents[Car]->GetComponentTransform();
    const double Speed=R.Get(Frame).Status[Car].speed_mps;
    const double WetTime=FMath::Max(0.,Seconds);
    FRandomStream Seeds(7011+Car*71);
    // A road-car screen is raked: clear the sampled surface along its normal on either side, and
    // draw the drops as large as they read on the steeper racing screen.
    const bool bRaked=G.Wipers==2;
    const double Bead=bRaked ? -.8 : -.38, Rubber=bRaked ? -1.7 : -.80, Grow=bRaked ? (bOutside ? 1.75 : 1.4) : 1.;
    auto OnSurface=[&](double U,double V,double DX,FVector& Out)
    {
        FVector Local;
        if(!G.Project(U,V,Local)) return false;
        if(bRaked) Local+=FVector(.45*DX,0.,.89*DX)*Face;
        else Local.X+=DX*Face;
        Out=T.TransformPosition(Local);
        return true;
    };
    // Every driver switched on at another moment; the cabin and the outside view agree.
    const double Phase=Cycle(WetTime/Period+(CourseLook::WetGlass()?Cycle(Car*.381966):0.));
    const double Aspect=G.Aspect;
    // Left-hand drive: the arms rest towards the passenger and sweep up to the driver's pillar.
    // Right-hand drive is the mirror image. U is measured from the car's left.
    const FWiper* Set=G.Wipers==2?TwoArms:OneArm;
    const auto Side=[&](double U){return G.bRightHand?1.-U:U;};
    const double Stroke=Ease(1.-FMath::Abs(2.*Phase-1.));
    int32 Cleared=0;
    for(int32 I=0;I<BeadLimit;++I)
    {
        const double U0=Seeds.FRandRange(.07,.93), V0=Seeds.FRandRange(.10,.90), P=Seeds.FRand();
        const double Rate=.21+.14*P, Motion=Cycle(WetTime*Rate+P);
        const double U=U0+(U0-.5)*(.016+.04*FMath::Min(1.,Speed/48.))*Motion;
        const double V=V0+FMath::Lerp(-.045,.035,FMath::Clamp((Speed-8.)/26.,0.,1.))*Motion;
        double Restore=1.;
        for(int32 W=0;W<G.Wipers;++W)
        {
            const FWiper& Arc=Set[W];
            const double Y=Side(U)-Arc.U,Z=(V-Arc.V)*Aspect, Radius=FMath::Sqrt(Y*Y+Z*Z),A=FMath::Atan2(Z,Y);
            if(Radius<=Arc.Hub || Radius>=Arc.Length || A<=Arc.A0 || A>=Arc.A1) continue;
            // Inverse smoothstep solves crossings of the actual blade. The second
            // pass happens on its return, so rewinds need no remembered drop state.
            double Low=0.,High=1.;
            for(int32 K=0;K<8;++K)
            {
                const double M=(Low+High)*.5;
                if(FMath::Lerp(Arc.A0,Arc.A1,Ease(M))<A) Low=M; else High=M;
            }
            const double F=(Low+High)*.25;
            const double Ago=FMath::Min(Cycle(Phase-F),Cycle(Phase-(1.-F)))*Period;
            Restore=FMath::Min(Restore,FMath::Clamp((Ago-.12)/.62,0.,1.));
        }
        if(Restore<.25) ++Cleared;
        const double Half=(.00145+.00245*P)*Grow, Long=Half*(bRaked?1./FMath::Max(.3,Aspect)-.3:1.)*(1.35+P*.6+FMath::Min(.8,Speed*.014));
        if(Restore<.04) continue;
        FVector Q[4];
        if(OnSurface(U-Half,V-Long,Bead,Q[0]) && OnSurface(U+Half,V-Long,Bead,Q[1]) &&
           OnSurface(U-Half,V+Long,Bead,Q[2]) && OnSurface(U+Half,V+Long,Bead,Q[3]))
            Drops.Quad(Q[2],Q[3],Q[0],Q[1],FLinearColor(.62f,.75f,.83f,float(Restore*FMath::Min(.95,(.40+.36*P)*(bRaked?1.45:1.)))));
    }
    for(int32 N=0;N<G.Wipers;++N)
    {
        const FWiper& Arc=Set[N];
        const double Angle=FMath::Lerp(Arc.A0,Arc.A1,Stroke), Step=(Arc.Length-.001)/BladeLimit;
        for(int32 I=0;I<BladeLimit;++I)
        {
            const double P=.015+I*Step,Q=P+Step*.997, Width=I<4 ? .0034:.0066;
            const double CY=FMath::Cos(Angle),CZ=FMath::Sin(Angle);
            auto Edge=[&](double L,double W,FVector& Pos)
            {
                return OnSurface(Side(Arc.U+CY*L-CZ*W),Arc.V+(CZ*L+CY*W)/Aspect,Rubber,Pos);
            };
            FVector P0,P1,Q0,Q1;
            if(Edge(P,-Width,P0)&&Edge(P,Width,P1)&&Edge(Q,-Width,Q0)&&Edge(Q,Width,Q1))
                Arm.Quad(P0,P1,Q0,Q1,FLinearColor(.017f,.023f,.026f,1.f));
        }
    }
    ClearedPeak=FMath::Max(ClearedPeak,Cleared);
}

void FRaceWetVisuals::WriteReport(const FString& Path) const
{
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("frames=%d\nair_peak=%d\nspray_peak=%d\nbead_peak=%d\nwiped_peak=%d\nblade_peak=%d\nparked_views=%d\nglass_models=%d\nsoft_material=%d\n"),
        Frames,AirPeak,SprayPeak,BeadPeak,ClearedPeak,BladePeak,Parked,Glass.Num(),Spray.IsValid()?1:0),*Path);
}

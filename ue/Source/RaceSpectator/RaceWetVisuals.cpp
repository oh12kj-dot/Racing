#include "RaceWetVisuals.h"
#include "SimRecording.h"
#include "SimCoords.h"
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

    struct FCards
    {
        TArray<FVector> V;
        TArray<FLinearColor> C;
        TArray<FVector2D> UV;
        int32 Count=0;
        FCards(int32 Size,const FVector& Empty,bool bCustomUV=false)
        {
            V.Init(Empty,Size*4); C.Init(FLinearColor::Transparent,Size*4);
            if(bCustomUV) for(int32 I=0;I<Size;++I) UV.Append({{0.,0.},{1.,0.},{0.,1.},{1.,1.}});
        }
        void Quad(const FVector& A,const FVector& B,const FVector& D,const FVector& E,
            const FLinearColor& Color)
        {
            if(Count*4>=V.Num()) return;
            const int32 I=4*Count++;
            V[I]=A; V[I+1]=B; V[I+2]=D; V[I+3]=E;
            C[I]=C[I+1]=C[I+2]=C[I+3]=Color;
        }
        void Span(const FVector& A,const FVector& B,const FVector& D,const FVector& E,
            FLinearColor Young,FLinearColor Old,double YoungU,double OldU)
        {
            if(Count*4>=V.Num() || UV.Num()!=V.Num()) return;
            const int32 I=4*Count;
            Quad(A,B,D,E,Young);
            C[I+1]=C[I+3]=Old;
            // V traverses the feathered cross-section. U is continuous across
            // spans, never a reset to one full round smoke texture per span.
            UV[I]={YoungU,0.}; UV[I+1]={OldU,0.};
            UV[I+2]={YoungU,1.}; UV[I+3]={OldU,1.};
        }
        void Draw(UProceduralMeshComponent* M) const
        {
            if(!M) return;
            if(Count) M->UpdateMeshSection_LinearColor(0,V,{},UV,C,{},false);
            M->SetVisibility(Count>0);
        }
    };
    struct FWaterEdge
    {
        FVector Lower=FVector::ZeroVector, Upper=FVector::ZeroVector, Hub=FVector::ZeroVector;
        double U=.5;
        FLinearColor Color=FLinearColor::Transparent;
        bool bValid=false;
    };
    struct FWaterSpan
    {
        FWaterEdge Young,Old;
        double Depth;
    };
    double Cycle(double T) { return T-FMath::FloorToDouble(T); }
    double Ease(double T) { return T*T*(3.-2.*T); }
}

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

void FRaceWetVisuals::Bind(AActor* Owner,const TArray<TArray<TWeakObjectPtr<AActor>>>& Cars)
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
    auto* Water=UMaterialInstanceDynamic::Create(Soft,Owner);
    Water->SetScalarParameterValue(TEXT("GlassBead"),1.f);
    Beads=Create(Owner,TEXT("WindscreenBeads"),Water,BeadLimit,6);
    auto* Rubber=UMaterialInstanceDynamic::Create(Soft,Owner);
    Rubber->SetScalarParameterValue(TEXT("GlassBead"),2.f);
    Blade=Create(Owner,TEXT("WindshieldWiperBlade"),Rubber,BladeLimit,7);
    TMap<UStaticMesh*,int32> ByMesh;
    GlassComponents.SetNum(Cars.Num());
    GlassIndex.Init(INDEX_NONE,Cars.Num());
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
            Cloud.Depth.Init(Missing,FGlass::NY*FGlass::NZ);
            for(int32 K=0;K+2<Ind.Num();K+=3)
            {
                const FVector TriA(Vert.VertexPosition(Ind[K])), B(Vert.VertexPosition(Ind[K+1])),
                    C(Vert.VertexPosition(Ind[K+2]));
                const FVector E=B-TriA,F=C-TriA;
                const double Det=E.Y*F.Z-E.Z*F.Y;
                if(FMath::Abs(Det)<.1 || FMath::Abs(FVector::CrossProduct(E,F).GetSafeNormal().X)<.24) continue;
                if(FMath::Max(TriA.X,FMath::Max(B.X,C.X))<Cloud.Bounds.GetCenter().X+8.) continue;
                for(int32 J=0;J<FGlass::NZ;++J)
                {
                    const double V=double(J)/(FGlass::NZ-1);
                    const double Z=FMath::Lerp(Cloud.Bounds.Min.Z,Cloud.Bounds.Max.Z,V)-TriA.Z;
                    for(int32 I=0;I<FGlass::NY;++I)
                    {
                        const double U=double(I)/(FGlass::NY-1);
                        const double Y=FMath::Lerp(Cloud.Bounds.Min.Y,Cloud.Bounds.Max.Y,U)-TriA.Y;
                        const double M=(Y*F.Z-Z*F.Y)/Det, N=(E.Y*Z-E.Z*Y)/Det;
                        if(M<-.001 || N<-.001 || M+N>1.001) continue;
                        const float X=float(TriA.X+M*E.X+N*F.X);
                        float& Cell=Cloud.Depth[I+J*FGlass::NY];
                        Cell=FMath::Max(Cell,X);
                    }
                }
            }
            break;
        }
    }
}

void FRaceWetVisuals::Draw(const FSimRecording& R,int64 Frame,double Seconds,const FTransform& View,int32 CabinCar)
{
    if(!Spray.IsValid() || Frame<0 || Frame>=R.NumPublished()) return;
    ++Frames;
    const FVector Cam=View.GetLocation(), Right=View.GetUnitAxis(EAxis::Y);
    const FVector ViewUp=View.GetUnitAxis(EAxis::Z), Forward=View.GetUnitAxis(EAxis::X);
    if(CabinCar==INDEX_NONE && Air.IsValid())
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

    FCards Fog(SprayLimit,Cam,true);
    TArray<FWaterSpan,TInlineAllocator<120>> Spans;
    TArray<FVector,TInlineAllocator<24>> Droplets;
    if(R.Get(Frame).bWheelAudio)
    {
        struct FNear { int32 Car; double D; };
        TArray<FNear,TInlineAllocator<SimMaxCars>> Nearest;
        const FSimFrame& Now=R.Get(Frame);
        for(int32 C=0;C<int32(Now.CarCount);++C)
        {
            if(C==CabinCar) continue;
            const FVector P=SimCoords::ToUeLocation(Now.Body[C].position);
            const double D=FVector::DistSquared(P,Cam);
            if(D<FMath::Square(11600.) && FVector::DotProduct(P-Cam,Forward)>-800.) Nearest.Add({C,D});
        }
        Nearest.Sort([](const FNear& A,const FNear& B){return A.D<B.D;});
        constexpr int32 Stride=2, SpansPerWheel=9, MaxCars=6;
        static_assert(2*MaxCars*(SpansPerWheel+2)<=SprayLimit);
        for(int32 I=0;I<FMath::Min(MaxCars,Nearest.Num());++I)
        {
            const int32 Car=Nearest[I].Car;
            for(int32 W:{2,3})
            {
                FWaterEdge Previous;
                for(int32 K=0;K<=SpansPerWheel;++K)
                {
                    const int64 J=Frame-K*Stride;
                    if(J<0) break;
                    const FSimFrame& Old=R.Get(J);
                    const uint16 Code=Old.bWheelAudio ? Old.WheelAudio[Car][W] : 0;
                    const uint32 Material=Code&7u, Load=(Code>>3)&63u;
                    const double Speed=Old.Status[Car].speed_mps;
                    if(!(Speed>7.) || !Load || (Material!=1 && Material!=2 && Material!=5))
                    {
                        Previous.bValid=false;
                        continue;
                    }

                    const FQuat Q=SimCoords::ToUeRotation(Old.Body[Car].orientation);
                    const FVector Along=Q.GetForwardVector().GetSafeNormal2D(),Side=Q.GetRightVector().GetSafeNormal2D();
                    const double Age=FMath::Clamp(Seconds-double(J)/SimFrameHz,0.,.32);
                    const double Strength=FMath::Clamp((Speed-7.)/40.,0.,1.);
                    const double Flank=W==2?-1.:1.;
                    // Light-rain evidence has opaque water only just behind the
                    // arches. Rapid asymmetric breakup caps the long-distance
                    // dry-looking filament even at full straight-line speed.
                    const double WakeLife=.17+.075*(1.-Strength);
                    const double Remaining=1.-FMath::Clamp(Age/WakeLife,0.,1.);
                    const FVector Hub=SimCoords::ToUeLocation(Old.Wheel[Car*4+W].position);
                    // Contact is the eligibility gate. Render origin estimates the contact height
                    // from the recorded hub, not from the chassis or rendered shadow.
                    const FVector Origin=Hub-FVector::UpVector*31.5-Along*25.;
                    const FVector P=Origin+Along*(Age*Speed*12.)+Side*Flank*(6.+Age*(26.+Age*170.));
                    const FVector V=(Cam-P).GetSafeNormal();
                    FVector Spread=FVector::CrossProduct(Along,V).GetSafeNormal();
                    if(Spread.IsNearlyZero()) Spread=FVector::UpVector;
                    if(Spread.Z<0. || (FMath::Abs(Spread.Z)<.05 && FVector::DotProduct(Spread,Side)<0.))
                        Spread=-Spread;
                    // Real reference: strongest at the contact patch, low thin veil
                    // that mixes while broadening across the road, not discrete clouds.
                    const double Ripple=FMath::Sin(double(J)*.29+Car*2.49+W*1.8);
                    const double Half=11.+Age*(81.+32.*Strength)+Ripple*3.4;
                    const double Rise=7.+Age*(63.+30.*Strength)*(1.+.16*Ripple);
                    FWaterEdge Next;
                    Next.Lower=P+FVector::UpVector*Rise-Spread*Half;
                    Next.Upper=P+FVector::UpVector*Rise+Spread*Half;
                    Next.Lower.Z=FMath::Max(Next.Lower.Z,Origin.Z+1.5);
                    Next.Upper.Z=FMath::Max(Next.Upper.Z,Origin.Z+1.5);
                    Next.Hub=Hub;
                    Next.U=.49+.17*Age/.32+.024*Ripple;
                    const double Range=FMath::Clamp((8400.-FVector::Dist(P,Cam))/4700.,0.,1.);
                    const double Volume=(.075+.31*Strength)*Remaining*Remaining*(.86+.14*Ripple)*
                        Range*FMath::Clamp(double(Load)/34.,.25,1.);
                    Next.Color=FLinearColor(.40f,.48f,.52f,float(Volume));
                    Next.bValid=true;
                    // Seek, teleport/no-contact and kerb transitions never connect distant pieces.
                    if(Previous.bValid && (Previous.Color.A>.003f || Next.Color.A>.003f) &&
                       FVector::DistSquared(Previous.Hub,Hub)<FMath::Square(Speed*4.+75.))
                        Spans.Add({Previous,Next,FVector::DistSquared(P,Cam)});
                    Previous=Next;

                    // Only two small individual thrown droplets near each wheel;
                    // no coarse sprites in the trailing veil.
                    if((K==1 || K==3) && (Previous.Color.A>.04f) && I<3)
                    {
                        const double Fly=Age*100.;
                        Droplets.Add(P+Side*Flank*(11.+Fly*.29)+FVector::UpVector*(7.+Fly*.63+Ripple*3.));
                    }
                }
            }
        }
    }
    Spans.Sort([](const FWaterSpan& A,const FWaterSpan& B){return A.Depth>B.Depth;});
    for(const auto& S:Spans)
        Fog.Span(S.Young.Lower,S.Old.Lower,S.Young.Upper,S.Old.Upper,
            S.Young.Color,S.Old.Color,S.Young.U,S.Old.U);
    for(const auto& P:Droplets)
    {
        const FVector X=Right*1.5, Z=ViewUp*3.4;
        Fog.Quad(P-X-Z,P+X-Z,P-X+Z,P+X+Z,FLinearColor(.60f,.72f,.75f,.39f));
    }
    Fog.Draw(Spray.Get());
    SprayPeak=FMath::Max(SprayPeak,Fog.Count);
    if(!GlassIndex.IsValidIndex(CabinCar) || !Glass.IsValidIndex(GlassIndex[CabinCar]) ||
        !GlassComponents[CabinCar].IsValid())
    {
        if(Beads.IsValid()) Beads->SetVisibility(false);
        if(Blade.IsValid()) Blade->SetVisibility(false);
        return;
    }
    const FGlass& G=Glass[GlassIndex[CabinCar]];
    const FTransform T=GlassComponents[CabinCar]->GetComponentTransform();
    const double Speed=R.Get(Frame).Status[CabinCar].speed_mps;
    const double WetTime=FMath::Max(0.,Seconds);
    FCards Drops(BeadLimit,Cam),Arm(BladeLimit,Cam);
    FRandomStream Seeds(7011+CabinCar*71);
    auto OnSurface=[&](double U,double V,double DX,FVector& Out)
    {
        FVector Local;
        if(!G.Project(U,V,Local)) return false;
        Local.X+=DX;
        Out=T.TransformPosition(Local);
        return true;
    };
    const double Phase=Cycle(WetTime/Period);
    const double Angle=FMath::Lerp(A0,A1,Ease(1.-FMath::Abs(2.*Phase-1.)));
    const double PivotU=.483,PivotV=.105, Aspect=.61;
    int32 Cleared=0;
    for(int32 I=0;I<BeadLimit;++I)
    {
        const double U0=Seeds.FRandRange(.07,.93), V0=Seeds.FRandRange(.10,.90), P=Seeds.FRand();
        const double Rate=.21+.14*P, Motion=Cycle(WetTime*Rate+P);
        const double U=U0+(U0-.5)*(.016+.04*FMath::Min(1.,Speed/48.))*Motion;
        const double V=V0+FMath::Lerp(-.045,.035,FMath::Clamp((Speed-8.)/26.,0.,1.))*Motion;
        const double Y=U-PivotU,Z=(V-PivotV)*Aspect, Radius=FMath::Sqrt(Y*Y+Z*Z),A=FMath::Atan2(Z,Y);
        double Restore=1.;
        if(Radius>.15 && Radius<.45 && A>A0 && A<A1)
        {
            // Inverse smoothstep solves crossings of the actual blade. The second
            // pass happens on its return, so rewinds need no remembered drop state.
            double Low=0.,High=1.;
            for(int32 K=0;K<8;++K)
            {
                const double M=(Low+High)*.5;
                if(FMath::Lerp(A0,A1,Ease(M))<A) Low=M; else High=M;
            }
            const double F=(Low+High)*.25;
            const double Ago=FMath::Min(Cycle(Phase-F),Cycle(Phase-(1.-F)))*Period;
            Restore=FMath::Clamp((Ago-.12)/.62,0.,1.);
            if(Restore<.25) ++Cleared;
        }
        const double Half=.00145+.00245*P, Long=Half*(1.35+P*.6+FMath::Min(.8,Speed*.014));
        if(Restore<.04) continue;
        FVector Q[4];
        if(OnSurface(U-Half,V-Long,-.38,Q[0]) && OnSurface(U+Half,V-Long,-.38,Q[1]) &&
           OnSurface(U-Half,V+Long,-.38,Q[2]) && OnSurface(U+Half,V+Long,-.38,Q[3]))
            Drops.Quad(Q[2],Q[3],Q[0],Q[1],FLinearColor(.62f,.75f,.83f,float(Restore*(.40+.36*P))));
    }
    for(int32 I=0;I<BladeLimit;++I)
    {
        const double P=.015+I*.031,Q=P+.0309, Width=I<4 ? .0034:.0066;
        const double CY=FMath::Cos(Angle),CZ=FMath::Sin(Angle);
        auto Edge=[&](double L,double W,FVector& Pos)
        {
            return OnSurface(PivotU+CY*L-CZ*W,PivotV+(CZ*L+CY*W)/Aspect,-.80,Pos);
        };
        FVector P0,P1,Q0,Q1;
        if(Edge(P,-Width,P0)&&Edge(P,Width,P1)&&Edge(Q,-Width,Q0)&&Edge(Q,Width,Q1))
            Arm.Quad(P0,P1,Q0,Q1,FLinearColor(.017f,.023f,.026f,1.f));
    }
    // Look around freely: both windscreen geometry and blade are anchored in
    // the car glass, so side/rear view does not drag a mask across the screen.
    Drops.Draw(Beads.Get());
    Arm.Draw(Blade.Get());
    BeadPeak=FMath::Max(BeadPeak,Drops.Count);
    BladePeak=FMath::Max(BladePeak,Arm.Count);
    ClearedPeak=FMath::Max(ClearedPeak,Cleared);
    Parked+=(R.Get(Frame).Status[CabinCar].speed_mps<.5);
}

void FRaceWetVisuals::WriteReport(const FString& Path) const
{
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("frames=%d\nair_peak=%d\nspray_peak=%d\nbead_peak=%d\nwiped_peak=%d\nblade_peak=%d\nparked_views=%d\nglass_models=%d\nsoft_material=%d\n"),
        Frames,AirPeak,SprayPeak,BeadPeak,ClearedPeak,BladePeak,Parked,Glass.Num(),Spray.IsValid()?1:0),*Path);
}


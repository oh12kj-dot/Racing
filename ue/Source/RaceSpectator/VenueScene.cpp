#include "VenueScene.h"
#include "TrackMesh.h"
#include "RaceSpectator.h"

#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"

namespace
{
    constexpr double WallCell = 3200.0;
    constexpr double SightMargin = 24.0;
    FVector ToUeCm(const FVector3d& V) { return 100.0 * FVector(V.X, V.Z, V.Y); }
    FIntPoint Cell(double X, double Y) {
        return FIntPoint(FMath::FloorToInt(X / WallCell), FMath::FloorToInt(Y / WallCell));
    }
    double Cross2(double Ax, double Ay, double Bx, double By) { return Ax * By - Ay * Bx; }

    uint32 Mix(uint32 N) {
        N ^= N >> 16u;
        N *= 0x7feb352du;
        N ^= N >> 15u;
        N *= 0x846ca68bu;
        return N ^ (N >> 16u);
    }
    double Unit(uint32 N) { return static_cast<double>(Mix(N) & 0xffffu) / 65535.0; }

    struct FMesh
    {
        TArray<FVector> V, Normal;
        TArray<FLinearColor> Color;
        TArray<FVector2D> UV;
        TArray<int32> Tri;
        void CrownFace(FVector A,FVector B,FVector C,FVector NA,FVector NB,FVector NC)
        {
            const FVector Cross=FVector::CrossProduct(B-A,C-A);
            if(Cross.SizeSquared()<1.e-5) return;
            // Closed crowns need a single outward face, not duplicated reverse
            // faces that waste vertices and shadow pixels.
            if(FVector::DotProduct(Cross,NA+NB+NC)>0.) { Swap(B,C); Swap(NB,NC); }
            const int32 I=V.Num();
            V.Append({A,B,C}); Normal.Append({NA,NB,NC});
            Tri.Append({I,I+1,I+2});
        }
        void Triangle(const FVector& A, const FVector& B, const FVector& C)
        {
            const FVector N = FVector::CrossProduct(B - A, C - A).GetSafeNormal();
            const int32 I = V.Num();
            V.Append({A, B, C});
            Normal.Append({N, N, N});
            Tri.Append({I, I+1, I+2, I, I+2, I+1});
        }
    };

    double LandSat(double V) { return FMath::Clamp(V,0.,1.); }
    double LandBlend(double V) { V=LandSat(V); return V*V*(3.-2.*V); }
    double LandNoise(double X,double Y,double Wavelength,uint32 Key)
    {
        const double U=X/Wavelength,V=Y/Wavelength;
        const int32 IX=FMath::FloorToInt(U),IY=FMath::FloorToInt(V);
        const auto Hash=[&](int32 A,int32 B){return Unit(uint32(A)*73856093u ^ uint32(B)*19349663u ^ Key);};
        const double SX=LandBlend(U-IX),SY=LandBlend(V-IY);
        return FMath::Lerp(FMath::Lerp(Hash(IX,IY),Hash(IX+1,IY),SX),
            FMath::Lerp(Hash(IX,IY+1),Hash(IX+1,IY+1),SX),SY);
    }
#include "VenueLandscape.inl"
}

void FVenueScene::BuildSight(const FTrackGeometry& Track)
{
    WallEdges.Reset();
    WallCells.Reset();
    for (const FVenueWall& Strip : Track.VenueWalls)
    {
        for (int32 I = 1; I < Strip.Points.Num(); ++I)
        {
            FVector A = ToUeCm(Strip.Points[I-1].Top);
            FVector B = ToUeCm(Strip.Points[I].Top);
            // Include an allowance for the boards mounted on these walls.
            if (Strip.bKeepLegacyBoards) { A.Z += 95.0; B.Z += 95.0; }
            AddSightBarrier(A,B);
        }
    }
}

void FVenueScene::AddSightBarrier(const FVector& A,const FVector& B)
{
    // Subdivide long straight buildings so the cell rectangles stay local.
    const int32 Parts=FMath::Max(1,FMath::CeilToInt(FVector::Dist2D(A,B)/WallCell));
    for (int32 I=0; I<Parts; ++I)
    {
        const FVector P=FMath::Lerp(A,B,static_cast<double>(I)/Parts);
        const FVector Q=FMath::Lerp(A,B,static_cast<double>(I+1)/Parts);
        const int32 Index=WallEdges.Add({P,Q});
        const FIntPoint Lo=Cell(FMath::Min(P.X,Q.X),FMath::Min(P.Y,Q.Y));
        const FIntPoint Hi=Cell(FMath::Max(P.X,Q.X),FMath::Max(P.Y,Q.Y));
        for (int32 Y=Lo.Y; Y<=Hi.Y; ++Y)
            for (int32 X=Lo.X; X<=Hi.X; ++X)
                WallCells.FindOrAdd(FIntPoint(X,Y)).Add(Index);
    }
}

double FVenueScene::WallLift(const FWallEdge& Wall, const FVector& Eye, const FVector& Aim)
{
    const FVector R = Aim - Eye;
    const FVector S = Wall.B - Wall.A;
    const FVector D = Wall.A - Eye;
    const double Den = Cross2(R.X,R.Y,S.X,S.Y);
    if (FMath::Abs(Den) < 1.e-5) { return 0.0; }
    const double T = Cross2(D.X,D.Y,S.X,S.Y) / Den;
    const double U = Cross2(D.X,D.Y,R.X,R.Y) / Den;
    if (T <= 0.0 || T >= 0.995 || U < 0.0 || U > 1.0) { return 0.0; }
    const double Obstacle = FMath::Lerp(Wall.A.Z,Wall.B.Z,U) + SightMargin;
    return FMath::Max(0.0,(Obstacle - FMath::Lerp(Eye.Z,Aim.Z,T)) / (1.0-T));
}

double FVenueScene::Height(double X, double Y) const
{
    if (!IsReady()) { return -1.e9; }
    const double U = (X-Origin.X) / TerrainStep, V = (Y-Origin.Y) / TerrainStep;
    const int32 I = FMath::FloorToInt(U), J = FMath::FloorToInt(V);
    if (I < 0 || J < 0 || I >= NX-1 || J >= NY-1) { return -1.e9; }
    const double A = U-I, B = V-J;
    const int32 K = J*NX+I;
    const double SW=Heights[K], SE=Heights[K+1], NW=Heights[K+NX], NE=Heights[K+NX+1];
    // Same diagonal and interpolation as the render triangles.
    return B <= A ? SW+(SE-SW)*A+(NE-SE)*B : SW+(NE-NW)*A+(NW-SW)*B;
}

double FVenueScene::RequiredLift(const FVector& Eye, const FVector& Aim) const
{
    if (!IsReady()) { return 0.0; }
    double Lift = FMath::Max(0.0, Height(Eye.X,Eye.Y)+SightMargin-Eye.Z);
    const FIntPoint Lo=Cell(FMath::Min(Eye.X,Aim.X),FMath::Min(Eye.Y,Aim.Y));
    const FIntPoint Hi=Cell(FMath::Max(Eye.X,Aim.X),FMath::Max(Eye.Y,Aim.Y));
    for (int32 Y=Lo.Y; Y<=Hi.Y; ++Y)
        for (int32 X=Lo.X; X<=Hi.X; ++X)
            if (const TArray<int32>* Indices=WallCells.Find(FIntPoint(X,Y)))
                for (int32 Index:*Indices) { Lift=FMath::Max(Lift,WallLift(WallEdges[Index],Eye,Aim)); }
    const int32 Parts=FMath::Clamp(FMath::CeilToInt(FVector::Dist2D(Eye,Aim)/750.0),1,100);
    for (int32 I=1; I<Parts; ++I)
    {
        const double T=static_cast<double>(I)/Parts;
        const FVector P=FMath::Lerp(Eye,Aim,T);
        Lift=FMath::Max(Lift,(Height(P.X,P.Y)+SightMargin-P.Z)/(1.0-T));
    }
    return Lift;
}

bool FVenueScene::RunSightTest()
{
    const FVector Eye(0,0,100), Aim(1000,0,100);
    const FWallEdge Wall{FVector(500,-100,200),FVector(500,100,200)};
    const FWallEdge Away{FVector(500,200,200),FVector(500,300,200)};
    const double Lift=WallLift(Wall,Eye,Aim);
    FVenueScene Scene;
    Scene.NX=2; Scene.NY=2;
    Scene.TerrainStep=1000.0;
    Scene.Heights={0.0f, 20.0f, 40.0f, 70.0f};
    return FMath::IsNearlyEqual(Lift,248.0)
        && WallLift(Away,Eye,Aim)==0.0
        && WallLift(Wall,Eye+FVector(0,0,Lift+1),Aim)==0.0
        && FMath::IsNearlyEqual(Scene.Height(750.0,250.0),27.5)
        && FMath::IsNearlyEqual(Scene.Height(250.0,750.0),37.5);
}

bool FVenueScene::Build(UWorld* World, const FTrackGeometry& Track,bool bPolish)
{
    UMaterialInterface* Master=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
    if (!World || !Master || Track.Stations.IsEmpty()) { return false; }
    BuildSight(Track);
    FVector Lo=TNumericLimits<double>::Max()*FVector::OneVector, Hi=-Lo;
    TArray<FVector> Reference;
    for (int32 I=0; I<Track.Stations.Num(); I+=8)
    {
        const FVector P=ToUeCm(Track.Stations[I].Pos);
        Reference.Add(P);
        Lo=Lo.ComponentMin(P); Hi=Hi.ComponentMax(P);
    }
    constexpr double Margin=66000.0;
    Origin=FVector2D(Lo.X-Margin,Lo.Y-Margin);
    NX=1+FMath::CeilToInt((Hi.X-Lo.X+2*Margin)/TerrainStep);
    NY=1+FMath::CeilToInt((Hi.Y-Lo.Y+2*Margin)/TerrainStep);
    if (NX>320 || NY>320) { return false; }
    Heights.SetNumUninitialized(NX*NY);
    TArray<float> Distance;
    Distance.SetNumUninitialized(NX*NY);
    for (int32 J=0; J<NY; ++J)
        for (int32 I=0; I<NX; ++I)
        {
            const double X=Origin.X+I*TerrainStep, Y=Origin.Y+J*TerrainStep;
            double MinD2=TNumericLimits<double>::Max(), RoadZ=0.0, Envelope=TNumericLimits<double>::Max();
            for (const FVector& P : Reference)
            {
                const double DS=FMath::Square(P.X-X)+FMath::Square(P.Y-Y);
                if (DS<MinD2) { MinD2=DS; RoadZ=P.Z; }
                if (DS<64000000.0)
                    Envelope=FMath::Min(Envelope,P.Z-86.0+0.30*FMath::Max(0.0,FMath::Sqrt(DS)-3300.0));
            }
            const double D=FMath::Sqrt(MinD2);
            const double U=FMath::Clamp((D-3300.0)/15500.0,0.0,1.0);
            const double Blend=U*U*(3.0-2.0*U);
            const double Rolling=100.0*(14.0+10.0*FMath::Sin(X/39500.0+Y/62000.0)
                +8.0*FMath::Sin(Y/19400.0-X/34700.0)+2.6*FMath::Sin(X/8900.0+Y/11700.0));
            // Outside the 155 m clear zone, gently roll the backdrop instead
            // of flattening the horizon to repeated waves. During QA this
            // leaves the track, huts, walls and principal rigs unmodified.
            const double Backdrop= bPolish ? LandBlend((D-15500.)/15500.)*
                (2600.*LandNoise(X,Y,26700.,1289u)+980.*LandNoise(X,Y,12100.,412u)-990.
                +LandBlend((D-29000.)/28700.)*(1750.+4840.*LandNoise(X,Y,21700.,613u)
                    +1450.*LandNoise(X,Y,7100.,224u)+540.*LandNoise(X,Y,3200.,3001u))) : 0.;
            Heights[J*NX+I]=static_cast<float>(FMath::Min(Envelope,FMath::Lerp(RoadZ-86.0,Rolling+Backdrop,Blend)));
            Distance[J*NX+I]=static_cast<float>(D);
        }

    auto Xyz=[&](int32 I,int32 J) { return FVector(Origin.X+TerrainStep*I,Origin.Y+TerrainStep*J,Heights[J*NX+I]); };
    auto Nrm=[&](int32 I,int32 J) {
        return FVector::CrossProduct(Xyz(FMath::Min(I+1,NX-1),J)-Xyz(FMath::Max(I-1,0),J),
            Xyz(I,FMath::Min(J+1,NY-1))-Xyz(I,FMath::Max(J-1,0))).GetSafeNormal();
    };
    FMesh Turf, Woods[PlantMaterialCount];
    // Keep a maintenance clearing next to the workshops; put a continuous
    // mixed woodland belt beyond it, not isolated poles across the whole hill.
    TArray<FVector> HillSpine;
    for(double S : {-230.,-174.,-124.,-65.,-12.,45.,107.,165.,223.})
        HillSpine.Add(Track.ToUe(Track.StartFinishS+S,152.+11.*FMath::Cos(S/157.)));
    const auto GroveFloor=[&](const FVector& P)
    {
        double Min=TNumericLimits<double>::Max();
        for(const FVector& Centre:HillSpine) Min=FMath::Min(Min,FVector::DistSquared2D(P,Centre));
        const double Edge=FMath::Sqrt(Min)-1250.*LandNoise(P.X,P.Y,4000.,923u);
        return (1.-LandBlend((Edge-4050.)/1960.))*
            (0.74+0.26*LandNoise(P.X,P.Y,2100.,112u));
    };
    const auto GroundTint=[&](int32 I,int32 J)
    {
        const int32 K=J*NX+I;
        const FVector P=Xyz(I,J);
        const double D=Distance[K];
        const double Cut=1.-LandBlend((D-1900.)/1850.);
        const double Coarse=LandNoise(P.X,P.Y,6600.,325u), Fine=LandNoise(P.X,P.Y,2410.,184u);
        const double Slope=LandBlend((1.-Nrm(I,J).Z)*7.3);
        const double Ochre=LandBlend((Coarse*.64+Fine*.36-.51)*3.4)*(0.48+0.52*Slope)*(1.-.74*Cut);
        const FLinearColor Mown=FMath::Lerp(FLinearColor(.052f,.091f,.022f),FLinearColor(.085f,.109f,.039f),
            float(.62*Coarse+.38*Fine));
        const FLinearColor Rough=FMath::Lerp(FLinearColor(.037f,.066f,.021f),FLinearColor(.077f,.097f,.032f),
            float(.57*Coarse+.43*Fine));
        // Mid-scale patchiness: dry buff, lush dark and worn strips, so open fields are not one flat tone.
        const double Patch=LandNoise(P.X,P.Y,1500.,411u), Dry=LandNoise(P.X,P.Y,3100.,977u);
        FLinearColor Base=FMath::Lerp(FMath::Lerp(Rough,Mown,float(Cut)),
            FLinearColor(.151f,.113f,.047f),float(FMath::Clamp(Ochre*.38+LandBlend((Dry-.56)/.2)*.5*(1.-.6*Cut),0.,.8)));
        Base*=float(1.+(Patch-.5)*.62);
        // Patchy forest floor in distant folds, not a featureless face
        // against the sky. No generated collision or camera-side slopes.
        const float Ridge=float(LandBlend((D-21100.)/17400.)*
            (.47+.47*LandNoise(P.X,P.Y,9700.,1970u)));
        if(bPolish)
        {
            const float Shade=float(GroveDensity(P)*LandBlend((D-8400.)/5350.));
            Base=FMath::Lerp(Base,FLinearColor(.020f,.040f,.023f),FMath::Max(Ridge,.83f*Shade));
        }
        return FMath::Lerp(Base,FLinearColor(.029f,.052f,.023f),
            bPolish ? float(GroveFloor(P)*LandBlend((D-7600.)/3300.)*.81) : 0.f);
    };
    Turf.V.Reserve(NX*NY); Turf.Normal.Reserve(NX*NY); Turf.Color.Reserve(NX*NY); Turf.UV.Reserve(NX*NY);
    for(int32 J=0;J<NY;++J)
        for(int32 I=0;I<NX;++I)
        {
            Turf.V.Add(Xyz(I,J));
            Turf.Normal.Add(Nrm(I,J));
            Turf.Color.Add(GroundTint(I,J));
            Turf.UV.Add(FVector2D(Turf.V.Last().X,Turf.V.Last().Y)*.01);
            if(I==NX-1 || J==NY-1) continue;
            const int32 K=J*NX+I;
            Turf.Tri.Append({K,K+NX+1,K+1,K,K+NX,K+NX+1});
        }

    int32 Trees=0, GroveTrees=0;
    constexpr int32 ForestStemBudget=3400;
    if(bPolish)
    {
        constexpr int32 GroveBudget=288;
        TArray<FVector> GroveRoots;
        GroveRoots.Reserve(GroveBudget);
        for(int32 J=0;J<8 && GroveTrees<GroveBudget;++J)
            for(int32 I=0;I<58 && GroveTrees<GroveBudget;++I)
            {
                const uint32 Seed=222617u+uint32(I)*457u+uint32(J)*1009u;
                const double Along=-236.+8.2*I+(Unit(Seed+285u)-.5)*7.;
                const double Edge=108.+13.*FMath::Cos(Along/67.+.52*J);
                const double Into=Edge+12.4*J+(Unit(Seed+19u)-.5)*10.;
                if(Unit(Seed)>.83-.16*FMath::Cos(Along/69.+J*.72)) continue;
                FVector Root=Track.ToUe(Track.StartFinishS+Along,Into);
                if(GroveFloor(Root)<.30 || GroveRoots.ContainsByPredicate([&](const FVector& A){
                    return FVector::DistSquared2D(A,Root)<FMath::Square(580.);})) continue;
                if(Reference.ContainsByPredicate([&](const FVector& Road){
                    return FVector::DistSquared2D(Root,Road)<FMath::Square(7200.);})) continue;
                Root.Z=Height(Root.X,Root.Y)-12.;
                if(!FMath::IsFinite(Root.Z)||Root.Z<-1.0e8) continue;
                GroveRoots.Add(Root);
                const double H=570.+470.*Unit(Seed+745u)+175.*LandNoise(Root.X,Root.Y,2800.,717u);
                const double W=225.+168.*Unit(Seed+96u);
                if(Unit(Seed+52u)<.24) PlantPine(Woods,Root,H,W,Seed,false);
                else PlantBroad(Woods,Root,H,W,Seed,false);
                ++Trees;
                ++GroveTrees;
            }
    }
    // Irregular clusters of mixed-height trees sit outside the belts. At
    // distance a few separate, broad, smooth lobes blend into a forest line.
    for (int32 J=2; J<NY-2 && Trees<ForestStemBudget; J+=2)
        for (int32 I=2; I<NX-2 && Trees<ForestStemBudget; I+=2)
        {
            const float D=Distance[J*NX+I];
            if(D<8250.f || D>(bPolish ? 18750.f : 54500.f)) continue;
            const uint32 Seed=uint32(I)+uint32(J)*257u+1231u;
            FVector P=Xyz(I,J);
            P.X+=(Unit(Seed+73)-.5)*1580.;
            P.Y+=(Unit(Seed+51)-.5)*1580.;
            const double Grove=LandNoise(P.X,P.Y,12800.,3129u)*.70+LandNoise(P.X,P.Y,5500.,1719u)*.30;
            const bool Near=D<22000.f;
            if(Unit(Seed)>(bPolish ? LandBlend((Grove-.27)/.49)*.33 : .29*Grove)) continue;
            const int32 Count=bPolish && Grove>.47 ? (Near?4:3) : 1;
            for(int32 K=0;K<Count && Trees<ForestStemBudget;++K)
            {
                const uint32 Key=Seed+7421u*K;
                const double Angle=2.*UE_PI*Unit(Key+254);
                const double Scatter=K==0?0.:240.+330.*Unit(Key+7);
                FVector Root=P+FVector(Scatter*FMath::Cos(Angle),Scatter*FMath::Sin(Angle),0.);
                if((bPolish && GroveFloor(Root)>.36) || Reference.ContainsByPredicate([&](const FVector& Road){
                    return FVector::DistSquared2D(Root,Road)<FMath::Square(7200.);})) continue;
                Root.Z=Height(Root.X,Root.Y)-12.;
                if(!FMath::IsFinite(Root.Z)||Root.Z<-1.0e8) continue;
                const double H=495.+765.*Unit(Key+35),W=213.+316.*Unit(Key+114);
                const double PineBias=.12+.40*LandNoise(P.X,P.Y,30000.,827u);
                if(Unit(Key+501)<.08) PlantColumn(Woods,Root,H*.95,W*.62,Key,false);
                else if(Unit(Key+349)<PineBias) PlantPine(Woods,Root,H,W,Key,false);
                else PlantBroad(Woods,Root,H,W,Key,false);
                ++Trees;
            }
        }
    if(bPolish)
    {
        // Sample all sectors before any budget cutoff. The former
        // row-major stem budget could stop partway across the venue.
        TArray<int32> Cells;
        for(int32 J=2;J<NY-2;++J) for(int32 I=2;I<NX-2;++I)
        {
            const int32 K=J*NX+I;
            if(Distance[K]<14000.f || Distance[K]>55700.f) continue;
            const double Weight=GroveDensity(Xyz(I,J))*LandBlend((Distance[K]-13200.)/5800.);
            if(Unit(uint32(K)*8347u+337u)<Weight*.89) Cells.Add(K);
        }
        Cells.Sort([](int32 A,int32 B){return Mix(uint32(A))<Mix(uint32(B));});
        constexpr int32 CrownBudget=12400;
        int32 CrownCount=0;
        for(int32 K:Cells)
        {
            if(CrownCount>=CrownBudget) break;
            const uint32 Seed=uint32(K)*12983u+22273u;
            FVector Root=Xyz(K%NX,K/NX);
            Root.X+=(Unit(Seed+290u)-.5)*TerrainStep*.94;
            Root.Y+=(Unit(Seed+733u)-.5)*TerrainStep*.94;
            // References are sampled every eighth station; even at the
            // nearest cell, jitter + grid diagonal + crown < 30 metres.
            if(GroveFloor(Root)>.42) continue;
            Root.Z=Height(Root.X,Root.Y)-25.;
            if (!FMath::IsFinite(Root.Z) || Root.Z<-1.e8) continue;
            const double Ridge=LandNoise(Root.X,Root.Y,6100.,741u);
            const bool bPine=Unit(Seed+21)<.12+.48*Ridge;
            const bool bSun=Unit(Seed+19)>.52+.23*Ridge;
            const bool bNear=Distance[K]<22800.f;
            const double H=620.+630.*Ridge+505.*Unit(Seed+3u);
            const double W=(442.+257.*Unit(Seed+15u))*(bPine?.79:1.);
            const int32 Finish=bPine ? (bSun?PineLight:PineDark) : (bSun?LeafLight:LeafDark);
            PlantFarCrown(Woods[Finish],Root,H,W,Seed,bPine,bNear);
            ++CrownCount;
            if(CrownCount<CrownBudget && (bNear || Unit(Seed+99u)<.47))
            {
                const double Angle=2.*UE_PI*Unit(Seed+9);
                Root+=FVector(FMath::Cos(Angle),FMath::Sin(Angle),0.)*W*.89;
                Root.Z=Height(Root.X,Root.Y)-27.;
                PlantFarCrown(Woods[bSun?LeafDark:LeafLight],Root,H*(.49+.42*Unit(Seed+69u)),W*.78,Seed+71u,false,bNear);
                ++CrownCount;
            }
        }
        Trees+=CrownCount;
    }
    FActorSpawnParameters Params;
    Params.Name=TEXT("AoyamaVenueScenery");
    AActor* Actor=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform::Identity,Params);
    if (!Actor) { return false; }
    UProceduralMeshComponent* Mesh=NewObject<UProceduralMeshComponent>(Actor,TEXT("Scenery"));
    Actor->SetRootComponent(Mesh);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Mesh->RegisterComponent();
    UMaterialInterface* TurfMaterial=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_AoyamaGround.M_AoyamaGround"));
    Mesh->CreateMeshSection_LinearColor(0,Turf.V,Turf.Tri,Turf.Normal,Turf.UV,Turf.Color,{},false);
    if(TurfMaterial) Mesh->SetMaterial(0,TurfMaterial);
    else
    {
        auto* Fallback=UMaterialInstanceDynamic::Create(Master,Mesh);
        Fallback->SetVectorParameterValue(TEXT("BaseColor"),FLinearColor(.051f,.084f,.027f));
        Fallback->SetScalarParameterValue(TEXT("Roughness"),.98f);
        Mesh->SetMaterial(0,Fallback);
    }
    int32 BackgroundTriangles=0;
    AddPlantMeshes(Mesh,Master,Woods,1,BackgroundTriangles);
    if(bPolish && !AddPlantedLandscape(Actor,Mesh,Master,*this,Track,Reference,Trees,GroveTrees,BackgroundTriangles,TurfMaterial!=nullptr)) return false;
    UE_LOG(LogRaceSpectator, Display,TEXT("SIMAPP scenery grid=%dx%d trees=%d trees_triangles=%d wall_cells=%d turf=%d"),
        NX,NY,Trees,BackgroundTriangles,WallCells.Num(),TurfMaterial?1:0);
    return true;
}

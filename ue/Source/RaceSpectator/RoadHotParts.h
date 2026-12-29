#pragma once

#include "CoreMinimal.h"
#include "FormulaGrid.h"
#include "GT3Effects.h"
#include "ProceduralMeshComponent.h"
#include "RaceImpactFx.h"
#include "RoadCarGrid.h"
#include "RoadSportRoster.h"

// Where the brake discs and the tailpipes are on the cars whose parts have no names (docs/course-vfx, stage 5).
// Measured from the built meshes: discs from the flat steel ring inside each wheel, pipes from the tail.
namespace HotParts
{
    struct FAxle { double Face,Inner,Outer; };
    struct FRoad
    {
        FAxle Front,Rear;
        FVector Pipe[2];     // right-hand side; mirrored unless on the centre line. Zero = none
        int32 Pops;          // afterfire profile, or -1
    };
    // In the order of RoadSportRoster::EFamily.
    inline constexpr double NoPipe=0.;
    inline const FRoad& RoadCar(int32 Family)
    {
        static const FVector No(NoPipe);
        static const FRoad Cars[RoadSportRoster::FamilyCount]={
            {{5.05,10.8,17.0},{6.15,10.8,16.9},{{-214.,50.,30.},No},-1},             // Supra
            {{5.05,10.8,17.4},{6.15,10.8,17.1},{{-211.,42.,31.},No},-1},             // Z
            {{5.05,10.8,19.1},{6.15,10.8,17.4},{{-238.,60.,32.},No},-1},             // Mustang
            {{6.10,10.8,18.6},{6.70,10.8,18.1},{{-228.,34.,31.},No},-1},             // M2
            {{4.15,10.8,17.1},{5.75,10.8,16.1},{{-210.,30.,26.},No},-1},             // Cayman
            {{4.15,10.2,18.7},{7.15,10.2,17.5},{{-206.,69.,29.},No},-1},             // R8
            {{4.95,10.2,19.2},{6.55,10.2,18.7},{{-229.,55.,36.},{-229.,69.,36.}},5},  // GT-R
            {{6.15,10.4,17.3},{6.15,10.4,15.1},{{-225.,0.,28.},No},-1},              // Civic
            {{3.75,10.4,14.5},{3.75,10.4,14.3},{{-211.,43.,32.},No},-1},             // GR86
            {{6.55,10.4,19.7},{9.95,10.4,19.2},{{-236.,13.,34.},No},-1},             // ZR1
            {{5.75,10.4,19.2},{6.15,10.4,17.9},{{-237.,52.,29.},No},-1},             // Camaro
            {{7.75,10.0,19.3},{9.75,10.0,19.3},{{-220.,67.,43.},No},-1},             // DB11
            {{7.35,10.0,19.3},{10.35,10.0,19.3},{{-226.,24.,40.},No},-1},            // MC20
            {{7.35,10.0,19.8},{10.35,10.0,17.9},{{-207.,0.,60.},No},-1},             // 296 GTB
            {{7.35,10.0,19.4},{10.35,10.0,18.9},{{-203.,5.,74.},{-203.,14.,74.}},13}, // 765LT
            {{8.35,10.0,20.4},{12.35,10.0,19.4},{{-226.,18.7,79.},No},0},            // Revuelto
            {{7.35,8.0,13.9},{9.75,8.0,13.9},{{-261.,49.5,39.4},No},8}};             // Charger
        return Cars[Family];
    }

    // The caliper mesh stands still in the carrier's axes (X forward, Z up), so its own points say what it covers.
    inline void Cover(UProceduralMeshComponent* Caliper,FRaceImpactFx::FWheelDisc& Disc)
    {
        const FProcMeshSection* S=Caliper ? Caliper->GetProcMeshSection(0) : nullptr;
        if(!S || S->ProcVertexBuffer.IsEmpty()) return;
        FVector2D Sum=FVector2D::ZeroVector;
        for(const FProcMeshVertex& V:S->ProcVertexBuffer) Sum+=FVector2D(V.Position.X,V.Position.Z).GetSafeNormal();
        const FVector2D Mid=Sum.GetSafeNormal();
        double Least=1.;
        for(const FProcMeshVertex& V:S->ProcVertexBuffer) Least=FMath::Min(Least,FVector2D(V.Position.X,V.Position.Z).GetSafeNormal()|Mid);
        Disc.Caliper=FMath::Atan2(Mid.Y,Mid.X);
        Disc.Half=FMath::Clamp(FMath::Acos(FMath::Clamp(Least,-1.,1.)),.15,.8);
    }

    inline void Road(const FRoadCarGrid& Grid,TArray<FRaceImpactFx::FWheelDisc>& Discs,TArray<FGT3Effects::FPipe>& Pipes)
    {
        for(int32 C=0;C<Grid.Num();++C)
        {
            const int32 Family=RoadSportRoster::FamilyBySlot(C);
            if(!RoadSportRoster::IsFamily(Family)) continue;
            const FRoad& Car=RoadCar(Family);
            for(int32 K=0;K<4;++K)
            {
                const FAxle& A=K<2 ? Car.Front : Car.Rear;
                Cover(Grid.Caliper(C,K),Discs.Add_GetRef({Grid.Wheel(C,K),C,K<2,(K&1) ? A.Face : -A.Face,A.Inner,A.Outer}));
            }
            for(const FVector& P:Car.Pipe)
            {
                if(P.X==NoPipe) continue;
                Pipes.Add({Grid.Shell(C),C,P,Car.Pops});
                if(P.Y>1.) Pipes.Add({Grid.Shell(C),C,FVector(P.X,-P.Y,P.Z),Car.Pops});
            }
        }
    }

    // The single-seater's carbon discs sit behind the spokes, inside the drum; one pipe on the centre line, no flame.
    inline void Formula(const FFormulaGrid& Grid,TArray<FRaceImpactFx::FWheelDisc>& Discs,TArray<FGT3Effects::FPipe>& Pipes)
    {
        for(int32 C=0;C<Grid.Num();++C)
        {
            if(!Grid.Tub(C)) continue; // a car of another class
            for(int32 K=0;K<4;++K)
            {
                const double Face=(K<2 ? 14. : 18.75)-4.6;
                Discs.Add({Grid.Wheel(C,K),C,K<2,(K&1) ? Face : -Face,12.4,16.7,K<2 ? UE_DOUBLE_PI : 0.,.45}); // calipers towards the middle of the car
            }
            Pipes.Add({Grid.Tub(C),C,FFormulaGrid::Exhaust(C),INDEX_NONE});
        }
    }
}

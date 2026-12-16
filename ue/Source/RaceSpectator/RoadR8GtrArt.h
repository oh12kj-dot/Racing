#pragma once
// Original ROAD SPORT render models, never a rebadged GT3 or a downloaded
// game model. Include inside RoadArt after FOpticalHardware.
// See docs/road-r8-gtr-photo-audit.md for manufacturer evidence and limits.
#include "RoadHeroCoachSurface.h"
#include "RoadHeroCoachEnds.h"
#include "RoadHeroCabin.h"
#include "RoadHeroWheels.h"

struct FR8Coach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    FColor Paint;
    explicit FR8Coach(FColor Tint):Paint(Tint){}
    int32 Build()
    {
        const HeroRoad::FCoachSkin Skin(HeroRoadModel::R8,Paint);
        Skin.Shell(M,Glass);
        HeroRoad::FCoachEnds Ends(Skin,M,Stop,Optics,PlatePos);
        Ends.R8Front(Paint);
        Ends.R8Rear(Paint);
        HeroRoad::MirrorPods(Skin,M,Paint);
        HeroRoad::TailWingAndFloor(Skin,M,Stop,Paint);
        HeroRoad::EngineGlassBay(M);
        const int32 Start=M.P.Num();
        HeroRoad::Cabin(M,Skin);
        return Start;
    }
};
struct FGtrCoach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    FColor Paint;
    explicit FGtrCoach(FColor Tint):Paint(Tint){}
    int32 Build()
    {
        const HeroRoad::FCoachSkin Skin(HeroRoadModel::Gtr,Paint);
        Skin.Shell(M,Glass);
        HeroRoad::FCoachEnds Ends(Skin,M,Stop,Optics,PlatePos);
        Ends.GtrFront(Paint);
        Ends.GtrRear(Paint);
        HeroRoad::MirrorPods(Skin,M,Paint);
        HeroRoad::TailWingAndFloor(Skin,M,Stop,Paint);
        R35Measured::CorrectHeadlampDepth(M);
        R35Measured::CorrectHeadlampDepth(Optics.Polycarbonate);
        R35Measured::CorrectHeadlampDepth(Optics.Reflectors);
        const int32 Start=M.P.Num();
        HeroRoad::Cabin(M,Skin);
        return Start;
    }
};

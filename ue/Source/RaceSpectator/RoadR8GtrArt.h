#pragma once
// Original ROAD SPORT render models, never a rebadged GT3 or a downloaded
// game model. Include inside RoadArt after FOpticalHardware.
// See docs/road-r8-gtr-photo-audit.md for manufacturer evidence and limits.
#include "RoadHeroCoachSurface.h"
#include "RoadHeroCoachEnds.h"
#include "RoadHeroCabin.h"
#include "RoadHeroWheels.h"

// Exterior comes from RoadSculptR8/Gtr.inl; the cabin still follows FCoachSkin.
struct FHeroCoach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
};

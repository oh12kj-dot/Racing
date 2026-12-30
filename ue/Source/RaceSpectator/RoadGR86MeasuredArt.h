#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool SplitMeasuredGR86Trim(SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh MeasuredGR86Pedal(int32 K);
    SpectatorBody::FMesh MeasuredGR86FixedFootwell();
    SpectatorBody::FMesh MeasuredGR86MountedSeat(bool bBack);
}

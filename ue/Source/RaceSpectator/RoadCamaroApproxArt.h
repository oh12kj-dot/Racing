#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool SplitApproxCamaroTrim(SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh ApproxCamaroPedal(int32 K);
    SpectatorBody::FMesh ApproxCamaroFixedFootwell();
    SpectatorBody::FMesh ApproxCamaroMountedSeat(bool bBack);
    FVector ApproxCamaroPedalPivot(int32 K);
    FVector ApproxCamaroPedalCentre(int32 K);
    FVector ApproxCamaroPedalHalf(int32 K);
    double ApproxCamaroPedalTravel(int32 K);
    FVector ApproxCamaroFootPose(int32 K,double Pressure);
    FVector ApproxCamaroClutchReadyToReleased(double T);
    FVector ApproxCamaroReleasedGasToBrake(double T);
}

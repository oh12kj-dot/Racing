#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool SplitApproxCaymanTrim(SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh ApproxCaymanPedal(int32 K);
    SpectatorBody::FMesh ApproxCaymanFixedFootwell();
    SpectatorBody::FMesh ApproxCaymanMountedSeat(bool bBack);
    FVector ApproxCaymanPedalPivot(int32 K);
    FVector ApproxCaymanPedalCentre(int32 K);
    FVector ApproxCaymanPedalHalf(int32 K);
    double ApproxCaymanPedalTravel(int32 K);
    FVector ApproxCaymanFootPose(int32 K,double Pressure);
    FVector ApproxCaymanTransferAnkle(bool bClutch,double T,double& PitchDeg,double& KneeDeltaDeg);
    void ApproxCaymanShiftArmPreference(int32 Side,double GateX,double GateY,double& LeanDeg,double& ProtractionDeg,double& Pole);
}

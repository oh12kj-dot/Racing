#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool SplitApproxZTrim(SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh ApproxZPedal(int32 K);
    SpectatorBody::FMesh ApproxZFixedFootwell();
    SpectatorBody::FMesh ApproxZMountedSeat(bool bBack);
    FVector ApproxZPedalPivot(int32 K);
    double ApproxZPedalTravel(int32 K);
    FVector ApproxZPedalAnkle(int32 K,double Pressure);
    FVector ApproxZTransferAnkle(bool bClutch,double T,double& PitchDeg);
    double ZApproxClutchPressure(double Cue);
    void ZApproxFootPose(int32 Side,double Cue,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole);
}

#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool SplitApproxCivicTrim(SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh ApproxCivicPedal(int32 K);
    SpectatorBody::FMesh ApproxCivicFixedFootwell();
    SpectatorBody::FMesh ApproxCivicMountedSeat(bool bBack);
    FVector ApproxCivicPedalPivot(int32 K);
    double ApproxCivicPedalTravel(int32 K);
    FVector ApproxCivicPedalCentre(int32 K);
    FVector ApproxCivicPedalHalf(int32 K);
    double CivicApproxClutchPressure(double Cue);
    void CivicApproxFootPose(int32 Side,double Cue,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole);
    double CivicApproxPadTiltDegrees();
}

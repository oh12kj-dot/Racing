#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    bool IsApproxMidEngineFamily(int32 Family);
    bool SplitApproxMidEngineTrim(int32 Family,SpectatorBody::FMesh& Shared,SpectatorBody::FMesh& Original,SpectatorBody::FMesh& Candidate);
    SpectatorBody::FMesh ApproxMidEnginePedal(int32 K);
    SpectatorBody::FMesh ApproxMidEngineFixedFootwell();
    SpectatorBody::FMesh ApproxMidEngineMountedSeat(int32 Family,bool bBack);
    FVector ApproxMidEnginePedalCentre(int32 K);
    FVector ApproxMidEnginePedalHalf(int32 K);
    FVector ApproxMidEnginePedalPivot(int32 K);
    double ApproxMidEnginePedalTravel(int32 K);
    FVector ApproxMidEnginePelvis(int32 Family);
    FVector ApproxMidEngineWheel(int32 Family);
    double ApproxMidEngineReclineDegrees(int32 Family);
    double ApproxMidEngineHeadNodDegrees(int32 Family);
    void MidEngineApproxFootPose(int32 Family,int32 Side,double Brake,double Gas,double Transfer,FVector& Ankle,FQuat& Boot,FVector& KneePole);
    void MidEngineApproxArmPreference(int32 Family,int32 Side,double RollDeg,double& ProtractionDeg,double& Pole);
}

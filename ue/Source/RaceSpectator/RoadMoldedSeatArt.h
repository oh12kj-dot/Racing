#pragma once
#include "SpectatorBodyMesh.h"
namespace RoadArt
{
    SpectatorBody::FMesh MeasuredMoldedSeat(bool bBack,bool bCayman);
    SpectatorBody::FMesh MeasuredDB11Seat(bool bBack);
    SpectatorBody::FMesh MeasuredDB11Footrest();
    SpectatorBody::FMesh MeasuredCivicSeat(bool bBack);
    SpectatorBody::FMesh MeasuredGtrSeat(bool bBack);
    SpectatorBody::FMesh MeasuredMustangHighBack();
    bool AdjustChargerLumbarCandidate(SpectatorBody::FMesh& Candidate);
}

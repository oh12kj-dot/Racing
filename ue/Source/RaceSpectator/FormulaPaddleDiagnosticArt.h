#pragma once
#if !UE_BUILD_SHIPPING
#include "SpectatorBodyMesh.h"
namespace FormulaPaddleDiagnosticArt
{
SpectatorBody::FMesh Part(int32 Side,int32 Kind);
FVector Pivot(int32 Side);
}
#endif

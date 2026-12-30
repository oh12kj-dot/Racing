// Explicit non-Shipping proof harness, not a product driver binding.
#pragma once
#include "CoreMinimal.h"

class UStaticMeshComponent;
class UPoseableMeshComponent;
#if !UE_BUILD_SHIPPING
/** One of six independently measured Crest static control samples.
 * Call only from an explicit isolated QA scene, not the normal driver path.
 * Vehicle-local poses are absolute, not driven by a fabricated input timeline.
 * Caller hides legacy driver only after Bind returns true, and must restore
 * legacy on failure/Remove. Same controls/seat/trim as offline proof required.
 */
struct FCC0DriverReplayDiagnostic
{
    bool Bind(UStaticMeshComponent* VehicleParent,const FString& Sample);
    void Remove();
    UPoseableMeshComponent* Get() const;
    bool WriteNativeSkin(const FString& Path) const;
    double Brake=0.,Gas=0.;
    double MaxBoneReadbackCm=0.,MaxRefErrorCm=0.;
private:
    TWeakObjectPtr<UPoseableMeshComponent> Mesh;
};
#endif

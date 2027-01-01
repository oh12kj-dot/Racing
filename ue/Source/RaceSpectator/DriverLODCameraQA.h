#pragma once
#if !UE_BUILD_SHIPPING
#include "DriverLODMetadata.h"
#include "DriverQaOptions.h"
#include "SimAppOptions.h"
namespace DriverLODCameraQA
{
    inline bool Requested()
    {
        // Existing Check-class script option; only exact explicit report suffix.
        static const bool bRequested=[](){
            const auto& Script=DriverQaOptions::Script();
            if(!Script.IsSet())return false;
            TArray<FString> Steps;Script.GetValue().ParseIntoArray(Steps,TEXT(";"),true);
            for(const auto& Step:Steps)
                if(Step.StartsWith(TEXT("roadmotionreport:"))&&Step.EndsWith(TEXT(",driver-lod-camera-qa")))return true;
            return false;
        }();
        return bRequested;
    }
    inline USkeletalMesh* SafeCopy(USkeletalMesh* Original,int32 Variant)
    {
        if(!Requested()||!Original)return Original;
        static const TCHAR* Names[]={
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverV15LODSafe2.DriverV15LODSafe2"),
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverV17LODSafe2.DriverV17LODSafe2"),
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverMC20PadLODSafe2.DriverMC20PadLODSafe2")};
        if(Variant<0||Variant>=UE_ARRAY_COUNT(Names))return nullptr;
        auto* Mesh=LoadObject<USkeletalMesh>(nullptr,Names[Variant]);
        const auto* D=Mesh?Mesh->GetResourceForRendering():nullptr;
        if(!D||D->LODRenderData.Num()!=2||!DriverLODMetadata::BaseEqual(Original,Mesh))return nullptr;
        auto* Info=Mesh->GetLODInfo(1);if(!Info)return nullptr;
        int32 Tri=0;for(const auto& S:D->LODRenderData[1].RenderSections)Tri+=S.NumTriangles;
        if(Tri!=(Variant==1?9200:9199)||D->LODRenderData[1].RenderSections.Num()!=8)return nullptr;
        // UE FSkeletalMeshObject copies this from GetLODInfo on registration.
        // Only this private diagnostic copy, never save asset or mutate original.
        Info->ScreenSize.Default=.19f;Info->LODHysteresis=.02f;
        UE_LOG(LogTemp,Display,TEXT("DriverLODCameraQA safe_copy=%d lod_count=2 base_equal=1 mid_tri=%d threshold=%.3f"),Variant,Tri,Info->ScreenSize.Default);
        return Mesh;
    }
}
#endif

#pragma once
#if !UE_BUILD_SHIPPING
#include "Rendering/SkeletalMeshRenderData.h"
#include "Animation/Skeleton.h"
namespace DriverLODMetadata
{
    inline bool BaseEqual(const USkeletalMesh* A,const USkeletalMesh* B)
    {
        if(!A||!B)return false;
        const auto& AR=A->GetRefSkeleton();const auto& BR=B->GetRefSkeleton();
        if(AR.GetNum()!=BR.GetNum()||A->GetSkeleton()!=B->GetSkeleton())return false;
        for(int32 I=0;I<AR.GetNum();++I)
            if(AR.GetBoneName(I)!=BR.GetBoneName(I)||AR.GetParentIndex(I)!=BR.GetParentIndex(I)
                ||!AR.GetRefBonePose()[I].Equals(BR.GetRefBonePose()[I],1.e-8))return false;
        const auto* AD=A->GetResourceForRendering();const auto* BD=B->GetResourceForRendering();
        if(!AD||!BD||AD->LODRenderData.IsEmpty()||BD->LODRenderData.IsEmpty())return false;
        const auto& X=AD->LODRenderData[0];const auto& Y=BD->LODRenderData[0];
        if(X.GetNumVertices()!=Y.GetNumVertices()||X.RenderSections.Num()!=Y.RenderSections.Num())return false;
        TArray<uint32> AI,BI;X.MultiSizeIndexContainer.GetIndexBuffer(AI);Y.MultiSizeIndexContainer.GetIndexBuffer(BI);
        if(AI!=BI)return false;
        auto* AS=X.GetSkinWeightVertexBuffer();auto* BS=Y.GetSkinWeightVertexBuffer();
        if(!AS||!BS||AS->GetMaxBoneInfluences()!=BS->GetMaxBoneInfluences())return false;
        const auto& AV=X.StaticVertexBuffers;const auto& BV=Y.StaticVertexBuffers;
        if(AV.StaticMeshVertexBuffer.GetNumTexCoords()!=BV.StaticMeshVertexBuffer.GetNumTexCoords())return false;
        for(uint32 I=0;I<X.GetNumVertices();++I)
        {
            if(AV.PositionVertexBuffer.VertexPosition(I)!=BV.PositionVertexBuffer.VertexPosition(I)
                ||AV.StaticMeshVertexBuffer.VertexTangentX(I)!=BV.StaticMeshVertexBuffer.VertexTangentX(I)
                ||AV.StaticMeshVertexBuffer.VertexTangentZ(I)!=BV.StaticMeshVertexBuffer.VertexTangentZ(I))return false;
            for(uint32 U=0;U<AV.StaticMeshVertexBuffer.GetNumTexCoords();++U)
                if(AV.StaticMeshVertexBuffer.GetVertexUV(I,U)!=BV.StaticMeshVertexBuffer.GetVertexUV(I,U))return false;
            for(uint32 J=0;J<AS->GetMaxBoneInfluences();++J)
                if(AS->GetBoneIndex(I,J)!=BS->GetBoneIndex(I,J)||AS->GetBoneWeight(I,J)!=BS->GetBoneWeight(I,J))return false;
        }
        for(int32 I=0;I<X.RenderSections.Num();++I)
        {
            const auto& P=X.RenderSections[I];const auto& Q=Y.RenderSections[I];
            if(P.MaterialIndex!=Q.MaterialIndex||P.NumTriangles!=Q.NumTriangles||P.BaseIndex!=Q.BaseIndex||P.BoneMap!=Q.BoneMap)return false;
        }
        return true;
    }
    inline void Report()
    {
        const TCHAR* Original[]={
            TEXT("/Game/DriverRedesign20261229/DriverCrestAdult.DriverCrestAdult"),
            TEXT("/Game/DriverRedesign20261229/Anatomical/DriverCrestAdultAnatomical.DriverCrestAdultAnatomical"),
            TEXT("/Game/DriverRedesign20261229/AnatomicalMC20/DriverCrestAdultMC20Pad.DriverCrestAdultMC20Pad")};
        const TCHAR* Proof[]={
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverV15LODProof.DriverV15LODProof"),
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverV17LODProof.DriverV17LODProof"),
            TEXT("/Game/DriverRedesign20261229/LODProof/DriverMC20PadLODProof.DriverMC20PadLODProof")};
        for(int32 K=0;K<3;++K)
        {
            auto* Old=LoadObject<USkeletalMesh>(nullptr,Original[K]);auto* Mesh=LoadObject<USkeletalMesh>(nullptr,Proof[K]);
            const auto* D=Mesh?Mesh->GetResourceForRendering():nullptr;
            if(!D){UE_LOG(LogTemp,Error,TEXT("DriverLODProof id=%d missing"),K);continue;}
            UE_LOG(LogTemp,Display,TEXT("DriverLODProof id=%d lods=%d bones=%d base_equal=%d"),K,D->LODRenderData.Num(),
                Mesh->GetRefSkeleton().GetNum(),BaseEqual(Old,Mesh)?1:0);
            for(int32 L=0;L<D->LODRenderData.Num();++L)
            {
                const auto& R=D->LODRenderData[L];const auto* Info=Mesh->GetLODInfo(L);
                int32 Tri=0;FString Sections;
                for(const auto& S:R.RenderSections)
                {Tri+=S.NumTriangles;Sections+=FString::Printf(TEXT("%d:%d,"),int32(S.MaterialIndex),int32(S.NumTriangles));}
                UE_LOG(LogTemp,Display,TEXT("DriverLODProof id=%d lod=%d triangles=%d vertices=%u screen=%.8f hysteresis=%.8f sections=%s"),K,L,Tri,
                    R.GetNumVertices(),Info?Info->ScreenSize.Default:-1.,Info?Info->LODHysteresis:-1.,*Sections);
            }
        }
    }
}
#endif

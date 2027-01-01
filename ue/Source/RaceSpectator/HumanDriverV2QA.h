#pragma once
#if !UE_BUILD_SHIPPING
#include "CoreMinimal.h"
#include "ProceduralMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "StaticMeshResources.h"
#include "Components/StaticMeshComponent.h"

// Explicit QA geometry: selected current CPU-skinned specimen only. Never in
// Shipping and never per frame. Broadphase bins avoid full cross-product.
namespace HumanRuntimeQA
{
    struct FTri
    {
        FVector V[3]; FBox Box=FBox(ForceInit);
        FTri(const FVector& A,const FVector& B,const FVector& C):V{A,B,C}{Box+=A;Box+=B;Box+=C;}
    };
    inline FIntVector Cell(const FVector& P)
    {
        return FIntVector(FMath::FloorToInt(P.X/5.),FMath::FloorToInt(P.Y/5.),FMath::FloorToInt(P.Z/5.));
    }
    template<typename F> void Cells(const FBox& B,F&& Fn)
    {
        const auto A=Cell(B.Min),C=Cell(B.Max);
        for(int32 X=A.X;X<=C.X;++X)for(int32 Y=A.Y;Y<=C.Y;++Y)for(int32 Z=A.Z;Z<=C.Z;++Z)Fn(FIntVector(X,Y,Z));
    }
    inline bool Intersects(const FTri& A,const FTri& B)
    {
        FVector P,N;
        for(int32 I=0;I<3;++I)
            if(FMath::SegmentTriangleIntersection(A.V[I],A.V[(I+1)%3],B.V[0],B.V[1],B.V[2],P,N)
               || FMath::SegmentTriangleIntersection(B.V[I],B.V[(I+1)%3],A.V[0],A.V[1],A.V[2],P,N))return true;
        return false;
    }
    struct FResult {int32 BodyTriangles=0,OtherTriangles=0,Pairs=0,Crossings=0;};
    inline FResult Compare(const TArray<FTri>& Body,const TArray<FTri>& Other,TArray<FIntPoint>* Hits=nullptr)
    {
        FResult R;R.BodyTriangles=Body.Num();R.OtherTriangles=Other.Num();
        if(Body.IsEmpty() || Other.IsEmpty())return R;
        TMap<FIntVector,TArray<int32>> Bins;
        FBox Occupant(ForceInit);for(const auto& T:Body)Occupant+=T.Box;
        for(int32 I=0;I<Other.Num();++I)
            if(Other[I].Box.Intersect(Occupant))Cells(Other[I].Box,[&](FIntVector K){Bins.FindOrAdd(K).Add(I);});
        TArray<int32> Seen;Seen.Init(INDEX_NONE,Other.Num());
        for(int32 I=0;I<Body.Num();++I)
        {
            const auto& T=Body[I];
            Cells(T.Box,[&](FIntVector K){if(const auto* List=Bins.Find(K))for(int32 J:*List)
            {
                if(Seen[J]==I)continue;Seen[J]=I;
                const auto& U=Other[J];if(!T.Box.Intersect(U.Box))continue;
                ++R.Pairs;if(Intersects(T,U)){++R.Crossings;if(Hits)Hits->Emplace(I,J);}
            }});
        }
        return R;
    }
    // Exact selected-pose distance: bounding boxes only prune pairs, not verdict.
    // The closest points of disjoint triangles lie at vertex-face or edge-edge.
    inline double BoxGapSquared(const FBox& A,const FBox& B)
    {
        const FVector D(FMath::Max(0.,FMath::Max(A.Min.X-B.Max.X,B.Min.X-A.Max.X)),
            FMath::Max(0.,FMath::Max(A.Min.Y-B.Max.Y,B.Min.Y-A.Max.Y)),
            FMath::Max(0.,FMath::Max(A.Min.Z-B.Max.Z,B.Min.Z-A.Max.Z)));
        return D.SizeSquared();
    }
    inline double NearestGap(const TArray<FTri>& Body,const TArray<FTri>& Other,int32 First,int32 End)
    {
        if(Body.IsEmpty() || First<0 || End<=First || End>Other.Num())return -1.;
        double Best=1.e10;
        for(const auto& A:Body)for(int32 K=First;K<End;++K)
        {
            const auto& B=Other[K];
            if(BoxGapSquared(A.Box,B.Box)>=Best)continue;
            if(Intersects(A,B))return 0.;
            for(int32 I=0;I<3;++I)
            {
                Best=FMath::Min(Best,FVector::DistSquared(A.V[I],FMath::ClosestPointOnTriangleToPoint(A.V[I],B.V[0],B.V[1],B.V[2])));
                Best=FMath::Min(Best,FVector::DistSquared(B.V[I],FMath::ClosestPointOnTriangleToPoint(B.V[I],A.V[0],A.V[1],A.V[2])));
                for(int32 J=0;J<3;++J)
                {
                    FVector P,Q;FMath::SegmentDistToSegmentSafe(A.V[I],A.V[(I+1)%3],B.V[J],B.V[(J+1)%3],P,Q);
                    Best=FMath::Min(Best,FVector::DistSquared(P,Q));
                }
            }
        }
        return FMath::Sqrt(Best);
    }
    inline TArray<FTri> ReadProc(UProceduralMeshComponent* C,const FTransform& Frame)
    {
        TArray<FTri> Out;if(!C)return Out;
        const auto* S=C->GetProcMeshSection(0);if(!S)return Out;
        const auto& V=S->ProcVertexBuffer;const auto& I=S->ProcIndexBuffer;const FTransform T=C->GetComponentTransform();
        const auto At=[&](uint32 J){return Frame.InverseTransformPosition(T.TransformPosition(V[J].Position));};
        Out.Reserve(I.Num()/3);
        for(int32 K=0;K+2<I.Num();K+=3)
            if(I[K]<uint32(V.Num()) && I[K+1]<uint32(V.Num()) && I[K+2]<uint32(V.Num()))Out.Emplace(At(I[K]),At(I[K+1]),At(I[K+2]));
        return Out;
    }
    inline TArray<FTri> ReadStatic(UStaticMeshComponent* C,const FTransform& Frame)
    {
        TArray<FTri> Out;if(!C || !C->GetStaticMesh() || !C->GetStaticMesh()->bAllowCPUAccess)return Out;
        const auto* D=C->GetStaticMesh()->GetRenderData();if(!D || D->LODResources.IsEmpty())return Out;
        const auto& L=D->LODResources[0];const auto& V=L.VertexBuffers.PositionVertexBuffer;
        const auto I=L.IndexBuffer.GetArrayView();const FTransform T=C->GetComponentTransform();
        const auto At=[&](uint32 J){return Frame.InverseTransformPosition(T.TransformPosition(FVector(V.VertexPosition(J))));};
        Out.Reserve(I.Num()/3);
        if(!V.GetNumVertices() || I.Num()==0)return Out;
        for(int32 K=0;K+2<I.Num();K+=3)
            if(I[K]<V.GetNumVertices() && I[K+1]<V.GetNumVertices() && I[K+2]<V.GetNumVertices())Out.Emplace(At(I[K]),At(I[K+1]),At(I[K+2]));
        return Out;
    }
}
#endif

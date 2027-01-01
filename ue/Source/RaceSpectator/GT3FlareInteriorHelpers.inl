#include "GT3FlareStoredPoint.inl"
#include "GT3FlareInteriorGeometry.inl"
#include "GT3FlareMotionData.inl"
#include "GT3FlareSourceFingerprint.inl"

// Exact source bits emitted by FGT3FitExport::Point. This is a strict source
// identity gate, not an approximate match to a visually similar vehicle.
void FlareFingerprintPoint(uint64& Hash,const FVector& Point)
{
    for(double V:{Point.X,Point.Y,Point.Z})
    {
        const float F=float(V);uint32 Bits=0;FMemory::Memcpy(&Bits,&F,sizeof(Bits));
        for(int32 B=0;B<4;++B){Hash^=uint64((Bits>>(8*B))&255u);Hash*=1099511628211ull;}
    }
}
bool FlareStaticSourceGuard(const TArray<TWeakObjectPtr<AActor>>& Actors,UStaticMeshComponent* Seat,const FVector& OldAdult)
{
    const FTransform Frame=Seat->GetComponentTransform();
    const FBox Near(OldAdult-FVector(75.,59.,40.),OldAdult+FVector(160.,59.,120.));
    static_assert(UE_ARRAY_COUNT(FlareStaticFingerprints)==UE_ARRAY_COUNT(FlareStaticSourceOffsets));
    for(int32 S0=0;S0<UE_ARRAY_COUNT(FlareStaticFingerprints);++S0)
    {
        const auto& Expected=FlareStaticFingerprints[S0];
        const FFlareQuantizedPoint* ExpectedPoints=FlareStaticSourceQ+FlareStaticSourceOffsets[S0];
        UStaticMeshComponent* Found=nullptr;
        for(const auto& Weak:Actors)
        {
            auto* Actor=Cast<AStaticMeshActor>(Weak.Get());
            auto* Part=Actor?Actor->GetStaticMeshComponent():nullptr;
            const UStaticMesh* Mesh=Part?Part->GetStaticMesh().Get():nullptr;
            if(Mesh&&Mesh->GetName()==Expected.Name){if(Found)return false;Found=Part;}
        }
        if(!Found)return false;
        const FMeshDescription* Desc=Found->GetStaticMesh()->GetMeshDescription(0);
        if(!Desc)return false;
        const FStaticMeshConstAttributes Attr(*Desc);const auto Positions=Attr.GetVertexPositions();
        const FTransform T=Found->GetComponentTransform();
        int32 Count=0;uint64 Hash=14695981039346656037ull;bool bWithin=true;
        for(const FTriangleID Id:Desc->Triangles().GetElementIDs())
        {
            const auto Indices=Desc->GetTriangleVertices(Id);if(Indices.Num()!=3)continue;
            FVector Points[3];FBox Box(ForceInit);
            for(int32 I=0;I<3;++I){Points[I]=Frame.InverseTransformPosition(T.TransformPosition(FVector(Positions[Indices[I]])));Box+=Points[I];}
            if(Box.Intersect(Near))
            {
                for(int32 K=0;K<3;++K)
                {
                    FlareFingerprintPoint(Hash,Points[K]);
                    // Compare the complete ordered source, not sparse
                    // samples. A 1e-5cm stored quantization leaves .000495cm
                    // Euclidean numeric room inside the physical .0005cm gate.
                    if(Count>=Expected.FaceCount||FVector::DistSquared(Points[K],ExpectedPoints[3*Count+K].Decode())>FMath::Square(.00049))bWithin=false;
                }
                ++Count;
            }
        }
        if(Count!=Expected.FaceCount||(!bWithin&&Hash!=Expected.Hash))
        {
            UE_LOG(LogTemp,Warning,TEXT("GT3Flare native source guard %s count=%d/%d hash=%016llx/%016llx"),
                Expected.Name,Count,Expected.FaceCount,static_cast<unsigned long long>(Hash),static_cast<unsigned long long>(Expected.Hash));
            return false;
        }
        if(Hash!=Expected.Hash)UE_LOG(LogTemp,Display,TEXT("GT3Flare native %s full ordered tolerance PASS"),Expected.Name);
    }
    return true;
}
bool FlareShapeFingerprint(const FShape& Shape,const FVector& Offset,int32 Faces,uint64 Expected,
                           const TArray<FIntPoint>* Skip=nullptr)
{
    if(Shape.P.Num()!=Shape.N.Num()||Shape.P.Num()!=Shape.C.Num()||Shape.P.Num()!=Shape.UV.Num()||Shape.I.Num()%3)return false;
    uint64 Hash=14695981039346656037ull;int32 Count=0;bool bWithin=true;
    const auto* ExpectedPoints=Skip?FlareRimSourceQ:FlareCabinSourceQ;
    for(int32 I=0;I<Shape.I.Num();I+=3)
    {
        bool bSkip=false;
        if(Skip)for(const auto& R:*Skip)if(I>=R.X&&I<R.Y){bSkip=true;break;}
        if(bSkip)continue;
        for(int32 K=0;K<3;++K)
        {
            const int32 P=Shape.I[I+K];if(!Shape.P.IsValidIndex(P))return false;
            const FVector V=Shape.P[P]+Offset;FlareFingerprintPoint(Hash,V);
            if(Count>=Faces||FVector::DistSquared(V,ExpectedPoints[3*Count+K].Decode())>FMath::Square(.00049))bWithin=false;
        }
        ++Count;
    }
    if(Count!=Faces||(!bWithin&&Hash!=Expected))
        UE_LOG(LogTemp,Warning,TEXT("GT3Flare procedural source guard count=%d/%d hash=%016llx/%016llx"),
            Count,Faces,static_cast<unsigned long long>(Hash),static_cast<unsigned long long>(Expected));
    const bool Valid=Count==Faces&&(bWithin||Hash==Expected);
    if(Valid&&Hash!=Expected)UE_LOG(LogTemp,Display,TEXT("GT3Flare procedural full ordered tolerance PASS faces=%d"),Faces);
    return Valid;
}

template<int32 N> bool FlareAppendMapped(FShape& D,const FShape& S,FFlareSourceRange Range,
                                         const FFlareStoredPoint (&New)[N],bool bRigid=false)
{
    if(Range.Begin<0||Range.End>FlareExpectedCabinFaces||Range.End<=Range.Begin||N!=3*(Range.End-Range.Begin))return false;
    TMap<int32,int32> Map;TArray<FVector> Sum;
    const int32 Start=D.P.Num();
    for(int32 I=Range.Begin;I<Range.End;++I)
    {
        int32 A[3]{};
        for(int32 K=0;K<3;++K)
        {
            const int32 Old=S.I[I*3+K];const FVector Position=New[(I-Range.Begin)*3+K].Decode();
            if(const auto* Existing=Map.Find(Old))
            {
                A[K]=*Existing;if(!D.P[A[K]].Equals(Position,.0005))return false;
            }
            else
            {
                A[K]=D.P.Num();Map.Add(Old,A[K]);D.P.Add(Position);D.N.Add(S.N[Old]);D.C.Add(S.C[Old]);D.UV.Add(S.UV[Old]);
                Sum.Add(FVector::ZeroVector);
            }
        }
        // Preserve exact exported winding. The source builder Face() orients
        // its normal opposite the PMC index winding. Recompute only the
        // changed smooth normal, retaining original authored material/UV.
        const FVector Face=(D.P[A[1]]-D.P[A[0]]).Cross(D.P[A[2]]-D.P[A[0]]);
        if(Face.IsNearlyZero(1.e-8))return false;
        for(int32 K=0;K<3;++K)Sum[A[K]-Start]-=Face;
        D.I.Append({A[0],A[1],A[2]});
    }
    if(!bRigid)for(int32 I=0;I<Sum.Num();++I)
    {
        const FVector N0=Sum[I].GetSafeNormal();if(N0.IsNearlyZero())return false;D.N[Start+I]=N0;
    }
    return true;
}
template<int32 NV,int32 NN,int32 NI> void FlareAppendSolid(FShape& S,
    const FFlareStoredPoint (&Vertices)[NV],const FFlareStoredPoint (&Normals)[NN],
    const int32 (&Indices)[NI],FColor Color,const FVector& Offset=FVector::ZeroVector)
{
    static_assert(NV==NN&&NI%3==0);
    const int32 Start=S.P.Num();
    for(int32 I=0;I<NV;++I)S.Point(Vertices[I].Decode()+Offset,Normals[I].Decode(),Color);
    for(int32 I=0;I<NI;I+=3)S.Face(Start+Indices[I],Start+Indices[I+1],Start+Indices[I+2]);
}
#define FLARE_SOLID(Part,Color) FlareAppendSolid(D,Flare##Part##Vertices,Flare##Part##Normals,Flare##Part##Indices,Color)

bool FlareCabinCandidate(const FShape& Source,FShape& D)
{
    if(!FlareShapeFingerprint(Source,FVector::ZeroVector,FlareExpectedCabinFaces,FlareCabinFingerprint))return false;
    TArray<uint8> Cut;Cut.Init(0,FlareExpectedCabinFaces);
    for(const auto& R:FlareCutRanges)
    {
        if(R.Begin<0||R.End>FlareExpectedCabinFaces||R.Begin>=R.End)return false;
        for(int32 I=R.Begin;I<R.End;++I){if(Cut[I])return false;Cut[I]=1;}
    }
    // Drop unused legacy vertices as well as faces so obsolete dash/seat
    // vertices cannot enlarge the diagnostic procedural component bounds.
    D=FShape{};D.I.Reserve(Source.I.Num());
    TMap<int32,int32> Retained;
    for(int32 I=0;I<Cut.Num();++I)if(!Cut[I])for(int32 K=0;K<3;++K)
    {
        const int32 Old=Source.I[I*3+K];
        const int32* Existing=Retained.Find(Old);
        if(Existing){D.I.Add(*Existing);continue;}
        const int32 Id=D.P.Num();Retained.Add(Old,Id);D.P.Add(Source.P[Old]);D.N.Add(Source.N[Old]);
        D.C.Add(Source.C[Old]);D.UV.Add(Source.UV[Old]);D.I.Add(Id);
    }
    if(D.I.Num()/3!=4958)return false;
    if(!FlareAppendMapped(D,Source,FlareDashboardRange,FlareDashboardNew)
        ||!FlareAppendMapped(D,Source,FlareToeReturnRange,FlareToeReturnNew)
        ||!FlareAppendMapped(D,Source,FlareShoeEdgeRange,FlareShoeEdgeNew)
        ||!FlareAppendMapped(D,Source,FlareDisplayRange,FlareDisplayNew,true)
        ||!FlareAppendMapped(D,Source,FlareSwitchConsoleRange,FlareSwitchConsoleNew)
        ||!FlareAppendMapped(D,Source,FlareLouvresVentsRange,FlareLouvresVentsNew))return false;
    FLARE_SOLID(ColumnShaft,Metal);
    FLARE_SOLID(ColumnHousing,Coating);
    FLARE_SOLID(ColumnSleeve,Metal);
    FLARE_SOLID(SeatCushion,Cloth);
    FLARE_SOLID(SeatBack,Cloth);
    FLARE_SOLID(SeatHead,SeatShell);
    FLARE_SOLID(SeatRails,Steel);
    FLARE_SOLID(Floor,Carbon);
    FLARE_SOLID(PedalMount0,Metal);
    FLARE_SOLID(PedalMount1,Metal);
    return true;
}
#undef FLARE_SOLID
FShape FlareMovingPedal(int32 Side)
{
    FShape P;
    if(Side==0)FlareAppendSolid(P,FlarePedal0Vertices,FlarePedal0Normals,FlarePedal0Indices,Metal,-FlarePedal0PivotData[0].Decode());
    else FlareAppendSolid(P,FlarePedal1Vertices,FlarePedal1Normals,FlarePedal1Indices,Metal,-FlarePedal1PivotData[0].Decode());
    return P;
}

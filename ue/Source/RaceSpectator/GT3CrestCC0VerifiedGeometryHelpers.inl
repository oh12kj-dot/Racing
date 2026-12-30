#include "GT3CrestCC0VerifiedGeometryCandidate.inl"
// Full ordered source geometry identity, independent of Nanite fallback or
// optional CPU-access bounds. Native allfit and actual failed render full
// MeshDescription rows matched in all 4848/10080 triangles. Quantize to
// .001 cm (10 micrometre), not an AABB substitute.
bool CrestCC0StaticFingerprint(UStaticMeshComponent* Part,const FTransform& Frame,int32 Faces,uint64 Expected)
{
    if(!Part||!Part->GetStaticMesh())return false;
    const auto* Desc=Part->GetStaticMesh()->GetMeshDescription(0);
    if(!Desc||Desc->Triangles().Num()!=Faces)return false;
    const FStaticMeshConstAttributes Attr(*Desc);const auto Points=Attr.GetVertexPositions();
    const FTransform T=Part->GetComponentTransform();uint64 Hash=14695981039346656037ull;
    for(const FTriangleID Id:Desc->Triangles().GetElementIDs())
    {
        const auto V=Desc->GetTriangleVertices(Id);if(V.Num()!=3)return false;
        for(const auto K:V)
        {
            const FVector P=Frame.InverseTransformPosition(T.TransformPosition(FVector(Points[K])));
            for(double X:{P.X,P.Y,P.Z})
            {
                if(!FMath::IsFinite(X)||FMath::Abs(X)>10000.)return false;
                const uint32 Bits=uint32(int32(FMath::FloorToDouble(1000.*X+.5)));
                for(int32 B=0;B<4;++B){Hash^=uint64((Bits>>(8*B))&255u);Hash*=1099511628211ull;}
            }
        }
    }
    UE_LOG(LogTemp,Display,TEXT("CC0Crest static source %s faces=%d hash=%016llx expected=%016llx pass=%d"),
        *Part->GetStaticMesh()->GetName(),Faces,static_cast<unsigned long long>(Hash),static_cast<unsigned long long>(Expected),Hash==Expected?1:0);
    return Hash==Expected;
}

bool CrestCC0ShapeFingerprint(const FShape& S,const FVector& Offset,int32 Faces,uint64 Expected)
{
    if(S.I.Num()!=Faces*3||S.P.Num()!=S.N.Num()||S.P.Num()!=S.C.Num()||S.P.Num()!=S.UV.Num())return false;
    uint64 Hash=14695981039346656037ull;
    for(int32 I:S.I){if(!S.P.IsValidIndex(I))return false;FlareFingerprintPoint(Hash,S.P[I]+Offset);}
    if(Hash!=Expected)UE_LOG(LogTemp,Error,TEXT("CC0Crest source hash mismatch %016llx != %016llx"),
        static_cast<unsigned long long>(Hash),static_cast<unsigned long long>(Expected));
    return Hash==Expected;
}
template<int32 N> bool CrestCC0Mapped(FShape& D,const FShape& S,FCrestCC0Range R,const FCrestCC0StoredPoint (&V)[N])
{
    if(N!=3*(R.End-R.Begin)||R.Begin<0||R.End>S.I.Num()/3)return false;
    // Source corner UV and material preserved. Different transformed corners of
    // one original vertex are not merged blindly. Smooth exactly shared corners.
    TMap<int32,TArray<int32>> Map;const int32 Start=D.P.Num();TArray<FVector> Sum;
    for(int32 I=R.Begin;I<R.End;++I)
    {
        int32 A[3];
        for(int32 K=0;K<3;++K)
        {
            const int32 Old=S.I[3*I+K];const FVector P=V[3*(I-R.Begin)+K].Decode();
            auto& Choices=Map.FindOrAdd(Old);A[K]=INDEX_NONE;
            for(int32 J:Choices)if(D.P[J].Equals(P,1.e-7)){A[K]=J;break;}
            if(A[K]==INDEX_NONE)
            {
                A[K]=D.P.Num();Choices.Add(A[K]);D.P.Add(P);D.N.Add(S.N[Old]);D.C.Add(S.C[Old]);D.UV.Add(S.UV[Old]);Sum.Add(FVector::ZeroVector);
            }
        }
        const FVector F=(D.P[A[1]]-D.P[A[0]]).Cross(D.P[A[2]]-D.P[A[0]]);
        if(!F.IsNearlyZero(1.e-10))for(int32 K=0;K<3;++K)Sum[A[K]-Start]-=F;
        // Preserve even purely degenerate exact mapped source corners; no
        // hidden geometry is omitted from the source identity or candidate.
        D.I.Append({A[0],A[1],A[2]});
    }
    for(int32 I=0;I<Sum.Num();++I)if(!Sum[I].IsNearlyZero())D.N[Start+I]=Sum[I].GetSafeNormal();
    return true;
}
template<int32 NV,int32 NN,int32 NI> void CrestCC0Solid(FShape& S,const FCrestCC0StoredPoint (&V)[NV],
    const FCrestCC0StoredPoint (&N)[NN],const int32 (&I)[NI],FColor Color,const FVector& Offset=FVector::ZeroVector)
{
    static_assert(NV==NN&&NI%3==0);
    const int32 Start=S.P.Num();
    for(int32 J=0;J<NV;++J)S.Point(V[J].Decode()+Offset,N[J].Decode(),Color);
    for(int32 J=0;J<NI;J+=3)S.Face(Start+I[J],Start+I[J+1],Start+I[J+2]);
}
bool CrestCC0Cabin(const FShape& S,FShape& D)
{
    if(!CrestCC0ShapeFingerprint(S,FVector::ZeroVector,CrestCC0ExpectedCabinFaces,CrestCC0CabinFingerprint))return false;
    TArray<uint8> Cut;Cut.Init(0,CrestCC0ExpectedCabinFaces);
    for(const auto& R:CrestCC0CutRanges)
    {
        if(R.Begin<0||R.End>Cut.Num()||R.Begin>=R.End)return false;
        for(int32 I=R.Begin;I<R.End;++I){if(Cut[I])return false;Cut[I]=1;}
    }
    TMap<int32,int32> Retained;
    for(int32 I=0;I<Cut.Num();++I)if(!Cut[I])for(int32 K=0;K<3;++K)
    {
        const int32 Old=S.I[3*I+K];
        if(const auto* J=Retained.Find(Old)){D.I.Add(*J);continue;}
        const int32 J=D.P.Num();Retained.Add(Old,J);D.P.Add(S.P[Old]);D.N.Add(S.N[Old]);D.C.Add(S.C[Old]);D.UV.Add(S.UV[Old]);D.I.Add(J);
    }
    if(D.I.Num()/3!=10266)return false;
    if(!CrestCC0Mapped(D,S,CrestCC0DriverPanRange,CrestCC0DriverPanMapped)||
       !CrestCC0Mapped(D,S,CrestCC0DriverToeRange,CrestCC0DriverToeMapped)||
       !CrestCC0Mapped(D,S,CrestCC0ConsoleRange,CrestCC0ConsoleMapped)||
       !CrestCC0Mapped(D,S,CrestCC0DriverDoorRange,CrestCC0DriverDoorMapped))return false;
#define CREST_CC0_SOLID(Part,Color) CrestCC0Solid(D,CrestCC0##Part##Vertices,CrestCC0##Part##Normals,CrestCC0##Part##Indices,Color)
    CREST_CC0_SOLID(FloorExtension,Carbon);CREST_CC0_SOLID(ColumnShaft,Metal);
    CREST_CC0_SOLID(ColumnCoupling,Metal);CREST_CC0_SOLID(ColumnHousing,Coating);
    CREST_CC0_SOLID(ColumnSleeve,Metal);CREST_CC0_SOLID(ColumnBearing,Metal);
    CREST_CC0_SOLID(ConsoleGround,Carbon);CREST_CC0_SOLID(DoorLowerBridge,Coating);
    CREST_CC0_SOLID(SeatCushion,Cloth);CREST_CC0_SOLID(SeatBack,Cloth);CREST_CC0_SOLID(SeatHead,SeatShell);
    CREST_CC0_SOLID(SeatRails,Steel);CREST_CC0_SOLID(SeatMounts,Metal);
    CREST_CC0_SOLID(PedalMount0,Metal);CREST_CC0_SOLID(PedalMount1,Metal);
#undef CREST_CC0_SOLID
    return true;
}
FShape CrestCC0Pedal(int32 Side)
{
    FShape P;
    if(Side==0)CrestCC0Solid(P,CrestCC0Pedal0Vertices,CrestCC0Pedal0Normals,CrestCC0Pedal0Indices,Metal,-CrestCC0Pedal0Pivot[0].Decode());
    else CrestCC0Solid(P,CrestCC0Pedal1Vertices,CrestCC0Pedal1Normals,CrestCC0Pedal1Indices,Metal,-CrestCC0Pedal1Pivot[0].Decode());
    return P;
}

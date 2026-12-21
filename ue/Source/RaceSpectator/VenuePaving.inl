// Material boundaries follow the original A-B-C / C-B-D collision
// triangles, including banked corners. No decal plane, displacement or new
// collision. Positions, smooth normals and signed rubber coordinates use
// the exact same weights on the two sides of every cut.
struct FSurveySlice
{
    struct FPoint
    {
        FVector P, N;
        FVector2D UV = FVector2D::ZeroVector;
    };
    FPoint A,B,C,D;
    static FPoint Blend(const FPoint& X,const FPoint& Y,double V)
    {
        if (V==0.) return X;
        if (V==1.) return Y;
        return {FMath::Lerp(X.P,Y.P,V),FMath::Lerp(X.N,Y.N,V).GetSafeNormal(),FMath::Lerp(X.UV,Y.UV,V)};
    }
    void Emit(FStrip& Out,double V0,double V1,TArray<FVector2D>* Coordinates=nullptr) const
    {
        // Vertex order: near U=0; existing diagonal U=1-V; far U=1.
        const FPoint P[]={Blend(A,B,V0),Blend(A,B,V1),Blend(C,B,V0),
                          Blend(C,B,V1),Blend(C,D,V0),Blend(C,D,V1)};
        const int32 Base=Out.Verts.Num();
        for(const FPoint& T:P)
        {
            Out.Verts.Add(T.P); Out.Normals.Add(T.N);
            if (Coordinates) Coordinates->Add(T.UV);
        }
        const auto Face=[&](int32 I,int32 J,int32 K)
        {
            Out.Tris.Append({Base+I,Base+J,Base+K,Base+I,Base+K,Base+J});
        };
        Face(0,1,2);
        if(V1<1.) Face(1,3,2);
        if(V0>0.) Face(2,3,4);
        Face(3,5,4);
    }
};

struct FPavingLot { double Start, End, From, To; bool Fresh; };
// Deliberately local repairs, not a stripe cycling down the straight.
// Whole-width relays and one-sided cut-ins use a different binder age.
static constexpr FPavingLot PavingLots[]={
    {121.,162.,.62,1.,true}, {410.,476.,0.,1.,false},
    {731.,755.,.13,.46,true}, {936.,997.,.55,1.,false},
    {1075.,1110.,0.,.30,true}, {1204.,1284.,0.,1.,true},
    {1460.,1482.,.39,.78,false}, {1771.,1829.,0.,.41,true},
    {1975.,2012.,.68,1.,false}, {2308.,2403.,0.,1.,false},
    {2710.,2740.,.23,.68,true}, {3030.,3113.,.47,1.,false},
    {3248.,3316.,0.,.57,true}, {3429.,3456.,.63,1.,true},
    {3600.,3670.,0.,1.,false}, {3816.,3850.,.56,1.,true},
    {3995.,4021.,0.,.38,false}, {4110.,4126.,.54,1.,true}
};
static const FPavingLot* PavingLotAt(double S)
{
    for(const auto& Lot:PavingLots)
    {
        if(S<Lot.Start) return nullptr;
        if(S<Lot.End) return &Lot;
    }
    return nullptr;
}
static bool SplitServiceOrStone(const FVenueSurfaceQuad& Q,FStrip& Original,FStrip& Apron,FStrip& Bed)
{
    if(Q.Material!=4 && Q.Material!=2) return false;
    const double W=FVector3d::Dist(Q.P[0],Q.P[1]);
    const double W1=FVector3d::Dist(Q.P[2],Q.P[3]);
    const bool bPit=Q.Material==4;
    // Only the full-width fixed apron (t=11.5..28) gets jointed concrete.
    // The fan-in, circulation lane and pit entry retain their original surface.
    if(bPit ? FMath::Abs(W-16.5)>.01 || FMath::Abs(W1-16.5)>.01 : W<2.0 || W1<2.0) return false;
    auto Vertex=[&](int32 I){ return FSurveySlice::FPoint{UePos(Q.P[I]),UeVec(Q.N[I])}; };
    const FSurveySlice Slice{Vertex(0),Vertex(1),Vertex(2),Vertex(3)};
    if(bPit)
    {
        constexpr double Cut=7./16.5;
        Slice.Emit(Original,0.,Cut);
        Slice.Emit(Apron,Cut,1.);
    }
    else
    {
        // Wheel-worn inner stone shoulder (not a second road).
        const double Cut=.52/W;
        Slice.Emit(Bed,0.,Cut);
        Slice.Emit(Original,Cut,1.);
    }
    return true;
}

// Optional Shipping diagnostics for verifying a packaged build, not a new
// draw path. All FStrip sections here use both windings. Recompute actual
// area rather than inferring it from widths on a banked, turning course.
static void AuditPaving(const TArray<FVector>& L,const TArray<FVector>& R,const FStrip& Road,
    const FStrip& Fresh,const FStrip& Light,const FStrip& Concrete,const FStrip& Stone,
    const TArray<FVector2D>& RoadUV,const TArray<FVector2D>& FreshUV,const TArray<FVector2D>& LightUV)
{
    FString File;
    if(!FParse::Value(FCommandLine::Get(),TEXT("SimAppPavingReport="),File) || File.IsEmpty()) return;
    int32 Bad=0,Zero=0;
    const auto Area=[](const FVector& A,const FVector& B,const FVector& C)
    {
        return FVector::CrossProduct(B-A,C-A).Size()*.00005;
    };
    double Original=0.;
    for(int32 I=0;I<L.Num();++I)
    {
        const int32 J=(I+1)%L.Num();
        Original+=Area(L[I],R[I],L[J])+Area(L[J],R[I],R[J]);
    }
    const auto Measure=[&](const FStrip& M,const TArray<FVector2D>* UV=nullptr)
    {
        if(M.Verts.Num()!=M.Normals.Num() || M.Tris.Num()%3!=0) ++Bad;
        if(UV && !UV->IsEmpty() && UV->Num()!=M.Verts.Num()) ++Bad;
        if(UV) for(const auto& P:*UV) Bad+=P.ContainsNaN()?1:0;
        for(const auto& N:M.Normals) Bad+=(N.ContainsNaN() || N.IsNearlyZero())?1:0;
        double A=0.;
        for(int32 I=2;I<M.Tris.Num();I+=3)
        {
            const int32 A0=M.Tris[I-2], A1=M.Tris[I-1], A2=M.Tris[I];
            if(!M.Verts.IsValidIndex(A0) || !M.Verts.IsValidIndex(A1) || !M.Verts.IsValidIndex(A2))
            { ++Bad; continue; }
            const double Part=Area(M.Verts[A0],M.Verts[A1],M.Verts[A2]);
            if(!FMath::IsFinite(Part)) ++Bad;
            if(Part<1.e-10) ++Zero;
            A+=Part;
        }
        return A*.5;
    };
    const double Base=Measure(Road,&RoadUV), A=Measure(Fresh,&FreshUV), B=Measure(Light,&LightUV);
    const double Pit=Measure(Concrete), Edge=Measure(Stone);
    const FString Report=FString::Printf(TEXT("original_m2=%.8f\nrender_m2=%.8f\nfresh_m2=%.5f\nold_m2=%.5f\nconcrete_m2=%.5f\nstone_edge_m2=%.5f\ninvalid=%d\nzero=%d\n"),
        Original,Base+A+B,A,B,Pit,Edge,Bad,Zero);
    FFileHelper::SaveStringToFile(Report,*File);
}

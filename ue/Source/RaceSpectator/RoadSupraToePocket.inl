// Supra visual v2 driver-side toe-pocket; source-ready helper, not installed.
// Clip only the rear cap of the original RoadCoach firewall loft. The original
// terminal X73 wall, outer skin and untouched faces remain identical. Coordinates
// intentionally match the actual RFIT proof; existing FinishCabin/Tuck remains.
inline void SupraToePocket(FMesh& M,FColor Paint)
{
    constexpr double RearX=55.,FrontX=73.,Y0=-59.5,Y1=-17.,Z0=20.15,Z1=49.5,FrontY0=-57.;
    FMesh Original;
    Original.Loft({{RearX,71.,15.,64.},{FrontX,60.,15.,67.}},Paint,.25,20);
    const int32 Base=M.P.Num();
    M.P.Append(Original.P);M.N.Append(Original.N);M.C.Append(Original.C);M.UV.Append(Original.UV);
    const auto Clip=[](const TArray<FVector>& P,int32 Axis,double Value,bool Positive)
    {
        TArray<FVector> Out;if(P.IsEmpty())return Out;
        const auto Distance=[&](const FVector& V){return (V[Axis]-Value)*(Positive?1.:-1.);};
        FVector A=P.Last();double DA=Distance(A);
        for(const FVector& B:P){const double DB=Distance(B);if((DA>=-1.e-9)!=(DB>=-1.e-9))Out.Add(FMath::Lerp(A,B,DA/(DA-DB)));if(DB>=-1.e-9)Out.Add(B);A=B;DA=DB;}
        return Out;
    };
    const auto Surface=[&](const TArray<FVector>& Poly,const FVector& Normal)
    {
        if(Poly.Num()<3)return;const int32 B=M.P.Num();for(const FVector& P:Poly)M.Vertex(P,Normal,Paint);
        for(int32 K=1;K+1<Poly.Num();++K)M.Tri(B,B+K,B+K+1);
    };
    for(int32 K=0;K+2<Original.I.Num();K+=3)
    {
        const int32 A=Original.I[K],B=Original.I[K+1],D=Original.I[K+2];
        const FVector& P0=Original.P[A];const FVector& P1=Original.P[B];const FVector& P2=Original.P[D];
        if(!(P0.X==RearX&&P1.X==RearX&&P2.X==RearX))
        {M.I.Append({Base+A,Base+B,Base+D});continue;}
        const TArray<FVector> P{P0,P1,P2};const FVector Normal=Original.N[A];
        Surface(Clip(P,1,Y0,false),Normal);Surface(Clip(P,1,Y1,true),Normal);
        const auto Mid=Clip(Clip(P,1,Y0,true),1,Y1,false);
        Surface(Clip(Mid,2,Z0,false),Normal);Surface(Clip(Mid,2,Z1,true),Normal);
    }
    const FVector R[]={FVector(RearX,Y0,Z0),FVector(RearX,Y1,Z0),FVector(RearX,Y1,Z1),FVector(RearX,Y0,Z1)};
    const FVector F[]={FVector(FrontX,FrontY0,Z0),FVector(FrontX,Y1,Z0),FVector(FrontX,Y1,Z1),FVector(FrontX,FrontY0,Z1)};
    const FVector Normal[]={FVector(0.,0.,1.),FVector(0.,-1.,0.),FVector(0.,0.,-1.),FVector(-(FrontY0-Y0)/(FrontX-RearX),1.,0.).GetSafeNormal()};
    for(int32 K=0;K<4;++K){const int32 J=(K+1)%4;Surface({R[K],R[J],F[K]},Normal[K]);Surface({R[J],F[J],F[K]},Normal[K]);}
}

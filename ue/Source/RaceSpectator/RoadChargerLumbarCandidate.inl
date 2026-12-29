// Charger exact RFIT-local lumbar relief; call on *transformed v2 driver back*
// only (J==1 && Id==RoadFamily::Charger), never Original or passenger.
// Current source geometry provenance and neutral/hold/turn proof are recorded
// in target/driver-redesign-20261229/road-charger-lumbar-local-proof.json.
inline bool AdjustChargerLumbarCandidate(SpectatorBody::FMesh& Candidate)
{
    if(Candidate.I.Num()!=1642*3 || Candidate.P.Num()!=Candidate.N.Num())return false;
    FBox Bounds(ForceInit);for(const FVector& P:Candidate.P)Bounds+=P;
    if(!Bounds.Min.Equals(FVector(-80.25480652,-59.59999847,39.90693283),.015)||
       !Bounds.Max.Equals(FVector(-36.18083572,-14.39999962,102.66147614),.015))return false;
    constexpr double Depth=.5877,Fade=3.;
    constexpr double YMin=-43.34000778,YMax=-30.67554665,ZMin=70.69802856,ZMax=82.11354828;
    TArray<double> Offset;Offset.Init(0.,Candidate.P.Num());
    TArray<uint8> Moved;Moved.Init(0,Candidate.P.Num());
    for(int32 K=0;K<Candidate.P.Num();++K)
    {
        const FVector& P=Candidate.P[K];
        const double D=FMath::Max(FMath::Max3(YMin-P.Y,P.Y-YMax,0.),FMath::Max3(ZMin-P.Z,P.Z-ZMax,0.));
        const double T=FMath::Clamp(D/Fade,0.,1.);
        Offset[K]=Depth*(1.-T*T*(3.-2.*T));
        Moved[K]=Offset[K]>1e-8;
    }
    int32 Faces=0;for(int32 F=0;F<Candidate.I.Num();F+=3)
        if(Moved[Candidate.I[F]]||Moved[Candidate.I[F+1]]||Moved[Candidate.I[F+2]])++Faces;
    if(Faces!=104)return false;
    // Same analytic local warp as the RFIT proof. Preserve all indices,
    // UVs, colors, authored thickness and cushion/passenger/legacy geometry.
    for(int32 K=0;K<Candidate.P.Num();++K)if(Moved[K])Candidate.P[K].X-=Offset[K];
    TArray<uint8> Affected=Moved;TArray<FVector> Sum;Sum.Init(FVector::ZeroVector,Candidate.P.Num());
    for(int32 F=0;F<Candidate.I.Num();F+=3)
    {
        const int32 A=Candidate.I[F],B=Candidate.I[F+1],D=Candidate.I[F+2];
        if(Moved[A]||Moved[B]||Moved[D])Affected[A]=Affected[B]=Affected[D]=1;
    }
    for(int32 F=0;F<Candidate.I.Num();F+=3)
    {
        const int32 A=Candidate.I[F],B=Candidate.I[F+1],D=Candidate.I[F+2];
        if(!Affected[A]&&!Affected[B]&&!Affected[D])continue;
        FVector N=(Candidate.P[B]-Candidate.P[A]).Cross(Candidate.P[D]-Candidate.P[A]);
        if(N.Dot(Candidate.N[A]+Candidate.N[B]+Candidate.N[D])<0.)N=-N;
        Sum[A]+=N;Sum[B]+=N;Sum[D]+=N;
    }
    for(int32 K=0;K<Candidate.P.Num();++K)if(Affected[K]&&!Sum[K].IsNearlyZero())Candidate.N[K]=Sum[K].GetSafeNormal();
    return true;
}

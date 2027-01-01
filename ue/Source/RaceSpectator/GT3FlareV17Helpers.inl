#include "GT3FlareStoredPoint.inl"
#include "GT3FlareMotionData.inl"
#include "GT3FlareV17GuardData.inl"

bool GT3FlareHeadClear(const FVector& Origin,const FQuat& Q)
{
    // Same exact rigid helmet/cage triangle narrow phase as Ridge/Mesa,
    // but only the actual Flare source cage AND glass from its measured region.
    static const FBox HelmetLocal=[](){FBox B(ForceInit);for(const auto& G:GT3V17HelmetGroups)B+=G.Box;return B;}();
    const FBox Helmet=GT3TurnBox(HelmetLocal,Origin,Q);
    const FVector H=FlarePelvisData[0].Decode();
    const FBox Region(H+FVector(-50.,-23.,49.),H+FVector(5.,23.,91.));
    if(Helmet.Min.X<Region.Min.X||Helmet.Min.Y<Region.Min.Y||Helmet.Min.Z<Region.Min.Z||
       Helmet.Max.X>Region.Max.X||Helmet.Max.Y>Region.Max.Y||Helmet.Max.Z>Region.Max.Z)return false;
    for(const auto& CG:GT3Style1CageGroups)
    {
        const FBox CageBox(CG.Minimum.Decode(),CG.Maximum.Decode());
        if(!CageBox.Intersect(Helmet))continue;
        for(const auto& HG:GT3V17HelmetGroups)
        {
            if(!CageBox.Intersect(GT3TurnBox(HG.Box,Origin,Q)))continue;
            for(int32 I=HG.First;I<HG.First+HG.Count;++I)
            {
                const FGT3FitTri T=GT3V17HelmetTris[I].Decode();
                const FGT3FitTri R={Origin+Q.RotateVector(T.A),Origin+Q.RotateVector(T.B),Origin+Q.RotateVector(T.C)};
                FBox B(ForceInit);B+=R.A;B+=R.B;B+=R.C;
                if(!B.Intersect(CageBox))continue;
                for(int32 J=CG.First;J<CG.First+CG.Count;++J)if(GT3TriCross(R,GT3Style1CageTris[J].Decode()))return false;
            }
        }
    }
    return true;
}
bool GT3FlareBackCross(const FVector& P)
{
    const double Z0=GT3FlareBackGrid[0].Z;
    const double DZ=(GT3FlareBackGrid[(GT3FlareBackRows-1)*GT3FlareBackCols].Z-Z0)/(GT3FlareBackRows-1);
    const double R=(P.Z-Z0)/DZ;
    if(R<0.||R>GT3FlareBackRows-1)return false;
    const int32 I=FMath::Min(FMath::FloorToInt(R),GT3FlareBackRows-2);
    const auto Cross=[&](const FVector& A,const FVector& B,const FVector& C)
    {
        const double AY=B.Y-A.Y,AZ=B.Z-A.Z,BY=C.Y-A.Y,BZ=C.Z-A.Z;
        const double D=AY*BZ-AZ*BY;
        if(FMath::Abs(D)<1.e-10)return false;
        const double U=((P.Y-A.Y)*BZ-(P.Z-A.Z)*BY)/D;
        const double V=(AY*(P.Z-A.Z)-AZ*(P.Y-A.Y))/D;
        if(U< -1.e-7||V< -1.e-7||U+V>1.+1.e-7)return false;
        return P.X<A.X+U*(B.X-A.X)+V*(C.X-A.X)-.10;
    };
    for(int32 J=0;J+1<GT3FlareBackCols;++J)
    {
        const int32 K=I*GT3FlareBackCols+J;
        const FVector A=GT3FlareBackGrid[K].Decode(),B=GT3FlareBackGrid[K+1].Decode();
        const FVector C=GT3FlareBackGrid[K+GT3FlareBackCols].Decode(),D=GT3FlareBackGrid[K+GT3FlareBackCols+1].Decode();
        if(Cross(A,C,B)||Cross(B,C,D))return true;
    }
    return false;
}
void GT3FlareFoot(int32 Side,double Pressure,const FVector& Pelvis,FVector& Ankle,FQuat& Boot)
{
    const double X=FMath::Clamp(Pressure,0.,1.)*20.;
    const int32 I=FMath::Min(FMath::FloorToInt(X),19);
    const double A=X-I;
    const auto* Path=Side?FlarePedal1AnkleData:FlarePedal0AnkleData;
    const auto* Pitch=Side?FlarePedal1PitchPressureData:FlarePedal0PitchPressureData;
    Ankle=FMath::Lerp(Path[I].Decode(),Path[I+1].Decode(),A)-Pelvis;
    Boot=FQuat(FVector::RightVector,-FMath::DegreesToRadians(FMath::Lerp(Pitch[I].Y,Pitch[I+1].Y,A)));
}

// FL5 measured source plus approved approximate controls. Causal ready-rest and transfer.
static const FVector CivicApproxClutchReady[9]={
    FVector(72.728824164,23.700000000,27.670558083),
    FVector(72.857730414,23.785937500,27.672171546),
    FVector(73.197574164,24.012500000,27.676425220),
    FVector(73.678042914,24.332812500,27.682439035),
    FVector(74.228824164,24.700000000,27.689332921),
    FVector(74.779605414,25.067187500,27.850453998),
    FVector(75.260074164,25.387500000,28.033537880),
    FVector(75.599917914,25.614062500,28.163036235),
    FVector(75.728824164,25.700000000,28.213305105),
};
static const FVector CivicApproxGasBrakeTransfer[13]={
    FVector(82.477126050,47.700000000,30.784286497),
    FVector(80.075596745,47.700000000,29.868498346),
    FVector(75.615613750,47.700000000,28.169010089),
    FVector(73.214084445,47.700000000,27.576658877),
    FVector(73.214084445,46.892592593,27.588892689),
    FVector(73.214084445,44.874074074,27.619477218),
    FVector(73.214084445,42.250000000,27.654480401),
    FVector(73.214084445,39.625925926,27.657496352),
    FVector(73.214084445,37.607407407,27.659971206),
    FVector(73.214084445,36.800000000,27.660961147),
    FVector(73.991862223,36.800000000,27.671331991),
    FVector(75.436306667,36.800000000,28.100684653),
    FVector(76.214084445,36.800000000,28.397294064),
};
static double CivicApproxEase(double T)
{
    T=FMath::Clamp(T,0.,1.);return T*T*(3.-2.*T);
}
template<int N> static FVector CivicApproxTransferSample(const FVector (&Path)[N],double T)
{
    const double F=FMath::Clamp(T,0.,1.)*(N-1);const int I=FMath::Min(N-2,FMath::FloorToInt(F));return FMath::Lerp(Path[I],Path[I+1],F-I);
}
static FVector CivicApproxClutchReadyPose(double T)
{
    T=FMath::Clamp(T,0.,1.);FVector A=CivicApproxTransferSample(CivicApproxClutchReady,T);
    const double E=CivicApproxEase(T);
    A.X=FMath::Lerp(CivicApproxClutchReady[0].X,CivicApproxClutchReady[8].X,E);
    A.Y=FMath::Lerp(CivicApproxClutchReady[0].Y,CivicApproxClutchReady[8].Y,E);
    return A;
}
static double CivicApproxReadyKneePoleDegrees(double T)
{
    return -3.*(1.-CivicApproxEase(T));
}
static FVector CivicApproxReleasedGasToBrake(double T)
{
    T=FMath::Clamp(T,0.,1.);FVector A=CivicApproxTransferSample(CivicApproxGasBrakeTransfer,T);
    constexpr double SafeX=73.214084445006;
    A.Y=FMath::Lerp(CivicApproxGasBrakeTransfer[0].Y,CivicApproxGasBrakeTransfer[12].Y,CivicApproxEase((T-.25)*2.));
    A.X=T<.25?FMath::Lerp(CivicApproxGasBrakeTransfer[0].X,SafeX,CivicApproxEase(T*4.)):
        T>.75?FMath::Lerp(SafeX,CivicApproxGasBrakeTransfer[12].X,CivicApproxEase((T-.75)*4.)):SafeX;
    return A;
}

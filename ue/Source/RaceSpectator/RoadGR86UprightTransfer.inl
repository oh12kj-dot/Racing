// GR86 fixed 55deg toe-up; sampled heel-supported ready-rest -> released clutch,
// and released accelerator -> released brake. Requires all pedals involved in
// lateral transfer to be released; reverse the parameter for return.
// Static proof: 22 path samples + 18 simultaneous corners / soft endpoint blend.
// These are authored operator visual data, not actual input or OEM CAD.
// Coord convention: skeleton R = clutch and skeleton L = gas/brake (native RHD).
static const FVector GR86ClutchReadyApproach[9]={
    FVector(56.013134488,23.700000000,27.447672060),
    FVector(56.142040738,23.785937500,27.449285523),
    FVector(56.481884488,24.012500000,27.453539197),
    FVector(56.962353238,24.332812500,27.459553012),
    FVector(57.513134488,24.700000000,27.466446898),
    FVector(58.063915738,25.067187500,27.473340783),
    FVector(58.544384488,25.387500000,27.479354598),
    FVector(58.884228238,25.614062500,27.483608272),
    FVector(59.013134488,25.700000000,27.485221735),
};
static const FVector GR86GasBrakeTransfer[13]={
    FVector(63.040523364,47.700000000,27.461268899),
    FVector(61.633893387,47.700000000,27.445314701),
    FVector(59.021580573,47.700000000,27.415685477),
    FVector(57.614950596,47.700000000,27.399731279),
    FVector(57.614950596,46.892592593,27.411965091),
    FVector(57.614950596,44.874074074,27.442549620),
    FVector(57.614950596,42.250000000,27.449920904),
    FVector(57.614950596,39.625925926,27.452120774),
    FVector(57.614950596,37.607407407,27.453812982),
    FVector(57.614950596,36.800000000,27.454489865),
    FVector(58.392728373,36.800000000,27.464689267),
    FVector(59.837172818,36.800000000,27.483631013),
    FVector(60.614950596,36.800000000,27.493830414),
};

// Preserve exact pressure LUT endpoint Z. Corrections relative to local floor ray +0.06 cm.
static constexpr double GR86ClutchTransferEndDeltaZ=0.039826689045;
static constexpr double GR86GasTransferEndDeltaZ=-0.011801764193;
static constexpr double GR86BrakeTransferEndDeltaZ=0.018162868044;
static double GR86TransferEase(double T)
{
    T=FMath::Clamp(T,0.0,1.0);
    return T*T*(3.0-2.0*T);
}
template<int N>
static FVector GR86TransferSample(const FVector (&Path)[N], double T)
{
    const double F=FMath::Clamp(T,0.0,1.0)*(N-1);
    const int I=FMath::Min(FMath::FloorToInt(F),N-2);
    return FMath::Lerp(Path[I],Path[I+1],F-I);
}
static FVector GR86ClutchReadyToReleased(double T)
{
    T=FMath::Clamp(T,0.0,1.0);
    FVector A=GR86TransferSample(GR86ClutchReadyApproach,T);
    // Original measured XY follows smoothstep. Height follows the sampled actual floor.
    const double Ease=GR86TransferEase(T);
    A.X=FMath::Lerp(GR86ClutchReadyApproach[0].X,GR86ClutchReadyApproach[8].X,Ease);
    A.Y=FMath::Lerp(GR86ClutchReadyApproach[0].Y,GR86ClutchReadyApproach[8].Y,Ease);
    A.Z+=GR86ClutchTransferEndDeltaZ*GR86TransferEase((T-0.875)*8.0);
    return A;
}
static FVector GR86ReleasedGasToBrake(double T)
{
    T=FMath::Clamp(T,0.0,1.0);
    FVector A=GR86TransferSample(GR86GasBrakeTransfer,T);
    // Retreat, cross on planted heel, then approach. Never sweep a depressed pedal.
    constexpr double SafeX=57.614950595693;
    const double YEase=GR86TransferEase((T-0.25)*2.0);
    A.Y=FMath::Lerp(GR86GasBrakeTransfer[0].Y,GR86GasBrakeTransfer[12].Y,YEase);
    A.X=T<0.25 ? FMath::Lerp(GR86GasBrakeTransfer[0].X,SafeX,GR86TransferEase(T*4.0)) :
        T>0.75 ? FMath::Lerp(SafeX,GR86GasBrakeTransfer[12].X,GR86TransferEase((T-0.75)*4.0)) : SafeX;
    A.Z+=GR86GasTransferEndDeltaZ*GR86TransferEase(1.0-12.0*T);
    A.Z+=GR86BrakeTransferEndDeltaZ*GR86TransferEase(12.0*T-11.0);
    return A;
}

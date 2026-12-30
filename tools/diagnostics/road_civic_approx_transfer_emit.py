"""Export verified FL5 causal released ready and lateral transfer; no C++ edits."""
from pathlib import Path
import json
p=Path('target/driver-redesign-20261229');r=json.loads((p/'civic-approx-coupled-ready-rest-proof.json').read_text());t=json.loads((p/'civic-approx-coupled-transfer-proof.json').read_text());a=[q['A']for q in r['rows']if q['label'].startswith('clutch-ready')];b=[q['C']for q in t['rows']if q['label'].startswith('transfer-')];assert len(a)==9 and len(b)==13 and not r['bad'] and all(q['label'].startswith('clutch-ready')for q in t['bad'])
def arr(n,v):return [f'static const FVector {n}[{len(v)}]={{']+['    FVector('+','.join(f'{x:.9f}'for x in q)+'),'for q in v]+['};']
lines=['// FL5 measured source plus approved approximate controls. Causal ready-rest and transfer.']
lines+=arr('CivicApproxClutchReady',a)+arr('CivicApproxGasBrakeTransfer',b)
lines += ['''static double CivicApproxEase(double T)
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
    constexpr double SafeX='''+f"{t['safe']:.12f}"+''';
    A.Y=FMath::Lerp(CivicApproxGasBrakeTransfer[0].Y,CivicApproxGasBrakeTransfer[12].Y,CivicApproxEase((T-.25)*2.));
    A.X=T<.25?FMath::Lerp(CivicApproxGasBrakeTransfer[0].X,SafeX,CivicApproxEase(T*4.)):
        T>.75?FMath::Lerp(SafeX,CivicApproxGasBrakeTransfer[12].X,CivicApproxEase((T-.75)*4.)):SafeX;
    return A;
}''']
(p/'RoadCivicApproxTransferCandidate.inl').write_text('\n'.join(lines)+'\n')
print((p/'RoadCivicApproxTransferCandidate.inl').stat().st_size)

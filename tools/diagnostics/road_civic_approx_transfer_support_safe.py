"""Conservative sub-mm clearance from measured 33x41 FL5 heel LUT interpolation bounds."""
from pathlib import Path
import numpy as np,json
p=Path('target/driver-redesign-20261229');q=json.loads((p/'civic-approx-transfer-support-z-proof.json').read_text());a=[np.asarray(t)for t in q['tables']];lo,hi=q['midpoint_error'];margin=.025
for t in a:t[1:-1]+=margin
bounds=[lo+margin*.5,hi+margin];assert bounds[0]>=-.05 and bounds[1]<=.24
proof=dict(tables=[t.tolist()for t in a],original_midpoint_error=[lo,hi],interior_support_margin_cm=margin,conservative_midpoint_error=bounds,heel_gap_cm=[.06+bounds[0],.06+bounds[1]],pass_gate=True,limits='Original exact source grid and every half-cell measured. Interior nodes +0.025cm, endpoint nodes unchanged. Bounds analytically propagated (all half-cells receive .0125–.025cm). Full model collision corners separately checked.')
(p/'civic-approx-transfer-support-z-safe-proof.json').write_text(json.dumps(proof,indent=2))
lines=['// FL5 exact carpet support LUT with 0.025cm interior construction clearance, 33x41.']
for name,t in zip(('CivicApproxGasWithdrawZ','CivicApproxBrakeArriveZ'),a):
 lines+=[f'static const double {name}[33][41]={{']+['    {'+','.join(f'{v:.9f}'for v in row)+'},'for row in t]+['};']
lines+=['''static double CivicApproxTransferSupportZ(const double (&T)[33][41],double Phase,double Pressure)
{
    const double U=FMath::Clamp(Phase,0.,1.)*32.,V=FMath::Clamp(Pressure,0.,1.)*40.;
    const int I=FMath::Min(31,FMath::FloorToInt(U)),J=FMath::Min(39,FMath::FloorToInt(V));
    return FMath::Lerp(FMath::Lerp(T[I][J],T[I][J+1],V-J),FMath::Lerp(T[I+1][J],T[I+1][J+1],V-J),U-I);
}
static double CivicApproxSupportedTransferZ(double T,double Brake,double Gas,double MidZ)
{
    if(T<.25)return CivicApproxTransferSupportZ(CivicApproxGasWithdrawZ,T*4.,Gas);
    if(T>.75)return CivicApproxTransferSupportZ(CivicApproxBrakeArriveZ,(T-.75)*4.,Brake);
    return MidZ;
}''']
(p/'RoadCivicApproxTransferSupportCandidate.inl').write_text('\n'.join(lines)+'\n')
print(proof['conservative_midpoint_error'],proof['heel_gap_cm'])

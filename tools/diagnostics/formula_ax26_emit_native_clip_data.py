"""Generate only small scalar/cell/lip data for inactive Formula source clipping.

Requires saved native-clipping parameters and the independently verified final
offline shell; no native build or raw vehicle replacement.
"""
from pathlib import Path
import numpy as np

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';d=np.load(p/'formula-ax26-native-clip-parameters.npz')
 a=np.load(p/'formula-ax26-parametric-liner-refined-candidate.npz')['hard'];b=np.load(p/'formula-ax26-parametric-turn33-final-shell.npz')['hard']
 src=np.load(p/'formula-ax26-segmented-control-open.npz')['hard'];hit=src[d['hits']]
 hitgrid=np.zeros_like(d['need'],dtype=int)
 for t in hit:
  lo=t.min(0);hi=t.max(0);i0=max(0,int(np.floor(lo[0]+30)));i1=min(88,int(np.ceil(hi[0]+30))+1);j0=max(0,int(np.floor(lo[2]-15)));j1=min(58,int(np.ceil(hi[2]-15))+1);hitgrid[i0:i1,j0:j1]=1
 x=a.reshape(-1,3);y=b.reshape(-1,3);changed=np.flatnonzero(np.any(x!=y,axis=1));pairs={}
 for i in changed:pairs[tuple(np.rint(x[i]*1000).astype(int))]=int(round(y[i,1]*1000))
 nr=len(d['liner']);t=b[-nr:];assert nr%4==0
 cells=[]
 for i in range(0,nr,4):
  q=t[i:i+4]
  def corners(z):return [z[0,0],z[0,1],z[0,2],z[1,2]]
  n=corners(q[:2]);r=corners(q[2:])
  assert all(np.allclose(v[[0,2]],w[[0,2]]) for v,w in zip(n,r))
  X,Z=n[0][0],n[0][2]
  cells.append([int(round(X)),int(round(Z)),*[int(round(abs(v[1])*1000)) for v in n],*[int(round(abs(v[1])*1000)) for v in r]])
 lines=['// Source-derived sampled AX26 turn33 geometry parameters, not an exterior mesh.',
 '// Grid X=-30..57, Z=15..72 cm. Liner cells 2x2 cm. Values in 0.001cm.',
 'static const uint16 TurnNeed[88][58]={']
 lines+=['    {'+','.join(map(str,np.rint(r*1000).astype(int)))+'},' for r in d['need']]
 lines+=['};','static const uint64 TurnHitRows[88]={']
 lines+=['    0x%015xull,'%sum(int(v)<<i for i,v in enumerate(r)) for r in hitgrid]
 lines+=['};','struct FTurnLinerCell {int16 X,Z;uint16 N[4],P[4];};','static const FTurnLinerCell TurnLiner[]={']
 lines+=['    {%d,%d,{%s},{%s}},'%(v[0],v[1],','.join(map(str,v[2:6])),','.join(map(str,v[6:10]))) for v in cells]
 lines+=['};','struct FTurnLipPoint {int32 X,Y,Z,NewY;};','static const FTurnLipPoint TurnLip[]={']
 lines+=['    {%d,%d,%d,%d},'%(*q,v) for q,v in sorted(pairs.items())];lines+=['};','']
 (root/'ue/Source/RaceSpectator/FormulaAdultTurnData.inl').write_text('\n'.join(lines),encoding='utf8')
 print('cells',len(cells),'lip pairs',len(pairs),'need grid nonzero',int(np.count_nonzero(d['need'])))
if __name__=='__main__':main()

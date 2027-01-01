"""Emit exact proof-approved compact ZR1 visual controls for native integration."""
from pathlib import Path
import json, numpy as np
def main():
 p=Path('target/driver-redesign-20261229'); proof=json.loads((p/'zr1-compact-wall-mounted-transfer-proof.json').read_text());assert proof['pass_corridor'] and len(proof['rows'])==78
 v=np.load(p/'zr1-compact-wall-mounted-control-meshes.npz');layout=json.loads((p/'zr1-compact-wall-mounted-pedal-screen.json').read_text())['layout'];lines=['// ZR1 compact hanging pedals and supported left dead-rest. Modeled source-constrained candidate, not GM CAD.']
 def vec(x): return 'FVector('+','.join(f'{a:.7f}'for a in x)+')'
 for k in (1,2):
  pre='ZR1CompactPedal'+str(k);lines += [f'static const FVector {pre}Pivot={vec(layout[str(k)]["pivot"])};',f'static constexpr double {pre}Travel=-12.;']
  rows=[r for r in proof['rows']if r.get('pedal')==k];assert len(rows)==21
  lines += [f'static const FVector {pre}Ankles[21]={{']+['    '+vec(r['ankle'])+',' for r in rows]+['};']
 for name,t in v.items():
  pre='ZR1Compact'+name;lines += [f'static constexpr int32 {pre}TriangleCount={len(t)};',f'static const FVector {pre}Triangles[]={{']+['    '+vec(x)+','for x in t.reshape(-1,3)]+['};']
 park=proof['park'];lines += [f'static const FVector ZR1CompactParkAnkle={vec(park["ankle"])};',f'static constexpr double ZR1CompactParkPitch={park["pitch"]}, ZR1CompactParkPole={park["theta"]};',f'static constexpr double ZR1CompactTransferSafeX={proof["safe_x"]:.7f};']
 # Transfer source true carpet height: explicit exact 4 corners x pressure
 # endpoints and nine time knots. Interpolation must preserve actual heel.
 lines += ['static const FVector ZR1CompactTransferAnkles[2][2][9]={']
 for pb in (0.,1.):
  lines+=['    {']
  for pg in (0.,1.):
   rows=[r for r in proof['rows']if r.get('pb')==pb and r.get('pg')==pg];assert len(rows)==9
   lines += ['      {']+['         '+vec(r['ankle'])+',' for r in rows]+['      },']
  lines+=['    },']
 lines+=['};']
 (p/'RoadZR1CompactMountedControlsCandidate.inl').write_text('\n'.join(lines)+'\n',encoding='utf-8')
if __name__=='__main__':main()

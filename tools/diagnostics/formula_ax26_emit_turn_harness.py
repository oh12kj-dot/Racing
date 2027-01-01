"""Generate compact measured four-point diagnostic visual restraint geometry."""
from pathlib import Path
import numpy as np,json

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229'
 rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text())['triangles']
 d=json.loads((p/'formula-ax26-native-dynamic-shoulders.json').read_text());lines=['// Measured visual restraint only; anti-submarine pair not implemented.']
 for label,names in [('Lap',['lap_R','lap_L']),('Metal',['hub','mount_R','mount_L'])]:
  t=np.concatenate([np.asarray(rest[n]) for n in names]);pts,ids=np.unique(np.rint(t.reshape(-1,3)*1000).astype(int),axis=0,return_inverse=True)
  assert len(pts)<65536;lines+=['static const int32 Turn'+label+'P[][3]={']+['    {%d,%d,%d},'%tuple(row)for row in pts]+['};','static const uint16 Turn'+label+'I[]={']
  for i in range(0,len(ids),24):lines.append('    '+','.join(map(str,ids[i:i+24]))+',')
  lines+=['};']
 rows=np.array([[np.asarray(d[str(st)][j]['rows']) for j in ('-1','1')] for st in (-33,-15,0,15,33)])
 assert np.isfinite(rows).all();assert rows.shape[3:]==(9,3)
 lines+=['static constexpr double ShoulderAngles[]={-33.,-15.,0.,15.,33.};',f'static constexpr int32 ShoulderRows={rows.shape[2]};','static const int32 ShoulderP[5][2][ShoulderRows][9][3]={']
 for sample in np.rint(rows*1000).astype(int):
  lines+=['    {']
  for side in sample:
   lines+=['        {']
   for row in side:lines+=['            {'+','.join('{%d,%d,%d}'%tuple(q)for q in row)+'},']
   lines+=['        },']
  lines+=['    },']
 lines+=['};','']
 (root/'ue/Source/RaceSpectator/FormulaHumanTurnHarnessData.inl').write_text('\n'.join(lines),encoding='utf8')
 print('shoulder rows',rows.shape)
if __name__=='__main__':main()

"""Replace only named wheel families in current measured profile table.
Regenerate each from exact verified proof, no modifications to other rows.
"""
from pathlib import Path
import re,sys,json,hashlib
import numpy as np
from scipy.spatial.transform import Rotation
from export_calibrated_grips import GROUPS,fmt
root=Path(__file__).resolve().parents[2]
out=root/'ue/Source/RaceSpectator/RoadCalibratedGrip.inl'
src=out.read_text()
for spec in sys.argv[1:]:
 family,raw=spec.split('=',1);path=Path(raw).resolve()
 if family not in ('Ferrari','Mc20','Zr1') or not path.is_relative_to(root):raise ValueError('unapproved exact row')
 p=json.loads(path.read_text());lines=[f'    // {family}: {path.name} SHA256 {hashlib.sha256(path.read_bytes()).hexdigest()}']
 for side in ('R','L'):
  d=p['hands'][side];assert d['wheel_crossings']==0 and not any(d['self'].values())
  for group in GROUPS:
   g=d['contacts'][group];assert g['near_le_0_3']>0 and g['min_gap_cm']<=.3
  lines.append(f'    {{RoadSportRoster::{family},{int(side=="L")},{{')
  names=[f'hand_{side}']+[f'finger_{f}_{j}_{side}' for f in range(4) for j in range(1,4)]+[f'thumb_{j}_{side}' for j in range(1,4)]
  for n in names:
   j=d['wheel_local_joints'][n];r=np.asarray(j['rotation_from_reference']);assert np.max(np.abs(r.T@r-np.eye(3)))<1e-5 and abs(np.linalg.det(r)-1)<1e-5
   lines.append('        {FVector('+','.join(map(fmt,j['position_cm']))+'), FQuat('+','.join(map(fmt,Rotation.from_matrix(r).as_quat()))+')},')
  lines.append('    }},')
 # Match only existing one comment + two complete rows, preserving all other families.
 pat=rf'^    // {family}:.*?(?=^    // |^\}};)'
 hits=list(re.finditer(pat,src,re.M|re.S));assert len(hits)==1
 src=src[:hits[0].start()]+'\n'.join(lines)+'\n'+src[hits[0].end():]
 print(f'{family}: 2 hands verified and replaced')
out.write_text(src,encoding='utf8')

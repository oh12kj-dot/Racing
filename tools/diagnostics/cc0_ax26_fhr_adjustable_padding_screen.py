"""One visual FHR candidate: preserve shell, shift detachable pad outboard 8mm.
Manufacturer supports adjustable pad; limit is FIA visual reference overhang, not real fit guidance.
No actual physical hardware/safety claim. Reuse existing recorded yaw and source poses.
"""
from pathlib import Path
import time
start=time.perf_counter();p=Path('target/driver-redesign-20261229');s=Path('tools/diagnostics/cc0_ax26_actual_yaw_fhr_screen.py').read_text(encoding='utf8');exec(s[:s.index('result=[]; meshes={}')]);
Y=np.load(D/'cc0-ax26-raised-fhr-yoke-envelope-diagnostic.npz')
def strip(q):
 a=q[:-1,:-1];b=q[1:,:-1];c=q[1:,1:];d=q[:-1,1:];return np.stack((np.stack((a,b,c),axis=-2),np.stack((a,c,d),axis=-2)),axis=-3).reshape(-1,3,3)
def closed(lo,hi):
 top=strip(hi);bottom=strip(lo)[:,[0,2,1]];sides=[]
 for k in (0,-1):sides.append(strip(np.stack([lo[:,k],hi[:,k]],axis=1)))
 for k in (0,-1):sides.append(strip(np.stack([lo[k],hi[k]],axis=1)))
 return np.concatenate([top,bottom,*sides])
# Known prior source combines nominal 13mm removable pad + 2.8mm approximate shell.
# Shift only the complete intact pad, preserving all vertices' relative positions.
parts={};rows=[]
for side,sign in [('R',-1),('L',1)]:
 hi=Y['yoke_top_'+side];lo=Y['yoke_lower_'+side];mid=hi.copy();mid[:,:,2]-=.28
 parts['shell_'+side]=closed(mid,hi);parts['pad_original_'+side]=closed(lo,mid);parts['pad_shift_'+side]=parts['pad_original_'+side]+[0,sign*.8,0]
 # Body-neutral side contact geometry remains unaltered; other structure not moved.
for label,theta in [('neutral',0.),('negative',float(yaw.min())),('positive',float(yaw.max()))]:
 P,Q=pose(theta,0.,0.,0.);T=deform_skin(M,P)[F];Nd=deform_skin(NM,P)[NF];
 for side in 'RL':
  row={'label':label,'side':side,'yaw_deg':theta}
  for key in ['shell','pad_original','pad_shift']:
   H=TriangleHash(parts[key+'_'+side],3.)
   row[key]={'neck_and_helmet_surface':len(H.intersection_pairs(T[affected])),'bare_head_neck':len(H.intersection_pairs(Nd[nhead]))}
   if key=='pad_shift':
    row[key]['whole_clothed_body']=len(H.intersection_pairs(T));row[key]['whole_nude_body']=len(H.intersection_pairs(Nd[N['body_triangle_mask']]))
  print(json.dumps(row),flush=True);rows.append(row)
 # Fail fast: if critical bare intersections at neutral, don't proceed to new tether construction.
 if any(r['pad_shift']['whole_nude_body'] for r in rows[-2:]):break
out={'scope':'One intact pad moved away from neck by 8mm, shell unchanged, all original body/cockpit/harness preserved. Collision screen only; not a real device fit or certification. Tether proposal conditional on yoke; not applied if fail. Manufacturer says pad adjustable away from neck (https://www.hansdevice.com/faq/); manufacturer guide confirms sliding carrier system (https://documents.hansdevice.com/techlibrary_hans_2022_qsg.pdf#page=5); 8mm is existing source/FIA visual overhang datum, not a prescribed adjustment. Original attached native geometry matches original source yoke to ~2e-6cm. No new race or build.','rows':rows,'seconds':time.perf_counter()-start}
(D/'cc0-ax26-fhr-adjustable-padding-screen-proof.json').write_text(json.dumps(out,indent=2),encoding='utf8');np.savez(D/'cc0-ax26-fhr-adjustable-padding-screen-samples.npz',**parts)

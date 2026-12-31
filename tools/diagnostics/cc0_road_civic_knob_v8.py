"""Single actual Civic held frame + connected official glove, exact previously exported selector surface.
The old exported mesh is translated to its authored knob origin; runtime recheck is required.
Use the photographed spherical shift grip: palm supported on top/near side, opposing thumb,
natural finger flexion, not arbitrary fingertip-only inverse kinematics.
"""
from pathlib import Path
import sys,re,json,time
import numpy as np
from scipy.spatial.transform import Rotation
p=Path('target/driver-redesign-20261229')
sys.path[:0]=['tools/diagnostics',str(p)]
from road_exact_glove_fit import *
from road_v2_geometry import SkinModel
s=np.load(p/'hand-posing-axis-corrected/real-grip-reference/single-178-approved-grip-v2-source.npz')
f=s['triangles'][s['materials']==3];ids,ix=np.unique(f,return_inverse=True)
M=SkinModel(s['vertices'][ids],ix.reshape(-1,3),s['joints'][ids],s['weights'][ids],tuple(s['names']),s['rest_positions'],tuple(s['parent_names']),s['materials'][s['materials']==3]);r=M.rest
dom=np.array(M.names)[M.joints[np.arange(len(M.vertices)),np.argmax(M.weights,axis=1)]]
raw=(p/'runtime-road-wrist-v7-baseline/cockpit.held').read_text(encoding='utf-8-sig')
def bone(n):
 vals=[float(x) for x in re.search(r'pose_bone_'+n+r'_refP=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) refQ=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) W=([^ ]+) actP=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) actQ=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) W=([^ ]+)',raw).groups()]
 return Rotation.from_quat(vals[10:14]).as_matrix()@Rotation.from_quat(vals[3:7]).as_matrix().T,np.array(vals[7:10])
h='hand_R';D0,w0=bone(h);sh=bone('upperarm_R')[1];el=bone('forearm_R')[1]
center=np.array([40.281,-4.1,74.150]);pivot=np.array([41.1,0,65]);K=align(np.array([-1.1,0,10.]),center-pivot)
_,parts=load_export(p/'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.07.bin')
g0=parts[8]-np.array([3.05,0,63.12989]);geo=g0@K.T+center;geom=TriangleHash(geo,1.5)
U=unit(r['finger_2_1_R']-r[h]);V0=r['finger_3_1_R']-r['finger_0_1_R'];V=unit(V0-U*np.dot(U,V0));N=np.cross(U,V)
local=M.vertices[dom==h]-r[h];tri=M.triangles[np.all(dom[M.triangles]==h,axis=1)];pid,pix=np.unique(tri,return_inverse=True);pix=pix.reshape(-1,3)
names=[n for n in r if n==h or (n.endswith('_R') and n.startswith(('finger_','thumb_')))]
opts=[]
for a in (0,-10,10,-20,20):
 for b in (0,-10,10):
  D=axis_rot(D0@N,b)@axis_rot(D0@V,a)@D0;n=D@N
  if n[2]<.6:continue
  surface=geo.reshape(-1,3); radial=(surface-center)@n;top=center+n*float(radial.max())
  for anchor in (5.3,6.6,7.7,8.7):
   q=local[(abs(local@U-anchor)<.9)&(abs(local@V)<1.5)]
   if not len(q):continue
   pad=q[np.argmin(q@N)]
   for off in (.05,.25,.5,.8):
    w=top+n*off-D@pad
    base={k:(D,w+D@(r[k]-r[h]))for k in names}
    vv=skin_subset(M,pid,base);near=geom.query(vv.min(0)-1,vv.max(0)+1)
    if not len(near) or geom.intersects(vv[pix]):continue
    ds=point_surface_dist(vv,geo[near]);ct=int(sum(ds<.3))
    if ct<2:continue
    arm=bounded_chain(sh,w,np.array([-.42,.20,-1]),np.linalg.norm(r['upperarm_R']-r['forearm_R']),np.linalg.norm(r['forearm_R']-r[h]))
    if not arm or arm[2]>145:continue
    wrist=angle(w-arm[1],D@U)
    if wrist>28:continue
    opts.append((-.15*ct+.35*wrist+.04*(abs(a)+abs(b))+.5*off,base,D,w,ct,wrist,a,b,anchor,off))
if not opts:raise SystemExit('No natural palm candidate')
_,base,D,w,ct,wrist,a,b,anchor,off=min(opts,key=lambda z:z[0]);print('PALM',ct,wrist,a,b,anchor,off,flush=True)
found=[]
for ns in [[f'finger_{i}_{k}_R' for k in (1,2,3)] for i in range(4)]+[[f'thumb_{k}_R'for k in (1,2,3)]]:
 cs=digit(M,r,geom,(D,w),'R',ns,D@V,base,True,True);found.append((ns,cs));print(ns[0],cs[0][:5],flush=True)
meshes=[];hashes=[];costs=[]
for ns,cs in found:
 F=M.triangles[np.all(np.isin(dom[M.triangles],ns),axis=1)]; ii,jj=np.unique(F,return_inverse=True);ff=jj.reshape(-1,3)
 T=[skin_subset(M,ii,{**base,**c[5]})[ff]for c in cs];meshes.append(T);hashes.append([TriangleHash(t,1.)for t in T]);costs.append([c[0] for c in cs])
cache={};beam=[(0.,{})]
for j in (4,3,2,1,0):
 trial=[]
 for score,sel in beam:
  for b,_ in enumerate(found[j][1]):
   nn=0
   for i,a0 in sel.items():
    key=(i,a0,j,b)
    if key not in cache:cache[key]=len(hashes[i][a0].intersection_pairs(meshes[j][b]))
    nn+=cache[key]
   trial.append((score+costs[j][b]+50*nn,{**sel,j:b}))
 beam=sorted(trial,key=lambda z:z[0])[:12]
pose=dict(base)
for j,(ns,cs) in enumerate(found):pose.update(cs[beam[0][1][j]][5])
F=M.triangles[np.all(np.isin(dom[M.triangles],names),axis=1)];ii,jj=np.unique(F,return_inverse=True);vv=skin_subset(M,ii,pose);cross=len(geom.intersection_pairs(vv[jj.reshape(-1,3)]));near=geom.query(vv.min(0)-1,vv.max(0)+1);contact=int(sum(point_surface_dist(vv,geo[near])<.3))
out=dict(wrist=wrist,palm_contacts=ct,whole_cross=cross,contacts=contact,angles=[cs[beam[0][1][j]][4]for j,(ns,cs) in enumerate(found)],pose={n:dict(position_cm=(K.T@(pose[n][1]-center)).tolist(),rotation_from_reference=(K.T@pose[n][0]).tolist())for n in names})
(p/'civic-connected-knob-v8-fit.json').write_text(json.dumps(out,indent=2));print('DONE',cross,contact,out['angles'],flush=True)

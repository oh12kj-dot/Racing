"""Fit the official connected 178 cm glove to each actual Road rim.
Use the captured UE wheel transform, hand/wrist and shoulder, keep lengths;
choose joint angles with actual mesh contacts, not generic fingertip IK.
"""
from pathlib import Path
import sys,re,struct,json,time
import numpy as np
from scipy.spatial.transform import Rotation
p=Path('target/driver-redesign-20261229')
sys.path[:0]=['tools/diagnostics',str(p)]
from road_exact_glove_fit import point_surface_dist,skin_subset,digit,unit,axis_rot,angle,bounded_chain
from road_v2_geometry import SkinModel,TriangleHash
family=int(sys.argv[1]);root=p/'runtime-road-wheel-v11-export';raw=(root/f'cockpit.family-{family}').read_text()
q=np.array([float(x) for x in re.search(r'wheel_rotation=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) W=([^ ]+)',raw).groups()])
Q=Rotation.from_quat(q).as_matrix();center=np.array([float(x)for x in re.search(r'wheel=X=([^ ]+) Y=([^ ]+) Z=([^ ]+)',raw).groups()])
b=(root/f'cockpit.fit-export.{family:02d}.bin').read_bytes();magic,ver,fam,n=struct.unpack_from('<IIii',b);assert fam==family and ver==1;o=16;parts={}
for _ in range(n):
 k,c=struct.unpack_from('<ii',b,o);o+=8;t=np.frombuffer(b,dtype='<f4',count=c*9,offset=o).reshape(-1,3,3);o+=c*36
 if k==7:parts[k]=t.astype(float)
assert o==len(b)
G=(parts[7]-center)@Q
s=np.load(p/'hand-posing-axis-corrected/real-grip-reference/single-178-approved-grip-v2-source.npz')
f=s['triangles'][s['materials']==3];ids,ix=np.unique(f,return_inverse=True)
M=SkinModel(s['vertices'][ids],ix.reshape(-1,3),s['joints'][ids],s['weights'][ids],tuple(s['names']),s['rest_positions'],tuple(s['parent_names']),s['materials'][s['materials']==3]);r=M.rest
dom=np.array(M.names)[M.joints[np.arange(len(M.vertices)),np.argmax(M.weights,axis=1)]]
def bone(n):
 v=[float(x)for x in re.search(r'pose_bone_'+n+r'_refP=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) refQ=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) W=([^ ]+) actP=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) actQ=X=([^ ]+) Y=([^ ]+) Z=([^ ]+) W=([^ ]+)',raw).groups()]
 return Q.T@Rotation.from_quat(v[10:14]).as_matrix()@Rotation.from_quat(v[3:7]).as_matrix().T,(np.array(v[7:10])-center)@Q
out=[]
shift=float(re.search(r' reach=([^ ]+)',raw).group(1));manual=family in (0,1,2,3,4,7,8,10,16);reach_side='R' if family in (7,8) else 'L'
for side,sign in [('R',-1),('L',1)]:
 began=time.monotonic();g=G[G[:,:,1].mean(1)*sign>4];geom=TriangleHash(g,2.);h='hand_'+side
 U=unit(r['finger_2_1_'+side]-r[h]);V0=r['finger_3_1_'+side]-r['finger_0_1_'+side];V=unit(V0-U*np.dot(U,V0));N=np.cross(U,V)*(-1 if side=='L' else 1)
 D0,w0=bone(h);sh=bone('upperarm_'+side)[1];el=bone('forearm_'+side)[1];pole=el-sh
 if manual and shift>.15 and side==reach_side:
  other='L' if side=='R' else 'R';D1,w1=bone('hand_'+other);P=np.diag([1.,-1.,1.]);D0=P@D1@P;w0=P@w1;pole=P@(bone('forearm_'+other)[1]-bone('upperarm_'+other)[1])
 tri=M.triangles[np.all(dom[M.triangles]==h,axis=1)];pid,pix=np.unique(tri,return_inverse=True);pix=pix.reshape(-1,3);local=M.vertices[dom==h]-r[h]
 names=[h]+[k for k in r if k.endswith('_'+side)and k.startswith(('finger_','thumb_'))];opts=[]
 pts=g.reshape(-1,3)
 st0=float(np.clip(np.degrees(np.arctan2(w0[2],abs(w0[1]))),-10,35))
 for st in sorted(set([0,10,20,28,round(st0)])):
  th=np.radians(st);rad=np.array([0,sign*np.cos(th),np.sin(th)]);tangent=np.array([0,-sign*np.sin(th),np.cos(th)])
  slab=pts[abs(pts@tangent)<1.2]
  if not len(slab):continue
  slab=slab[(slab@rad)>max(6.,float((slab@rad).max())-3.6)]
  if not len(slab):continue
  for a in (-20,-10,0,10,20):
   for b0 in (-10,0,10):
    D=axis_rot(rad,b0)@axis_rot(tangent,a)@D0;n=D@N
    # Actual foremost support vertex in this section along the dorsal normal.
    p0=slab[np.argmax(slab@n)]
    for anchor in (4.5,5.8,7.1,8.4):
     pad=local[(abs(local@U-anchor)<1.0)&(abs(local@V)<1.6)]
     if not len(pad):continue
     pad=pad[np.argmin(pad@N)]
     for off in (.08,.30,.55):
      w=p0+n*off-D@pad
      base={k:(D,w+D@(r[k]-r[h])) for k in names}
      vv=skin_subset(M,pid,base);near=geom.query(vv.min(0)-1,vv.max(0)+1)
      if not len(near) or geom.intersects(vv[pix]):continue
      ds=point_surface_dist(vv,g[near]);ct=int(sum(ds<.3))
      if ct<2:continue
      arm=bounded_chain(sh,w,pole,np.linalg.norm(r['upperarm_'+side]-r['forearm_'+side]),np.linalg.norm(r['forearm_'+side]-r[h]))
      if not arm or arm[2]>150:continue
      wrist=angle(w-arm[1],D@U)
      if wrist>35:continue
      opts.append((.7*wrist-.35*ct+.15*abs(st-st0)+.04*(abs(a)+abs(b0))+.2*np.linalg.norm(w-w0),D,w,ct,base,st,wrist))
 if not opts:
  out.append(dict(side=side,status='no plausible contacting palm'));print(side,'NO PALM',flush=True);continue
 _,D,w,ct,base,st,wr=min(opts,key=lambda z:z[0]);print(side,'PALM',ct,'station',st,'wrist',round(wr,2),flush=True)
 found=[]
 for j,ns in enumerate([[f'finger_{i}_{k}_{side}'for k in(1,2,3)]for i in range(4)]+[[f'thumb_{k}_{side}'for k in(1,2,3)]]):
  cs=digit(M,r,geom,(D,w),side,ns,D@V,base,True,True)
  if j<4:
   cs=[c for c in cs if c[4][1]>=25 and c[4][2]>=25] or cs
  found.append((ns,cs));print(side,j,cs[0][:5],flush=True)
 meshes=[];hashes=[];costs=[]
 for ns,cs in found:
  F=M.triangles[np.all(np.isin(dom[M.triangles],ns),axis=1)];ii,jj=np.unique(F,return_inverse=True);ff=jj.reshape(-1,3)
  T=[skin_subset(M,ii,{**base,**c[5]})[ff]for c in cs];meshes.append(T);hashes.append([TriangleHash(t,1.)for t in T]);costs.append([c[0]+120*max(0.,c[3]-.45)+ (50*max(0.,50-c[4][1])/50 if not ns[0].startswith('thumb_') else 0.) for c in cs])
 cache={};beam=[(0.,{})]
 for j in (4,3,2,1,0):
  trial=[]
  for cost,sel in beam:
   for k,_ in enumerate(found[j][1]):
    nn=0
    for i,a0 in sel.items():
     key=(i,a0,j,k)
     if key not in cache:cache[key]=len(hashes[i][a0].intersection_pairs(meshes[j][k]))
     nn+=cache[key]
    trial.append((cost+costs[j][k]+4*nn,{**sel,j:k}))
  beam=sorted(trial,key=lambda z:z[0])[:12]
 pose=dict(base)
 for j,(ns,cs) in enumerate(found):pose.update(cs[beam[0][1][j]][5])
 F=M.triangles[np.all(np.isin(dom[M.triangles],names),axis=1)];ii,jj=np.unique(F,return_inverse=True);vv=skin_subset(M,ii,pose);cross=len(geom.intersection_pairs(vv[jj.reshape(-1,3)]));near=geom.query(vv.min(0)-1,vv.max(0)+1);contact=int(sum(point_surface_dist(vv,g[near])<.3))
 out.append(dict(side=side,wrist=wr,station=st,palm_contacts=ct,whole_cross=cross,contacts=contact,angles=[cs[beam[0][1][j]][4]for j,(ns,cs) in enumerate(found)],pose={n:dict(position_cm=pose[n][1].tolist(),rotation_from_reference=pose[n][0].tolist()) for n in names}))
 print(side,'DONE',cross,contact,'sec',round(time.monotonic()-began,1),flush=True)
 (root/f'family-{family:02d}-grasp-fit.json').write_text(json.dumps(out,indent=2))

(root/f'family-{family:02d}-grasp-fit.json').write_text(json.dumps(out,indent=2))

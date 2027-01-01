"""V20 simultaneous contact-constrained offline feasibility solver.
Not a runtime optimizer. One bounded solve per representative recorded pose.
Exact fixed hand/leg targets, analytic equal-length elbow circle, scapula
on thorax-oriented 21.085cm clavicle sphere, common trunk rotation constrained.
Objective uses sampled garment-envelope distances; final real triangles
decide acceptance. No body scaling, relaxed gates, or asset emission.
"""
from gt3_style1_4_grounded_package import *
from road_knee_clearance import parse_pose
from road_exact_glove_fit import skin_subset
from road_v2_geometry import SkinModel
from road_molded_seat import clip_polygon
from scipy.optimize import minimize
from scipy.spatial.transform import Rotation
from scipy.spatial import cKDTree
import re, time, argparse
src=Path('tools/diagnostics/gt3_style4_self_depth_area.py').read_text()
exec(src[src.index('def clip_negative'):src.index('def report')])
Z=np.load(p/'v20-whole-garment-diagnostic.npz')
M=SkinModel(Z['vertices'],Z['triangles'],Z['joints'],Z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(Z['triangles']),int))
V=M.vertices;I=M.triangles;tag=Z['tags']
ax0=unit(r['neck']-r['pelvis']);length=np.linalg.norm(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);X=np.cross(ax0,Y)
# Source garment cross sections, not individual naked core. No compression.
TR=np.array([[.12,16.9,12.8],[.25,15.3,11.2],[.34,15.1,11.2],[.44,15.8,12.3],[.56,16.9,13.3],[.68,17.8,13.5],[.80,18.4,12.3],[.89,19.,11.],[.96,18.2,10.1],[1.015,15.5,8.8],[1.065,12.4,7.7],[1.105,8.6,6.3],[1.14,6.,5.2]])
def dec(P):return {n:(np.asarray(x['rotation_from_reference']),np.asarray(x['position_cm']))for n,x in P.items()}
def enc(P):return {n:dict(rotation_from_reference=a.tolist(),position_cm=b.tolist())for n,(a,b)in P.items()}
def axis_angle(u,a):return Rotation.from_rotvec(np.radians(a)*unit(u)).as_matrix()
def body_pose(log,H):
 Q,P,er=parse_pose(log,r);pr=list(map(float,re.search(r'selected_pro=([-0-9.]+),([-0-9.]+)',log).groups()));s='R'if pr[0]<=pr[1]else'L';sg=-1. if s=='R'else 1.;B=P['clavicle_'+s][0]@axis_rot([0,0,1],sg*min(pr));C=P['clavicle_'+s][1];base=r['clavicle_'+s];P['pelvis']=(np.eye(3),H+r['pelvis'])
 for n in ('spine_lower','spine_upper','chest'):P[n]=(B,C+B@(r[n]-base))
 h=C-B@base;P['neck']=(np.eye(3),h+B@r['neck']);P['head']=(np.eye(3),P['neck'][1]+r['head']-r['neck'])
 return Q,P,er
def scalar(log,field):
 q=re.search(r'(?:^| )'+field+r'=([-0-9.eE+]+)',log);return float(q[1])if q else None
def vector(log,field):
 q=re.search(field+r'=X=([-0-9.]+) Y=([-0-9.]+) Z=([-0-9.]+)',log);return np.array(list(map(float,q.groups())))
def grip_from_profile(P,Q,W,profile):
 # Fixed actual wrist transform is authoritative; a profile may be used only
 # if its wrist FK matches, otherwise fingers are unknown and final gate blocked.
 err={};out={}
 for s,rec in profile.items():
  j=rec['wheel_local_joints'];d={n:(Q@np.asarray(k['rotation_from_reference']),W+Q@np.asarray(k['position_cm']))for n,k in j.items()}
  n='hand_'+s
  if n not in P:continue
  pe=float(np.linalg.norm(d[n][1]-P[n][1]));re0=float(np.degrees(Rotation.from_matrix(d[n][0]@P[n][0].T).magnitude()))
  err[s]=dict(wrist_position_cm=pe,wrist_rotation_deg=re0)
  if pe<=.015 and re0<=.1:out.update({n:v for n,v in d.items()if not n.startswith('hand_')})
 return out,err
def pose_source(name):
 if name=='revuelto':
  log=(p/'runtime-road-approx-seven-focused-physical/cockpit.txt.car-23-1264').read_text();Q,P,er=body_pose(log,vector(log,'pelvis'));W=vector(log,'wheel')
  _,a=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.15.bin');a[2]=a[2].copy();a[2][21317:21317+160]=np.load(p/'midengined-carpet-recessed-terminal-candidates.npz')['15'];a[2][32053:32053+72]=np.load(p/'midengined-15-actual-lean-column.npy')
  wl=(a[7]-np.array([22.,-37.,72.]))@rot_y(14.);seat=np.load(p/'midengined-15-final-seat-diagnostic.npz');geo={'shell':a[1],'trim':a[2],'glass':a[3],'wheel':wl@Q.T+W,**{k:seat[k]for k in ('Cmesh','Bmesh','Hmesh','mounts')}}
  pr=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-revuelto-contact-resolved.json').read_text())['hands'];alt=json.loads((p/'revuelto-actual-alternate-clock-10deg-contact-final.json').read_text())['hand'];opts=[]
  for q in (pr,{**pr,'L':alt}):opts.append(grip_from_profile(P,Q,W,q))
  extra,grip=max(opts,key=lambda q:len(q[0]));P.update(extra)
  meta=dict(source='actual log frame1264 with exact measured arms and legs; head gaze not logged',rest_error=er,frame=1264,roll=scalar(log,'wheel_roll_deg'),load=[scalar(log,'load_'+n)for n in 'xyz'],brake=scalar(log,'brake_input'),gas=scalar(log,'gas_input'),shift=scalar(log,'reach'),grip_profile=grip)
 elif name=='cayman':
  log=(p/'runtime-road-approx-eight-focused-physical/cockpit.txt.skin-export-car-13-600').read_text();Q,P,er=body_pose(log,vector(log,'pelvis'));W=vector(log,'wheel')
  # Exact existing source lineage (same independent actual600 equation), not
  # repeated source generation or actual run.
  from road_cayman_mounted_pedals import make_pocket
  from formula_ax26_adult_candidate import rod as source_rod
  from formula_ax26_native_paddle_exact_audit import match
  _,a=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin');orig=a[2].copy();lin=json.loads((p/'road-cayman-oem-selector-source-lineage.json').read_text());sid=np.asarray([j for group in lin['source_groups'].values()for _,j in group['cropped']['matched']],dtype=int);assert len(sid)==828 and len(set(sid))==828
  orig[sid]+=np.array([-1.3,-.65,0.]);trim,_=make_pocket(orig);root=np.array([33.,-37.,72.]);oldW=np.array([6.,-37.,74.]);oldshaft=source_rod(root,oldW,4.59,16,1.);e,idx=match(oldshaft,trim);assert len(set(idx))==64 and max(e)<1e-4;mask=np.ones(len(trim),bool);mask[idx]=False;shaft=source_rod(root,W,4.59,16,1.);wl=(a[7]-oldW)@rot_y(14.);seat=np.load(p/'road-cayman-telescope-mounted-seat-meshes.npz')
  geo=dict(shell=a[1],glass=a[3],trim=np.concatenate([trim[mask],shaft]),wheel=wl@Q.T+W,**{k:seat[k] for k in ('Cushion','Back','Head','Base','BaseRails','FloorTracks','UpperBridge')})
  prof=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];extra,grip=grip_from_profile(P,Q,W,prof);P.update(extra)
  meta=dict(source='actual frame600 exact loaded arm/leg/control transforms; head gaze not logged',rest_error=er,frame=600,roll=scalar(log,'wheel_roll_deg'),load=[scalar(log,'load_'+n)for n in 'xyz'],brake=scalar(log,'brake_input'),gas=scalar(log,'gas_input'),shift=scalar(log,'reach'),grip_profile=grip)
 elif name=='ion':
  q=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());rec=min(q,key=lambda x:x['angles']);lo=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());P={}
  for k in (0,1):P.update(dec(lo['records'][str(k)]['rows'][0]['pose']))
  P.update(dec(rec['upper_poses']));_,_,oldW,_,_,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.4.bin');Q=axis_rot([1,0,0],rec['angles']);W=np.asarray(lo['W']);geo={k:g[k]for k in ('body','glass','roll_cage','cabin_sill_join')};geo['wheel']=(g['wheel_neutral']-oldW)@Q.T+W
  meta=dict(source='existing exact static Ion source geometry + measured actual recorded signed wheel angle, not native new fit',roll=rec['angles'],load=None,brake=None,gas=None,shift=0.,grip_profile='full source FK in original pose')
 elif name=='crest':
  rs=json.loads((p/'crest-v17-native-fullbody-turn-proposal.json').read_text());rec=next(q for q in rs if q['label']=='s1-turnneg');P=dec(rec['pose']);_,_,oldW,_,_,g=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin');geo={k:g[k]for k in ('body','glass','roll_cage','cabin_sill_join')};cs=next(rr for rr in csv.DictReader((p/'runtime-gt3-allpose-export/cockpit.allpose.s1-turnneg.controls.csv').open(encoding='utf8'))if int(rr['style'])==0 and int(rr['kind'])==0);C=np.array([float(cs[k])for k in ('x','y','z')]);Q=Rotation.from_quat([float(cs[k])for k in ('qx','qy','qz','qw')]).as_matrix();geo['wheel']=(g['wheel_neutral']-oldW)@Q.T+C
  for k in ('cockpit_floor','generated_cabin'):
   if k in g and len(g[k]):geo[k]=g[k]
  meta=dict(source='Crest retained exact static pose and recorded native wheel matrix',label=rec['label'],roll=float(np.degrees(2*np.arctan2(float(cs['qx']),float(cs['qw'])))),load=None,brake=None,gas=None,shift=0.,grip_profile='full source FK in original pose')
 else:raise ValueError(name)
 return P,geo,meta
class Problem:
 def __init__(self,name,pose,geo,meta):
  self.name=name;self.P=pose;self.geo=geo;self.meta=meta;self.B,self.C=pose['spine_lower'];self.h=self.C-self.B@r['spine_lower'];self.H=pose['pelvis'][1]
  self.base=deform_skin(M,pose);self.arm={};self.ids={};self.tris={};self.x0=[0.,0.,0.]
  for s in 'RL':
   cl,u,l,w=[k+'_'+s for k in ('clavicle','upperarm','forearm','hand')];c=pose[cl][1];a=pose[u][1];b=pose[l][1];d=pose[w][1];u0=self.B.T@(a-c);A=np.linalg.norm(r[u]-r[cl]);sg=-1 if s=='R'else 1
   lengths=[float(np.linalg.norm(a-c)),float(np.linalg.norm(b-a)),float(np.linalg.norm(d-b))]
   if abs(lengths[1]-33.9)>.05 or abs(lengths[2]-27.2)>.05 or abs(lengths[0]-A)>.08:raise ValueError(f'{name}:{s} measured lengths {lengths}')
   self.arm[s]=dict(cl=cl,u=u,l=l,w=w,c=c,a=a,b=b,d=d,A=A,sg=sg,local=u0,lengths=lengths)
   # x/z coordinates parameterize exact sphere, clavicle y derived.
   self.x0 += [u0[0],u0[2],0.,0.]
   # Distal sleeve actual surface points. Anatomical shoulder seam is joined
   # and excluded from approximate clearance only, included in exact proof.
   ii=np.unique(I[tag==s]);dist=np.linalg.norm(V[ii]-r[u],axis=1)
   ii=ii[dist>=9.];self.ids[s]=ii[::3]
  self.x0=np.array(self.x0)
  self.torsoids=np.unique(I[tag=='T']);self.hash={k:TriangleHash(v,5. if k not in ('wheel','Cmesh','Bmesh','Cushion','Back')else 3.)for k,v in geo.items()}
  # Local hard-clearance proxy: exact closest point on near baseline faces,
  # then fixed side inequality. Final triangle check remains authoritative.
  # Include a sparse torso/head/sleeve sample; only moving geometry needed.
  ii=np.unique(np.r_[self.torsoids[::5],self.ids['R'],self.ids['L'],getattr(self,'extra_sample_ids',np.zeros(0,dtype=int))]);pts=self.base[ii];ob=[]
  faces=np.concatenate([v for k,v in geo.items()if k not in getattr(self,'soft_names',('Cmesh','Bmesh','Cushion','Back','Hmesh','Head','Base','mounts','BaseRails','FloorTracks','UpperBridge'))])
  tree=cKDTree(faces.mean(1));_,jj=tree.query(pts,k=min(12,len(faces)))
  for k,(q,js) in enumerate(zip(pts,jj)):
   best=None
   for t in faces[np.atleast_1d(js)]:
    a,b,c=t;ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=np.dot(n,n)
    if nn<1.e-10:continue
    pp=q-n*np.dot(q-a,n)/nn
    # Keep plane projection only when inside finite triangle.
    d0=ab@ab;d1=ab@ac;d2=ac@ac;v=pp-a;den=d0*d2-d1*d1
    u=(d2*(v@ab)-d1*(v@ac))/den;w=(d0*(v@ac)-d1*(v@ab))/den
    options=[pp]if u>=0 and w>=0 and u+w<=1 else []
    for x,y in ((a,b),(b,c),(c,a)):
     e=y-x;options.append(x+e*np.clip(np.dot(q-x,e)/max(e@e,1.e-10),0.,1.))
    for v in options:
     d=np.linalg.norm(q-v)
     if best is None or d<best[0]:best=(d,v)
   if best and .005<best[0]<4.0:ob.append((ii[k],best[1],(q-best[1])/best[0]))
  self.oid=np.array([a[0]for a in ob],dtype=int);self.op=np.array([a[1]for a in ob]).reshape(-1,3);self.on=np.array([a[2]for a in ob]).reshape(-1,3)
 def pose(self,x):
  yaw,pitch,roll=x[:3];D=Rotation.from_euler('zyx',[yaw,pitch,roll],degrees=True).as_matrix();B=D@self.B;h=self.C-B@r['spine_lower'];P=dict(self.P);out={}
  for n in ('spine_lower','spine_upper','chest'):P[n]=(B,h+B@r[n])
  if 'neck'in P:P['neck']=(self.P['neck'][0],h+B@r['neck'])
  if 'head'in P:P['head']=(self.P['head'][0],P['neck'][1]+self.P['head'][1]-self.P['neck'][1])
  for j,s in enumerate('RL'):
   q=self.arm[s];cl,u,l,w=[q[k]for k in ('cl','u','l','w')];x0,z0,el,tw=x[3+j*4:7+j*4];c=h+B@r[cl];rad=q['A']**2-x0*x0-z0*z0;a=c+B@np.array([x0,q['sg']*np.sqrt(max(rad,1.e-6)),z0]);d=q['d'];delta=d-a;dist=np.linalg.norm(delta);dr=unit(delta)
   # Exact law-of-cosines elbow circle; out-of-range distance is explicit
   # violation, never hidden by a stretched limb. Surrogate clipped only to
   # keep objective finite away from feasible domain.
   l1,l2=33.9,27.2;dc=np.clip(dist,abs(l1-l2)+1.e-5,l1+l2-1.e-5);proj=(l1*l1-l2*l2+dc*dc)/(2*dc);rr=np.sqrt(max(l1*l1-proj*proj,0.))
   dr0=unit(q['d']-q['a']);e0=q['b']-q['a'];pole=unit(e0-dr0*np.dot(e0,dr0));pole=align(dr0,dr)@pole;pole=axis_angle(dr,el)@pole;b=a+dr*proj+pole*rr
   ar=unit(b-a);fr=unit(d-b);ar0=unit(q['b']-q['a']);fr0=unit(q['d']-q['b'])
   # Transport actual component rotations, preserving axial twist at zero.
   ru=axis_angle(ar,tw)@align(ar0,ar)@self.P[u][0];rl=align(fr0,fr)@self.P[l][0]
   cr=D@self.P[cl][0];cr=align(D@(q['a']-q['c']),a-c)@cr
   P.update({cl:(cr,c),u:(ru,a),l:(rl,b)})
   wr=self.P[w][0];pa=wr@unit(r['finger_2_1_'+s]-r[w]);rv=wr@unit(r['finger_3_1_'+s]-r['finger_0_1_'+s]);deviation=angle(fr,pa);actualel=angle(a-b,d-b)
   # Use true anatomical relative clavicle excursion from reference, not
   # an added root translation. Elbows/wrists use existing 15..150/60 gates.
   rootdelta=float(np.linalg.norm(B.T@(a-c)-(r[u]-r[cl])))
   out[s]=dict(elbow=actualel,wrist=deviation,clavicle_excursion=rootdelta,reach=dist,shoulder=a,elbow_pos=b,wrist_pos=d,lengths=[float(np.linalg.norm(b-a)),float(np.linalg.norm(d-b))])
  return P,B,h,out
 def torso_clear(self,a,B,h):
  q=(a-h)@B;t=q@ax0/length;rad=q-(t*length)[:,None]*ax0;uy=rad@Y;uz=rad@X;d=np.hypot(uy,uz);yy=uy/np.maximum(d,1.e-8);zz=uz/np.maximum(d,1.e-8)
  ry=np.interp(t,TR[:,0],TR[:,1]);rz=np.interp(t,TR[:,0],TR[:,2]);radius=1./np.sqrt((yy/ry)**2+(zz/rz)**2+1.e-12);c=d-radius
  # Outside axial source ellipse no torso contact; signed cap distance.
  return np.maximum(c,np.maximum((TR[0,0]-t)*length,(t-TR[-1,0])*length))
 def parameter_scale(self):return np.array([5,3,2,2,2,45,20,2,2,45,20.])
 def parameter_bounds(self):return [(-5,5),(-3,3),(-2,2),(-2,2),(-2,2),(-45,45),(-20,20),(-2,2),(-2,2),(-45,45),(-20,20),(0,10)]
 def joint_limits(self,o):
  limits=[]
  for s in 'RL':
   q=o[s];limits.extend([(150-q['elbow'])/10.,(q['elbow']-15.)/10.,(60-q['wrist'])/10.,2.-q['clavicle_excursion'],61.1-q['reach'],q['reach']-6.7])
  return limits
 def constraints(self,x):
  P,B,h,o=self.pose(x[:-1]);sl=x[-1];limits=self.joint_limits(o);clears=[]
  for s in 'RL':
   ap=skin_subset(M,self.ids[s],P);clears.extend(self.torso_clear(ap,B,h)+sl)
  hard=np.sum((skin_subset(M,self.oid,P)-self.op)*self.on,axis=1) if len(self.oid) else np.array([])
  return np.r_[limits,clears,hard]
 def exact(self,x):
  P,B,h,o=self.pose(x);v=deform_skin(M,P);t=v[I];tor=t[np.isin(tag,['T','Rhip','Lhip','Rleg','Lleg'])];hh=TriangleHash(tor,3.);out={}
  for s in 'RL':
   arm=t[tag==s];pairs=hh.intersection_pairs(arm);ds=[]
   for i,j in pairs:
    d1,_=measure(arm[i],tor[j],1.);d2,_=measure(tor[j],arm[i],1.);ds.append(max(d1,d2))
   out[s]=dict(pairs=len(ds),max_depth_cm=max(ds,default=0.),over_point3=int(sum(d>.3 for d in ds)))
  op=TriangleHash(t[tag=='R'],3.).intersection_pairs(t[tag=='L'])
  legs=TriangleHash(t[np.isin(tag,['Rhip','Rleg'])],3.).intersection_pairs(t[np.isin(tag,['Lhip','Lleg'])])
  # Complete new garment vs exact cabin; V17 hands and boots are preserved in
  # asset architecture, but not included here unless original full FK known.
  hard={k:len(g.intersection_pairs(t))for k,g in self.hash.items()}
  q={s:{k:(value.tolist() if isinstance(value,np.ndarray)else value)for k,value in a.items()}for s,a in o.items()}
  return dict(self_depth=out,opposite_arm=len(op),leg_leg=len(legs),hard=hard,kinematics=q,pose=enc(P))
 def active_terms(self,x):
  P,_,_,_=self.pose(x);v=deform_skin(M,P);t=v[I];A=np.flatnonzero(np.isin(tag,['R','L']));B=np.flatnonzero(np.isin(tag,['T','Rhip','Lhip','Rleg','Lleg']));pairs=TriangleHash(t[B],3.).intersection_pairs(t[A]);terms=[]
  def deepest(a,b):
   e=unit(b[1]-b[0]);n=unit(np.cross(b[1]-b[0],b[2]-b[0]));f=np.cross(n,e);M2=np.column_stack([e,f]);u=(a-b[0])@M2;w=(b-b[0])@M2;E=np.column_stack([u,np.ones(3)]);G=np.column_stack([w,np.ones(3)])
   if min(abs(np.linalg.det(E)),abs(np.linalg.det(G)))<1.e-9:return None
   poly=clip_polygon(u,w)
   if len(poly)<3:return None
   iA=np.linalg.solve(E.T,np.column_stack([poly,np.ones(len(poly))]).T).T
   iB=np.linalg.solve(G.T,np.column_stack([poly,np.ones(len(poly))]).T).T
   ds=(iA@a-iB@b)@n;k=int(np.argmin(ds))
   if ds[k]>-.01:return None
   return iA[k],iB[k],float(ds[k])
  # Contact constraints exactly follow source barycentric material points
  # and deformed face normals. No ellipsoid surrogate in this refinement.
  for i,j in pairs:
   ia,ib=int(A[i]),int(B[j])
   for a,b in ((ia,ib),(ib,ia)):
    c=deepest(t[a],t[b])
    if c is not None:terms.append((I[a],I[b],*c))
  # Also require existing source back support, not simply torso translation
  # through the seat. Along actual back-face normal facing front (+X).
  seat=[]
  for key in ('Bmesh','Back'):
   if key not in self.geo:continue
   g=self.geo[key];perm=TriangleHash(g,3.).intersection_pairs(t)
   for i,j in perm:
    if tag[i]!='T':continue
    b=g[j].copy();n=unit(np.cross(b[1]-b[0],b[2]-b[0]))
    if abs(n[0])<.3:continue
    if n[0]<0:b=b[[0,2,1]]
    c=deepest(t[i],b)
    if c is not None:seat.append((I[i],c[0],c[1]@b,unit(np.cross(b[1]-b[0],b[2]-b[0])),c[2]))
  return terms,seat
 def refine_exact_contacts(self,x):
  terms,seat=self.active_terms(x);idx=np.unique(np.r_[np.asarray([q[0]for q in terms],int).ravel(),np.asarray([q[1]for q in terms],int).ravel(),np.asarray([q[0]for q in seat],int).ravel()]);mp=np.full(len(V),-1,dtype=int);mp[idx]=np.arange(len(idx))
  AA=np.array([mp[q[0]]for q in terms]);BB=np.array([mp[q[1]]for q in terms]);aw=np.array([q[2]for q in terms]);bw=np.array([q[3]for q in terms]);SA=np.asarray([mp[q[0]]for q in seat],int).reshape(-1,3);sw=np.array([q[1]for q in seat]).reshape(-1,3);sp=np.array([q[2]for q in seat]).reshape(-1,3);sn=np.array([q[3]for q in seat]).reshape(-1,3)
  def con(z):
   P,B,h,o=self.pose(z[:-1]);limits=self.joint_limits(o)
   v=skin_subset(M,idx,P);a=v[AA];b=v[BB];norm=np.cross(b[:,1]-b[:,0],b[:,2]-b[:,0]);norm/=np.maximum(np.linalg.norm(norm,axis=1)[:,None],1.e-10);d=np.sum((np.sum(a*aw[:,:,None],axis=1)-np.sum(b*bw[:,:,None],axis=1))*norm,axis=1)
   sd=np.sum((np.sum(v[SA]*sw[:,:,None],axis=1)-sp)*sn,axis=1) if len(seat) else np.zeros(0)
   hard=np.sum((skin_subset(M,self.oid,P)-self.op)*self.on,axis=1) if len(self.oid) else np.array([])
   return np.r_[limits,d+.3+z[-1],sd+.3+z[-1],hard]
  if not len(terms):return dict(status='no active self terms',candidate=self.exact(x))
  scale=self.parameter_scale();bounds=self.parameter_bounds()
  fun=lambda z:float(z[-1]*10.+.05*np.sum(((z[:-1]-self.x0)/scale)**2));start=time.monotonic()
  opt=minimize(fun,np.r_[x,5.],bounds=bounds,constraints=[{'type':'ineq','fun':con}],method='SLSQP',options=dict(maxiter=80,ftol=1.e-6,eps=1.e-4));dt=time.monotonic()-start
  ans=self.exact(opt.x[:-1]);return dict(terms=len(terms),seat_back_terms=len(seat),optimizer=dict(success=bool(opt.success),message=opt.message,iterations=int(opt.nit),seconds=dt,slack=float(opt.x[-1]),min_constraint=float(con(opt.x).min())),parameters=opt.x[:-1].tolist(),candidate=ans,limitation='Single active local contact set; not a global infeasibility certificate; actual final finite mesh crossings decide.')
 def solve(self):
  base=self.exact(self.x0);c=self.constraints(np.r_[self.x0,0])
  # Both arms and common thorax are optimized in one continuous solve.
  # Bounded trunk excursion relative actual recorded pose only; no pelvis/foot
  # movement and no wider shoulder reach. Penalize departing from baseline.
  x=np.r_[self.x0,10.]
  bounds=self.parameter_bounds()
  scale=self.parameter_scale()
  fun=lambda z:float(z[-1]*10.+.05*np.sum(((z[:-1]-self.x0)/scale)**2))
  print('START',self.name,'baseline',base['self_depth'],base['hard'],'x0',self.x0.tolist(),flush=True)
  start=time.monotonic();opt=minimize(fun,x,bounds=bounds,constraints=[{'type':'ineq','fun':self.constraints}],method='SLSQP',options=dict(maxiter=80,ftol=1.e-6,eps=1.e-4));dt=time.monotonic()-start
  final=self.exact(opt.x[:-1]);con=self.constraints(opt.x)
  rec=dict(name=self.name,meta=self.meta,baseline_parameters=self.x0.tolist(),candidate_parameters=opt.x[:-1].tolist(),optimizer=dict(success=bool(opt.success),message=opt.message,iterations=int(opt.nit),seconds=dt,slack=float(opt.x[-1]),min_constraint=float(con.min())),baseline=base,candidate=final,limitations='V20 exact garment intersections (not full native body); fixed measured hands, pelvis/legs; no seat redesign or actual gaze data; analytic torso proxy not guaranteed sufficient or global infeasibility proof.')
  print('END PROXY',self.name,rec['optimizer'],'candidate',final['self_depth'],final['hard'],flush=True);rec['active_contact_refinement']=self.refine_exact_contacts(opt.x[:-1]);af=rec['active_contact_refinement'];print('END CONTACT',self.name,af.get('optimizer'),af['candidate']['self_depth'],af['candidate']['hard'],flush=True);return rec
def main():
 ap=argparse.ArgumentParser();ap.add_argument('cases',nargs='+',choices=['revuelto','cayman','ion','crest']);args=ap.parse_args();out=[]
 for name in args.cases:
  try:
   P,g,m0=pose_source(name);q=Problem(name,P,g,m0).solve();out.append(q)
  except Exception as e:
   import traceback;traceback.print_exc();out.append(dict(name=name,error=str(e)))
  (p/('v20-simultaneous-'+name+'-contact-proof.json')).write_text(json.dumps(out[-1],indent=2))
if __name__=='__main__':main()






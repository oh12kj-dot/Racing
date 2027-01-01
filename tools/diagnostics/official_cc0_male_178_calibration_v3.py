"""Official CC0 realistic male -> single same 178cm anthropometric adult.
Original Blender topology/UV/indices preserved. Explicit anatomy marker
hypotheses from source geometry, independent same-cohort dimensions, true
internal V22 bone lengths. Isolated shape calibration, not rig weights.
"""
from official_cc0_male_section_inspect import *
import json,hashlib
from scipy.interpolate import PchipInterpolator
from scipy.sparse.linalg import spsolve
from scipy.sparse import diags
from scipy.spatial.transform import Rotation
from scipy.spatial import ConvexHull
from scipy.optimize import brentq
D=p
root=D.parent
Zold=np.load(root/'v22-single-adult-whole-neutral-bootfit.npz')
assert hashlib.sha256((root/'v22-single-adult-whole-neutral-bootfit.npz').read_bytes()).hexdigest()=='4f790bb9d2ae95b68999e93ee8629a8a934e7dfbece9ef2045d184eee49f2768'
H=91.75296823658269
AcZ=146.0618838992333
AcW=42.17
Crotch=85.9105147864184
Bt=90.07699890470975
Wa=107.25553121577218
Ch=130.85443592552028
C7=153.82946330777654
SN=145.8247535596933
up=np.array([0.,0.,1.]);Y=np.array([0.,1.,0.]);X=np.array([1.,0.,0.])
def unit(x):return x/max(1.e-12,np.linalg.norm(x))
def align(a,b):
 a=unit(a);b=unit(b);k=np.cross(a,b);dot=np.clip(a@b,-1.,1.)
 if np.linalg.norm(k)<1.e-10:
  if dot>0:return np.eye(3)
  u=unit(np.cross(a,Y if abs(a@Y)<.95 else X));return Rotation.from_rotvec(np.pi*u).as_matrix()
 return Rotation.from_rotvec(unit(k)*np.arctan2(np.linalg.norm(k),dot)).as_matrix()
def center_loop(h,branch=None):
 loops=slice_loops(v,F,h+.017)
 if branch is None:loops=[x for x in loops if abs(x.mean(0)[1])<6.]
 else:
  sg=-1 if branch=='R'else 1
  loops=[x for x in loops if sg*x.mean(0)[1]>6.]
 if not loops:raise ValueError(('no section',h,branch))
 # For arms, laterality is far outside source torso. At given height leg
 # or arm must be disambiguated by chosen anatomical station.
 x=max(loops,key=lambda x:np.linalg.norm(np.roll(x,-1,axis=0)-x,axis=1).sum())
 return x,(x.min(0)+x.max(0))*.5
srcH_z=87.585
_,srcH_c=center_loop(srcH_z);srcH_x=srcH_c[0]
srcAc={}
for s in 'RL':
 sg=-1 if s=='R'else 1
 target=np.array([-2.5,sg*20.38,137.80]);ids=np.flatnonzero(cc==body)
 i=ids[np.argmin(np.linalg.norm(v[ids]-target,axis=1))];srcAc[s]=(int(i),v[i].copy())
# Source named surface stations are explicit model points, not clinical scan.
crotch_id=int(np.argmin(np.linalg.norm(v-np.array([-.557,.009,76.715]),axis=1)))
c7_id=int(np.argmin(np.linalg.norm(v-np.array([-7.53,-.01,143.54]),axis=1)))
sn_id=int(np.argmin(np.linalg.norm(v-np.array([3.29,0.,139.86]),axis=1)))
top_id=int(np.argmax(v[:,2]))
srcBt=85.9;srcWa=105.0;srcCh=120.5
# Define actual source limb joint centerline from anatomical cross sections.
oldJ={};newJ={};rotD={};Rold={n:q for n,q in zip(Zold['names'],Zold['rest_positions'])}
for s in 'RL':
 sg=-1 if s=='R'else 1
 Ac0=srcAc[s][1];gh=Ac0-np.array([0,0,3.45*168.99610758/178.])
 _,el=center_loop(111.,s);_,wr=center_loop(88.5,s)
 # Source arm centerline bilateral source asymmetry preserved in skin, use
 # symmetric averaged joint direction below.
 _,kn=center_loop(43.,s);_,an=center_loop(8.5,s)
 hip=np.array([srcH_x,sg*9.,srcH_z])
 oldJ.update({'upperarm_'+s:gh,'forearm_'+s:el,'hand_'+s:wr,'thigh_'+s:hip,'shin_'+s:kn,'foot_'+s:an})
# Centerline directions: symmetrize actual source stance without replacing
# the actual linked artist-authored anatomical geometry.
for k in ['upperarm','forearm','hand','thigh','shin','foot']:
 a=oldJ[k+'_R'];b=oldJ[k+'_L'];c=(a+b*[1,-1,1])*.5;oldJ[k+'_R']=c;oldJ[k+'_L']=c*[1,-1,1]
newJ={str(k):np.asarray(q).copy()for k,q in Rold.items()}
# Natural official A stance, same true lengths. Displayed A standing span differs slightly from standard measured stature.
for s in 'RL':
 a,b,c=[oldJ[k+'_'+s]for k in ('thigh','shin','foot')];h=Rold['thigh_'+s];k=h+40.75463876797765*unit(b-a);ank=k+43.63945902506125*unit(c-b)
 newJ['thigh_'+s]=h.copy();newJ['shin_'+s]=k;newJ['foot_'+s]=ank
for s in 'RL':
 G0,E0,W0=[oldJ[k+'_'+s]for k in ('upperarm','forearm','hand')]
 Gnew=np.array([0.,-AcW/2 if s=='R'else AcW/2,AcZ-H-3.45]);Enew=Gnew+28.895*unit(E0-G0);Wnew=Enew+28.95*unit(W0-E0)
 newJ['upperarm_'+s]=Gnew;newJ['forearm_'+s]=Enew;newJ['hand_'+s]=Wnew
 # Keep exact existing glove FK/calibration by rigid equipment rest basis
 # change only: arm direction changes; actual target is unchanged.
 Rg=align(Rold['hand_'+s]-Rold['forearm_'+s],Wnew-Enew);rotD[s]=Rg
 for n0 in newJ:
  if n0.endswith('_'+s)and n0.startswith(('finger','thumb')):newJ[n0]=Wnew+Rg@(Rold[n0]-Rold['hand_'+s])
# Actual topology disconnected branch flood fill below known axilla.
def label_subset(mask):
 ids=np.flatnonzero(mask);im=np.full(len(v),-1);im[ids]=np.arange(len(ids));ee=e[np.all(im[e]>=0,axis=1)];ee=im[ee]
 ns2,l=connected_components(coo_matrix((np.ones(len(ee)*2),(np.r_[ee[:,0],ee[:,1]],np.r_[ee[:,1],ee[:,0]])),shape=(len(ids),len(ids))).tocsr())
 return ids,l
ids,l=label_subset((cc==body)&(v[:,2]<121.))
labels={}
for j in np.unique(l):
 vv=ids[l==j];sg=np.mean(v[vv,1])
 if abs(sg)>25.:labels['arm_'+('R'if sg<0 else'L')]=vv
assert len(labels)==2
ids,l=label_subset((cc==body)&(v[:,2]<75.8)&~np.isin(np.arange(len(v)),np.r_[labels['arm_R'],labels['arm_L']]))
for j in np.unique(l):
 vv=ids[l==j]
 if len(vv)>100 and abs(np.mean(v[vv,1]))>7.:
  labels['leg_'+('R'if np.mean(v[vv,1])<0 else'L')]=vv
assert 'leg_R'in labels and 'leg_L'in labels
# Harmonic shape blend in actual connecting joint topology only.
Lw=1./np.maximum(np.linalg.norm(v[e[:,1]]-v[e[:,0]],axis=1),1.e-5)
Adj=coo_matrix((np.r_[Lw,Lw],(np.r_[e[:,0],e[:,1]],np.r_[e[:,1],e[:,0]])),shape=(len(v),len(v))).tocsr()
Lap=diags(np.asarray(Adj.sum(1)).ravel())-Adj
def harmonic(part,s):
 sg=-1 if s=='R'else 1;seed=labels[part+'_'+s]
 if part=='arm':unknown=(cc==body)&(v[:,2]>=120.8)&(v[:,2]<=140.)&(sg*v[:,1]>9.)
 else:
  # Exact v2 offending source vertices show a hard cutoff at raw z75.8
  # gives asymmetrical 0/1 shape blend across central groin. Move the
  # medial proximal branch into the real harmonic junction, keep central
  # perineum vertices torso anchors and distal thigh seeds.
  seed=seed[~((v[seed,2]>68.)&(sg*v[seed,1]<5.))]
  unknown=(cc==body)&(v[:,2]>=68.)&(v[:,2]<=95.)&(sg*v[:,1]>.04)&~np.isin(np.arange(len(v)),np.r_[labels['arm_R'],labels['arm_L']])
 unknown[seed]=False;u=np.flatnonzero(unknown)
 x=np.zeros(len(v));x[seed]=1.
 if len(u):x[u]=spsolve(Lap[u][:,u],-(Lap[u]@x))
 return np.clip(x,0,1)
field={k+'_'+s:harmonic(k,s)for k in ('arm','leg')for s in 'RL'}
assert max(np.sum(list(field.values()),axis=0))<=1.+1.e-6
# Actual torso tape section calibration: preserve real asymmetry, set widths
# and depths at same measured levels, diagonal contour adjustment only as
# demanded by circumference with fixed physical extrema.
def girth(P):return float(ConvexHull(P).area)
def xy_metrics(P):
 return [float(np.ptp(P[:,1])),float(np.ptp(P[:,0])),girth(P)]
def section_map(P,C,sx,sy,k):
 q=P-C;rx=max(abs(q[:,0]).max(),1.e-8);ry=max(abs(q[:,1]).max(),1.e-8)
 norm=q/np.array([rx,ry]);th=np.arctan2(norm[:,1],norm[:,0]);f=1.+k*np.sin(2.*th)**2
 q=q*f[:,None];q[:,0]=np.clip(q[:,0],-rx,rx);q[:,1]=np.clip(q[:,1],-ry,ry)
 return C+q*np.array([sx,sy])
sec=[]
for key,z0,w,d,g in [('buttock',srcBt,34.90580503833516,24.70635268346112,102.80613362541074),('waist',srcWa,32.894,23.930340522885842,94.7415147749822),('chest',srcCh,None,25.541,106.4465497215729)]:
 loop,C0=center_loop(z0);P=loop[:,:2];C0=C0[:2];raw=xy_metrics(P);sx=d/raw[1]
 if w is None:
  sy=brentq(lambda x:girth(section_map(P,C0,sx,x,0.))-g,.6,1.6);k=0.
 else:
  sy=w/raw[0]
  fun=lambda k:girth(section_map(P,C0,sx,sy,k))-g
  if fun(-.1)*fun(.8)>0:raise ValueError(('section target impossible',key,raw,fun(-.1),fun(.8)))
  k=brentq(fun,-.1,.8)
 sec.append(dict(name=key,z_raw=z0,center=C0.tolist(),raw=raw,scale=[sx,sy,k],target=[w,d,g],preblend=xy_metrics(section_map(P,C0,sx,sy,k))))
# Correct full axial trunk projection using physically identified source
# landmarks. Head top and crotch are actual source vertex IDs.
zsrc=np.array([0.,8.5,43.,v[crotch_id,2],srcBt,srcH_z,srcWa,srcCh,(srcAc['R'][1][2]+srcAc['L'][1][2])*.5,v[c7_id,2],v[top_id,2]])
ztar=np.array([0.,7.388,51.016,Crotch,Bt,H,Wa,Ch,AcZ,C7,178.])
assert np.all(np.diff(zsrc)>0)and np.all(np.diff(ztar)>0)
zmap=PchipInterpolator(zsrc,ztar)
# Smooth local cross-sectional fields between actual measured levels.
sk=np.array([0.,70.,srcBt,srcWa,srcCh,137.8,143.5,150.,168.99610758])
ss=np.array([[1,1,0],[1,1,0],*[q['scale']for q in sec],[1.,AcW/(2*abs(srcAc['L'][1][1])),0.],[1.,1.,0.],[1.,1.,0.],[1.,1.,0.]])
pp=PchipInterpolator(sk,ss,axis=0)
# Actual source torso AP section center progression, not symmetric body loft.
centers=[]
for h in [75.,77.6,srcBt,srcH_z,srcWa,srcCh,130.,137.8,143.5,150.,160.,165.]:
 try:_,c=center_loop(h);centers.append([h,c[0],0.])
 except ValueError:pass
cmap=PchipInterpolator([0.]+[x[0]for x in centers]+[168.99610758],[srcH_x]+[x[1]for x in centers]+[srcH_x])
vtor=v.copy();vtor[:,2]=zmap(v[:,2])-H
for i,(x,y,z0)in enumerate(v):
 if cc[i]!=body:continue
 sx,sy,k=pp(z0);C0=np.array([float(cmap(z0)),0.]);xy=np.array([x,y]);q=xy-C0
 # Field angle from actual source local torso shape. At landmark slices
 # use exact section radii; between interpolate those values.
 rx=np.interp(z0,[0.,srcBt,srcWa,srcCh,137.8,150.,169.],[12.,sec[0]['raw'][1]/2,sec[1]['raw'][1]/2,sec[2]['raw'][1]/2,8.,8.,8.])
 ry=np.interp(z0,[0.,srcBt,srcWa,srcCh,137.8,150.,169.],[18.,sec[0]['raw'][0]/2,sec[1]['raw'][0]/2,sec[2]['raw'][0]/2,20.,8.,8.])
 th=np.arctan2(q[1]/ry,q[0]/rx);fac=1.+k*np.sin(2*th)**2;qq=q*fac
 # Clip only at measured calibration cross section extrema; never truncate
 # anatomical arm/leg vertices (their branch transforms override).
 if abs(z0-srcBt)<.8 or abs(z0-srcWa)<.8 or abs(z0-srcCh)<.8:qq=np.clip(qq,[-rx,-ry],[rx,ry])
 vtor[i,:2]=C0-np.array([srcH_x,0.])+qq*np.array([sx,sy])
# Source head/eyes relative H: no uniform scale, same skull geometry with
# axial height map, preserve AP/lateral topology and physical eye components.
for i in np.flatnonzero(cc!=body):vtor[i,:2]=v[i,:2]-np.array([srcH_x,0.])
# Actual limb piecewise material mapping. No global body scale. Segment
# radial field derives from measured anatomical section targets.
def chain_map(P,A,B,C,AA,BB,CC,scales,part,s):
 u=unit(B-A);v0=unit(C-B);U=unit(BB-AA);V0=unit(CC-BB)
 ka=np.clip((P-A)@u,0.,np.linalg.norm(B-A));kb=np.clip((P-B)@v0,0.,np.linalg.norm(C-B))
 ca=A+ka[:,None]*u;cb=B+kb[:,None]*v0;ia=np.linalg.norm(P-ca,axis=1)<=np.linalg.norm(P-cb,axis=1)
 out=np.empty_like(P)
 al=(P-A)@u;bl=(P-B)@v0
 for sel,a,b,aa,bb,d0,d1,z0 in [(ia,A,B,AA,BB,u,U,al),(~ia,B,C,BB,CC,v0,V0,bl)]:
  if not sel.any():continue
  ratio=np.linalg.norm(bb-aa)/np.linalg.norm(b-a)
  q0=P[sel]-a-z0[sel,None]*d0
  radial=scales(P[sel],part,s)
  out[sel]=aa+z0[sel,None]*ratio*d1+q0@align(d0,d1).T*radial[:,None]
 return out
def legscale(P,part,s):
 z0=P[:,2]
 # Same cohort actual relaxed thigh62.9769 lower thigh41.2064; max calf
 #39.462 and min ankle23.113. Source actual section estimates from exact
 # horizontal contours; target verify final calibrated sections below.
 return np.interp(z0,[0.,8.5,12.5,32.5,43.,47.5,75.,87.585],[1.,1.04,23.113/21.12,39.462/35.51,1.11,41.206/35.21,62.977/57.07,1.])
def armscale(P,part,s):
 # Measured biceps/forearm are flexed, not relaxed circumference. Preserve
 # source upperarm/forearm shape; slight actual wrist girth target independent.
 return np.interp(P[:,2],[71.,85.,88.5,95.,105.,121.,134.,145.],[1.,1.,17.718/17.5,1.,1.,1.02,1.,1.])
out=vtor.copy();mix=np.zeros_like(vtor);total=np.zeros(len(v))
for s in 'RL':
 A,B,C=[oldJ[k+'_'+s]for k in ('upperarm','forearm','hand')];AA,BB,CC=[newJ[k+'_'+s]for k in ('upperarm','forearm','hand')]
 pp0=chain_map(v,A,B,C,AA,BB,CC,armscale,'arm',s)
 # Nude hand reference follows source actual relaxed fingertips and wrist.
 # Preserve anatomical shape, calibrate projected longest tip length.
 ids0=labels['arm_'+s];hids=ids0[v[ids0,2]<86.]
 direction=unit(v[hids[np.argmin(v[hids,2])]]-C);q0=v-C;proj=q0@direction;dist=max(proj[hids]);sel=(proj>0)&(v[:,2]<88.5)
 # Map distal hand from wrist; blend gradual 2cm around wrist boundary.
 scale=19.305/max(dist,1.e-8);Qh=np.eye(3);hand=CC+q0+(scale-1.)*proj[:,None]*direction
 fade=np.clip(proj/2.,0.,1.);fade=fade*fade*(3.-2.*fade)
 pp0[sel]=(1.-fade[sel,None])*pp0[sel]+fade[sel,None]*hand[sel]
 w=field['arm_'+s];mix+=w[:,None]*pp0;total+=w
 A,B,C=[oldJ[k+'_'+s]for k in ('thigh','shin','foot')];AA,BB,CC=[newJ[k+'_'+s]for k in ('thigh','shin','foot')]
 pp0=chain_map(v,A,B,C,AA,BB,CC,legscale,'leg',s)
 # Foot shape independent from lower leg, actual source foot long direction
 # from PCA of sole region; toe/heel external dimensions made coherent.
 ids0=labels['leg_'+s];fid=ids0[v[ids0,2]<5.]
 vv=v[fid,:2];_,_,vh=np.linalg.svd(vv-vv.mean(0),full_matrices=False);u=vh[0];u*=np.sign(u[0]);ey=np.array([-u[1],u[0]])
 q0=(v[:,:2]-C[:2])@np.column_stack([u,ey]);lo,hi=np.min(q0[fid,0]),np.max(q0[fid,0]);width=np.ptp(q0[fid,1]);q1=q0.copy()
 # Barefoot target27.5 and10.254; maintain actual heel-vs-ankle offset
 # unless source heel protrudes beyond plausible existing equipment.
 heel=lo;toe=heel+27.5;fac=toe/max(hi,1.e-8);q1[:,0]=np.where(q0[:,0]>0,q0[:,0]*fac,q0[:,0]);q1[:,1]*=10.25366922234392/max(width,1.e-8)
 foot=np.column_stack([CC[0]+q1[:,0],CC[1]+q1[:,1],CC[2]-7.388+v[:,2]*(7.388/C[2])])
 f=np.clip((10.-v[:,2])/3.,0.,1.);f=f*f*(3.-2.*f)
 pp0=(1-f[:,None])*pp0+f[:,None]*foot
 w=field['leg_'+s];mix+=w[:,None]*pp0;total+=w
out=(1-total[:,None])*vtor+mix
# Exact same external surface markers: limited smooth local correction to
# actual source acromion pair and anterior/posterior neck landmarks. Apply
# through anatomical neighborhood; no vehicle-informed shape change.
external={}
for name,i,target in [
 ('crotch',crotch_id,np.array([out[crotch_id,0],0.,Crotch-H])),
 ('C7',c7_id,np.array([out[c7_id,0],0.,C7-H])),
 ('SN',sn_id,np.array([out[sn_id,0],0.,SN-H])),
 *[(f'Ac_{s}',srcAc[s][0],np.array([0.,-AcW/2 if s=='R'else AcW/2,AcZ-H]))for s in 'RL']]:
 delta=target-out[i];dist=np.linalg.norm(v-v[i],axis=1);f=np.clip(1.-dist/6.,0.,1.);f=f*f*(3.-2.*f);f[cc!=body]=0.;out+=f[:,None]*delta
 external[name]=dict(source_id=int(i),source_cm=v[i].tolist(),target=target.tolist(),correction_cm=float(np.linalg.norm(delta)),actual=out[i].tolist())
# Explicit mapped marker residual and actual contour metrics; no body scan claim.
external['scalp']=dict(source_id=top_id,source_cm=v[top_id].tolist(),target_z=178.-H,actual=out[top_id].tolist())
# Source topological axilla saddles identified independently by minimax path
# along actual mesh (posterior ids 2992/8248; anterior fold 3097/8353).
# Calibrate the measured anterior scye height134.820 and keep original
# anatomical posterior-vs-anterior differential. Smooth local correction
# across the shared fold surface, not a rigid sleeve translation.
axilla={}
for s,back_i,front_i in [('R',2992,3097),('L',8248,8353)]:
 a=v[back_i];b=v[front_i];ab=b-a;ss=np.clip(((v-a)@ab)/(ab@ab),0.,1.);center=a+ss[:,None]*ab
 radius=np.linalg.norm(v-center,axis=1);weight=np.clip(1.-radius/6.5,0.,1.);weight=weight*weight*(3.-2.*weight);weight[cc!=body]=0.
 zfront=134.82004-H;zback=zfront-(b[2]-a[2]);df=zfront-out[front_i,2];db=zback-out[back_i,2]
 out[:,2]+=weight*(db+(df-db)*ss)
 axilla[s]=dict(source_posterior_id=back_i,source_anterior_id=front_i,source_anterior_z=float(b[2]),source_posterior_z=float(a[2]),target_anterior_height=zfront+H,target_posterior_height=zback+H,actual_anterior_height=float(out[front_i,2]+H),actual_posterior_height=float(out[back_i,2]+H),anterior_delta_cm=float(df),posterior_delta_cm=float(db))
# Correct exact final buttock exterior once using the actual calibrated
# section, not a preblend number. Smooth measured local scale/shape fields.
from scipy.optimize import root as solve_root
def actual_section(q,h):
 loops=slice_loops(q,F,h-H+.017);central=[x for x in loops if abs(x.mean(0)[1])<6.]
 if not central:raise ValueError('No actual central section at '+str(h))
 r=max(central,key=lambda x:np.linalg.norm(x-np.roll(x,1,axis=0),axis=1).sum())
 return r,xy_metrics(r[:,:2])
def final_section_fit(q,key,h,width,depth,girth_t,fade):
 r0,old=actual_section(q,h);C0=(r0[:,:2].min(0)+r0[:,:2].max(0))/2.;xy=q[:,:2]-C0;rr=np.ptp(r0[:,:2],axis=0)/2.
 weight=np.clip(1.-abs((q[:,2]+H)-h)/fade,0.,1.);weight=weight*weight*(3.-2.*weight)
 # actual source topology torso only; don't move arm/leg distal surfaces
 # when calibrating chest/buttock exterior cross section.
 weight[cc!=body]=0.;weight[np.abs(q[:,1])>26.]=0.
 if key=='chest':
  ww=field['arm_R']+field['arm_L'];weight[ww>.85]=0.
 th=np.arctan2(xy[:,1]/rr[1],xy[:,0]/rr[0])
 def shape(k):
  a,b,c=k;u=q.copy();fac=1.+weight*c*np.sin(2*th)**2;u[:,:2]=C0+xy*fac[:,None]*np.column_stack([1.+weight*(a-1.),1.+weight*(b-1.)]);return u
 if width is not None:
  target=np.array([width,depth,girth_t])
  fit=solve_root(lambda k:np.asarray(actual_section(shape(k),h)[1])-target,[depth/old[1],width/old[0],.035])
  params=np.asarray(fit.x);ok=fit.success
 else:
  def q2(k):return np.array([k[0],k[1],0.])
  fit=solve_root(lambda k:np.asarray(actual_section(shape(q2(k)),h)[1])[1:]-[depth,girth_t],[depth/old[1],1.]);params=q2(fit.x);ok=fit.success
 result=shape(params);_,new=actual_section(result,h)
 if not ok or max(abs(params[:2]-1.))>.15 or abs(params[2])>.25:raise ValueError(('physical measured section correction infeasible',key,old,params.tolist(),new))
 return result,dict(before=old,after=new,parameter=params.tolist(),target=[width,depth,girth_t])
out,hipfit=final_section_fit(out,'buttock',Bt,34.90580503833516,24.70635268346112,102.80613362541074,8.)
# Now the actual chest tape section should be below native axilla junction.
# Reject if the same contour still contains both upper arms before fitting.
r0,check=actual_section(out,Ch)
if check[0]>48.:raise ValueError(('actual chest still attached arms; do not fit wrong contour',check))
out,chfit=final_section_fit(out,'chest',Ch,None,25.541,106.4465497215729,5.)
# True component anatomical axes: rotate old canonical arm/hand axis by
# new canonical direction (same true internal lengths), fixed body/feet.
names=Zold['names'];R=np.array([newJ[str(n)] for n in names]);axes=Zold['canonical_component_axes'].copy()
for s in 'RL':
 for k,next0 in [('upperarm','forearm'),('forearm','hand')]:
  i=list(names).index(k+'_'+s);d0=Rold[next0+'_'+s]-Rold[k+'_'+s];d1=newJ[next0+'_'+s]-newJ[k+'_'+s];axes[i]=align(d0,d1)@axes[i]
 for k,next0 in [('thigh','shin'),('shin','foot')]:
  i=list(names).index(k+'_'+s);d0=Rold[next0+'_'+s]-Rold[k+'_'+s];d1=newJ[next0+'_'+s]-newJ[k+'_'+s];axes[i]=align(d0,d1)@axes[i]
 for i,k in enumerate(names):
  if str(k).endswith('_'+s)and str(k).startswith(('hand','finger','thumb')):axes[i]=rotD[s]@axes[i]
# Source official eyes/underlying body, raw UV corner correspondence intact.
dst=D/'official-male-178-calibrated-v3.npz'
arrays={k:z[k]for k in z.files if k!='vertices'}
np.savez_compressed(dst,vertices=out,**arrays,raw_vertices_blender_m=z['vertices'],body_vertex_mask=cc==body,connected_component_ids=cc,body_triangle_mask=np.all(cc[T]==body,axis=1),arm_R_source_mask=np.isin(np.arange(len(v)),labels['arm_R']),arm_L_source_mask=np.isin(np.arange(len(v)),labels['arm_L']),leg_R_source_mask=np.isin(np.arange(len(v)),labels['leg_R']),leg_L_source_mask=np.isin(np.arange(len(v)),labels['leg_L']),source_shape_regions=np.stack([field[k]for k in ('arm_R','arm_L','leg_R','leg_L')],axis=1),names=names,parent_names=Zold['parent_names'],rest_positions=R,canonical_component_axes=axes)
proof=dict(source_sha256='70d8b693009819383c3da1fc92965e3c6b260a41c4de2b18c900fc9bf1deef26',calibrated_sha256=hashlib.sha256(dst.read_bytes()).hexdigest(),coordinate='UE-like cm +X forward +Y left +Z up, origin H91.752968 above barefoot floor. Blender raw proper Rz(+90deg).',source_connected_components={int(k):int(n)for k,n in zip(*np.unique(cc,return_counts=True))},source_hip_X_z=[srcH_x,srcH_z],ground=float(out[cc==body,2].min()+H),stature=float(out[cc==body,2].max()+H),standard_anatomical_stature_cm=178.,canonical_A_vertical_span_cm=float(np.ptp(out[cc==body,2])),canonical_A_ground_above_standard_floor_cm=float(out[cc==body,2].min()+H),source_axilla_calibration=axilla,final_buttock_section=hipfit,final_chest_section=chfit,source_stations=zsrc.tolist(),target_stations=ztar.tolist(),external_marker=external,torso_section_calibration=sec,source_joint_centers={k:x.tolist()for k,x in oldJ.items()},canonical_joint_centers={k:x.tolist()for k,x in newJ.items()},arm_directions_from_source=True,arm_total_lengths={s:[float(np.linalg.norm(newJ['forearm_'+s]-newJ['upperarm_'+s])),float(np.linalg.norm(newJ['hand_'+s]-newJ['forearm_'+s]))]for s in 'RL'},equipment_old_V22_to_new_foot={s:{'rotation':np.eye(3).tolist(),'old_ankle':Rold['foot_'+s].tolist(),'new_ankle':newJ['foot_'+s].tolist()}for s in 'RL'},equipment_old_V22_to_new_hand={s:{'rotation':rotD[s].tolist(),'old_wrist':Rold['hand_'+s].tolist(),'new_wrist':newJ['hand_'+s].tolist()}for s in 'RL'},region_seed_counts={k:len(x)for k,x in labels.items()},all_source_vertices_polygons_triangles_UV_indices_unchanged=True,limitation='Synthetic landmark calibration from official source sculpt, not clinical anatomical scan. Source rest arm direction retained; underlying naked body only, no apparel or rig weights yet. Actual section validation, internal center containment, full skin motion, and equipment fit remain.')
(D/'official-male-178-calibrated-v3.json').write_text(json.dumps(proof,indent=2))
print({k:q for k,q in proof.items()if k not in ('canonical_joint_centers','source_joint_centers','equipment_old_V22_to_new_hand')},flush=True)




"""Build actual full-angle tilted profile bundles for admitted team sources.
Keep the measured adult, wheel shape, seat foam and shell. Reuse liner and mask
whenever possible; only local interior collision patches may be adjusted."""
import numpy as np,json,sys,struct,hashlib,functools,collections,re,time
from pathlib import Path
from scipy.interpolate import RegularGridInterpolator
from scipy.ndimage import maximum_filter,gaussian_filter
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference'
sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics'];from road_v2_geometry import TriangleHash
pre=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8').split('for deg in (-33,0,33):')[0]
fnv=lambda a:functools.reduce(lambda h,b:((h^b)*0x100000001b3)&0xffffffffffffffff,a,0xcbf29ce484222325)
text=Path('ue/Source/RaceSpectator/FormulaTeamRBProof.h').read_text(encoding='utf8')
def arr(n):return list(map(int,re.findall(r'\d+',re.search(r'constexpr uint32 '+n+r'\[\]=\{(.*?)\};',text,re.S).group(1))))
special={0:(arr('MCLRemovable'),'mcl-lining-preview.fcl'),4:(arr('Removable')+arr('PreviewAdditional'),'rb-lining-preview.fcl'),6:(arr('SFRemovable'),'mcl-lining-preview.fcl'),20:(arr('MACRemovable'),'mcl-lining-preview.fcl')}
d=(p/'official-base-human-cc0/formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r').read_bytes();off=12;parts=[]
for i in range(26):
 nn,nv,ni,h=struct.unpack_from('<IIIQ',d,off);off+=20;name=d[off:off+nn].decode();off+=nn;v=np.frombuffer(d,'<f8',nv*3,off).reshape(nv,3).copy();off+=24*nv;f=np.frombuffer(d,'<u4',ni,off).reshape(-1,3).copy();off+=4*ni;parts.append((name,v,f))
assert off==len(d)
def load_liner(path):
 d=path.read_bytes();magic,n=struct.unpack_from('<II',d);assert (magic,n)==(0x314c4252,3);off=8;vmap={}
 for _ in range(n):
  j,nv=struct.unpack_from('<II',d,off);off+=8;vmap[j]=np.frombuffer(d,'<f8',nv*3,off).reshape(nv,3).copy();off+=24*nv
 assert off==len(d);return vmap
def oldroots(slot):
 if slot in special:return special[slot]
 stem=f'team{slot//2:02d}';return np.frombuffer((q/(stem+'-extended-roots.fcr')).read_bytes(),dtype='<u4',offset=8).tolist(),stem+'-extended-lining.fcl'
def intersections(T,P):
 lo=np.maximum(T.min((0,1)),P.min((0,1)));hi=np.minimum(T.max((0,1)),P.max((0,1)));ti=np.flatnonzero(np.all(T.max(1)>=lo,1)&np.all(T.min(1)<=hi,1));pi=np.flatnonzero(np.all(P.max(1)>=lo,1)&np.all(P.min(1)<=hi,1));pairs=TriangleHash(P[pi],3.).intersection_pairs(T[ti]);return ti[pairs[:,0]],pi[pairs[:,1]]
def local_liner(poses,G,V):
 faces=parts[1][2];rail=V[1];P=rail[faces];hits=[]
 for T,W in poses.values():
  for A in (T,W):
   ti,_=intersections(A,P)
   if len(ti):hits.append(A[ti].reshape(-1,3))
 if hits:
  A=np.concatenate(hits);L=np.floor(A.min(0)-4);U=np.ceil(A.max(0)+4);X=np.arange(max(-8,L[0]),min(75,U[0])+1,1.);Z=np.arange(max(20,L[2]),min(76,U[2])+1,1.);H=[TriangleHash(np.concatenate([T,W])[:,:,[0,2,1]],3.)for T,W in poses.values()];team=TriangleHash(G[:,:,[0,2,1]],3.);env=np.zeros((len(X),len(Z),2))
  for i,xx in enumerate(X):
   for k,zz in enumerate(Z):
    vals=np.concatenate([np.array(h.vertical_hits(xx,zz)) for h in H]);env[i,k,0]=max(abs(vals[vals<0]),default=0.);env[i,k,1]=max(abs(vals[vals>0]),default=0.)
  smooth=np.maximum(env,gaussian_filter(maximum_filter(env,size=(3,3,1)),sigma=(.6,.6,0)))
  it=RegularGridInterpolator((X,Z),smooth,bounds_error=False,fill_value=0.);m=(rail[:,0]>=X[0])&(rail[:,0]<=X[-1])&(rail[:,2]>=Z[0])&(rail[:,2]<=Z[-1])&(abs(rail[:,1])>=9.);idx=np.flatnonzero(m);t=it(rail[idx][:,[0,2]]);sg=np.sign(rail[idx,1]);side=(sg>0).astype(int);delta=np.maximum(0,t[np.arange(len(t)),side]+.5-abs(rail[idx,1]));delta=np.where(t[np.arange(len(t)),side]>0,delta,0.);rail=rail.copy();rail[idx,1]+=sg*delta
  for k in idx[delta>1e-8]:
   ys=np.array(team.vertical_hits(rail[k,0],rail[k,2]));ys=ys[ys*np.sign(rail[k,1])>0]
   if len(ys) and abs(rail[k,1])>max(abs(ys))-.15:return None,{'outer_violation':1}
  V[1]=rail
 counts=[]
 for deg,(T,W) in poses.items():
  row={}
  for j in (1,7,8):
   P=V[j][parts[j][2]];row[j]=[len(intersections(T,P)[0]),len(intersections(W,P)[0])]
  counts.append([deg,row])
 if any(row[j][i] for _,row in counts for j,i in ((1,0),(1,1),(8,0),(8,1),(7,1))):return None,counts
 return V,counts
def lineage(G,parents,raw,candidates,V):
 P=V[1][parts[1][2]];_,hit=intersections(P,G);extra=set(map(int,parents[hit]))|{j for j,(k,t) in raw.items() if k==13}
 rb=np.array([v for k,v in raw.values()]);hx=TriangleHash(rb[:,:,[0,2,1]],3.);hz=TriangleHash(rb,4.);keep=set(candidates);protected=[]
 for root in sorted(extra-keep):
  k,t=raw[root];reason=k not in {10,11,13,20,21,30,31,34,35,46}
  if not reason and k not in (11,13):
   c=G[parents==root];pts=np.unique(np.round(np.concatenate([t,t.mean(0)[None],c.reshape(-1,3),c.mean(1)]),5),axis=0)
   for v in pts:
    hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
    if (outer>=0 and abs(v[1])>=outer-.05) or (bottom<1e8 and v[2]<=bottom+.05):reason=True;break
  if reason:protected.append(root)
  else:keep.add(root)
 return sorted(keep),protected
def payloads(stem,roots,meta,raw):
 R=struct.pack('<II',0x31524346,len(roots))+np.asarray(roots,dtype='<u4').tobytes();W=b''.join(struct.pack('<IH9d',i,int(raw[i][0]),*raw[i][1].ravel())for i in roots);(q/(stem+'-roots.fcr')).write_bytes(R);(q/(stem+'-native-witness.fco')).write_bytes(W);return f'{fnv(R):016x}',f'{fnv(W):016x}'
slots=list(map(int,sys.argv[1:])) or list(range(0,22,2))
for slot in slots:
 start=time.monotonic();r=json.loads((q/f'team{slot//2:02d}-full-angle-source-tilted.json').read_text())
 if r['protected_roots'] or any(x['body'] or x['wheel'] or x['nonhand'] for x in r['remaining']):print(slot,'source not accepted');continue
 sys.argv=['diag','--slot',str(slot),'--wheel-x',str(r['wheel_x']),'--wheel-z',str(r['wheel_z']),'--elbow',str(r['elbow_pole_deg']),'--knee',str(r['knee_inward_deg']),'--foot-x',str(r['foot_x']),'--foot-z',str(r['foot_z'])]
 e={};exec(compile(pre,'full','exec'),e);ns=e['ns'];ns['BASE']=ns['axis_rot']([0.,1.,0.],r['wheel_pitch']);wheel=e['wheel']
 def tri(deg):
  pose,qr,_=e['team_pose'](deg);B=ns['baseActual']+ns['deform_skin'](ns['oldM'],pose)-ns['baseS'];H=ns['WHEEL'];V=np.concatenate([B[ns['keepv']],H+ns['approved']@qr.T,H+(ns['approved']@ns['M'].T)@qr.T]);return V[ns['Fnew']],wheel@qr.T+H
 poses={deg:tri(deg) for deg in(-66,-45,-33,0,33,45,66)};old,fc=oldroots(slot)
 V,counts=local_liner(poses,e['G'],load_liner(q/fc));stem=f'team{slot//2:02d}-full'
 if V is None:print(slot,'liner rejected',counts,flush=True);continue
 roots,protected=lineage(e['G'],e['parents'],e['raw'],set(old)|set(r['removable_roots']),V)
 rootset=set(roots);meta=[]
 from read_fto import read_fto
 for j in (slot,slot+1):
  x=e['x'] if j==slot else read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{j:02d}.bin')
  assert all(e['raw'][i][0]==x['raw'][i][0] and np.array_equal(e['raw'][i][1],x['raw'][i][1]) for i in roots)
  meta.append({'slot':j,'raw':x['totalraw'],'final':x['totalfinal'],'removed':sum(f[1] in rootset for f in x['faces'])})
 rf,gh=payloads(stem,roots,meta,e['raw'])
 doc=json.loads((q/'approved-grip-native-replay-paddle.json').read_text());samples={}
 for deg in range(-66,67,3):
  pose,qr,_=e['team_pose'](deg);samples['rb-neutral' if deg==0 else f'rb-{deg:+03d}']={'degrees':deg,'pose':{n:{'rotation_from_reference':np.round(a,9).tolist(),'position_cm':np.round(b,9).tolist()}for n,(a,b) in pose.items()}}
 doc['samples']=samples;doc['source_pose_sha256']=hashlib.sha256(json.dumps(samples,sort_keys=True,separators=(',',':')).encode()).hexdigest();payload=json.dumps(doc,separators=(',',':')).encode();assert len(payload)<512*1024,len(payload)
 (q/(stem+'-extended-pose.json')).write_bytes(payload);F=bytearray(struct.pack('<II',0x314c4252,len(V)))
 for j in (1,7,8):F+=struct.pack('<II',j,len(V[j]))+np.asarray(V[j],dtype='<f8').tobytes()
 (q/(stem+'-extended-lining.fcl')).write_bytes(F)
 result={'stem':stem,'slot':slot,'pose_fnv':f'{fnv(payload):016x}','pose_sha':doc['source_pose_sha256'],'lining_fnv':f'{fnv(F):016x}','root_fnv':rf,'geometry_fnv':gh,'root_count':len(roots),'preserved_outer_roots':len(protected),'wheel':[r['wheel_x'],0,r['wheel_z']],'wheel_pitch':r['wheel_pitch'],'foot':[r['foot_x'],0,r['foot_z']],'knees':[samples['rb-neutral']['pose'][n]['position_cm']for n in ('shin_R','shin_L')],'meta':meta,'liner_checks':counts,'seconds':time.monotonic()-start}
 (q/(stem+'-manifest.json')).write_text(json.dumps(result,indent=2));print(slot,'PASS',len(roots),'retained overlaps',len(protected),'pose bytes',len(payload),'elapsed',round(result['seconds'],1),flush=True)
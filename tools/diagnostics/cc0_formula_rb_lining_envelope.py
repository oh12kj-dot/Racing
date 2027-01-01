"""RB private lining/seat adaptation, from actual V2 envelope and preserved team exterior.
No car exterior or human changes; conservative source candidate, not a finished cabin.
"""
from pathlib import Path
import struct,numpy as np,json,sys,time,collections
s=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8');sys.argv+=['--knee-inward4'];exec(s[:s.index('# Discard only proven internal roots')]);start=time.monotonic()
# Actual approved common geometry payload; preserve indices and all unchanged components.
D=p/'official-base-human-cc0';src=D/'formula-raised-neutral-parametric-parts-closure-rail-terminal.fc0r';data=src.read_bytes();magic,vers,n=struct.unpack_from('<III',data);assert (magic,vers,n)==(0x52304346,1,26);off=12;parts=[]
for i in range(n):
 nn,nv,ni,h=struct.unpack_from('<IIIQ',data,off);off+=20;name=data[off:off+nn].decode();off+=nn;v=np.frombuffer(data,'<f8',nv*3,off).reshape(nv,3).copy();off+=24*nv;f=np.frombuffer(data,'<u4',ni,off).reshape(-1,3).copy();off+=4*ni;parts.append((name,v,f))
assert off==len(data)
# Lateral sectional body envelope; actual deformed mesh at signed turn poses. Grid
# is only for smooth shape proposal; triangle checks below establish acceptance.
H=[TriangleHash(T[:,:,[0,2,1]],3.) for T,W in pose_data.values()];team=TriangleHash(G[:,:,[0,2,1]],3.)
from scipy.interpolate import RegularGridInterpolator
from scipy.ndimage import gaussian_filter,maximum_filter

def adjust(ids,xrange,zrange,ymin,margin):
 X=np.arange(xrange[0],xrange[1]+.01,1.);Z=np.arange(zrange[0],zrange[1]+.01,1.);env=np.zeros((len(X),len(Z),2))
 for i,xx in enumerate(X):
  for k,zz in enumerate(Z):
   for side,sign in enumerate((-1,1)):
    vv=[np.array(h.vertical_hits(xx,zz)) for h in H];v=np.concatenate(vv) if vv else np.empty(0);v=v[v*sign>0];env[i,k,side]=max(abs(v),default=0.)
 # Conservative softened max (a smooth envelope with 1cm neighborhood).
 smooth=np.maximum(env,gaussian_filter(maximum_filter(env,size=(3,3,1)),sigma=(.6,.6,0)))
 it=RegularGridInterpolator((X,Z),smooth,bounds_error=False,fill_value=0.)
 changes=[];outside=[]
 for j in ids:
  name,v,f=parts[j];qv=v.copy();m=(v[:,0]>=X[0])&(v[:,0]<=X[-1])&(v[:,2]>=Z[0])&(v[:,2]<=Z[-1])&(abs(v[:,1])>=ymin);idx=np.flatnonzero(m);t=it(v[idx][:,[0,2]]);sign=np.sign(v[idx,1]);side=(sign>0).astype(int);delta=np.maximum(0,t[np.arange(len(t)),side]+margin-abs(v[idx,1]));delta=np.where(t[np.arange(len(t)),side]>0,delta,0.)
  # Apply the same local displacement field to paired seat layers; smoothing at
  # the region edge keeps baseline support and connected mesh intact.
  qv[idx,1]+=sign*delta
  for k in idx[delta>1e-8]:
   ys=np.array(team.vertical_hits(qv[k,0],qv[k,2]));ys=ys[ys*np.sign(qv[k,1])>0]
   if len(ys) and abs(qv[k,1])>max(abs(ys))-.15:outside.append((j,int(k),float(abs(qv[k,1])-max(abs(ys)))))
  parts[j]=(name,qv,f);changes.append({'name':name,'changed_vertices':int((delta>1e-8).sum()),'max_shift_cm':float(max(delta,default=0.))})
 return changes,outside
rail_margin=float(sys.argv[sys.argv.index("--margin")+1]) if "--margin" in sys.argv else .2
rail_xmax=70 if FootZ else 52
ra,ro=adjust([1],(-6,rail_xmax),(23,66),9.,rail_margin) if "--lower-liner" in sys.argv else adjust([1],(9,52),(39,66),9.,.2);foam0=parts[7][1].copy();shell0=parts[8][1].copy()
assert np.array_equal(parts[7][2],parts[8][2]) and np.array_equal(foam0[:,:2],shell0[:,:2])
se,so=([],[]) if "--lining-only" in sys.argv else adjust([8],(3,20),(23,35),10.,.2)
# Same lateral displacement on corresponding foam/shell vertices preserves
# both support x/z and every original vertical thickness, not a separate fit.
name,foam,f=parts[7];delta=parts[8][1]-shell0;foam=foam+delta;parts[7]=(name,foam,f)
assert np.max(np.abs((foam[:,2]-parts[8][1][:,2])-(foam0[:,2]-shell0[:,2])))<1e-12
se.append({'name':name,'changed_vertices':int(np.count_nonzero(np.linalg.norm(delta,axis=1)>1e-8)),'max_shift_cm':float(np.linalg.norm(delta,axis=1).max())})
print('changes',ra+se,'outside',len(ro+so),flush=True)
result=[]
for deg,(T,W) in pose_data.items():
 row={'angle':deg,'parts':{}}
 for j in [1,7,8]:
  name,v,f=parts[j];P=v[f];lo=np.maximum(T.min((0,1)),P.min((0,1)));hi=np.minimum(T.max((0,1)),P.max((0,1)));ti=np.flatnonzero(np.all(T.max(1)>=lo,1)&np.all(T.min(1)<=hi,1));pi=np.flatnonzero(np.all(P.max(1)>=lo,1)&np.all(P.min(1)<=hi,1));pairs=TriangleHash(P[pi],3.).intersection_pairs(T[ti]);w=TriangleHash(P,3.).intersection_pairs(W);row['parts'][name]={'body':len(pairs),'wheel':len(w)}
  if len(pairs) and name=='rail_inner':row['parts'][name]['hit_bounds_cm']=[T[ti[np.unique(pairs[:,0])]].min((0,1)).tolist(),T[ti[np.unique(pairs[:,0])]].max((0,1)).tolist()]
 result.append(row);print(row,flush=True)
out={'scope':'RB source lining/seat proposal; actual body envelope, same exact topology; no exterior mutation, no release','changes':ra+se,'outer_limit_violations':len(ro+so),'outer_examples':(ro+so)[:20],'results':result,'seconds':time.monotonic()-start};stem='rb' if slot==4 else f'team{slot//2:02d}'
if '--wheel-x' in sys.argv:stem+=f'-w{wx:.2f}-z{wz:.2f}-e{pole:.1f}-k{KneeInward:.1f}'
if FootZ or FootX:stem+=f'-fx{FootX:.2f}-fz{FootZ:.2f}'
if '--margin' in sys.argv:stem+=f'-margin{rail_margin:.2f}'
if '--lower-liner' in sys.argv:stem+='-lower-liner'
(q/(stem+'-lining-envelope-paired-seat.json')).write_text(json.dumps(out,indent=2));np.savez_compressed(q/(stem+'-lining-envelope-paired-seat.npz'),**{name:v for name,v,f in parts if name in ('rail_inner','seat_foam','seat_shell')})

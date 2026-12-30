"""Actual frozen AX26 CPU skin versus actual emitted car parts, no UE rerender."""
import struct,json,hashlib,sys,time
from pathlib import Path
import numpy as np
from road_v2_geometry import TriangleHash
from road_exact_glove_fit import unit
from road_molded_seat import clip_polygon
def clip_negative(poly,ds):
 if not len(poly):return poly,ds
 out=[];D=[];a=poly[-1];da=ds[-1]
 for b,db in zip(poly,ds):
  if (da<=0)!=(db<=0):
   t=da/(da-db);out.append(a+(b-a)*t);D.append(0.)
  if db<=0:out.append(b);D.append(db)
  a,da=b,db
 return np.asarray(out),np.asarray(D)
def measure(A,B,sg):
 e=unit(B[1]-B[0]);N=unit(np.cross(B[1]-B[0],B[2]-B[0]))*sg
 if np.linalg.norm(e)<.5 or np.linalg.norm(N)<.5:return 0.,0.
 f=np.cross(N,e);M=np.column_stack([e,f]);a=(A-B[0])@M;b=(B-B[0])@M;P=np.column_stack([a,np.ones(3)])
 if abs(np.linalg.det(P))<1e-9:return 0.,0.
 poly=clip_polygon(a,b)
 if len(poly)<3:return 0.,0.
 ds=np.column_stack([poly,np.ones(len(poly))])@np.linalg.solve(P,(A-B[0])@N)
 pp,dd=clip_negative(poly,ds)
 if len(pp)<3:return 0.,0.
 area=.5*abs(float(np.dot(pp[:,0],np.roll(pp[:,1],-1))-np.dot(pp[:,1],np.roll(pp[:,0],-1))))
 return max(0.,-float(dd.min())),area

P=Path('target/driver-redesign-20261229/official-base-human-cc0')
rows={'neutral':P/'runtime-cc0-formula-final-render-neutral','left16':P/'runtime-cc0-formula-final-material-left16','right16':P/'runtime-cc0-formula-final-material-right16'}
names={1:'structural_hard',7:'wheel',100:'seat_foam',101:'seat_carbon',102:'seat_outserts',103:'anti_sub_R',104:'anti_sub_L',105:'R_pedal_platform',106:'R_pedal_posts',107:'R_pedal_axle',108:'R_pedal_link',109:'R_pedal_lever',110:'L_pedal_platform',111:'L_pedal_posts',112:'L_pedal_axle',113:'L_pedal_link',114:'L_pedal_lever'}
def load_geo(p):
 b=p.read_bytes();m,v,s,n=struct.unpack_from('<IIii',b);assert (m,v,s,n)==(0x54494652,1,22,17);off=16; parts={}
 for i in range(n):
  k,num=struct.unpack_from('<ii',b,off);off+=8;assert k in names and k not in parts and num>0;parts[k]=np.frombuffer(b,dtype='<f4',count=num*9,offset=off).reshape(-1,3,3).astype(float);off+=num*36
 assert off==len(b) and set(parts)==set(names);return parts
start=time.perf_counter();report={}
for key,p in rows.items():
 base=p/('formula-cc0-signed-qa.'+key);skin=Path(str(base)+'.skin.bin');geo=Path(str(base)+'.geometry.bin');b=skin.read_bytes();m,v,n,ni=struct.unpack_from('<4I',b);assert (m,v,n,ni)==(0x304f4343,1,21486,33444*3)
 V=np.frombuffer(b,'<f4',count=n*3,offset=16).reshape(-1,3).astype(float);I=np.frombuffer(b,'<u4',count=ni,offset=16+12*n).reshape(-1,3);T=V[I];parts=load_geo(geo);res={}
 for k,t in parts.items():
  lo=np.maximum(T.min((0,1)),t.min((0,1)));hi=np.minimum(T.max((0,1)),t.max((0,1)))
  ids=np.flatnonzero(np.all(t.max(1)>=lo,1)&np.all(t.min(1)<=hi,1));si=np.flatnonzero(np.all(T.max(1)>=lo,1)&np.all(T.min(1)<=hi,1));pairs=TriangleHash(t[ids],3.).intersection_pairs(T[si]) if len(ids) and len(si) else []
  sg=1. if float(np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.)>0 else -1.
  depths=[(float(measure(T[si[a]],t[ids[c]],sg)[0]),float(max(measure(T[si[a]],t[ids[c]],1.)[0],measure(T[si[a]],t[ids[c]],-1.)[0])),int(si[a]),int(ids[c]))for a,c in pairs]
  res[names[k]]={'triangle_count':len(t),'raw_pairs':len(pairs),'oriented_local_max_cm':max((r[0]for r in depths),default=0.),'conservative_two_sided_local_max_cm':max((r[1]for r in depths),default=0.),'pairs_local_over_0_3cm':sum(r[1]>.3 for r in depths),'worst_local':sorted(depths,key=lambda r:r[1],reverse=True)[:5],'sample_pairs':[[int(si[a]),int(ids[c])]for a,c in list(pairs)[:10]]}
 report[key]={'skin_sha256':hashlib.sha256(b).hexdigest(),'geometry_sha256':hashlib.sha256(geo.read_bytes()).hexdigest(),'parts':res};print(key,{k:r['raw_pairs']for k,r in res.items()},flush=True)
report['elapsed_s']=time.perf_counter()-start;report['limitation']='Actual native crossing counts and oriented finite-triangle local surface intrusion, with conservative two-sided bound. Tangency, enclosed solids and global signed compression not resolved. Exact frozen three samples, not continuous/other classes/full harness.'
(P/'cc0-ax26-actual-native-frozen-collision-depth-proof.json').write_text(json.dumps(report,indent=2));print('elapsed',report['elapsed_s'])

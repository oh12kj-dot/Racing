"""Source-only RB operator cavity mask feasibility. Raw ancestry, protects exterior.
Neither a rendered candidate nor a product mesh. No geometry mutation.
"""
from pathlib import Path
import ast,sys,json,time,collections,numpy as np
p=Path('target/driver-redesign-20261229');sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics'];from read_fto import read_fto;from road_v2_geometry import TriangleHash
s=Path('tools/diagnostics/assemble_approved_f1_grip_motion.py');nodes=[]
for n in ast.parse(s.read_text(encoding='utf8')).body:
 if isinstance(n,ast.If) and 'range-candidate' in ast.unparse(n.test):continue
 if isinstance(n,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='manifest' for t in n.targets):break
 nodes.append(n)
ns={};exec(compile(ast.Module(body=nodes,type_ignores=[]),str(s),'exec'),ns)
q=ns['Q'];slot=int(sys.argv[sys.argv.index('--slot')+1]) if '--slot' in sys.argv else 4;assert slot in range(0,22,2);native=p/'runtime-formula-team-origin-native';x=read_fto(native/f'formula-team-origin-export.{slot:02d}.bin');G=x['triangles'];kind=x['kinds'];parents=np.asarray([v[1] for v in x['faces']]);raw=x['raw'];rb=np.asarray([v for k,v in raw.values()]);hx=TriangleHash(rb[:,:,[0,2,1]],3.);hz=TriangleHash(rb,4.);cap=json.loads((p/'formula-team-origin-design/native-cap-and-heel-envelope.json').read_text())['results'][slot//2]['cap_x'];wx=float(sys.argv[sys.argv.index('--wheel-x')+1]) if '--wheel-x' in sys.argv else min(46.,cap-3.);wz=float(sys.argv[sys.argv.index('--wheel-z')+1]) if '--wheel-z' in sys.argv else 54.8;pole=float(sys.argv[sys.argv.index('--elbow')+1]) if '--elbow' in sys.argv else 20.;ns['WHEEL']=np.array([wx,0.,wz]);rows=[];start=time.monotonic();hit_roots=set();pose_data={};wheel=np.load(q/'little-photo-final-adjustment.npz')['wheel']
KneeInward=float(sys.argv[sys.argv.index('--knee')+1]) if '--knee' in sys.argv else 4. if '--knee-inward4' in sys.argv else 0.
FootZ=float(sys.argv[sys.argv.index('--foot-z')+1]) if '--foot-z' in sys.argv else 0.
FootX=float(sys.argv[sys.argv.index('--foot-x')+1]) if '--foot-x' in sys.argv else 0.
def team_pose(deg):
 pose,qr,arms=ns['world_pose'](deg,pole)
 for side,sign in [('R',-1),('L',1)]:
  h,k,a=[v+'_'+side for v in ('thigh','shin','foot')];H,K,A=[pose[v][1] for v in (h,k,a)]
  if FootZ or FootX:
   An=A+np.array([FootX,0.,FootZ]);L1=np.linalg.norm(K-H);L2=np.linalg.norm(A-K);vec=An-H;D=np.linalg.norm(vec);U=vec/D;along=(L1*L1+D*D-L2*L2)/(2*D);r2=L1*L1-along*along
   if r2<=0: raise ValueError('unreachable foot shift')
   C=H+U*along;P=K-H-U*np.dot(K-H,U);Kn=C+np.sqrt(r2)*ns['unit'](P);pose[h]=(ns['align'](K-H,Kn-H)@pose[h][0],H);pose[k]=(ns['align'](A-K,An-Kn)@pose[k][0],Kn);pose[a]=(pose[a][0],An);K,A=Kn,An
  if KneeInward:
   U=ns['unit'](A-H);C=H+U*np.dot(K-H,U);Kn=C+ns['axis_rot'](U,KneeInward*sign)@(K-C)
   pose[h]=(ns['align'](K-H,Kn-H)@pose[h][0],H);pose[k]=(ns['align'](A-K,A-Kn)@pose[k][0],Kn)
 return pose,qr,arms

for deg in (-33,0,33):
 pose,qr,arms=team_pose(deg)
 B=ns['baseActual']+ns['deform_skin'](ns['oldM'],pose)-ns['baseS'];H=ns['WHEEL'];V=np.concatenate([B[ns['keepv']],H+ns['approved']@qr.T,H+(ns['approved']@ns['M'].T)@qr.T]);T=V[ns['Fnew']];W=wheel@qr.T+H;pose_data[deg]=(T,W)
 if '--check-nonhand' in sys.argv:
  nonhand=T[:len(ns['F0'])];lo=W.min((0,1));hi=W.max((0,1));ix=np.flatnonzero(np.all(nonhand.max(1)>=lo,1)&np.all(nonhand.min(1)<=hi,1));pairs=TriangleHash(W,3.).intersection_pairs(nonhand[ix]);print('wheel/nonhand',deg,len(pairs),flush=True)
 for name,A in [('body',T),('wheel',W)]:
  lo=A.min((0,1));hi=A.max((0,1));ix=np.flatnonzero(np.all(G.max(1)>=lo,1)&np.all(G.min(1)<=hi,1));pairs=TriangleHash(G[ix],3.).intersection_pairs(A);roots=parents[ix[pairs[:,1]]];hit_roots.update(map(int,roots));rows.append({'angle':deg,'component':name,'root_count':len(set(roots.tolist())),'pairs':len(pairs)});print(deg,name,len(pairs),len(set(roots.tolist())),flush=True)
# Discard only proven internal roots. Any sampled exterior support on raw face
# OR its final children keeps the entire raw root. Cap11 artificial closure,
# column13 replacement, separate proof required; keel/outer retained by ray.
removable=[];protected=[];stats=collections.Counter();allowed={10,11,13,20,21,30,31,32,33,34,35,36,37,46}
for root in sorted(hit_roots):
 k,t=raw[root];reason=None
 if k not in allowed:reason='role protected'
 elif k not in (11,13):
  child=G[parents==root];pts=np.concatenate([t,t.mean(0)[None],child.reshape(-1,3),child.mean(1)]);pts=np.unique(np.round(pts,5),axis=0)
  for v in pts:
   hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
   if outer>=0 and abs(v[1])>=outer-.05 or bottom<1e8 and v[2]<=bottom+.05:reason='raw/final directional surface';break
 if reason:protected.append({'root':root,'kind':k,'reason':reason})
 else:removable.append(root);stats[k]+=1
keep=~np.isin(parents,removable);res=[]
for deg,(T,W) in pose_data.items():
 for name,A in [('body',T),('wheel',W)]:
  lo=A.min((0,1));hi=A.max((0,1));ix=np.flatnonzero(keep&np.all(G.max(1)>=lo,1)&np.all(G.min(1)<=hi,1));pairs=TriangleHash(G[ix],3.).intersection_pairs(A);counts=collections.Counter(int(kind[ix[j]])for i,j in pairs);res.append({'angle':deg,'component':name,'remaining_pairs':len(pairs),'by_kind':dict(counts)});print('retained',deg,name,dict(counts),flush=True)
import hashlib
out={'source_fto_sha256':hashlib.sha256((native/f'formula-team-origin-export.{slot:02d}.bin').read_bytes()).hexdigest(),'source_total_raw':x['totalraw'],'source_total_final':x['totalfinal'],'scope':'RB source-only feasibility of removing WHOLE colliding raw roots with sampled raw/final lateral and underside exterior protection; no native/source mutation, no closed cavity or support proof','slot':slot,'wheel_x':wx,'wheel_z':wz,'elbow_pole_deg':pole,'knee_inward_deg':KneeInward,'initial':rows,'removable_root_count':len(removable),'removable_roots':removable,'removable_by_kind':dict(stats),'protected_roots':protected,'removed_final_faces':int((~keep).sum()),'remaining':res,'seconds':time.monotonic()-start}
stem='rb' if slot==4 else f'team{slot//2:02d}'
suffix=f'-operator-cavity-ancestry-w{wx:.2f}-z{wz:.2f}-e{pole:.1f}-k{KneeInward:.1f}-screen.json' if '--wheel-x' in sys.argv or '--knee' in sys.argv else ('-operator-cavity-ancestry-knee4-screen.json' if KneeInward else '-operator-cavity-ancestry-screen.json')
if FootZ or FootX:suffix=suffix.replace('-screen.json',f'-fx{FootX:.2f}-fz{FootZ:.2f}-screen.json')
out['foot_x']=FootX;out['foot_z']=FootZ
(q/(stem+suffix)).write_text(json.dumps(out,indent=2));print('elapsed',round(time.monotonic()-start,2),'removable',len(removable),'protected',len(protected))

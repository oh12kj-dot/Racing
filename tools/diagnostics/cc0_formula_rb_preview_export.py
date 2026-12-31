"""Private RB pose/lining bundle from measured source candidate; no asset change."""
from pathlib import Path
import ast,sys,json,hashlib,struct,numpy as np
p=Path('target/driver-redesign-20261229');sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics'];s=Path('tools/diagnostics/assemble_approved_f1_grip_motion.py');nodes=[]
for n in ast.parse(s.read_text(encoding='utf8')).body:
 if isinstance(n,ast.If) and 'range-candidate' in ast.unparse(n.test):continue
 if isinstance(n,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='manifest' for t in n.targets):break
 nodes.append(n)
ns={};exec(compile(ast.Module(body=nodes,type_ignores=[]),str(s),'exec'),ns);q=ns['Q'];bMCL='--mcl' in sys.argv;stem='mcl' if bMCL else 'rb';r=json.loads((q/('team00-operator-cavity-ancestry-w39.50-z56.80-e5.0-k6.0-screen.json' if bMCL else 'rb-operator-cavity-ancestry-knee4-screen.json')).read_text());assert r['protected_roots']==[] and all(x['remaining_pairs']==0 for x in r['remaining']);ns['WHEEL']=np.array([r['wheel_x'],0.,r.get('wheel_z',54.8)]);doc=json.loads((q/'approved-grip-native-replay-paddle.json').read_text());samples={}
for deg in range(-33,34,3):
 pose,qr,arms=ns['world_pose'](deg,r.get('elbow_pole_deg',20.))
 for side,sign in [('R',-1),('L',1)]:
  h,k,a=[v+'_'+side for v in ('thigh','shin','foot')];H,K,A=[pose[v][1] for v in (h,k,a)];U=ns['unit'](A-H);C=H+U*np.dot(K-H,U);Kn=C+ns['axis_rot'](U,r['knee_inward_deg']*sign)@(K-C);pose[h]=(ns['align'](K-H,Kn-H)@pose[h][0],H);pose[k]=(ns['align'](A-K,A-Kn)@pose[k][0],Kn)
 samples['rb-neutral' if deg==0 else f'rb-{deg:+03d}']={'degrees':deg,'pose':{n:dict(rotation_from_reference=np.round(a,9).tolist(),position_cm=np.round(b,9).tolist())for n,(a,b)in pose.items()}}
doc['samples']=samples;doc['source_pose_sha256']=hashlib.sha256(json.dumps(samples,sort_keys=True,separators=(',',':')).encode()).hexdigest();payload=json.dumps(doc,separators=(',',':')).encode('utf8');assert len(payload)<512*1024
fnv=lambda a:__import__('functools').reduce(lambda h,b:((h^b)*0x100000001b3)&0xffffffffffffffff,a,0xcbf29ce484222325)
(q/(stem+'-approved-grip-preview.json')).write_bytes(payload)
# Reproducible relief from paired layer and the measured delta ledger; same connectivity.
z=np.load(q/('team00-w39.50-z56.80-e5.0-k6.0-lower-liner-lining-envelope-paired-seat.npz' if bMCL else 'rb-lining-envelope-paired-seat.npz'));foam=z['seat_foam'].copy()
if not bMCL:
 rel=json.loads((q/'rb-seat-local-relief-proof.json').read_text())
 for i,d in rel['changed']:foam[i,2]-=d
vmap={1:z['rail_inner'],7:foam,8:z['seat_shell']};raw=bytearray(struct.pack('<II',0x314c4252,len(vmap)))
for i,v in vmap.items():raw+=struct.pack('<II',i,len(v))+np.asarray(v,dtype='<f8').tobytes()
(q/(stem+'-lining-preview.fcl')).write_bytes(raw)
print(json.dumps({'pose_sha':doc['source_pose_sha256'],'pose_fnv':f'{fnv(payload):016x}','pose_bytes':len(payload),'lining_fnv':f'{fnv(raw):016x}','lining_bytes':len(raw),'neutral_knees_cm':{n:samples['rb-neutral']['pose'][n]['position_cm']for n in('shin_R','shin_L')}},indent=2))

"""V20 regrasp endpoint screen using independently calibrated real rim FK.
No prior fixed-grip optimization rerun. One contact station per input case.
A true endpoint pass is required before any release corridor/seat design.
"""
from gt3_v20_simultaneous_solver import *
from road_cross_section_transfer import Solver, unpack
import hashlib
def control_frame(name):
 if name in ('revuelto','cayman'):
  file=(p/'runtime-road-approx-seven-focused-physical/cockpit.txt.car-23-1264') if name=='revuelto' else (p/'runtime-road-approx-eight-focused-physical/cockpit.txt.skin-export-car-13-600')
  log=file.read_text();Q,_,_=parse_pose(log,r);return Q,vector(log,'wheel'),file
 if name=='ion':
  lo=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());return axis_rot([1,0,0],-50.80245474277833),np.asarray(lo['W']),p/'gt3-style4-reclined-outboard-proof.json'
 if name=='crest':
  file=p/'runtime-gt3-allpose-export/cockpit.allpose.s1-turnneg.controls.csv';cs=next(rr for rr in csv.DictReader(file.open(encoding='utf8'))if int(rr['style'])==0 and int(rr['kind'])==0);Q=Rotation.from_quat([float(cs[k])for k in ('qx','qy','qz','qw')]).as_matrix();return Q,np.array([float(cs[k])for k in ('x','y','z')]),file
 raise ValueError(name)
def local_pose(P,Q,W,side):
 return {n:(Q.T@a,Q.T@(b-W))for n,(a,b) in P.items()if n.endswith('_'+side)and n.startswith(('hand','finger','thumb'))}
def apply_grip(P,Q,W,S,local,side):
 # Rebuild elbow circle for the new independently calibrated wrist station;
 # preserve original clavicle/shoulder, upper/lower lengths and body.
 P=dict(P);r0=dict(P);world={n:(Q@a,W+Q@b)for n,(a,b)in local.items()};w='hand_'+side;u='upperarm_'+side;l='forearm_'+side;cl='clavicle_'+side
 if set(local)!=set(local_pose(P,Q,W,side)):raise ValueError('Incomplete actual hand/digit FK')
 a=P[u][1];b=P[l][1];d=P[w][1];z=world[w][1];s=unit(z-a);old=unit(d-a);dist=np.linalg.norm(z-a)
 if not abs(33.9-27.2)<dist<33.9+27.2:raise ValueError(f'New wrist beyond exact initial shoulder reach: {dist:.4f}')
 L1,L2=33.9,27.2;proj=(L1**2-L2**2+dist**2)/(2*dist);radius=np.sqrt(L1**2-proj**2);pole=unit((b-a)-old*np.dot(b-a,old));pole=align(old,s)@pole;bn=a+s*proj+pole*radius
 P[u]=(align(b-a,bn-a)@P[u][0],a);P[l]=(align(d-b,z-bn)@P[l][0],bn);P.update(world)
 # preserve fixed peer and lower (both world position and reference delta).
 for n in r0:
  if n.startswith(('pelvis','thigh','shin','foot'))or n.endswith('_'+('L'if side=='R'else'R'))and n.startswith(('hand','finger','thumb')):
   assert np.array_equal(P[n][0],r0[n][0])and np.array_equal(P[n][1],r0[n][1]),n
 return P,dict(wrist_delta_cm=float(np.linalg.norm(z-d)),seed_elbow=angle(a-bn,z-bn),new_wrist_cm=z.tolist())
def get_hand(file,side):
 data=json.loads(file.read_text())
 if 'results' in data:
  viable=[q for q in data['results'] if q.get('score')==[0,0,0]]
  if len(viable)!=1:raise ValueError('Expected one source-certified alternate station')
  h=viable[0]['hand']
 elif 'result' in data:h=data['result']['hand']
 else:h=data.get('hand') or data.get('hands',{}).get(side) or data
 return unpack(h)
def run(name,side,file):
 P,geo,meta=pose_source(name);Q,W,source=control_frame(name);local=(geo['wheel']-W)@Q;S=Solver(m,local);peer='L'if side=='R'else'R';n0=get_hand(file,side);old=local_pose(P,Q,W,side);other=local_pose(P,Q,W,peer)
 checks={}
 for label,d,s in [('original',old,side),('peer',other,peer),('new',n0,side)]:
  stats=S.stats(d,s);checks[label]=dict(score=list(S.score(stats)),contacts={k:float(v['min_gap_cm'])for k,v in stats['contacts'].items()},crossings=stats.get('wheel_crossings'),self0=stats.get('self'))
 print('CONTACT',name,side,checks,flush=True)
 if checks['new']['score']!=[0,0,0]or checks['peer']['score']!=[0,0,0]:
  return dict(name=name,side=side,status='REJECT rim exact station / peer',checks=checks)
 N,seed=apply_grip(P,Q,W,S,n0,side);meta.update(regrasp_side=side,station_path=str(file),station_sha=hashlib.sha256(file.read_bytes()).hexdigest(),actual_control_source=str(source),exact_hand_checks=checks,seed=seed)
 pr=Problem(name+'-regrasp-'+side,N,geo,meta)
 outcome=pr.solve();c=outcome['active_contact_refinement']['candidate'];seats={'Cmesh','Bmesh','Cushion','Back','Head','Hmesh','Base','mounts','BaseRails','FloorTracks','UpperBridge'}
 hard={k:v for k,v in c['hard'].items()if k not in seats};seat={k:v for k,v in c['hard'].items()if k in seats}
 ok=all(c['self_depth'][s]['max_depth_cm']<=.3 for s in 'RL')and not c['opposite_arm']and not c['leg_leg']and not any(hard.values())
 outcome.update(status='ARM/TORSO ENDPOINT CANDIDATE (seat/path/full retained geometry unverified)'if ok else 'REJECT',exact_rim_checks=checks,hard_endpoint=hard,seat_endpoint=seat,source_wrist_peer_invariant=True)
 print('REGRASP ENDPOINT',name,side,outcome['status'],c['self_depth'],hard,seat,flush=True)
 return outcome
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--case',action='append',nargs=3,required=True,metavar=('NAME','SIDE','FK_JSON'));a=ap.parse_args()
 for name,side,file in a.case:
  try:q=run(name,side,Path(file))
  except Exception as e:
   import traceback;traceback.print_exc();q=dict(name=name,side=side,status='REJECT input/geometry',reason=str(e))
  (p/f'v20-regrasp-{name}-{side}-endpoint-proof.json').write_text(json.dumps(q,indent=2))
if __name__=='__main__':main()



"""R8 visual brake/gas transfer: heel-supported withdrawal before lateral move.
Exact active and adjacent pad collision tests across independent source travel
fractions. This is a deterministic geometric path in transfer progress; actual
transition timing, knee/cabin geometry and UE rendering remain separate.
"""
from road_exact_pedal_face_fit import *
def smooth(t):t=np.clip(t,0,1);return t*t*(3-2*t)
def transfer(A,B,u,safe):
 # A = throttle, B = brake. A reverse transition follows the same curve.
 if u<.25:return np.array([A[0]+(safe-A[0])*smooth(u/.25),A[1],A[2]])
 if u<.75:return np.array([safe,A[1]+(B[1]-A[1])*smooth((u-.25)/.50),A[2]])
 return np.array([safe+(B[0]-safe)*smooth((u-.75)/.25),B[1],B[2]])
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--family',type=int,default=5);ap.add_argument('--input',type=Path);ap.add_argument('--out',type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];boot='foot_L';rel=m.vertices[dom==boot]-m.rest[boot];tri=m.triangles[np.all(dom[m.triangles]==boot,axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);tv=m.vertices[ids]-m.rest[boot];f=fits[a.family];_,parts=load_export(wp/f'cockpit.txt.fit-export.{a.family:02}.bin');data=json.loads((a.input or wp/'exact-road-pedal-travel-priority-v17.json').read_text());r8=next(x for x in data['results'] if x['family_id']==a.family);P={x['pedal']:x for x in r8['pedals']};floor=f['floor'];z=floor+.15-rel[:,2].min();rows=[];start=time.monotonic();safe=min(P[k]['neutral']['ankle_cm'][0] for k in (1,2))-.75
 for b in (0.,.5,1.):
  for g in (0.,.5,1.):
   operators={};faces={};hashes={};anchors={}
   for k,t in ((1,b),(2,g)):
    centre,half,pivot=nominal(f,k);src=parts[9+k];mask=(abs(src.mean(1)[:,1]-centre[1])<=half[1]+.7)&(abs(src.mean(1)[:,2]-centre[2])<=half[2]+.7);Q=rot_y((8. if centre[2]>pivot[2] else -12.)*t);op=pivot+(src-pivot)@Q.T;operators[k]=op;faces[k]=op[mask];hashes[k]=TriangleHash(op,cell=2.);anchors[k]=(1-t)*np.array(P[k]['neutral']['ankle_cm'])+t*np.array(P[k]['full']['ankle_cm']);anchors[k][2]=z
   for u in np.linspace(0,1,41):
    A=transfer(anchors[2],anchors[1],u,safe);v=rel+A;t=tv[ix]+A;hit={k:len(q.intersection_pairs(t)) for k,q in hashes.items()};gaps={k:float(point_surface_dist(v,faces[k]).min()) for k in (1,2)};rows.append(dict(brake=b,gas=g,progress=float(u),ankle_cm=A.tolist(),crossings=hit,gap_cm=gaps,heel_gap_cm=float(v[rel[:,0]<=10,2].min()-floor),intended_contact=2 if u==0 else 1 if u==1 else None))
 bad=[x for x in rows if any(x['crossings'].values())];middle=[x for x in rows if .25<=x['progress']<=.75];ends=[x for x in rows if x['intended_contact']];out=dict(safe_ankle_x_cm=safe,phase_boundaries=[0,.25,.75,1],samples=rows,pass_path=not bad,max_crossings=max(sum(r['crossings'].values()) for r in rows),min_middle_clearance_cm=min(min(r['gap_cm'].values()) for r in middle),max_end_contact_gap_cm=max(r['gap_cm'][r['intended_contact']] for r in ends),heel_gap_max_cm=max(r['heel_gap_cm'] for r in rows),seconds=time.monotonic()-start,limitations='Actual source pedal geometry and right boot only. No temporal filter, knee, cabin, floor ray or actual driver motion proof. Do not mark middle transfer as active pedal hold.')
 with (a.out or wp/'exact-r8-pedal-transfer-v17.json').open('x',encoding='utf8') as f:json.dump(out,f,indent=2)
 print({k:v for k,v in out.items() if k!='samples'});print('bad first',bad[:5])
if __name__=='__main__':main()
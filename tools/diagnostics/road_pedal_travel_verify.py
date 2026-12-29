"""Verify interpolated exact pedal anchors over 21 actual hinge travel fractions.
Recompute ankle Z from actual boot support, preserve physical floor/heel. A
small constant rearward margin is selected only by exact full skin/pedal tests.
No runtime edits or body/leg/cabin proof.
"""
from road_exact_pedal_face_fit import *

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--input',required=True,type=Path);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--families',nargs='+',type=int);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];data=json.loads(a.input.read_text());out=[];start=time.monotonic()
 for car in data['results']:
  id=car['family_id'];
  if a.families is not None and id not in a.families:continue
  f=fits[id];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');pedals=[]
  for k in (0,1,2):
   rr=[x for x in car['results'] if x['pedal']==k];
   if len(rr)!=2 or not all(x['pass_active_contact'] for x in rr):continue
   lo,hi=rr;side='R' if k==0 else 'L';boot='foot_'+side;rel=m.vertices[dom==boot]-m.rest[boot];tri=m.triangles[np.all(dom[m.triangles]==boot,axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);tv=m.vertices[ids]-m.rest[boot];source=parts[9+k];centre,half,pivot=nominal(f,k);mask=(abs(source.mean(1)[:,1]-centre[1])<=half[1]+.7)&(abs(source.mean(1)[:,2]-centre[2])<=half[2]+.7);others=[parts[j] for j in (9,10,11) if j in parts and j!=9+k];other=TriangleHash(np.concatenate(others),cell=3.) if others else None;floor=lo['floor_cm'];samples=[]
   for t in np.linspace(0,1,21):
    pitch=(1-t)*lo['calibrated']['pitch_deg']+t*hi['calibrated']['pitch_deg'];R=rot_y(-pitch);v=rel@R.T;A=(1-t)*np.array(lo['calibrated']['ankle_cm'])+t*np.array(hi['calibrated']['ankle_cm']);A[2]=floor+.15-v[:,2].min();Q=rot_y((8. if centre[2]>pivot[2] else -12.)*t);op=pivot+(source-pivot)@Q.T;face=op[mask];samples.append((t,pitch,A,v,(tv@R.T)[ix],op,face,TriangleHash(op,cell=2.)))
   candidates=[]
   for retreat in (0.,.05,.10,.15,.20):
    rows=[]
    for t,pitch,A,v,tv0,op,face,h in samples:
     A=A-np.array([retreat,0.,0.]);w=v+A;tr=tv0+A;gap=float(point_surface_dist(w,face).min());active=len(h.intersection_pairs(tr));adj=len(other.intersection_pairs(tr)) if other else 0;heel=float(w[rel[:,0]<=10,2].min()-floor);rows.append(dict(travel=float(t),pitch_deg=float(pitch),ankle_cm=A.tolist(),gap_cm=gap,active_cross=active,adjacent_cross=adj,heel_gap_cm=heel))
    score=(max(x['active_cross']+x['adjacent_cross'] for x in rows),max(x['gap_cm'] for x in rows),max(x['heel_gap_cm'] for x in rows));ok=score[0]==0 and score[1]<=.30 and score[2]<=.8;candidates.append(dict(retreat_cm=retreat,score=score,pass_travel=ok,rows=rows));
    if ok:break
   best=min(candidates,key=lambda x:(not x['pass_travel'],x['score']));pedals.append(dict(pedal=k,side=side,pass_travel=best['pass_travel'],retreat_cm=best['retreat_cm'],neutral=best['rows'][0],full=best['rows'][-1],score=best['score'],samples=best['rows']));print(car['family'],k,'PASS',best['pass_travel'],'retreat',best['retreat_cm'],'score',best['score'],flush=True)
  out.append(dict(family=car['family'],family_id=id,pedals=pedals))
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='21 actual hinge fractions, calibrated ankle/pitch interpolation; no UE/leg/cabin/dynamic pedal switching proof.'),f,indent=2)
if __name__=='__main__':main()
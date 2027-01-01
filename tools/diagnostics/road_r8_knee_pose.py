"""Exact R8 low-seat candidate knee plane only; no control or body resize."""
from road_roof_seat_pose import *

def main():
 p=argparse.ArgumentParser();p.add_argument('--out',type=Path,required=True);a=p.parse_args();root=Path(__file__).resolve().parents[2];work=root/'target/driver-redesign-20261229';base=work/'runtime-road-v2-fit-export-null';m=load_v15(work/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[5];_,parts=load_export(base/'cockpit.txt.fit-export.05.bin');r=next(x for x in json.loads((work/'road-roof-seat-audit-v2.json').read_text()) if x['family']==5);cand=next(x for x in r['best'] if x['translation_x_cm']==16 and x['recline_deg']==5 and x['head_pitch_deg']==0 and x['gaps_cm']['trim']>.3);prof=load_profile(base,5);v,t,h,poses=test_candidate(f,parts,m,prof,cand,geometry_only=True);rest=m.rest;side='L';leg=[n+'_'+side for n in ('thigh','shin','foot')];hip,knee,ankle=[poses[n][1] for n in leg];span=unit(ankle-hip);hard=TriangleHash(merged(parts,(1,2,3)),cell=5);wheel_local=(parts[7]-f['wheel'])@rot_y(14.);out=[]
 for theta in (0,-5,5,-10,10,-15,15,-20,20,-25,25):
  ps=dict(poses);k=hip+axis_rot(span,theta)@(knee-hip);ps[leg[0]]=(align(rest[leg[1]]-rest[leg[0]],k-hip),hip);ps[leg[1]]=(align(rest[leg[2]]-rest[leg[1]],ankle-k),k);v0=deform_skin(m,ps);t0=v0[m.triangles];counts={}
  # Wheel turn rotates hands, so only leg/body non-hand triangles measured
  names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];mask=np.any(np.isin(dom[m.triangles],['thigh_L','shin_L','foot_L','thigh_R','shin_R','foot_R']),axis=1);legtris=t0[mask]
  for roll in (0.,-30.,30.):
   Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wt=wheel_local@Q.T+f['wheel'];counts[str(roll)]=len(TriangleHash(wt,cell=3).intersection_pairs(legtris))
  counts['hard']=len(hard.intersection_pairs(t0));rec=dict(theta=theta,knee=k.tolist(),counts=counts);out.append(rec);print(rec,flush=True)
  if all(x==0 for x in counts.values()):break
 with a.out.open('x',encoding='utf8') as w:json.dump(dict(candidate=cand,tests=out),w,indent=2)
if __name__=='__main__':main()

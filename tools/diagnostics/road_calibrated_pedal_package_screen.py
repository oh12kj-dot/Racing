"""Road remaining neutral geometry using exact calibrated pedal endpoints.
No pedal hardware movement, no driver scaling. Check both actual brake/gas
and parked foot independently, static sampled wheel -30/0/+30.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');m=load_v15(p/'driver-crest-v17-anatomical.glb');rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];out=[]
 for i in (9,11,12,15):
  f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');prof=load_profile(base,i);H=np.array([-22.,-35.,42.85] if i==9 else [-9.,-37.,40.35]);tilt=15 if i in (9,11) else 25;model=load_v15(p/'driver-crest-v17-mc20-pad.glb') if i==12 else m;rest=model.rest; q=test_candidate(f,parts,model,prof,{'pelvis_cm':H.tolist(),'recline_deg':tilt},geometry_only=True)
  if isinstance(q,dict):print(NAMES[i],q,flush=True);continue
  _,_,_,pose=q;names=np.array(model.names);hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f['wheel'])@rot_y(14);wh=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],cell=2.5) for a in (-30.,0.,30.)];cases=[]
  for side,pedal in [('R',None),('L',1),('L',2)]:
   leg=[n+'_'+side for n in ('thigh','shin','foot')];a,b,c=leg;hip=pose[a][1];cal=next((v for v in rows if v['family_id']==i and v['pedal']==pedal),None);ank=pose[c][1] if cal is None else np.array(cal['neutral_ankle_cm']);boot=pose[c][0] if cal is None else rot_y(-cal['neutral_pitch_deg']);pole=np.array([0.,-.12 if side=='R' else .12,1.]);sol=chain(hip,ank,pole,43.5,43.)
   if sol is None:cases.append(dict(side=side,pedal=pedal,reason='reach'));continue
   knee,ang=sol;uu=unit(ank-hip);weight=np.sum(np.isin(names[model.joints],leg)*model.weights,axis=1)>.9999;tri=model.triangles[np.all(weight[model.triangles],axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);opts=[]
   for theta in (0.,5.,10.,15.,20.,25.) if side=='R' else (0.,-5.,-10.,-15.,-20.,-25.):
    k=hip+axis_rot(uu,theta)@(knee-hip);ps=dict(pose);ps[a]=(align(rest[b]-rest[a],k-hip),hip);ps[b]=(align(rest[c]-rest[b],ank-k),k);ps[c]=(boot,ank);t=skin_subset(model,ids,ps)[ix];rec=dict(theta=theta,wheel=[int(len(g.intersection_pairs(t))) for g in wh],hard=int(len(hard.intersection_pairs(t))),knee=k.tolist(),ankle=ank.tolist(),knee_angle=ang);opts.append(rec)
   cases.append(dict(side=side,pedal=pedal,candidates=opts));print(NAMES[i],side,pedal,[(x['theta'],x['wheel'],x['hard']) for x in opts],flush=True)
  out.append(dict(family=NAMES[i],H=H.tolist(),tilt=tilt,cases=cases))
 with (p/'road-calibrated-pedal-package-screen.json').open('x') as o:json.dump(dict(results=out,limitations='Exact neutral endpoint only. Full travel flags false for tested families; parked foot estimated, no deadpedal claim; no seat generation or runtime approval.'),o,indent=2)
if __name__=='__main__':main()

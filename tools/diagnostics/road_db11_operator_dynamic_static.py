"""DB11 exact candidate with actual unchanged calibrated pedal/hand geometry.
New adult H and only 2cm telescopic wheel change. Test signed wheel extremes,
active endpoint legs and every current hard component; save static body skin
for independent real-style seat design only on pass.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';fresh=p/'runtime-road-seat-supercar-rfit-current';base=p/'runtime-road-v2-fit-export-null';f0=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[11];_,parts=load_export(fresh/'cockpit.txt.fit-export.11.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;prof=load_profile(base,11);h=np.array([-21.,-37.,40.35]);f=dict(f0);f['wheel']=f0['wheel']+np.array([-2.,0.,0.]);C=f['wheel'];q=test_candidate(f,parts,m,prof,{'pelvis_cm':h.tolist(),'recline_deg':0.},geometry_only=True);assert not isinstance(q,dict);p0=q[3];hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f0['wheel'])@rot_y(14.);rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];B=np.eye(3);results=[];skins=[]
 for roll in (0.,-30.,30.):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(p0);arm=[]
  for side in ('R','L'):
   grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];options=[a for pro in (0.,5.) for pole in (-.45,-.20,.12) for a in [arm_pose(rest,side,h,B,w,wr,pro,pole,-.42)] if a is not None]
   if not options:arm.append(dict(side=side,rejected=True));continue
   a=min(options,key=lambda x:x[1]);ps.update(a[0]);ps.update(grip);arm.append(dict(side=side,elbow=a[2],wrist=a[3],root=a[4]))
  if any(x.get('rejected') for x in arm):results.append(dict(roll=roll,arm=arm));print('reject',roll,arm,flush=True);continue
  wh=TriangleHash(wl@Q.T+C,2.5)
  for pedal,st,theta in [(1,'neutral',-15.),(1,'full',-10.),(2,'neutral',-5.),(2,'full',-5.)]:
   pp=dict(ps)
   for side,angle0,k0 in [('R',5.,None),('L',theta,pedal)]:
    cal=next((x for x in rows if x['family_id']==11 and x['pedal']==k0),None);a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];ank=np.array([43.,-56.,30.419998019605714]) if cal is None else np.array(cal[st+'_ankle_cm']);boot=np.eye(3) if cal is None else rot_y(-cal[st+'_pitch_deg']);knee,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),angle0)@(knee-hip);pp[a]=(align(rest[b]-rest[a],k-hip),hip);pp[b]=(align(rest[c]-rest[b],ank-k),k);pp[c]=(boot,ank)
   v=deform_skin(m,pp);t=v[m.triangles];hits={key:g.intersection_pairs(t) for key,g in [('hard',hard),('wheel',wh)]};counts={key:len(a) for key,a in hits.items()};details={}
   for key,hit in hits.items():
    if len(hit):
     i=np.unique(hit[:,0]);u,n=np.unique(dom[m.triangles[i]],return_counts=True);details[key]=dict(bones={str(a):int(b) for a,b in zip(u,n)},bounds=[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()])
   rec=dict(roll=roll,pedal=pedal,state=st,arm=arm,counts=counts,details=details);results.append(rec);skins.append(t.astype(np.float32));print(rec,flush=True)
 ok=len(results)==12 and all(not any(x['counts'].values()) for x in results);out=dict(pass_static=ok,results=results,limitations='Static whole skin against current exact hard and wheel. Actual pedal endpoints match independent foot-only calibration, not continuous arm/regrasp/full runtime. Detached seat and wheel mount/footrest unproven.')
 with (p/'road-db11-operator-dynamic-static-proof.json').open('x') as o:json.dump(out,o,indent=2)
 if ok:np.save(p/'road-db11-operator-static-skins.npy',np.asarray(skins))
if __name__=='__main__':main()
"""Revuelto exact current RFIT arm/body/leg combined local correction.
Original hard exterior and interior unchanged; low molded seat not yet constructed.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_exact_pedal_face_fit import nominal
from road_rim_batch_fit import Solver
from road_cross_section_transfer import unpack
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[15];_,parts=load_export(fresh/'cockpit.txt.fit-export.15.bin');wp=json.loads((rf/'exact-glove-v17-revuelto-minimal-higher-left.json').read_text())['hands'];H=np.array([-9.,-37.,38.35]);B=rot_y(-25.);C=f['wheel']+[-4.,0.,3.];names=np.array(m.names);hard=TriangleHash(merged(parts,(1,2,3)),4.);wl=(parts[7]-f['wheel'])@rot_y(14.);s=Solver(m,wl);grips={side:s.stats(unpack(wp[side]),side)for side in ('R','L')};print('current exact wheel contact',[(k,s.score(v))for k,v in grips.items()],flush=True)
 if any(s.score(v)!=(0,0,0)for v in grips.values()):raise ValueError('current RFIT hand profile mismatch')
 # Neutral body and lower limb replacement from measured analytical shape.
 ff=dict(f);ff['wheel']=C;seed=test_candidate(ff,parts,m,wp,dict(pelvis_cm=H.tolist(),recline_deg=25.),geometry_only=True);ps0=seed[3];rows=json.loads((rf/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];rows=[x for x in rows if x['family_id']==15];P=np.array([43.,-56.,30.419998019605714])
 def leg_pose(side,ank,theta,boot):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=H+rest[a];k,ang=chain(hip,ank,np.array([0,-.12 if side=='R'else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),theta)@(k-hip);return {a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)}
 ps0.update(leg_pose('R',P,7.5,np.eye(3)))
 l=['thigh_L','shin_L','foot_L'];r=['thigh_R','shin_R','foot_R'];lw=np.sum(np.isin(names[m.joints],l)*m.weights,axis=1);rw=np.sum(np.isin(names[m.joints],r)*m.weights,axis=1);lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];rt=m.triangles[np.any(rw[m.triangles]>1e-6,axis=1)];uc=[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))];uw=np.sum(np.isin(names[m.joints],uc)*m.weights,axis=1);ut=m.triangles[np.all(uw[m.triangles]>.9999,axis=1)]
 # For leg-leg exclude the shared pelvis transition, which is contiguous
 # skin. Hand/arm vs legs nonadjacent exact full separated triangles.
 lonly=m.triangles[np.all(lw[m.triangles]>.9999,axis=1)];ronly=m.triangles[np.all(rw[m.triangles]>.9999,axis=1)]
 def pedals(k,t):
  c,half,piv=nominal(f,k);R=rot_y((8. if c[2]>piv[2] else -12.)*t);return TriangleHash(piv+(parts[9+k]-piv)@R.T,2.5)
 out=[];skins=[]
 for roll in(-30.,0.,30.):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(ps0);arms={}
  for side in ('R','L'):
   grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))for n,v in wp[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];a=[x for pro in(0.,5.)for pole in(-.45,-.2,.12)if(x:=arm_pose(rest,side,H,B,w,wr,pro,pole,-.42))is not None]
   if not a:out.append(dict(roll=roll,reject='arm '+side));print(out[-1],flush=True);break
   b=min(a,key=lambda x:x[1]);ps.update(b[0]);ps.update(grip);arms[side]=[b[2],b[3],b[4]]
  else:
   wh=TriangleHash(wl@Q.T+C,2.5)
   for ped in(2,1):
    row=next(x for x in rows if x['pedal']==ped)
    for st in('neutral','full'):
     pp=dict(ps);theta=-27.5 if ped==1 and st=='neutral'else -25. if ped==1 else -20.;pp.update(leg_pose('L',np.asarray(row[st+'_ankle_cm']),theta,rot_y(-row[st+'_pitch_deg'])));v=deform_skin(m,pp);t=v[m.triangles];upper=TriangleHash(v[ut],2.5);right=TriangleHash(v[ronly],2.5);counts=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),legleg=len(right.intersection_pairs(v[lonly])),arm_leftleg=len(upper.intersection_pairs(v[lt])),arm_rightleg=len(upper.intersection_pairs(v[rt])),pedal1=len(pedals(1,1. if ped==1 and st=='full'else 0.).intersection_pairs(t)),pedal2=len(pedals(2,1. if ped==2 and st=='full'else 0.).intersection_pairs(t)))
     rec=dict(roll=roll,pedal=ped,state=st,arms=arms,counts=counts);out.append(rec);skins.append(v);print(rec,flush=True)
     if any(counts.values()):break
    if any(out[-1].get('counts',{}).values()):break
  # Gate early if exact first signed event fails substantially. No repeated
  # 12 full pose suite when already structurally rejected.
  if roll==-30. and (any('reject'in z or sum(z['counts'].values()) for z in out)):break
 (p/'revuelto-combined-higher-left-wholebody-proof.json').write_text(json.dumps(out,indent=2));np.save(p/'revuelto-combined-higher-left-wholebody-skins.npy',np.array(skins))
if __name__=='__main__':main()
"""ZR1 complete exact static skin at combined corrected footwell and fixed wheel.
No runtime claims; seat & mounts are evaluated separately if full skin clears.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_exact_pedal_face_fit import nominal
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;prof=json.loads((rf/'exact-glove-v17-zr1-lower-clock-reach.json').read_text())['hands'];H=np.array([-22.,-35.,42.85]);B=rot_y(-15.);C=f['wheel'];q=test_candidate(f,parts,m,prof,dict(pelvis_cm=H.tolist(),recline_deg=15.),geometry_only=True);base=q[3];dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];rows=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0]['pedals'];park=json.loads((p/'zr1-deadpedal-static-screen.json').read_text());trim=np.load(p/'zr1-trim-profile-fit-part2.npy');wl=(parts[7]-C)@rot_y(14.);hard={1:TriangleHash(parts[1],4.),2:TriangleHash(trim,4.),3:TriangleHash(parts[3],4.),5:TriangleHash(parts[5],4.)}
 top=np.asarray(park['plate_top']);bot=top.copy();bot[:,2]=park['base'];plate=np.concatenate([top,bot])[[[0,2,1],[1,2,3],[4,5,6],[5,7,6],[0,1,4],[4,1,5],[1,3,5],[5,3,7],[3,2,7],[7,2,6],[2,0,6],[6,0,4]]];hard['footrest']=TriangleHash(plate,2.5)
 def leg_pose(side,ank,k,R):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hp=H+rest[a];return {a:(align(rest[b]-rest[a],k-hp),hp),b:(align(rest[c]-rest[b],ank-k),k),c:(R,ank)}
 r_ank=np.asarray(park['ankle']);hp=H+rest['thigh_R'];k,_=chain(hp,r_ank,np.array([0,-.12,1.]),43.5,43.);k=hp+axis_rot(unit(r_ank-hp),park['theta'])@(k-hp);r_pose=leg_pose('R',r_ank,k,rot_y(-park['pitch']))
 result=[];skins=[]
 for roll in (-30.,0.,30.):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(base);arms={}
  for side in ('R','L'):
   grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))for n,v in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];choices=[z for pro in (0.,5.)for pole in (-.45,-.2,.12) if (z:=arm_pose(rest,side,H,B,w,wr,pro,pole,-.42)) is not None]
   if not choices:
    print('arm reject',roll,side,flush=True);result.append(dict(roll=roll,arm_rejected=side));break
   r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip);arms[side]=dict(elbow=r[2],wrist=r[3],root=r[4])
  else:
   ps.update(r_pose);wh=TriangleHash(wl@Q.T+C,2.5)
   for row in rows:
    ped,tr=row['pedal'],row['travel'];peak=next(v for v in row['options'] if v['theta']==(-25. if ped==1 else -20.));pp=dict(ps);pp.update(leg_pose('L',np.asarray(row['ankle']),np.asarray(peak['knee']),np.eye(3)))
    v=deform_skin(m,pp);t=v[m.triangles];geom=dict(hard,wheel=wh)
    for k in (1,2):
     centre,half,piv=nominal(f,k);d=np.array([16.,0.,1.3 if k==1 else 2.7]);piv+=d;R=rot_y(-12.*(tr if k==ped else 0.));geom['pedal'+str(k)]=TriangleHash(piv+(parts[9+k]+d-piv)@R.T,2.5)
    counts={};details={}
    for k,g in geom.items():
     hit=g.intersection_pairs(t);counts[k]=len(hit)
     if len(hit):
      i=np.unique(hit[:,0]);u,n=np.unique(dom[m.triangles[i]],return_counts=True);details[k]=dict(bones=dict(zip(u,n.astype(int).tolist())),bounds=[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()])
    rec=dict(roll=roll,pedal=ped,travel=tr,arms=arms,counts=counts,details=details);result.append(rec);skins.append(v);print(rec,flush=True)
 (p/'zr1-fullbody-lower-clock-proof.json').write_text(json.dumps(result,indent=2));np.save(p/'zr1-fullbody-lower-clock-skins.npy',np.array(skins))
if __name__=='__main__':main()
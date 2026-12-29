"""ZR1 fixed visual steering column ergonomic adjustment.
OEM 2025 Corvette owner manual p75 confirms tilt/telescope; range not specified.
Preserve original rim/skin, actual seat/leg/pedals and anatomy.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_exact_pedal_face_fit import nominal
from road_exact_glove_fit import skin_subset
from road_zr1_lower_clock_reach_fit import arm_screen
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');H=np.array([-22.,-35.,42.85]);B=rot_y(-15.);wp=json.loads((rf/'exact-glove-v17-zr1-lower-clock-reach.json').read_text())['hands'];base=test_candidate(f,parts,m,wp,dict(pelvis_cm=H.tolist(),recline_deg=15.),geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];V=np.load(p/'zr1-fullbody-lower-clock-skins.npy');data=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0];park=json.loads((p/'zr1-deadpedal-static-screen.json').read_text());trim=np.load(p/'zr1-trim-profile-fit-part2.npy');wl=(parts[7]-f['wheel'])@rot_y(14.);hard=TriangleHash(np.concatenate([parts[1],trim,parts[3]]),4.)
 src=(p/'RoadZR1MoldedSeatCandidate.inl').read_text();seats=[]
 for k,d,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+k;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);vv,ii=closed_grid(g,d,t);seats.append(vv[ii])
 seats.append(np.load(p/'zr1-seat-support-triangles.npy'));seat=TriangleHash(np.concatenate(seats),3.)
 top=np.array(park['plate_top']);bot=top.copy();bot[:,2]=park['base'];plate=np.concatenate([top,bot])[[[0,2,1],[1,2,3],[4,5,6],[5,7,6],[0,1,4],[4,1,5],[1,3,5],[5,3,7],[3,2,7],[7,2,6],[2,0,6],[6,0,4]]];fixed=TriangleHash(np.concatenate([plate,np.load(p/'zr1-pedal-mount-and-floor-support-triangles.npy')]),2.5)
 # Reconstruct exact parked and active verified limbs; no new leg motion.
 def leg_pose(side,ank,k,R):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hp=H+rest[a];return {a:(align(rest[b]-rest[a],k-hp),hp),b:(align(rest[c]-rest[b],ank-k),k),c:(R,ank)}
 ank=np.array(park['ankle']);hp=H+rest['thigh_R'];k,_=chain(hp,ank,np.array([0,-.12,1.]),43.5,43.);k=hp+axis_rot(unit(ank-hp),10.)@(k-hp);base.update(leg_pose('R',ank,k,rot_y(-15.)))
 left=['thigh_L','shin_L','foot_L'];legs=left+['thigh_R','shin_R','foot_R'];lw=np.sum(np.isin(names[m.joints],legs)*m.weights,axis=1);lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];uw=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))])*m.weights,axis=1);ut=m.triangles[np.all(uw[m.triangles]>.9999,axis=1)]
 def ped_geom(k,travel):
  centre,half,piv=nominal(f,k);d=np.array([16.,0.,1.3 if k==1 else 2.7]);piv+=d;R=rot_y(-12.*travel);return TriangleHash(piv+(parts[9+k]+d-piv)@R.T,2.5)
 def one(C,roll,j,full=False):
  row=data['pedals'][j];ped,tr=row['pedal'],row['travel'];opt=next(x for x in row['options']if x['theta']==(-25. if ped==1 else -20.));ps=dict(base);ps.update(leg_pose('L',np.array(row['ankle']),np.array(opt['knee']),np.eye(3)));Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);arms={}
  for s in ('R','L'):
   grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))for n,v in wp[s]['wheel_local_joints'].items()};wr,w=grip['hand_'+s];choices=[a for pro in(0.,5.)for pole in(-.45,-.2,.12)if(a:=arm_pose(rest,s,H,B,w,wr,pro,pole,-.42))is not None]
   if not choices:return dict(roll=roll,pedal=ped,travel=tr,reject='arm '+s),None
   a=min(choices,key=lambda x:x[1]);ps.update(a[0]);ps.update(grip);arms[s]=[a[2],a[3],a[4]]
  v=deform_skin(m,ps);t=v[m.triangles];leg=TriangleHash(v[lt],2.5);upper=v[ut];wh=TriangleHash(wl@Q.T+C,2.5);r=dict(roll=roll,pedal=ped,travel=tr,arms=arms,self_arm_leg=len(leg.intersection_pairs(upper)),wheel=len(wh.intersection_pairs(t)),upper_hard=len(hard.intersection_pairs(upper)),upper_seat=len(seat.intersection_pairs(upper)))
  if full:r.update(hard=len(hard.intersection_pairs(t)),seat=len(seat.intersection_pairs(t)),fixed=len(fixed.intersection_pairs(t)),pedal1=len(ped_geom(1,tr if ped==1 else 0.).intersection_pairs(t)),pedal2=len(ped_geom(2,tr if ped==2 else 0.).intersection_pairs(t)))
  return r,v
 results=[]
 for z in(2.,3.):
  C=f['wheel']+np.array([-2.,0.,z]);tests=[]
  # Gate on exact known hand/leg counterexamples before any expensive full union.
  for j in(2,0):
   r,_=one(C,-30.,j);tests.append(r);print(z,r,flush=True)
  ok=all(not any(r.get(k,0) for k in('reject','self_arm_leg','wheel','upper_hard','upper_seat'))for r in tests);results.append(dict(column_offset=[-2.,0.,z],targeted=tests,targeted_pass=ok))
  if not ok:continue
  full=[];skins=[]
  for roll in(-30.,0.,30.):
   for j in range(4):
    r,v=one(C,roll,j,True);full.append(r)
    if v is not None:skins.append(v)
    print('FULL',z,r,flush=True)
  passed=all(not any(r.get(k,0)for k in('reject','self_arm_leg','wheel','hard','seat','fixed','pedal1','pedal2'))for r in full)
  results[-1].update(full=full,static_pass=passed)
  if passed:np.save(p/'zr1-column-adjusted-fullbody-skins.npy',np.array(skins));break
 (p/'zr1-column-ergonomic-adjustment-proof.json').write_text(json.dumps(dict(results=results,reference='2025 Chevrolet Corvette Owner Manual p75 electric tilt/telescope up/down/fore/aft; OEM travel range not specified; modest fixed visual 2cm reach and 2/3cm height only.'),indent=2))
if __name__=='__main__':main()
"""Coupled adult seating package screen for ZR1/Revuelto.
OEM relative legroom / adjustability does not establish absolute H-point.
One modest whole-seat fore/aft and recline adjustment, wheel/pedals unchanged.
No source vehicle, anatomy, or seat mesh change; reject known counterexample first.
"""
from road_roof_seat_pose import *
from road_rim_batch_fit import Solver
from road_cross_section_transfer import unpack
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];results=[]
 for family,H0,H,tilt0,tilt,C,fn in [(9,[-22.,-35.,42.85],[-24.54,-35.,42.85],15.,12.,[16.,-35.,77.],'exact-glove-v17-zr1-lower-clock-reach.json'),(15,[-9.,-37.,38.35],[-13.,-37.,38.35],25.,20.,[18.,-37.,75.],'exact-glove-v17-revuelto-minimal-higher-left.json')]:
  f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[family];_,parts=load_export((rf if family==9 else fresh)/f'cockpit.txt.fit-export.{family:02}.bin');C=np.array(C);H=np.array(H);H0=np.array(H0);B=rot_y(-tilt);wp=json.loads((rf/fn).read_text())['hands'];wheel_local=(parts[7]-f['wheel'])@rot_y(14.);trim=np.load(p/'zr1-trim-profile-fit-part2.npy')if family==9 else parts[2];hardtri=np.concatenate([parts[1],trim,parts[3]]);hard=TriangleHash(hardtri,5.);floor=TriangleHash(parts[2],3.);S=Solver(m,wheel_local)
  # Wide visual steering/paddle span is distinguishable from nominal grip radius.
  wv=wheel_local.reshape(-1,3);wb=[wv.min(0).tolist(),wv.max(0).tolist()]
  # Area-weighted centre of actual Dark_Visor material triangles. All
  # visor vertices have 100% head weights; this is not pupil or OEM eye ellipse.
  tr=m.triangles[m.materials==7];vi,ii=np.unique(tr,return_inverse=True);ii=ii.reshape(-1,3)
  vv=m.vertices[tr];area=np.linalg.norm(np.cross(vv[:,1]-vv[:,0],vv[:,2]-vv[:,0]),axis=1)
  def visor(hh,R):
   ps={'neck':(np.eye(3),hh+R@rest['neck']),'head':(np.eye(3),hh+R@rest['neck']+rest['head']-rest['neck'])}
   return np.average(skin_subset(m,vi,ps)[ii].mean(1),axis=0,weights=area)
  e=visor(H,B);e0=visor(H0,rot_y(-tilt0))
  floors=[]
  for x in (H[0]-9,H[0],H[0]+9):
   for y in (H[1]-9,H[1],H[1]+9):
    q=floor.vertical_hits(x,y);q=q[(q>f['floor_min']-.5)&(q<H[2]-8)]
    if len(q):floors.append(float(q.max()))
  floor_gap=float(H[2]-10.35-max(floors))if floors else None
  if family==9:ank=np.array([43.264557941029175,-31.,32.341942617177985]);park=np.array([47.,-52.,32.55732139763221]);parkpitch=15.;parkpole=10.;pedal_pole=-20.
  else:ank=np.array([48.631900404050306,-31.,32.3526342182808]);park=np.array([43.,-56.,30.419998019605714]);parkpitch=0.;parkpole=7.5;pedal_pole=-20.
  def leg(side,A,theta,boot):
   a,b,c=[n+'_'+side for n in('thigh','shin','foot')];hp=H+rest[a];k,ang=chain(hp,A,np.array([0,-.12 if side=='R'else .12,1.]),43.5,43.);k=hp+axis_rot(unit(A-hp),theta)@(k-hp);return {a:(align(rest[b]-rest[a],k-hp),hp),b:(align(rest[c]-rest[b],A-k),k),c:(boot,A)},k,float(ang)
  ps={n:(B,H+B@rest[n])for n in('spine_lower','spine_upper','chest')};ps['pelvis']=(np.eye(3),H+rest['pelvis']);ps['neck']=(np.eye(3),H+B@rest['neck']);ps['head']=(np.eye(3),H+B@rest['neck']+rest['head']-rest['neck']);rp,rk,rang=leg('R',park,parkpole,rot_y(-parkpitch));lp,lk,lang=leg('L',ank,pedal_pole,np.eye(3));ps.update(rp);ps.update(lp)
  row=dict(family=family,H_original=H0.tolist(),H_candidate=H.tolist(),recline=[tilt0,tilt],wheel=C.tolist(),steering_assembly_local_bounds=wb,wheel_span_yz=(wv.max(0)-wv.min(0))[1:].tolist(),source_seat_x_interval=[f['seat_min'][0],f['seat_max'][0]],floor_pad_stack_cm=floor_gap,actual_visor_centroid_original=e0.tolist(),actual_visor_centroid_candidate=e.tolist(),hip_to_active_ankle_original=float(np.linalg.norm(ank-(H0+rest['thigh_L']))),hip_to_active_ankle_candidate=float(np.linalg.norm(ank-(H+rest['thigh_L']))),active_knee=lk.tolist(),active_knee_angle=lang,park_knee=rk.tolist(),park_knee_angle=rang,source_heel_position=ank.tolist(),tests=[])
  print('package',row,flush=True)
  l=['thigh_L','shin_L','foot_L'];r=['thigh_R','shin_R','foot_R'];lw=np.sum(np.isin(names[m.joints],l)*m.weights,axis=1);rw=np.sum(np.isin(names[m.joints],r)*m.weights,axis=1);lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];rt=m.triangles[np.any(rw[m.triangles]>1e-6,axis=1)];lonly=m.triangles[np.all(lw[m.triangles]>.9999,axis=1)];ronly=m.triangles[np.all(rw[m.triangles]>.9999,axis=1)];uw=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))])*m.weights,axis=1);ut=m.triangles[np.all(uw[m.triangles]>.9999,axis=1)]
  for roll in(-30.,0.,30.):
   Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);pp=dict(ps);arms={}
   for side in('R','L'):
    grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))for n,v in wp[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];choices=[a for pro in(0.,5.)for pole in(-.45,-.2,.12)if(a:=arm_pose(rest,side,H,B,w,wr,pro,pole,-.42))is not None]
    if not choices:row['tests'].append(dict(roll=roll,reject='arm '+side));print(row['tests'][-1],flush=True);break
    a=min(choices,key=lambda q:q[1]);pp.update(a[0]);pp.update(grip);arms[side]=[a[2],a[3],a[4]]
   else:
    v=deform_skin(m,pp);t=v[m.triangles];uv=TriangleHash(v[ut],2.5);wv0=TriangleHash(wheel_local@Q.T+C,2.5);rleg=TriangleHash(v[ronly],2.5);c=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wv0.intersection_pairs(t)),arm_Lleg=len(uv.intersection_pairs(v[lt])),arm_Rleg=len(uv.intersection_pairs(v[rt])),legleg=len(rleg.intersection_pairs(v[lonly])))
    head=v[dom=='head'];bins={}
    for q in head:
     k=tuple(np.floor(q[:2]/2.5).astype(int))
     if k not in bins or q[2]>bins[k][2]:bins[k]=q
    gaps=[]
    for q in bins.values():
     z=hard.vertical_hits(q[0],q[1]);z=z[z>=q[2]-.5]
     if len(z):gaps.append(float(min(z)-q[2]))
    rec=dict(roll=roll,arms=arms,counts=c,helmet_high_cm=float(head[:,2].max()),helmet_sample_roof_gap_min=min(gaps,default=None),roof_samples=len(gaps));row['tests'].append(rec);print(rec,flush=True)
   # Stop at decisive known gas neutral self fail or hard/arm issue.
   if row['tests'][-1].get('reject') or any(row['tests'][-1].get('counts',{}).values()):break
  results.append(row)
 (p/'road-coupled-seating-package-screen.json').write_text(json.dumps(dict(results=results,limitations='One coupled seat H/recline candidate per car; OEM only relative seat/cabin gains and qualitative adjustability, no absolute H-point/column ranges; no new seat material, no runtime or source change. Dark_Visor material (7) area-weighted exact posed visor centroid, not pupil or OEM eye ellipse.'),indent=2))
if __name__=='__main__':main()
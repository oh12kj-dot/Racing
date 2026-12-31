"""GR86 actual H-hold frame reach, bounded lumbar lean (no hand rescale)."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[8];rest=m.rest;wp=json.loads((rf/'exact-glove-v17-gr86-batch.json').read_text())['hands'];kp=json.loads((rf/'exact-glove-v17-gr86-knob-reuse.json').read_text())['knob_local_joints'];_,parts=load_export(rf/'cockpit.txt.fit-export.08.bin')
 q0,actual,err=parse_pose((p/'runtime-road-r8-gr86-v17/cockpit.txt.gr86-neutral').read_text(),rest);assert err<.01
 h=np.array([-24.,37.,53.0885]);R=rot_y(-30.);pivot=R@rest['spine_lower'];base=np.array([1.1,0.,-10.]);u=np.array([.281-1.1,-4.1,0.]);u[2]=np.sqrt(np.dot(base,base)-np.dot(u,u));KQ=align(-base,u);KC=f['selector']+base+u;wheel_local=(parts[7]-f['wheel'])@rot_y(14.);knob_local=parts[8]-f['selector'];out=[]
 # Original hard trim includes removed 663 intersections; only head/upper
 # body exact screen to avoid mistaking unchanged old footwell for failure.
 names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 sel=~np.any(np.isin(dom[m.triangles],['thigh_L','thigh_R','shin_L','shin_R','foot_L','foot_R']),axis=1)
 hard=TriangleHash(merged(parts,(1,2,3)),cell=5.)
 for lean in (3.,5.,7.,9.):
  B=rot_y(lean)@R;hp=h+pivot-B@rest['spine_lower'];upper=lambda n:hp+B@rest[n];ps=dict(actual);ps['pelvis']=(np.eye(3),h+rest['pelvis'])
  for n in ('spine_lower','spine_upper','chest'):ps[n]=(B,upper(n))
  ps['neck']=(np.eye(3),upper('neck'));ps['head']=(np.eye(3),upper('neck')+rest['head']-rest['neck']);arms=[]
  for side in ('R','L'):
   if side=='R':j,q,c=kp,KQ,KC
   else:j,q,c=wp[side]['wheel_local_joints'],q0,f['wheel']
   grip={n:(q@np.array(v['rotation_from_reference']),c+q@np.array(v['position_cm'])) for n,v in j.items()};wr,w=grip['hand_'+side];choices=[]
   for pro in (0.,5.,8.):
    if side=='L' and pro>5:continue
    for pole in (-.45,-.2,.12):
     a=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
     if a is not None:choices.append(a)
   if not choices:break
   r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip);arms.append([r[2],r[3]])
  if len(arms)!=2:out.append(dict(lean=lean,fail='arm'));continue
  tri=deform_skin(m,ps)[m.triangles][sel];counts=dict(hard=len(hard.intersection_pairs(tri)),wheel=len(TriangleHash(wheel_local@q0.T+f['wheel'],cell=5.).intersection_pairs(tri)),knob=len(TriangleHash(knob_local@KQ.T+KC,cell=5.).intersection_pairs(tri)))
  out.append(dict(lean=lean,arms=arms,upperbody=counts))
 print(out,flush=True);(p/'gr86-shift-lean-screen.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

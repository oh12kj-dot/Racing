"""R8 steering height/depth adjustment screen using real neutral/peak bones.
Audi literature: +/-30 mm adjustment. Preserve wheel-local glove, actual ankles,
adult limbs, visual car geometry, simulation. Exact runtime confirmation required.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_r8_knee_plane import seat_mesh
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[5];rest=m.rest;wp=load_profile(rf,5);_,parts=load_export(rf/'cockpit.txt.fit-export.05.bin');c=json.loads((p/'road-r8-knee-pose-v2.json').read_text())['candidate'];_,_,h,neutral=test_candidate(f,parts,m,wp,c,geometry_only=True)
 source=root/'ue/Source/RaceSpectator/RoadR8LowSeat.inl'
 geom={k:TriangleHash(v,cell=5.) for k,v in [('hard',merged(parts,(1,2,3))),('cushion',seat_mesh(source,'Cushion')),('back',seat_mesh(source,'Back'))]}
 wheel_local=(parts[7]-f['wheel'])@rot_y(14.);results=[];cases=[]
 for tag in ('neutral','turn'):
  Q,actual,err=parse_pose((p/'runtime-road-r8-loaded-back'/f'cockpit.txt.r8-{tag}').read_text(),rest);assert err<.01
  B=actual['clavicle_R'][0];assert np.max(np.abs(B-actual['clavicle_L'][0]))<.002
  R=rot_y(-c['recline_deg']);hp=h+R@rest['spine_lower']-B@rest['spine_lower'];upper=lambda n:hp+B@rest[n];ps=dict(neutral)
  for n in ('spine_lower','spine_upper','chest'):ps[n]=(B,upper(n))
  ps['neck']=(np.eye(3),upper('neck'));ps['head']=(np.eye(3),upper('neck')+rest['head']-rest['neck']);ps.update(actual)
  cases.append((tag,Q,ps,B,hp))
 # First test only the 2-3cm upward geometry; no arbitrary fit change.
 for dx,dz in ((0.,0.),(0.,2.),(0.,3.),(1.,3.),(-1.,3.)):
  rr=[]
  for tag,Q,original,B,hp in cases:
   ps=dict(original);C=f['wheel']+np.array([dx,0.,dz]);arms=[]
   for side in ('R','L'):
    grip={n:(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm'])) for n,v in wp[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];choices=[]
    for pro in (0.,5.):
     for pole in (-.45,-.2,.12):
      r=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
      if r is not None:choices.append(r)
    if not choices:break
    r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip);arms.append([r[2],r[3]])
   if len(arms)!=2:rr.append(dict(tag=tag,fail='arm'));continue
   v=deform_skin(m,ps);tri=v[m.triangles];wc=wheel_local@Q.T+C;counts={k:len(g.intersection_pairs(tri)) for k,g in geom.items()};counts['wheel']=len(TriangleHash(wc,cell=5.).intersection_pairs(tri))
   rr.append(dict(tag=tag,arms=arms,counts=counts))
  results.append(dict(dx=dx,dz=dz,results=rr));print(results[-1],flush=True)
 (p/'r8-wheel-column-exact.json').write_text(json.dumps(results,indent=2))
if __name__=='__main__':main()

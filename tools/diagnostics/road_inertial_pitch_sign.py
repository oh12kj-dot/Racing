"""Reconstruct actual Road torso from both clavicles and test inertial pitch sign.
Actual acceleration drives Road old UE pitch wrong direction. No geometry edit.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_camaro_lowseat import closed_grid
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');res=[]
 for family,fn,prefix,h,recline,shift,cases in [
  (5,'driver-crest-v17-anatomical.glb','R8',[-14.,-36.2,38.0354936],5.,[1.,0.,3.],('r8-neutral','r8-turn','r8-brake')),
  (12,'driver-crest-v17-mc20-pad.glb','MC20',[-9.,-37.,40.35],25.,[-2.,0.,3.],('mc20-neutral','mc20-brake'))]:
  m=load_v15(p/fn);rest=m.rest;f=fits[family];h=np.array(h);wp=load_profile(rf,family);_,parts=load_export(rf/f'cockpit.txt.fit-export.{family:02}.bin')
  src=(root/f'ue/Source/RaceSpectator/Road{prefix}LowSeat.inl').read_text()
  def seat(key):
   nr,nc=map(int,re.search(prefix+key+r'Rows=(\d+), '+prefix+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(prefix+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return v[i]
  geom={k:TriangleHash(v,cell=5.) for k,v in [('hard',merged(parts,(1,2,3))),('cushion',seat('Cushion')),('back',seat('Back'))]}
  wheel_local=(parts[7]-f['wheel'])@rot_y(14.);C=f['wheel']+np.array(shift);R=rot_y(-recline);pivot=R@rest['spine_lower'];out=[]
  for tag in cases:
   path=p/('runtime-road-r8-296-pedal-mt8' if family==5 else 'runtime-road-mc20-gr86-final-samples')/f'cockpit.txt.{tag}';Q,act,err=parse_pose(path.read_text(),rest);assert err<.01
   BR,BL=act['clavicle_R'][0],act['clavicle_L'][0];opts=[]
   for pr in (0.,5.):
    for pl in (0.,5.):
     x=axis_rot(BR[:,2],-pr)@BR;y=axis_rot(BL[:,2],pl)@BL
     if np.max(np.abs(x-y))>.002:continue
     L=x@R.T;yaw=abs(np.degrees(np.arctan2(L[1,0],L[0,0])));opts.append((yaw,x))
   assert opts
   _,B=min(opts,key=lambda a:a[0]);L=B@R.T;theta=np.degrees(np.arctan2(-L[2,0],L[0,0]));rows=[]
   wheel=TriangleHash(wheel_local@Q.T+C,cell=5.)
   # Keep actual loaded torso roll, invert longitudinal pitch only; if old
   # theta positive (forward on acceleration) reduce opposite rear lean.
   for kind,q in [('old',theta),('corrected',-theta if theta<0 else -.2*theta)]:
    M=rot_y(q-theta)@B;hp=h+pivot-M@rest['spine_lower'];up=lambda n:hp+M@rest[n];ps=dict(act);ps['pelvis']=(np.eye(3),h+rest['pelvis'])
    for n in ('spine_lower','spine_upper','chest'):ps[n]=(M,up(n))
    ps['neck']=(np.eye(3),up('neck'));ps['head']=(np.eye(3),up('neck')+rest['head']-rest['neck']);arms=[]
    for side in ('R','L'):
     j=wp[side]['wheel_local_joints'];grip={n:(Q@np.array(v['rotation_from_reference']),C+Q@np.array(v['position_cm'])) for n,v in j.items()}
     if kind=='corrected':
      wr,w=grip['hand_'+side];choices=[]
      for pro in (0.,5.):
       for pole in (-.45,-.2,.12):
        a=arm_pose(rest,side,hp,M,w,wr,pro,pole,-.42)
        if a is not None:choices.append(a)
      if not choices:break
      a=min(choices,key=lambda x:x[1]);ps.update(a[0]);arms.append([a[2],a[3]])
     ps.update(grip)
    if kind=='corrected' and len(arms)!=2:rows.append(dict(kind=kind,angle=q,arm='reject'));continue
    v=deform_skin(m,ps);tri=v[m.triangles];counts={k:len(g.intersection_pairs(tri)) for k,g in geom.items()};counts['wheel']=len(wheel.intersection_pairs(tri));rows.append(dict(kind=kind,angle=q,counts=counts,arms=arms))
   out.append(dict(tag=tag,old_forward_deg=theta,rows=rows));print(out[-1],flush=True)
  res.append(dict(family=family,results=out))
 (p/'road-inertial-pitch-sign-proof.json').write_text(json.dumps(res,indent=2))
if __name__=='__main__':main()

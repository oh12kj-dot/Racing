"""296 exact column and neutral boot options against accepted current human.
Only a bounded sample, no dynamic/production approval.
"""
from road_296_column_ik import *
from road_camaro_lowseat import closed_grid
from road_knee_clearance import setup,skin_subset
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[13];rest=m.rest;wp=load_profile(rf,13);_,parts=load_export(rf/'cockpit.txt.fit-export.13.bin');log=(p/'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral').read_text()
 Q0,actual,err=parse_pose(log,rest);assert err<.01
 h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);hp=h;pose=dict(actual);up=lambda n:hp+B@rest[n]
 for n in ('spine_lower','spine_upper','chest'):pose[n]=(B,up(n))
 pose['pelvis']=(np.eye(3),h+rest['pelvis']);pose['neck']=(np.eye(3),up('neck'));pose['head']=(np.eye(3),up('neck')+rest['head']-rest['neck'])
 src=(root/'ue/Source/RaceSpectator/Road296LowSeat.inl').read_text()
 def seat(key):
  nr,nc=map(int,re.search(r'F296'+key+r'Rows=(\d+), F296'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'F296'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return v[i]
 geom={k:TriangleHash(v,cell=5.) for k,v in [('hard',merged(parts,(1,2,3))),('cushion',seat('Cushion')),('back',seat('Back'))]}
 wheel_local=(parts[7]-f['wheel'])@rot_y(14.);out=[]
 for dx,dz in ((-2.,0.),(-3.,0.)):
  rr=[]
  for roll in (-30.28,0.,30.28):
   Q=Q0@axis_rot([1.,0.,0.],roll);C=f['wheel']+np.array([dx,0.,dz]);ps=dict(pose)
   for side in ('R','L'):
    grip={n:(Q@np.array(v['rotation_from_reference']),C+Q@np.array(v['position_cm'])) for n,v in wp[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];choices=[]
    for pro in (0.,5.):
     for pole in (-.45,-.2,.12):
      a=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
      if a is not None:choices.append(a)
    r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip)
   v=deform_skin(m,ps);tri=v[m.triangles];wheel=wheel_local@Q.T+C
   counts={k:len(g.intersection_pairs(tri)) for k,g in geom.items()};counts['wheel']=len(TriangleHash(wheel,cell=5.).intersection_pairs(tri));rr.append(dict(roll=roll,counts=counts))
  out.append(dict(dx=dx,dz=dz,tests=rr));print(out[-1],flush=True)
 (p/'296-column-exact-screen.json').write_text(json.dumps(out,indent=2))
 # Exact actual pose left leg, neutral measured brake/gas, with same hips and
 # +3cm? No: only candidate column rear2cm, no artificial height change.
 ps,leg,ids,ix,geo,hh,err,ntri=setup(m,rest,parts,f,log,'L');hh['seat_cushion']=geom['cushion'];hh['seat_back']=geom['back'];hh.pop('pedal_neutral',None);h0=ps[leg[0]][1];rr=[]
 for label,ankle in [('brake0',[48.295103707,-44.3,32.352634218]),('gas0',[48.631900404,-31.,32.352634218])]:
  ankle=np.array(ankle);span=unit(ankle-h0)
  for deg in (-15.,-20.,-25.,-30.,-35.):
   k,ang=chain(h0,ankle,axis_rot(span,deg)@np.array([0.,.12,1.]),43.5,43.);a,b,d=leg;pp=dict(ps);pp[a]=(align(rest[b]-rest[a],k-h0),h0);pp[b]=(align(rest[d]-rest[b],ankle-k),k);pp[d]=(np.eye(3),ankle);tri=skin_subset(m,ids,pp)[ix];base={k:len(g.intersection_pairs(tri)) for k,g in hh.items() if k!='wheel'}
   counts=[len(TriangleHash(wheel_local@(Q0@axis_rot([1.,0.,0.],roll)).T+f['wheel']+np.array([-2.,0.,0.]),cell=5.).intersection_pairs(tri)) for roll in (-30.28,0.,30.28)]
   rr.append(dict(label=label,deg=deg,base=base,wheel=counts))
 print('calibrated neutral pedal pass', [r for r in rr if not sum(r['base'].values()) and not sum(r['wheel'])],flush=True)
 (p/'296-column-pedal-exact-screen.json').write_text(json.dumps(rr,indent=2))
if __name__=='__main__':main()

"""296 actual neutral and +/-30.28deg failed peak, bounded column/legs.
Real 296 adjustable steering rake/reach, no exact OEM range asserted.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[13];rest=m.rest;wp=load_profile(rf,13);_,parts=load_export(rf/'cockpit.txt.fit-export.13.bin')
 Q0,actual,err=parse_pose((p/'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral').read_text(),rest);assert err<.01
 h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);hp=h;rows=[]
 for dx in (0.,-1.,-2.,-3.,-4.):
  for dz in (-1.,0.,1.,2.,3.):
   worst=[];ok=True
   for roll in (-30.28,0.,30.28):
    Q=Q0@axis_rot([1.,0.,0.],roll);C=f['wheel']+np.array([dx,0.,dz]);arms=[]
    for side in ('R','L'):
     j=wp[side]['wheel_local_joints']['hand_'+side];w=C+Q@np.asarray(j['position_cm']);wr=Q@np.asarray(j['rotation_from_reference']);choices=[]
     for pro in (0.,5.):
      for pole in (-.45,-.2,.12):
       a=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
       if a is not None:choices.append(a)
     if not choices:ok=False;break
     r=min(choices,key=lambda x:x[1]);arms.append([r[2],r[3]])
    if len(arms)==2:worst.append([roll,arms])
   if ok:rows.append(dict(dx=dx,dz=dz,arms=worst,maxel=max(a[0] for _,r in worst for a in r),maxwr=max(a[1] for _,r in worst for a in r)))
 rows.sort(key=lambda x:(abs(x['dx'])+abs(x['dz']),x['maxel']))
 print('IK PASS',len(rows),rows[:4],flush=True)
 (p/'296-column-ik-screen.json').write_text(json.dumps(rows,indent=2))
if __name__=='__main__':main()

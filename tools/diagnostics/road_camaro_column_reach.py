"""Bounded Camaro reach screen. Exact operator-local V17 grips; measured wheel/knob.
GM tilt/telescope wheel, not physical control or anthropometry changes.
Checks both peak roll signs, neutral and all H-gate holds, no dynamic collision claim.
"""
from road_roof_seat_audit import *
from road_sleeve_clearance import arm_pose
def main():
    root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[10];rest=m.rest
    wp=load_profile(rf,10);kp=json.loads((rf/'exact-glove-v17-camaro-knob-reuse.json').read_text())['knob_local_joints']
    h=np.array([-48.,-37.,45.2999789]);pivot=rest['spine_lower'];r0=rot_y(14.)
    def case(dx,dz,lean,roll,gate=None):
        B=rot_y(lean if gate is not None else 0.);upper=lambda n:h+pivot+B@(rest[n]-pivot)
        qw=r0@axis_rot([1.,0.,0.],roll);wc=f['wheel']+np.array([dx,0.,dz]);choices=[]
        for side,sign in [('R',-1),('L',1)]:
            if gate is not None and side=='L':
                base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));q=align(-base,u);c=f['selector']+base+u;j=kp['hand_'+side]
            else:q=qw;c=wc;j=wp[side]['wheel_local_joints']['hand_'+side]
            wrist=c+q@np.array(j['position_cm']);wrot=q@np.array(j['rotation_from_reference']);axis=wrot@unit(rest['finger_2_1_'+side]-rest['hand_'+side]);cl=upper('clavicle_'+side);s=upper('upperarm_'+side);best=None
            for pro in (0.,5.,8.):
                S=cl+axis_rot(B@np.array([0.,0.,1.]),-sign*pro)@(s-cl)
                if pro>5 and (gate is None or side!='L' or np.linalg.norm(S-s)>2.):continue
                for pole in (-.45,-.20,.12):
                    v=bounded_chain(S,wrist,np.array([-.42,sign*pole,-1.]),33.9,27.2)
                    if v is None:continue
                    root,e,el,err=v;wr=angle(wrist-e,axis);score=wr+100*err+max(0.,el-145)*3+max(0.,20-el)*3+abs(pole+.25)*4+pro*.6
                    if best is None or score<best[0]:best=(score,el,wr,err)
            if best is None:return None
            choices.append(best)
        return [list(v[1:]) for v in choices]
    rows=[]
    for dx in (0.,-1.,-2.,-3.,-4.):
      for dz in (0.,1.,2.,3.):
       for lean in (3.,5.,7.,9.):
        tests=[dict(roll=r,gate=None,arms=case(dx,dz,lean,r)) for r in (0.,-27.,27.)]
        tests += [dict(roll=0.,gate=[x,y],arms=case(dx,dz,lean,0.,(x,y))) for x in (-2.7,0.,2.7) for y in (-4.1,0.,4.1)]
        if any(t['arms'] is None for t in tests):continue
        arms=[a for t in tests for a in t['arms']];worst=[max(x[i] for x in arms) for i in range(3)];valid=all(15.<=x[0]<=150. and x[1]<=60. and x[2]<=.3 for x in arms)
        rows.append(dict(dx=dx,dz=dz,lean=lean,pass_ik=valid,worst=worst,tests=tests))
    rows.sort(key=lambda x:(not x['pass_ik'], max(0,x['worst'][0]-150)+max(0,x['worst'][1]-60)+100*x['worst'][2],abs(x['dx'])+x['dz']+.2*abs(x['lean']-3)))
    path=p/'camaro-column-reach-audit.json';path.write_text(json.dumps(rows,indent=2))
    print('candidates',len(rows),'passing',sum(x['pass_ik'] for x in rows))
    print([{k:x[k] for k in ('dx','dz','lean','pass_ik','worst')} for x in rows[:8]])
if __name__=='__main__':main()

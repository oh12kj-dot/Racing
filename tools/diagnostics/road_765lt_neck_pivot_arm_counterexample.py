"""765LT fixed adult reach counterexample for source neck-pivot candidate."""
from road_roof_seat_pose import *

def main():
    p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[14];prof=load_profile(p/'runtime-road-v2-fit-export-null',14);H=np.array([-9.,-37.,38.35]);B=rot_y(-32.);up=lambda n:H+B@r[n];maxreach=float(np.sqrt(33.9**2+27.2**2-2*33.9*27.2*np.cos(np.deg2rad(150.))));res=[]
    for wd in ([-4,0,3],[-4,0,0]):
        C=f['wheel']+np.array(wd)
        for roll in (0.,-30.,30.):
            Q=rot_y(14.)@axis_rot([1.,0.,0.],roll)
            for side,sgn in [('R',-1),('L',1)]:
                j=prof[side]['wheel_local_joints']['hand_'+side];w=C+Q@np.asarray(j['position_cm']);wr=Q@np.asarray(j['rotation_from_reference']);cl=up('clavicle_'+side);s=up('upperarm_'+side);distance=[];options=[]
                for pro in (0.,5.):
                    sh=cl+axis_rot(B@np.array([0.,0.,1.]),-sgn*pro)@(s-cl);d=float(np.linalg.norm(w-sh));distance.append(dict(protraction_deg=pro,shoulder_cm=sh.tolist(),wrist_cm=w.tolist(),distance_cm=d,deficit_at_150deg_cm=max(0,d-maxreach),deficit_full_extension_cm=max(0,d-61.1)))
                    for pole in (-.45,-.20,.12):
                        a=arm_pose(r,side,H,B,w,wr,pro,pole,-.42)
                        if a:options.append(a)
                b=min(options,key=lambda a:a[1]) if options else None;res.append(dict(wheel_delta=wd,roll=roll,side=side,geometric_distances=distance,arm_solution=dict(elbow=b[2],wrist=b[3],root=b[4]) if b else None))
    out=dict(pelvis=H.tolist(),recline=32,head_nod=-8,upperarm_cm=33.9,forearm_cm=27.2,reach_at_150deg_cm=maxreach,fully_extended_cm=61.1,results=res,disposition='Neither documented column adjustment admits full signed 30 degree steering using current wheel profile. No whole body/seat candidate emitted; test lower-clock grip at actual rim before fitting seat.')
    (p/'road-765lt-neck-pivot-arm-reach-counterexample.json').write_text(json.dumps(out,indent=2));print('conditions',len(res),'failed',sum(x['arm_solution'] is None for x in res))
if __name__=='__main__':main()

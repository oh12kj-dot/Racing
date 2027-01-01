"""Fixed calibrated V17 wrist/digits, exact skinned sleeve vs RFIT wheel.
Only anatomically bounded elbow-plane and scapular protraction change. Static
neutral/turn samples approximate recorded body load, not actual runtime proof.
"""
from road_exact_glove_fit import *

def arm_pose(rest,side,h,body,wrist,hand_rot,pro,pole,px):
    sign=1 if side=='L' else -1;up=lambda n:h+body@rest[n];cl='clavicle_'+side;u='upperarm_'+side;l='forearm_'+side;w='hand_'+side
    RefU=unit(rest['finger_2_1_'+side]-rest[w]);RefV=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);across=hand_rot@RefV;PalmAxis=hand_rot@RefU;clroot=up(cl);s=clroot+axis_rot(body@np.array([0,0,1.]),-sign*pro)@(up(u)-clroot)
    sol=bounded_chain(s,wrist,np.array([px,sign*pole,-1.]),33.9,27.2)
    if sol is None:return None
    root,e,el,err=sol;along=unit(wrist-e);wa=angle(along,PalmAxis)
    if err>.3 or not 15<=el<=150 or wa>60:return None
    ru=align(rest[l]-rest[u],e-root);rl=align(rest[w]-rest[l],wrist-e);pp=lambda x:unit(x-along*np.dot(x,along));tw=np.clip(signed_axis(along,pp(rl@RefV),pp(across)),-70,70);rl=axis_rot(along,tw)@rl
    ha=unit(e-root);rn=ru@unit(np.cross(rest[l]-rest[u],rest[w]-rest[l]));en=unit(np.cross(e-root,wrist-e));roll=np.clip(signed_axis(ha,rn,en)-.45*tw,-45,45);ru=axis_rot(ha,roll)@ru
    pose={cl:(axis_rot(body@np.array([0,0,1.]),-sign*pro)@body,clroot),u:(ru,root),l:(rl,e)};score=wa+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6
    return pose,score,el,wa,err,tw,root,e

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wpath=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];results=[]
    for id,h,tilt,side,peak,filename in [(7,[-36,37,52.2],0,'R',31.72,'exact-glove-v17-civic-refined.json'),(0,[-24,-37,50.35],25,'L',29.03,'exact-glove-v17-supra-refined-middle.json')]:
        f=fits[id];h=np.array(h);body=rot_y(-tilt);_,parts=load_export(wpath/f'cockpit.txt.fit-export.{id:02}.bin');wheel_local=(parts[7]-f['wheel'])@rot_y(14.);hard=TriangleHash(merged(parts,(1,2,3)),cell=5.);ref=json.loads((wpath/filename).read_text())['hands'][side]['wheel_local_joints'];names=['clavicle_'+side,'upperarm_'+side,'forearm_'+side];mask=np.any(np.isin(dom[m.triangles],names),axis=1)&~np.all(np.isin(dom[m.triangles],list(ref)),axis=1);tri=m.triangles[mask];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3)
        for angle0 in (0.,-peak,peak):
            Q=rot_y(14.)@axis_rot([1.,0.,0.],angle0);wc=wheel_local@Q.T+f['wheel'];geom=TriangleHash(wc,cell=2.);base={n:(Q@np.array(v['rotation_from_reference']),f['wheel']+Q@np.array(v['position_cm'])) for n,v in ref.items()};w='hand_'+side;wrot,wrist=base[w];base.update({n:(body,h+body@rest[n]) for n in ('spine_lower','spine_upper','chest')});rows=[];baseopts=[]
            for pro in (0.,2.5,5.):
             for pole in (-.80,-.60,-.45,-.20,.0,.12,.30,.50,.70):
              for px in (-.75,-.42,-.10):
               q=arm_pose(rest,side,h,body,wrist,wrot,pro,pole,px)
               if q is None:continue
               pose,score,el,wa,err,tw,rr,e=q;ps=dict(base);ps.update(pose);v=skin_subset(m,ids,ps);st=v[ix];pairs=geom.intersection_pairs(st);count=len(pairs);r=(count,score,pro,pole,px,el,wa,err,tw,rr,e,st)
               rows.append(r)
               if pro in (0,5) and pole in (-.45,-.20,.12) and px==-.42:baseopts.append(r)
            if not rows:results.append(dict(family=NAMES[id],side=side,roll_deg=angle0,status='no feasible anatomical arm'));continue
            baseline=min(baseopts,key=lambda x:x[1]) if baseopts else None;rows.sort(key=lambda x:(x[0],x[1]));short=[]
            for r in rows[:5]:
                count,score,pro,pole,px,el,wa,err,tw,rr,e,st=r;hc=len(hard.intersection_pairs(st));short.append(dict(wheel_crossings=count,hard_crossings=hc,arm_score=score,protraction_deg=pro,pole_y=pole,pole_x=px,elbow_deg=el,wrist_deg=wa,root_error_cm=err,pronation_deg=tw,shoulder_cm=rr.tolist(),elbow_cm=e.tolist(),wheel_pair_detail=pair_detail(wc,st)))
            result=dict(family=NAMES[id],side=side,roll_deg=angle0,baseline=dict(wheel_crossings=baseline[0],score=baseline[1],protraction_deg=baseline[2],pole_y=baseline[3],pole_x=baseline[4],elbow_deg=baseline[5],wrist_deg=baseline[6],hard_crossings=len(hard.intersection_pairs(baseline[-1])),wheel_pair_detail=pair_detail(wc,baseline[-1])) if baseline else None,shortlist=short,feasible_count=len(rows));results.append(result);print(NAMES[id],side,angle0,'base',result['baseline'],'best',short[0],flush=True)
    with a.out.open('x',encoding='utf-8') as w:json.dump({'limitations':'static body load approximation, exact V17 skin and RFIT wheel/cabin; actual wheel roll signs both sampled, no runtime claim','results':results},w,indent=2)
if __name__=='__main__':main()

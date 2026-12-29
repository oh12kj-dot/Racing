"""765LT true neck-pivot + one bounded contact-first lower-clock alternative."""
from road_adjacent_clock_grip import *
from road_sleeve_clearance import arm_pose

def armcases(m,p,s,H,C,tilt):
    r=m.rest;B=rot_y(-tilt);ans=[]
    for roll in (0.,-30.,30.):
        Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);wr,w=p['hand_'+s];wr=Q@wr;w=C+Q@w;opt=[a for pro in (0.,5.) for pole in (-.45,-.20,.12) for a in [arm_pose(r,s,H,B,w,wr,pro,pole,-.42)] if a];a=min(opt,key=lambda a:a[1]) if opt else None;ans.append(dict(roll=roll,elbow=a[2],wrist=a[3],root=a[4]) if a else dict(roll=roll,failed=True))
    return ans

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[14];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.14.bin');wheel=(parts[7]-f['wheel'])@rot_y(14.);S=Solver(m,wheel);H=np.array([-9.,-37.,38.35]);C=np.array([18.,-37.,75.]);tilt=30.;src=json.loads((base/'exact-glove-v17-765lt-contact-resolved.json').read_text());out={};hands={};start=time.monotonic()
    for s in ('R','L'):
        seed=unpack(src['hands'][s]);sign=1 if s=='R' else -1;options=[];feas=[]
        for offset in (0.,15.,25.,35.,45.):
            x,delta=clock_map(seed,wheel,wheel,s,sign*offset);a=armcases(m,x,s,H,C,tilt);ok=all(not q.get('failed') for q in a);rec=dict(clock_offset_deg=sign*offset,section_delta_cm=delta.tolist(),arm=a,arm_ok=ok)
            if ok:
                stats=S.stats(x,s);score=S.score(stats);rec['grip_score']=score;feas.append((score,x,stats,rec));print(s,offset,'arm',a,'score',score,flush=True)
            else:print(s,offset,'reach rejected',flush=True)
            options.append(rec)
        if not feas:out[s]=dict(status='no feasible arm',options=options);continue
        feas.sort(key=lambda q:(q[0][0]+3*q[0][1],q[0][2],max(a['elbow'] for a in q[3]['arm'])));best=feas[0];ss=S if s=='R' else Solver(m,wheel@M)
        if best[0]!=(0,0,0):
            trial,adj=tune(ss,reflect(best[1]) if s=='L' else best[1],min(start+105,time.monotonic()+20));x=reflect(trial[1]) if s=='L' else trial[1];st=S.stats(x,s);sc=S.score(st);a=armcases(m,x,s,H,C,tilt);record=dict(best[3],tune=adj,final_score=sc,final_arm=a)
            if sc<best[0] and all(not q.get('failed') for q in a):best=sc,x,st,record
        out[s]=dict(status='PASS' if best[0]==(0,0,0) else 'no exact grip',options=options,best=best[3]);hands[s]=best[2];print(s,'best',best[0],out[s]['status'],flush=True)
    passed=all(s in hands and S.score(hands[s])==(0,0,0) for s in ('R','L'));row=dict(family='765LT',family_id=14,pelvis=H.tolist(),recline=tilt,nod=-10.,wheel=C.tolist(),geometric_pass=passed,hands=hands,details=out,limitations='Actual rim and exact glove with neutral and +/-30 source arm constraints; full body legs/self/hard and dynamic unproven.');(p/'road-765lt-lower-clock-reach-proof.json').write_text(json.dumps(row,indent=2))
    if passed:(base/'exact-glove-v17-765lt-lower-clock-reach.json').write_text(json.dumps(row,indent=2))
if __name__=='__main__':main()

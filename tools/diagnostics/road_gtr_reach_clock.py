"""GT-R recorded peak reach screen; exact wheel-local grip or nearby measured clock station.
Nissan 2024 GT-R owner manual pp208-209 confirms tilt/telescopic adjustment,
not a specific range. Screen original and modest 1/2cm rearward offsets, no
angle-cap or body/arm length changes. Fallback reported at actual frame1231.
"""
from road_adjacent_clock_grip import *

def arm(m,p,s,H,centre,peak):
    rest=m.rest;sign=-1 if s=='R' else 1;seat=np.eye(3);pivot=seat@rest['spine_lower'];U=unit(rest['finger_2_1_'+s]-rest['hand_'+s]);D,V=p['hand_'+s];cases=[]
    for roll in (0.,-peak*.5,peak*.5,-peak,peak):
        WQ=rot_y(14.)@axis_rot([1.,0.,0.],-roll);W=np.array(centre)+WQ@V;PD=WQ@D;axis=PD@U
        for pp,rr in ((0.,0.),(-1.8,-1.8),(-1.8,1.8),(1.8,-1.8),(1.8,1.8)):
            body=rot_y(-pp)@axis_rot([1.,0.,0.],-rr);upper=lambda P:H+pivot+body@(P-rest['spine_lower']);cl=upper(rest['clavicle_'+s]);sh=upper(rest['upperarm_'+s]);best=None
            for pro in (0.,5.):
                shoulder=cl+axis_rot(body@np.array([0.,0.,1.]),-sign*pro)@(sh-cl)
                for pole in (-.45,-.20,.12):
                    sol=bounded_chain(shoulder,W,np.array([-.42,sign*pole,-1.]),33.9,27.2)
                    if sol is None:continue
                    root,el,err=sol[1:];wr=angle(W-root,axis);score=wr+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6
                    if best is None or score<best[0]:best=(score,el,wr,err)
            if best is None:raise ValueError('missing arm solution')
            cases.append(dict(wheel_roll_deg=roll,body_pitch_deg=pp,body_roll_deg=rr,elbow_deg=best[1],wrist_deg=best[2],root_error_cm=best[3]))
    worst=[max(r[k] for r in cases) for k in ('elbow_deg','wrist_deg','root_error_cm')];ok=all(15<=r['elbow_deg']<=150 and r['wrist_deg']<=60 and r['root_error_cm']<=2 for r in cases);return dict(pass_bounds=ok,worst=worst,neutral=cases[0],cases=cases)

def main():
    p=Path('target/driver-redesign-20261229');wp=p/'runtime-road-v2-fit-export-null';cur=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(cur/'cockpit.txt.fit-export.06.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb',None);H=np.array([-18.,-38.,44.0355]);centre=np.array([33.,-38.,83.3]);peak=.14401*255.;src=json.loads((wp/'exact-glove-v17-gt-r-palm-constrained.json').read_text());wheel=(parts[7]-centre)@rot_y(14.);S=Solver(m,wheel);report={};start=time.monotonic()
    for side in ('R','L'):
        p0=unpack(src['hands'][side]);options=[];feasible=[];sign=1 if side=='R' else -1
        for dx in (0.,-1.,-2.):
            for theta in (0.,sign*10,sign*20,sign*30,sign*40):
                x,delta=clock_map(p0,wheel,wheel,side,theta) if theta else (p0,np.zeros(3));a=arm(m,x,side,H,centre+np.array([dx,0,0]),peak);r=dict(rearward_cm=dx,clock_deg=theta,section_delta_cm=delta.tolist(),arm=a);options.append(r)
                if a['pass_bounds']:
                    exact=S.stats(x,side);score=S.score(exact);r['hand_score']=score;feasible.append((score,x,exact,r));print(side,dx,theta,a['worst'],score,flush=True)
        print(side,'count feasible',len(feasible),flush=True)
        if not feasible:report[side]=dict(options=options,status='no arm-feasible exact station');continue
        feasible.sort(key=lambda q:(q[0][0]+3*q[0][1],q[0][2],abs(q[3]['rearward_cm']),abs(q[3]['clock_deg'])));choice=feasible[0]
        # At most two geometry-directed candidates, same bounded existing FK solver;
        # no new underlying wheel, driver geometry, or arm scoring.
        for score,x,exact,r in feasible[:2]:
            if choice[0]==(0,0,0) or time.monotonic()>start+80:break
            SS=S if side=='R' else Solver(m,wheel@M);trial,adj=tune(SS,reflect(x) if side=='L' else x,min(start+80,time.monotonic()+20));x=reflect(trial[1]) if side=='L' else trial[1];exact=S.stats(x,side);score=S.score(exact);a=arm(m,x,side,H,centre+np.array([r['rearward_cm'],0,0]),peak);r=dict(r,final_score=score,adjustments=adj,final_arm=a)
            if a['pass_bounds'] and score<choice[0]:choice=(score,x,exact,r)
        report[side]=dict(options=options,status='PASS' if choice[0]==(0,0,0) else 'no contact proof',best=choice[3],hand=choice[2],score=choice[0]);print(side,'FINAL',report[side]['status'],choice[0],choice[3]['rearward_cm'],choice[3]['clock_deg'],flush=True)
    good=all(report[s]['status']=='PASS' for s in ('R','L')) and report['R']['best']['rearward_cm']==report['L']['best']['rearward_cm'];proof=dict(family='GT-R',family_id=6,geometric_pass=good,peak_roll_deg=peak,results=report,limitations='Static exact grip and source arm screening of two-sided actual peak and bounded body lean; full arm/cabin and actual motion not yet proved. No steering/arm/body cap change.');(p/'road-gtr-reach-clock-proof.json').write_text(json.dumps(proof,indent=2))
    if good:(wp/'exact-glove-v17-gt-r-operator-clock.json').write_text(json.dumps(dict(proof,hands={s:report[s]['hand'] for s in ('R','L')}),indent=2))
if __name__=='__main__':main()

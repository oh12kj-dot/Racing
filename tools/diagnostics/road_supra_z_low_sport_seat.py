"""Supra/Z distinct real low sport-seat package screen, fixed adult and observed feet."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_gtr_operator_full_static import count

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-28.,-37.,42.35]);B=rot_y(-10.);C=np.array([4.,-37.,76.]);fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);am={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('upperarm','forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};fm={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};lm={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('thigh','shin','foot')) for n in t] for t in dt]),axis=1) for s in ('R','L')};allres=[]
    for i,n,fn in [(0,'supra','exact-glove-v17-supra-refined-middle.json'),(1,'z','exact-glove-v17-z-index-refined.json')]:
        f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');prof=json.loads((base/fn).read_text())['hands'];Q0,act,err=parse_pose((p/f'runtime-road-seat-exact-skin/cockpit.txt.skin-export-{n}-turn').read_text(),r);a0=rot_y(14.).T@Q0;peak=abs(np.degrees(np.arctan2(a0[2,1],a0[1,1])));world=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f['wheel'])@rot_y(14.);ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);nk=H+B@r['neck'];ps0['neck']=(np.eye(3),nk);ps0['head']=(np.eye(3),nk+r['head']-r['neck']);knees=[];res=[];skins=[]
        for s in ('R','L'):
            a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];ank=act[c][1];pole=act[b][1]-act[a][1];sol=chain(hip,ank,pole,43.5,43.)
            if sol is None:raise ValueError('actual ankle impossible')
            k,ang=sol;ps0[a]=(align(r[b]-r[a],k-hip),hip);ps0[b]=(align(r[c]-r[b],ank-k),k);ps0[c]=act[c];knees.append(dict(side=s,angle=ang,hip=hip.tolist(),knee=k.tolist(),ankle=ank.tolist()))
        for roll in (0.,-peak,peak):
            Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(ps0);arms=[]
            for s in ('R','L'):
                grip={k:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for k,z in prof[s]['wheel_local_joints'].items()};wr,w=grip['hand_'+s];opts=[a for pro in (0.,5.) for pole in (-.45,-.20,.12) for a in [arm_pose(r,s,H,B,w,wr,pro,pole,-.42)] if a];a=min(opts,key=lambda a:a[1]) if opts else None
                if not a:raise ValueError('arm infeasible')
                ps.update(a[0]);ps.update(grip);arms.append(dict(side=s,elbow=a[2],wrist=a[3],root=a[4]))
            v=deform_skin(m,ps);t=v[m.triangles];w=wl@Q.T+C;wheel=TriangleHash(w,2.5);hits={k:g.intersection_pairs(t) for k,g in [('hard',world),('wheel',wheel)]};counts={k:len(h) for k,h in hits.items()};details={}
            for k,h in hits.items():
                if len(h):
                    ids=np.unique(h[:,0]);u,ct=np.unique(dt[ids],return_counts=True);details[k]=dict(bones={str(a):int(b) for a,b in zip(u,ct)},bounds=[t[ids].reshape(-1,3).min(0).tolist(),t[ids].reshape(-1,3).max(0).tolist()])
            selfc={'opposite_arms':count(t[am['R']],t[am['L']]),'opposite_legs':count(t[lm['R']],t[lm['L']]),'forearmR_torso':count(t[fm['R']],t[torso]),'forearmL_torso':count(t[fm['L']],t[torso]),'arms_legs':count(t[am['R']|am['L']],t[lm['R']|lm['L']])};rec=dict(roll=roll,arm=arms,knees=knees,counts=counts,self_counts=selfc,details=details);print(n,rec,flush=True);res.append(rec);skins.append(t.astype(np.float32))
        ok=all(not any(x['counts'].values()) and not any(x['self_counts'].values()) for x in res);allres.append(dict(car=n,pass_static=ok,peak_deg=peak,body_reference_error_cm=err,results=res));
        if ok:np.save(p/f'road-{n}-low-sport-seat-static-skins.npy',np.asarray(skins))
    (p/'road-supra-z-low-sport-seat-package-proof.json').write_text(json.dumps(dict(pelvis=H.tolist(),recline=10.,wheel=C.tolist(),results=allres,limitations='Conditional visual lower molded seat/column location based actual source floor, OEM adjustments confirm type not exact travel; existing observed feet are bound to synthetic legacy pad, no actual pedal geometry. Exact wheel/hard full-body static; head neutral, no dynamic or source edits.'),indent=2))
if __name__=='__main__':main()

"""Coupled Supra/Z toe-pocket visual package, fixed adult, documented source pose options."""
from road_supra_z_toeboard_package import *

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-28.,-37.,42.35]);B=rot_y(-10.);C=np.array([4.,-37.,76.]);fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);am={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('upperarm','forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};fm={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};lm={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('thigh','shin','foot')) for n in t] for t in dt]),axis=1) for s in ('R','L')};records=[]
    for i,n,fn in [(0,'supra','exact-glove-v17-supra-refined-middle.json'),(1,'z','exact-glove-v17-z-index-refined.json')]:
        f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');prof=json.loads((base/fn).read_text())['hands'];Q,act,err=parse_pose((p/f'runtime-road-seat-exact-skin/cockpit.txt.skin-export-{n}-turn').read_text(),r);A=rot_y(14.).T@Q;peak=abs(np.degrees(np.arctan2(A[2,1],A[1,1])));newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);wl=(parts[7]-f['wheel'])@rot_y(14.);wheels={a:TriangleHash(wl@(rot_y(14.)@axis_rot([1,0,0],a)).T+C,2.5) for a in (0,-peak,peak)};ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);nk=H+B@r['neck'];ps0['neck']=(np.eye(3),nk);ps0['head']=(np.eye(3),nk+r['head']-r['neck']);layout=[]
        for k in ((1,2) if i==0 else (0,1,2)):
            y=(-49. if k==0 else -37. if k==1 else -26.);center=np.array([67.5 if k==2 else 66.5,y,26. if k==2 else 31.]);pivot=np.array([70.5,y,20.5 if k==2 else 47.5]);pitch=8. if k==2 else -15. if k==0 else -12.;full=pivot+rot_y(pitch)@(center-pivot);layout.append(dict(k=k,neutral_center=center.tolist(),pivot=pivot.tolist(),travel_deg=pitch,full_center=full.tolist()))
        legs={};legrec=[]
        for side,roles in [('R',[('park',None)] if i==0 else [('park',None),(0,0),(0,1)]),('L',[(1,0),(1,1),(2,0),(2,1)])]:
            a,b,c=[k+'_'+side for k in ('thigh','shin','foot')];hip=H+r[a];pole=act[b][1]-act[a][1];mask=lm[side];weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;mask&=np.all(weight[m.triangles],axis=1);ids,ix=np.unique(m.triangles[mask],return_inverse=True);ix=ix.reshape(-1,3)
            for role,state in roles:
                if role=='park':target=np.array([62.,-49.5 if i==0 else -49.,26.,.0,3.,5.4])
                else:
                    q=next(z for z in layout if z['k']==role);center=np.array(q['neutral_center'] if state==0 else q['full_center']);target=np.r_[center,.82,2.55 if role==2 else 3.05,5.4 if role==2 else 3.1]
                _,ank,boot=ankle_for(target,20.);k,ang=chain(hip,ank,pole,43.5,43.);ps={a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],ank-k),k),c:(boot,ank)};v=skin_subset(m,ids,ps)[ix];key=str(role)+':'+str(state);legs[(side,key)]=(ps,v);rec=dict(side=side,key=key,ankle=ank.tolist(),knee=ang,hard=len(hard.intersection_pairs(v)),wheel=[len(w.intersection_pairs(v)) for w in wheels.values()]);legrec.append(rec);print(n,'leg',rec,flush=True)
        inter=[dict(a=ka,b=kb,cross=count(v,w)) for (sa,ka),(a,v) in legs.items() if sa=='R' for (sb,kb),(b,w) in legs.items() if sb=='L'];lu=np.concatenate([v for ps,v in legs.values()]);lt=TriangleHash(lu,3.);vt=deform_skin(m,ps0)[m.triangles];tt=vt[torso];th=TriangleHash(tt,3.);results=[];skins=[]
        for roll,wh in wheels.items():
            Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);feas={};options={};
            for side in ('R','L'):
                grip={k:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for k,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];opts=[];good=[]
                for pro in (0.,5.):
                    for pole in (-.45,-.20,.12):
                        a=arm_pose(r,side,H,B,w,wr,pro,pole,-.42)
                        if not a:continue
                        ps=dict(ps0);ps.update(a[0]);ps.update(grip);v=deform_skin(m,ps)[m.triangles];at=v[am[side]];fo=v[fm[side]];cc=dict(hard=len(hard.intersection_pairs(at)),wheel=len(wh.intersection_pairs(at)),torso=len(th.intersection_pairs(fo)),legs=len(lt.intersection_pairs(at)));q=dict(pro=pro,pole=pole,elbow=a[2],wrist=a[3],root=a[4],counts=cc);opts.append(q)
                        if not any(cc.values()):good.append((a[1],a[0],grip,at,q))
                options[side]=opts;feas[side]=good
            pairs=[]
            for ar in feas['R']:
                for al in feas['L']:
                    x=count(ar[3],al[3]);
                    if x==0:pairs.append((ar[0]+al[0],ar,al))
            q=dict(roll=roll,options=options,feasible_pairs=len(pairs));
            if pairs:
                _,ar,al=min(pairs,key=lambda a:a[0]);common=dict(ps0);common.update(ar[1]);common.update(ar[2]);common.update(al[1]);common.update(al[2]);q['arms']=[ar[4],al[4]];full=[]
                # All exact endpoint pairings, separately preserve any partial failure.
                for (sa,ka),(a,v) in legs.items():
                    if sa!='R':continue
                    for (sb,kb),(b,w) in legs.items():
                        if sb!='L':continue
                        ps=dict(common);ps.update(a);ps.update(b);t=deform_skin(m,ps)[m.triangles];cc=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),interleg=count(t[lm['R']],t[lm['L']]),arms_legs=count(t[am['R']|am['L']],t[lm['R']|lm['L']]),foreR_torso=count(t[fm['R']],t[torso]),foreL_torso=count(t[fm['L']],t[torso]),opposite_arms=count(t[am['R']],t[am['L']]));full.append(dict(a=ka,b=kb,counts=cc));skins.append(t.astype(np.float32))
                q['full']=full
            results.append(q);print(n,'roll',roll,'arm pairs',len(pairs),'least side residuals',{s:min((sum(o['counts'].values()) for o in options[s]),default=-1) for s in ('R','L')},'full',[(o['a'],o['b'],sum(o['counts'].values())) for o in q.get('full',[])],flush=True)
        ok=all(not row['hard'] and not any(row['wheel']) for row in legrec) and all(not x['cross'] for x in inter) and all(q['feasible_pairs'] and all(not any(x['counts'].values()) for x in q.get('full',[])) for q in results);record=dict(car=n,pass_static=bool(ok),peak=peak,layout=layout,toe=toe,legs=legrec,interleg=inter,arms=results);records.append(record)
        if ok:np.save(p/f'road-{n}-toeboard-coupled-static-skins.npy',np.asarray(skins))
    (p/'road-supra-z-toeboard-coupled-proof.json').write_text(json.dumps(dict(pelvis=H.tolist(),wheel=C.tolist(),results=records,limitation='Static conditional toe-box proposal, fixed adult and existing exact rim grip, physically documented adjustment type not OEM actual travel. No mounted/exact pedal face or actual runtime yet.'),indent=2))
if __name__=='__main__':main()

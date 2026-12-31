"""765LT true neck pivot, exact lower-clock grip and fixed adult full-body screen."""
from road_roof_seat_pose import *
from road_gtr_operator_full_static import count

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[14];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.14.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;prof=json.loads((base/'exact-glove-v17-765lt-lower-clock-reach.json').read_text())['hands'];H=np.array([-9.,-37.,38.35]);B=rot_y(-30.);Look=rot_y(-10.);C=np.array([18.,-37.,75.]);names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],5.);wl=(parts[7]-f['wheel'])@rot_y(14.);rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows']
    torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);armmask={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('upperarm','forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};fore={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('forearm','hand','finger','thumb')) for n in t] for t in dt]),axis=1) for s in ('R','L')};legmask={s:np.all(np.array([[n.endswith('_'+s) and n.startswith(('thigh','shin','foot')) for n in t] for t in dt]),axis=1) for s in ('R','L')}
    rel=m.vertices[dom=='foot_R']-r['foot_R'];sole=rel[rel[:,2]<rel[:,2].min()+2.];park=np.array([40.64094,-56.,0.]);levels=[]
    for q in sole:
        v=q+park;hh=[z for z in floor.vertical_hits(*v[:2]) if f['floor']-5<z<f['floor']+5]
        if hh:levels.append(max(hh)-q[2])
    if not levels:raise ValueError('no actual floor support')
    park[2]=max(levels)+.10;print('park ankle',park,'floor-supported sole nearest',min(park[2]-np.array(levels)),flush=True)
    ps0={n:(B,H+B@r[n]) for n in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);neck=H+B@r['neck'];ps0['neck']=(Look,neck);ps0['head']=(Look,neck+Look@(r['head']-r['neck']));res=[];skins=[]
    for roll in (0.,-30.,30.):
        Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(ps0);arms=[]
        for side in ('R','L'):
            grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];opts=[a for pro in (0.,5.) for pole in (-.45,-.20,.12) for a in [arm_pose(r,side,H,B,w,wr,pro,pole,-.42)] if a];a=min(opts,key=lambda a:a[1]) if opts else None
            if a is None:raise ValueError('validated arm failed')
            ps.update(a[0]);ps.update(grip);arms.append(dict(side=side,elbow=a[2],wrist=a[3],root=a[4]))
        wh=TriangleHash(wl@Q.T+C,2.5)
        for pedal,st,theta in [(1,'neutral',-25.),(1,'full',-25.),(2,'neutral',-16.),(2,'full',-16.)]:
            pp=dict(ps);knees=[]
            for side,ang,k0 in [('R',5.,None),('L',theta,pedal)]:
                cal=next((x for x in rows if x['family_id']==14 and x['pedal']==k0),None);a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=H+r[a];ank=park.copy() if cal is None else np.array(cal[st+'_ankle_cm']);boot=np.eye(3) if cal is None else rot_y(-cal[st+'_pitch_deg']);sol=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);assert sol is not None;knee,_=sol;k=hip+axis_rot(unit(ank-hip),ang)@(knee-hip);pp[a]=(align(r[b]-r[a],k-hip),hip);pp[b]=(align(r[c]-r[b],ank-k),k);pp[c]=(boot,ank);knees.append(angle(hip-k,ank-k))
            v=deform_skin(m,pp);t=v[m.triangles];hits={k:g.intersection_pairs(t) for k,g in [('hard',hard),('wheel',wh)]};counts={k:int(len(h)) for k,h in hits.items()};detail={}
            for k,h in hits.items():
                if len(h):
                    i=np.unique(h[:,0]);u,n=np.unique(dt[i],return_counts=True);detail[k]=dict(bones={str(a):int(b) for a,b in zip(u,n)},bounds=[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()])
            selfc={'opposite_arms':count(t[armmask['R']],t[armmask['L']]),'opposite_legs':count(t[legmask['R']],t[legmask['L']]),'forearmR_torso':count(t[fore['R']],t[torso]),'forearmL_torso':count(t[fore['L']],t[torso]),'arms_legs':count(t[armmask['R']|armmask['L']],t[legmask['R']|legmask['L']])};q=dict(roll=roll,pedal=pedal,state=st,arm=arms,knee=knees,counts=counts,self_counts=selfc,details=detail);print(q,flush=True);res.append(q);skins.append(t.astype(np.float32))
    ok=all(not any(q['counts'].values()) and not any(q['self_counts'].values()) for q in res);(p/'road-765lt-lower-clock-fullbody-proof.json').write_text(json.dumps(dict(pass_static=ok,park_ankle=park.tolist(),park_heel_floor_min_cm=float(min(park[2]-np.array(levels))),results=res,limitations='Static full-body exact skin in actual hard cabin and wheel, source true neck pivot. Actual pedal pad travel prior independent Euro calibration; no continuous transfer or motion yet.'),indent=2));
    if ok:np.save(p/'road-765lt-lower-clock-static-skins.npy',np.asarray(skins))
if __name__=='__main__':main()

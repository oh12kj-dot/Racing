"""Supra measured mounted pedals, exact travel/transfer leg envelope and signed full-body skin."""
from road_supra_mounted_pedals import *
from road_supra_z_toeboard_trailing_arm import *
from road_db11_molded_seat import dedup

def main():
    p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;_,parts=load_export(b/'cockpit.txt.fit-export.00.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);proof=json.loads((p/'road-supra-mounted-pedal-travel-proof.json').read_text());dead=json.loads((p/'road-supra-deadrest-fullcell-proof.json').read_text());mesh=np.load(p/'road-supra-mounted-pedal-meshes.npz');prior=next(x for x in json.loads((p/'road-supra-z-toeboard-coupled-proof.json').read_text())['results'] if x['car']=='supra');tail=next(x for x in json.loads((p/'road-supra-z-toeboard-trailing-arm-proof.json').read_text()) if x['car']=='supra');assert tail['pass_full'];H=np.array([-28.,-37.,42.35]);B=rot_y(-10.);C=np.array([4.,-37.,76.]);f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[0];prof=json.loads((b/'exact-glove-v17-supra-refined-middle.json').read_text())['hands'];_,act,_=parse_pose((p/'runtime-road-seat-exact-skin/cockpit.txt.skin-export-supra-turn').read_text(),r);peak=prior['peak'];wl=(parts[7]-f['wheel'])@rot_y(14.);wh={a:TriangleHash(wl@(rot_y(14.)@axis_rot([1,0,0],a)).T+C,2.5) for a in (0.,-peak,peak)};fixed=TriangleHash(np.concatenate([mesh['Mount1'],mesh['Mount2'],mesh['DeadRest']]),3.);names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];am={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('upperarm','forearm','hand','finger','thumb')) for a in q] for q in dt]),axis=1) for s in ('R','L')};fm={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('forearm','hand','finger','thumb')) for a in q] for q in dt]),axis=1) for s in ('R','L')};lm={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('thigh','shin','foot')) for a in q] for q in dt]),axis=1) for s in ('R','L')};torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);nk=H+B@r['neck'];ps0['neck']=(np.eye(3),nk);ps0['head']=(np.eye(3),nk+r['head']-r['neck']);arms={};armgeom=[]
    for rr,ww in wh.items():
        Q=rot_y(14.)@axis_rot([1,0,0],rr);row=next(q for q in prior['arms'] if q['roll']==rr)
        if row.get('arms'):chosen=dict(zip(('R','L'),row['arms']))
        else:chosen={'L':tail['chosen'],'R':min([o for o in row['options']['R'] if not any(o['counts'].values())],key=lambda q:q['wrist'])}
        ps=dict(ps0)
        for s in ('R','L'):
            grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[s]['wheel_local_joints'].items()};wr,w=grip['hand_'+s];o=chosen[s];a=arm_pose(r,s,H,B,w,wr,o['pro'],o['pole'],-.42);assert a is not None;ps.update(a[0]);ps.update(grip)
        arms[rr]=ps;armgeom.append(deform_skin(m,ps)[m.triangles][am['R']|am['L']])
    ar=TriangleHash(dedup(np.concatenate(armgeom)),3.)
    def leg(side,ank,pitch):
        a,b,c=[k+'_'+side for k in ('thigh','shin','foot')];hip=H+r[a];pole=act[b][1]-act[a][1];k,ang=chain(hip,ank,pole,43.5,43.);ps={a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],ank-k),k),c:(rot_y(-pitch),ank)};mask=lm[side];weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;mask&=np.all(weight[m.triangles],axis=1);ids,ix=np.unique(m.triangles[mask],return_inverse=True);v=skin_subset(m,ids,ps)[ix.reshape(-1,3)];return ps,v,ang
    parkps,parkleg,ka=leg('R',np.array([40.04094,-49.5,26.35264]),0.);parkh=TriangleHash(parkleg,3.);parkcheck=dict(hard=len(hard.intersection_pairs(parkleg)),fixed=len(fixed.intersection_pairs(parkleg)),wheel=[len(g.intersection_pairs(parkleg)) for g in wh.values()],arms=len(ar.intersection_pairs(parkleg)));print('park',parkcheck,flush=True)
    def op(k,t):
        q=proof['layout'][str(k)];v=np.array(q['pivot']);return (mesh[f'Pedal{k}']-v)@rot_y(q['travel']*t).T+v
    rows=[];moving=[];endpoints={};
    for k in (1,2):
        for j,q in enumerate(proof['pedals'][str(k)]['samples']):
            a=np.array(q['ankle']);ps,v,ang=leg('L',a,q['pitch']);out=dict(mode='travel',pedal=k,t=q['t'],ankle=a.tolist(),knee=ang,hard=len(hard.intersection_pairs(v)),fixed=len(fixed.intersection_pairs(v)),wheel=[len(g.intersection_pairs(v)) for g in wh.values()],other_leg=len(parkh.intersection_pairs(v)),arms=len(ar.intersection_pairs(v)),active=len(TriangleHash(op(k,q['t']),2.).intersection_pairs(v)),adjacent=len(TriangleHash(op(3-k,0.),2.).intersection_pairs(v)));rows.append(out);moving.append(v.astype(np.float32));
            if j in (0,20):endpoints[(k,j)]=ps
    # Physically retreat the right foot before crossing. The independently
    # measured travel anchors establish smallest front contact X.
    safe=min(q['ankle'][0] for v in proof['pedals'].values() for q in v['samples'])-1.5;sm=lambda t:np.clip(t,0.,1.)**2*(3-2*np.clip(t,0,1.))
    for pressure,j in [(0.,0),(1.,20)]:
        ga=np.array(proof['pedals']['2']['samples'][j]['ankle']);br=np.array(proof['pedals']['1']['samples'][j]['ankle']);op1=TriangleHash(op(1,pressure),2.);op2=TriangleHash(op(2,pressure),2.);
        for t in np.linspace(0.,1.,21):
            u=sm((t-.25)/.5);x=ga[0]+(safe-ga[0])*sm(t/.25) if t<.25 else safe+(br[0]-safe)*sm((t-.75)/.25) if t>.75 else safe;a=np.array([x,ga[1]+(br[1]-ga[1])*u,ga[2]]);ps,v,ang=leg('L',a,0.);out=dict(mode='transfer',pressure=pressure,t=float(t),ankle=a.tolist(),knee=ang,hard=len(hard.intersection_pairs(v)),fixed=len(fixed.intersection_pairs(v)),wheel=[len(g.intersection_pairs(v)) for g in wh.values()],other_leg=len(parkh.intersection_pairs(v)),arms=len(ar.intersection_pairs(v)),active=len(op1.intersection_pairs(v)),adjacent=len(op2.intersection_pairs(v)));rows.append(out);moving.append(v.astype(np.float32))
    bad=[q for q in rows if q['hard']+q['fixed']+sum(q['wheel'])+q['other_leg']+q['arms']+q['active']+q['adjacent']];print('travel/transfer rows',len(rows),'bad',len(bad),bad[:5],flush=True);result=dict(park=parkcheck,safe_ankle_x=safe,samples=rows,failing=bad,full=[])
    if not bad and not (parkcheck['hard']+parkcheck['fixed']+sum(parkcheck['wheel'])+parkcheck['arms']):
        skins=[]
        for rr,ps0 in arms.items():
            wheel=wh[rr]
            for (k,j),ps in endpoints.items():
                q=dict(ps0);q.update(parkps);q.update(ps);t=deform_skin(m,q)[m.triangles];cc=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wheel.intersection_pairs(t)),arms_legs=count(t[am['R']|am['L']],t[lm['R']|lm['L']]),foreR_torso=count(t[fm['R']],t[torso]),foreL_torso=count(t[fm['L']],t[torso]),interleg=count(t[lm['R']],t[lm['L']]),opposite_arms=count(t[am['R']],t[am['L']]));result['full'].append(dict(roll=rr,pedal=k,travel=j,counts=cc));skins.append(t.astype(np.float32));print('full',rr,k,j,cc,flush=True)
        if all(not any(x['counts'].values()) for x in result['full']):np.save(p/'road-supra-mounted-static-skins.npy',np.asarray(skins));np.save(p/'road-supra-mounted-moving-leg-skins.npy',np.asarray(moving))
    (p/'road-supra-mounted-travel-coupled-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()

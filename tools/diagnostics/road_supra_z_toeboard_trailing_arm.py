"""One bounded trailing-arm pole adaptation in the already measured toe-board package."""
from road_supra_z_toeboard_coupled import *

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';prior=json.loads((p/'road-supra-z-toeboard-coupled-proof.json').read_text());m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array(prior['pelvis']);C=np.array(prior['wheel']);B=rot_y(-10.);fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1);allres=[]
    for i,n,side,fn,basepro,basepole in [(0,'supra','L','exact-glove-v17-supra-refined-middle.json',5.,.12),(1,'z','R','exact-glove-v17-z-index-refined.json',0.,.12)]:
        prev=next(x for x in prior['results'] if x['car']==n);roll=next(x['roll'] for x in prev['arms'] if not x['feasible_pairs']);f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');prof=json.loads((base/fn).read_text())['hands'];_,act,_=parse_pose((p/f'runtime-road-seat-exact-skin/cockpit.txt.skin-export-{n}-turn').read_text(),r);newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);wl=(parts[7]-f['wheel'])@rot_y(14.);Q=rot_y(14.)@axis_rot([1,0,0],roll);wheel=TriangleHash(wl@Q.T+C,2.5);ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);nk=H+B@r['neck'];ps0['neck']=(np.eye(3),nk);ps0['head']=(np.eye(3),nk+r['head']-r['neck']);legs=[];legpose={}
        for row in prev['legs']:
            s=row['side'];a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];ank=np.array(row['ankle']);pole=act[b][1]-act[a][1];k,_=chain(hip,ank,pole,43.5,43.);boot=np.eye(3) if abs(ank[2]-26.35264)<.001 else rot_y(0.)
            # Reproduce actual source FootPose boot pitch from declared target, not guess.
            role,state=row['key'].split(':');
            if role!='park':
                q=next(x for x in prev['layout'] if x['k']==int(role));center=np.array(q['neutral_center'] if state=='0' else q['full_center']);_,ank0,boot=ankle_for(np.r_[center,.82,2.55 if role=='2' else 3.05,5.4 if role=='2' else 3.1],20.);assert np.linalg.norm(ank0-ank)<.001
            ps={a:(align(r[b]-r[a],k-hip),hip),b:(align(r[c]-r[b],ank-k),k),c:(boot,ank)};mask=np.all(np.isin(dt,[a,b,c]),axis=1);weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;mask&=np.all(weight[m.triangles],axis=1);ids,ix=np.unique(m.triangles[mask],return_inverse=True);v=skin_subset(m,ids,ps)[ix.reshape(-1,3)];legs.append(v);legpose[(s,row['key'])]=ps
        lt=np.concatenate(legs);lh=TriangleHash(lt,3.);tt=deform_skin(m,ps0)[m.triangles][torso];th=TriangleHash(tt,3.);am=np.all(np.array([[a.endswith('_'+side) and a.startswith(('upperarm','forearm','hand','finger','thumb')) for a in t] for t in dt]),axis=1);fm=np.all(np.array([[a.endswith('_'+side) and a.startswith(('forearm','hand','finger','thumb')) for a in t] for t in dt]),axis=1);grip={k:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for k,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];opts=[];good=[]
        for pole in (basepole,.20,.30,.40):
            a=arm_pose(r,side,H,B,w,wr,basepro,pole,-.42)
            if not a:opts.append(dict(pole=pole,reason='ROM rejected'));continue
            ps=dict(ps0);ps.update(a[0]);ps.update(grip);t=deform_skin(m,ps)[m.triangles];leg=lh.intersection_pairs(t[am]);tr=th.intersection_pairs(t[fm]);cc=dict(hard=len(hard.intersection_pairs(t[am])),wheel=len(wheel.intersection_pairs(t[am])),legs=len(leg),torso=len(tr));details={}
            for name,hit,mask in [('legs',leg,am),('torso',tr,fm)]:
                if len(hit):
                    ix=np.flatnonzero(mask)[np.unique(hit[:,0])];uu,nn=np.unique(dt[ix],return_counts=True);details[name]=dict(bones={str(k):int(v) for k,v in zip(uu,nn)},bounds=[t[ix].reshape(-1,3).min(0).tolist(),t[ix].reshape(-1,3).max(0).tolist()])
            rec=dict(pole=pole,pro=basepro,elbow=a[2],wrist=a[3],root=a[4],counts=cc,details=details);opts.append(rec);print(n,rec,flush=True)
            if not any(cc.values()):good.append((a[1],a[0],rec))
        rec=dict(car=n,roll=roll,side=side,options=opts,pass_side=bool(good));
        if good:
            # Opposite side already fully validated at this sign: select best
            # known zero-contact option, then prove exact full endpoint union.
            _,a0,sel=min(good,key=lambda q:q[0]);opp='R' if side=='L' else 'L';pr=next(q for q in prev['arms'] if q['roll']==roll);other=min([o for o in pr['options'][opp] if not any(o['counts'].values())],key=lambda q:q['wrist']);grip2={k:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for k,z in prof[opp]['wheel_local_joints'].items()};wr,w=grip2['hand_'+opp];o=arm_pose(r,opp,H,B,w,wr,other['pro'],other['pole'],-.42);common=dict(ps0);common.update(a0);common.update(grip);common.update(o[0]);common.update(grip2);full=[];skins=[]
            for (sa,ka),pa in legpose.items():
                if sa!='R':continue
                for (sb,kb),pb in legpose.items():
                    if sb!='L':continue
                    ps=dict(common);ps.update(pa);ps.update(pb);t=deform_skin(m,ps)[m.triangles];both={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('upperarm','forearm','hand','finger','thumb')) for a in q] for q in dt]),axis=1) for s in ('R','L')};fo={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('forearm','hand','finger','thumb')) for a in q] for q in dt]),axis=1) for s in ('R','L')};lm={s:np.all(np.array([[a.endswith('_'+s) and a.startswith(('thigh','shin','foot')) for a in q] for q in dt]),axis=1) for s in ('R','L')};cc=dict(hard=len(hard.intersection_pairs(t)),wheel=len(wheel.intersection_pairs(t)),opposite_arms=count(t[both['R']],t[both['L']]),opposite_legs=count(t[lm['R']],t[lm['L']]),foreR_torso=count(t[fo['R']],t[torso]),foreL_torso=count(t[fo['L']],t[torso]),arms_legs=count(t[both['R']|both['L']],t[lm['R']|lm['L']]));full.append(dict(a=ka,b=kb,counts=cc));skins.append(t.astype(np.float32))
            rec['chosen']=sel;rec['full']=full;rec['pass_full']=all(not any(x['counts'].values()) for x in full);print(n,'full',rec['pass_full'],flush=True)
            if rec['pass_full']:np.save(p/f'road-{n}-toeboard-trailing-skins.npy',np.asarray(skins))
        allres.append(rec)
    (p/'road-supra-z-toeboard-trailing-arm-proof.json').write_text(json.dumps(allres,indent=2))
if __name__=='__main__':main()

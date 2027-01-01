"""Ridge alternative pivot: independent 0/.5/1 press, exact neutral lineage, no search."""
import sys,csv,json,time,hashlib
from pathlib import Path
import numpy as np
p=Path('target/driver-redesign-20261229');d=p/'official-base-human-cc0'
sys.path.insert(0,str(p.resolve()))
from gt3_allfit_rest_screen import read_gt3
from road_v2_geometry import TriangleHash
from road_exact_pedal_face_fit import ray_first_x
from road_gr86_upright_contact_distance import exact_gap
Z=np.load(d/'single-178-clothed-official-revised-v9.npz')
V=np.load(d/'cc0-gt3-ridge-mesa-supported-neutral-lower-source-poses.npz')['2']
A=np.load(d/'cc0-gt3-ridge-adjustable-pedalbox-neutral-candidate.npz')
base=json.loads((d/'cc0-gt3-ridge-mesa-supported-neutral-lower-source-proof.json').read_text())['2']['neutral']
spec=json.loads((d/'cc0-gt3-ridge-adjustable-pedalbox-neutral-proof.json').read_text());pv=np.array(spec['new_pivots'])
names=list(Z['names']);J=Z['joints'];W=Z['weights'];F=Z['triangles'];r=Z['rest_positions']
pos={n:(np.array(x['rotation_from_reference']),np.array(x['position_cm']))for n,x in base['pose'].items()}
D=np.repeat(np.eye(3)[None],len(names),0);T=r.copy()
for n,(R,t) in pos.items():D[names.index(n)]=R;T[names.index(n)]=t
def blend(D,T):
    L=(D[J]*W[:,:,None,None]).sum(1)
    b=((T-(D@r[:,:,None])[:,:,0])[J]*W[:,:,None]).sum(1)
    return L,b
L,b=blend(D,T)
VR=np.linalg.solve(L,(V-b)[:,:,None])[:,:,0]
assert np.abs((L@VR[:,:,None])[:,:,0]+b-V).max()<1.e-8
def unit(x):return x/np.linalg.norm(x)
def align(a,b):
    a,b=unit(a),unit(b);v=np.cross(a,b);s=np.linalg.norm(v);c=a@b
    if s<1e-12: assert c>0;return np.eye(3)
    x,y,z=v;K=np.array([[0,-z,y],[z,0,-x],[-y,x,0]])
    return np.eye(3)+K+K@K*((1-c)/(s*s))
def turn(deg):
    a=np.deg2rad(deg);c,s=np.cos(a),np.sin(a)
    return np.array([[c,0,s],[0,1,0],[-s,0,c]])
lo=(W*np.isin(J,[0,44,45,46,47,48,49])).sum(1)
lowmask=np.any(lo[F]>1.e-10,axis=1)
bootF=[];bootIDs=[]
for side in 'RL':
    pure=(W*(J==names.index('foot_'+side))).sum(1)>1.-1.e-7
    fs=F[np.all(pure[F],axis=1)];bootF.append(fs);bootIDs.append(np.unique(fs))
    assert len(fs)>100
baseface=[A[f'pedal{i}'][40:] for i in range(2)]
def target_gap(i,face):
    ids=bootIDs[i]; pts=V[ids];hits=ray_first_x(pts,face);good=np.isfinite(hits)
    if not good.any():return None
    return float(np.min(hits[good]-pts[good,0]))
baseline=[target_gap(i,baseface[i]) for i in range(2)]
assert all(x is not None for x in baseline)
def cnt(a,b):return len(TriangleHash(a,3.).intersection_pairs(b))
g=read_gt3(p/'runtime-gt3-ridge-mesa-v17-native-fixed/cockpit.v17pairpose.2.bin')[-1]
cab=g['generated_cabin'];idx=list(csv.DictReader((p/'runtime-gt3-ridge-mesa-v17-native-fixed/cockpit.v17pairpose.2.cabin-groups.csv').open()))
# Pair cushion is prior separate unresolved soft support. Exclude from hard checks, record its raw count.
hard={k:g[k] for k in ['body','glass','roll_cage','cockpit_floor','cabin_sill_join','wheel_neutral']}
hard['shaft']=A['axle'];hard['cheeks']=A['cheek']
for a,b0 in zip(idx,idx[1:]):
    k=a['group'];i=int(a['first_triangle']);j=int(b0['first_triangle'])
    if i==j or k in ('pair_cushion','pair_pedal_mounts'):continue
    v=cab[i:j] if k!='after_window_net' else cab[i:j-80]
    if len(v):hard[k]=np.concatenate([hard[k],v]) if k in hard else v
soft=cab[15916:19740]
outputs={};rows=[]
# Each pedal pressed independently at existing source visual angular travel, with orthopaedic neutral foot orientation unchanged.
for pressure in [(0,0),(.5,0),(1,0),(0,.5),(0,1)]:
    D2=D.copy();T2=T.copy();ops=[];faces=[];legs=[];status='candidate'
    for i,(u,side,travel) in enumerate(zip(pressure,'RL',(15.,23.))):
        rot=turn(travel*u); pivot=pv[i];op=(A[f'pedal{i}']-pivot)@rot.T+pivot;face=(baseface[i]-pivot)@rot.T+pivot
        ops.append(op);faces.append(face)
        a,b1,c1=[names.index(k+'_'+side)for k in ('thigh','shin','foot')]
        h,k,ank=T[a],T[b1],T[c1];delta=target_gap(i,face)
        if delta is None:status='no finite forward foot contact';break
        dx=delta-baseline[i]; ank2=ank+[dx,0,0]
        u0=unit(ank-h);pole=k-h-u0*((k-h)@u0)
        l1=np.linalg.norm(k-h);l2=np.linalg.norm(ank-k);dist=np.linalg.norm(ank2-h)
        if not abs(l1-l2)<dist<l1+l2:status='true limb unreachable';break
        U=unit(ank2-h);p0=unit(pole-U*(pole@U))
        x=(l1*l1+dist*dist-l2*l2)/(2*dist);height=np.sqrt(l1*l1-x*x);k2=h+x*U+height*p0
        D2[a]=align(k-h,k2-h)@D[a];T2[b1]=k2
        D2[b1]=align(ank-k,ank2-k2)@D[b1];T2[c1]=ank2
        kd=np.degrees(np.arccos(np.clip(unit(h-k2)@unit(ank2-k2),-1,1)))
        legs.append(dict(side=side,dx=dx,ankle=ank2.tolist(),knee=k2.tolist(),knee_deg=kd,heel_z_unchanged=True))
    if status!='candidate':rows.append(dict(pressure=pressure,status=status));print(rows[-1],flush=True);continue
    L2,b2=blend(D2,T2);X=(L2@VR[:,:,None])[:,:,0]+b2
    q=X[F[lowmask]]
    result=dict(pressure=pressure,legs=legs,status=status,hard={k:cnt(v,q) for k,v in hard.items()},pedal_body=[cnt(op,q) for op in ops],pedal_fixed=[{k:cnt(op,hard[k])for k in ('body','glass','roll_cage','cockpit_floor','cabin_sill_join','pair_tray_rails','pair_tray_plate','cheeks')}for op in ops],pedal_other=cnt(ops[0],ops[1]),soft_cushion_raw=cnt(soft,q))
    for i,l in enumerate(legs):l['shoe_to_face_exact_gap']=exact_gap(X[bootF[i]],faces[i])[3];l['shoe_lowest_z_delta_cm']=float(X[bootIDs[i],2].min()-V[bootIDs[i],2].min())
    key=f'p{pressure[0]}_{pressure[1]}';outputs[key+'_skin']=q;outputs[key+'_pedal0']=ops[0];outputs[key+'_pedal1']=ops[1]
    rows.append(result); print(json.dumps(result),flush=True)
    # fail fast on first real hard collision; no other geometry trial.
    if any(result['hard'].values()) or any(result['pedal_body']) or any(any(v.values()) for v in result['pedal_fixed']) or result['pedal_other'] or any(l['shoe_to_face_exact_gap']>.3 for l in legs):break
out=dict(scope='Existing source exact neutral skin inverse and re-deform, one constant-pitch and supported heel-slide response to independent authored 15/23deg pedal stroke; no search, no sim/UE/actual pressure record claim. Current soft cushion raw is separate unresolved. Stop first actual hard failure.',neutral_forward_ray_baseline=baseline,rows=rows)
(d/'cc0-gt3-ridge-adjustable-pedalbox-press-proof.json').write_text(json.dumps(out,indent=2));np.savez(d/'cc0-gt3-ridge-adjustable-pedalbox-press-samples.npz',**outputs)

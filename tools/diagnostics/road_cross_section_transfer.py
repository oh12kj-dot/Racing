"""Final bounded cross-section transfer of actual V17 Road grip calibrations.
Choose calibrated sources by measured local ring section thickness/axis (not car
name); transfer rigidly to actual target rim, then solve each wheel side on its
own actual geometry. Preserve exact anatomy and original contact gate.
"""
from road_palm_constrained_fit import *
from road_palm_thumb_clearance import fix_thumb

M=np.diag([1.,-1.,1.])
def reflect(p):return {n[:-1]+('L' if n[-1]=='R' else 'R'):(M@R@M,M@q) for n,(R,q) in p.items()}
def unpack(h):return {n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in h['wheel_local_joints'].items()}
def section(mesh,theta):
    v=mesh.reshape(-1,3);r=np.linalg.norm(v[:,1:],axis=1);a=np.arctan2(v[:,2],v[:,1]);d=np.abs(np.arctan2(np.sin(a-theta),np.cos(a-theta)));mask=(d<.10)&(r>.75*np.max(r));v=v[mask];r=r[mask]
    if not len(v):return None
    # Robust actual triangle vertex envelope; radial and axial widths as signature.
    rr=np.quantile(r,[.10,.90]);xx=np.quantile(v[:,0],[.10,.90]);center=np.array([xx.mean(),np.cos(theta)*rr.mean(),np.sin(theta)*rr.mean()]);sig=np.array([np.diff(xx)[0],np.diff(rr)[0],rr.mean()])
    return center,sig

def rank_seeds(S,wheels,refs,side):
    out=[]
    for ref,hands in refs.items():
        pose=unpack(hands[side]);source=wheels[ref]
        if side=='L':pose=reflect(pose);source=source@M
        palm=pose['finger_2_1_R'][1];theta=np.arctan2(palm[2],palm[1]);a=section(source,theta);b=section(S.wheel,theta)
        if a is None or b is None:continue
        c0,s0=a;c1,s1=b;delta=c1-c0
        # Radial location differences handled by rigid translation; section
        # thickness mismatch is more relevant to compatible hand shape.
        dist=np.linalg.norm((s1-s0)*np.array([1.,1.,.15]));out.append((dist,ref,pose,delta,s0,s1))
    return sorted(out,key=lambda x:x[0])

def tune(S,seed,deadline):
    base=S.stats(seed,'R');best=(S.score(base),seed,base);records=[]
    # Actual palm support normal + exact constrained phalanx compensation.
    if not base['contacts']['palm']['near_le_0_3']:
        palm_options=[]
        for depth in (.20,.27):
            for retain in (1.,.75,.5):
                x,met,delta=correct_palm(S,seed,'R',depth,retain)
                if x is None:continue
                rec=S.stats(x,'R');sc=S.score(rec)
                if rec['contacts']['palm']['near_le_0_3']:palm_options.append((sc,x,rec))
                if sc<best[0]:best=sc,x,rec
        if not best[2]['contacts']['palm']['near_le_0_3'] and palm_options:best=min(palm_options,key=lambda x:x[0])
    # Identify actual colliding digit groups; refit only offending digits.
    for lab in ('middle','index','ring','little','thumb'):
        if best[0]==(0,0,0) or time.monotonic()>deadline:break
        dn=S.groups['R'][lab];m=S.m;tri=m.triangles[np.any(np.isin(S.dom[m.triangles],dn),axis=1)&np.all(np.isin(S.dom[m.triangles],list(best[1])),axis=1)];ids,ix=np.unique(tri,return_inverse=True);cross=len(S.hash.intersection_pairs(skin_subset(m,ids,best[1])[ix.reshape(-1,3)]))
        if best[2]['contacts'][lab]['near_le_0_3'] and not cross:continue
        if lab=='thumb':result,n=fix_thumb(S,best[1],'R',deadline);x=result[1]
        else:x,n,local=S.local_digit(best[1],lab,deadline)
        rec=S.stats(x,'R');sc=S.score(rec);records.append((lab,n,sc))
        if sc<best[0]:best=sc,x,rec
    return best,records

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--seconds',type=float,default=170);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);wheels={}
    for id in range(17):_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');wheels[id]=(parts[7]-fits[id]['wheel'])@Q
    files={0:'supra-refined-middle',1:'z-index-refined',2:'mustang-batch',3:'m2-batch',4:'cayman-batch',5:'r8-palm-constrained',6:'gt-r-palm-constrained',7:'civic-refined',8:'gr86-batch',10:'camaro-palm-constrained',11:'db11-batch'}
    refs={id:json.loads((wp/f'exact-glove-v17-{n}.json').read_text())['hands'] for id,n in files.items()};prior={r['family_id']:r['hands'] for r in json.loads((wp/'exact-rim-batch-v17-expanded.json').read_text())['results']};start=time.monotonic();records=[]
    for id in (9,12,13,14,15,16):
        begin=time.monotonic();hands={};details={};outS=Solver(m,wheels[id]);print('FAMILY',NAMES[id],flush=True)
        for side in ('R','L'):
            s0=time.monotonic();deadline=min(start+a.seconds,s0+a.seconds/12);S=outS if side=='R' else Solver(m,wheels[id]@M);p0=unpack(prior[id][side]);p0=reflect(p0) if side=='L' else p0;rec=S.stats(p0,'R');best=(S.score(rec),p0,rec);desc={'reference':'prior','score':best[0]};options=[]
            for dist,ref,pose,delta,source_sig,target_sig in rank_seeds(S,wheels,refs,side)[:5]:
                if time.monotonic()>deadline:break
                # Direct rigid section alignment; also exact unshifted pose
                # where actual profiles are nearly congruent.
                for f in (1.,0.) if np.linalg.norm(delta)<5 else (0.,):
                    x={n:(R,q+f*delta) for n,(R,q) in pose.items()};rec=S.stats(x,'R');sc=S.score(rec);info={'reference':NAMES[ref],'shape_distance':float(dist),'section_delta_cm':(f*delta).tolist(),'source_section':source_sig.tolist(),'target_section':target_sig.tolist(),'score':sc};options.append(info)
                    if sc<best[0]:best=sc,x,rec;desc=info
                    if sc==(0,0,0):break
                if best[0]==(0,0,0):break
            print(NAMES[id],side,'seed',desc,flush=True);best,adjust=tune(S,best[1],deadline) if best[0]!=(0,0,0) else (best,[]);p0=reflect(best[1]) if side=='L' else best[1];hands[side]=outS.stats(p0,side);details[side]=dict(seed=desc,examined=options,adjustments=adjust,seconds=time.monotonic()-s0);print(NAMES[id],side,'actual',outS.score(hands[side]),'seconds',details[side]['seconds'],flush=True)
        ok=all(outS.score(r)==(0,0,0) for r in hands.values());row=dict(family=NAMES[id],family_id=id,geometric_pass=ok,hands=hands,details=details,seconds=time.monotonic()-begin);records.append(row)
        if ok:
            with (a.out.parent/f'exact-glove-v17-{NAMES[id].lower()}-section-transfer.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
    with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=records,seconds=time.monotonic()-start,limitations='Exact neutral bilateral hand skin only. No arm, cabin, motion or visual validity.'),f,indent=2)
if __name__=='__main__':main()
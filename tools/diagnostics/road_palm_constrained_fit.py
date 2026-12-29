"""One contact-directed V17 palm correction with exact finger two-link FK.
For prior near-misses, move palm along measured nearest real surface direction,
then solve each fixed-length phalanx chain against its retained contact pose.
No scaling, arbitrary offsets, or changed geometric threshold.
"""
from road_rim_batch_fit import *

def closest_surface(v,t):
    # Exact nearest point among triangle face and edge projections.
    a,b,c=[t[None,:,i,:] for i in range(3)];p=v[:,None,:];ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(-1);d=((p-a)*n).sum(-1)/np.maximum(nn,1e-15);q=p-d[...,None]*n;u0=q-a
    d00=(ab*ab).sum(-1);d01=(ab*ac).sum(-1);d11=(ac*ac).sum(-1);d20=(u0*ab).sum(-1);d21=(u0*ac).sum(-1);den=d00*d11-d01*d01;u=(d11*d20-d01*d21)/np.maximum(den,1e-15);w=(d00*d21-d01*d20)/np.maximum(den,1e-15)
    ds=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),d*d*nn,np.inf);i,j=np.unravel_index(np.argmin(ds),ds.shape);best=(float(ds[i,j]),v[i],q[i,j])
    for x,y in ((a,b),(b,c),(c,a)):
        e=y-x;z=np.clip(((p-x)*e).sum(-1)/np.maximum((e*e).sum(-1),1e-15),0,1);q=x+z[...,None]*e;ds=((p-q)**2).sum(-1);i,j=np.unravel_index(np.argmin(ds),ds.shape)
        if ds[i,j]<best[0]:best=(float(ds[i,j]),v[i],q[i,j])
    return np.sqrt(best[0]),best[2]-best[1]

def correct_palm(S,pose,side,depth,retain):
    m=S.m;rest=m.rest;verts=skin_subset(m,S.vid[side,'palm'],pose);near=S.hash.query(verts.min(0)-2,verts.max(0)+2);gap,d=closest_surface(verts,S.wheel[near])
    if gap<=depth:return pose,[],d*0
    delta=d*(1-depth/gap);out=dict(pose);h='hand_'+side;H,W=pose[h];out[h]=(H,W+delta);metrics=[]
    for lab in GROUPS[1:]:
        a,b,c=S.groups[side][lab];R0,A=pose[a];R1,B=pose[b];R2,C=pose[c];A1=A+delta;C1=C+(1-retain)*delta;L=np.linalg.norm(rest[b]-rest[a]);M=np.linalg.norm(rest[c]-rest[b]);v=C1-A1;length=np.linalg.norm(v)
        if length>L+M-1e-5 or length<abs(L-M)+1e-5:return None,[],delta
        u=v/length;along=(L*L-M*M+length*length)/(2*length);center=A1+along*u;radius=np.sqrt(max(0,L*L-along*along));pole=B+delta*.5-center;pole=unit(pole-u*np.dot(u,pole));B1=center+radius*pole
        old0=B-A;old1=C-B;new0=B1-A1;new1=C1-B1;d0=angle(old0,new0);d1=angle(old1,new1);bend=angle(new0,new1)
        if max(d0,d1)>20 or bend>110:return None,[],delta
        D0=align(old0,new0);D1=align(old1,new1);out.update({a:(D0@R0,A1),b:(D1@R1,B1),c:(R2,C1)});metrics.append((lab,d0,d1,bend))
    return out,metrics,delta

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--seconds',type=float,default=110);ap.add_argument('--families',nargs='+',type=int,default=[10,5,6]);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);M=np.diag([1.,-1.,1.]);prev=json.loads((wp/'exact-rim-batch-v17-expanded.json').read_text())['results'];start=time.monotonic();rows=[]
    for id in a.families:
        begin=time.monotonic();deadline=min(start+a.seconds,begin+a.seconds/len(a.families));old=next(x for x in prev if x['family_id']==id);_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');S=Solver(m,(parts[7]-fits[id]['wheel'])@Q);seed={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in old['hands']['R']['wheel_local_joints'].items()};base=S.stats(seed,'R');best=(S.score(base),seed,base,None);attempts=[];bestPalm=None
        for depth in (.20,.10,.27):
            for retain in (1.,.75,.5,0.):
                x,met,delta=correct_palm(S,seed,'R',depth,retain)
                if x is None:continue
                r=S.stats(x,'R');score=S.score(r);proof={'target_palm_gap_cm':depth,'retained_distal_fraction':retain,'palm_delta_cm':delta.tolist(),'joint_adjustment_deg':met,'score':score};attempts.append(proof)
                # Prioritize exact clearance, then palm actually supports and all digits.
                if r['contacts']['palm']['near_le_0_3'] and (bestPalm is None or score<bestPalm[0]):bestPalm=score,x,r,proof
                if score<best[0]:best=score,x,r,proof
                if score==(0,0,0):break
            if best[0]==(0,0,0):break
        # If the constrained palm achieved contact and zero crossings but a digit
        # floats, independently refit only that digit at the now-correct palm.
        if not best[2]['contacts']['palm']['near_le_0_3'] and bestPalm is not None:best=bestPalm
        print(NAMES[id],'palm result',best[0],best[3],flush=True)
        for lab in ('middle','ring','little','index'):
            if best[0]==(0,0,0) or time.monotonic()>deadline:break
            if not best[2]['contacts']['palm']['near_le_0_3']:break
            dn=S.groups['R'][lab];tri=m.triangles[np.any(np.isin(S.dom[m.triangles],dn),axis=1)&np.all(np.isin(S.dom[m.triangles],list(best[1])),axis=1)];ids,ix=np.unique(tri,return_inverse=True);cross=len(S.hash.intersection_pairs(skin_subset(m,ids,best[1])[ix.reshape(-1,3)]))
            if best[2]['contacts'][lab]['near_le_0_3'] and not cross:continue
            x,n,local=S.local_digit(best[1],lab,deadline);r=S.stats(x,'R');score=S.score(r)
            attempts.append({'digit':lab,'tested':n,'score':score})
            if score<best[0]:best=score,x,r,best[3]
        # Both sides evaluated separately on their actual asymmetrical geometry.
        # No automatic mirror pass; retain independent measured contacts.
        left={n[:-1]+'L':(M@R@M,M@q) for n,(R,q) in best[1].items()};hands={'R':best[2],'L':S.stats(left,'L')};ok=all(S.score(v)==(0,0,0) for v in hands.values());row=dict(family=NAMES[id],family_id=id,geometric_pass=ok,seconds=time.monotonic()-begin,initial_score=S.score(base),final_scores={k:S.score(v) for k,v in hands.items()},hands=hands,attempts=attempts,chosen_palm=best[3]);rows.append(row)
        print(NAMES[id],'final',row['final_scores'],ok,'seconds',row['seconds'],flush=True)
        if ok:
            with (a.out.parent/f'exact-glove-v17-{NAMES[id].lower()}-palm-constrained.json').open('x',encoding='utf-8') as f:json.dump(row,f,indent=2)
    with a.out.open('x',encoding='utf-8') as f:json.dump(dict(results=rows,limitations='Neutral exact skin/geometry only; no arm, cabin, dynamic, or visual pass.'),f,indent=2)
if __name__=='__main__':main()
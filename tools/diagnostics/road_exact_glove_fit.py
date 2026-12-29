"""Read-only bounded exact V15 digit triangle search against RFIT wheel mesh.
Fixed palm pad pose from calibrated neutral sweep. FK rotations preserve
joint lengths; rigid-body skin weights used directly. This is a candidate
screen, not actual runtime contacts/pose or signed penetration proof.
"""
from road_palm_support_sweep import *

def point_surface_dist(p,t):
    # Exact closest point to triangle: orthogonal projection inside or nearest
    # of three finite edges. np broadcast over points and triangles.
    a,b,c=[t[None,:,i,:] for i in range(3)]; p=p[:,None,:];ab=b-a;ac=c-a;n=np.cross(ab,ac);nn=(n*n).sum(-1);d=((p-a)*n).sum(-1)/np.maximum(nn,1e-15); q=p-d[...,None]*n;v=q-a
    d00=(ab*ab).sum(-1);d01=(ab*ac).sum(-1);d11=(ac*ac).sum(-1);d20=(v*ab).sum(-1);d21=(v*ac).sum(-1); den=d00*d11-d01*d01;u=(d11*d20-d01*d21)/np.maximum(den,1e-15);w=(d00*d21-d01*d20)/np.maximum(den,1e-15)
    best=np.where((u>=0)&(w>=0)&(u+w<=1)&(nn>1e-15),d*d*nn,np.inf)
    for x,y in ((a,b),(b,c),(c,a)):
        e=y-x;z=np.clip(((p-x)*e).sum(-1)/np.maximum((e*e).sum(-1),1e-15),0,1);best=np.minimum(best,((p-x-z[...,None]*e)**2).sum(-1))
    return np.sqrt(best.min(1))

def skin_subset(m,ids,poses):
    j=m.joints[ids];rest=m.rest_positions;R=np.repeat(np.eye(3)[None,:,:],len(rest),axis=0);P=rest.copy()
    for k,(a,b) in poses.items():i=m.names.index(k);R[i]=a;P[i]=b
    q=m.vertices[ids,None,:]-rest[j];return np.sum((np.einsum('nkij,nkj->nki',R[j],q)+P[j])*m.weights[ids,:,None],axis=1)

def digit(m,rest,geom,hand,side,digitnames,axis,base_poses):
    names=np.array(m.names); dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]; mask=np.any(np.isin(dom[m.triangles],digitnames),axis=1);tri=m.triangles[mask];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);H,W=hand
    # Anchor each digit at the posed proximal/metacarpal root; flex the three
    # phalanges about anatomical across-palm axis, not arbitrary translocations.
    a,b,c=digitnames;root=W+H@(rest[a]-rest['hand_'+side]); v1=rest[b]-rest[a];v2=rest[c]-rest[b]
    sample=np.arange(len(ids))[::max(1,len(ids)//24)]
    candidates=[]
    ax2=unit(np.cross(axis,H@(rest[a]-rest['hand_'+side])))
    for spread in (-12,0,12):
     for a0 in (-30,-15,0,15,30):
      for a1 in (-30,-15,0,15,30):
       # Distal flexion changes moderately; no dislocation or tip translation.
       for a2 in (0,15):
        R0=axis_rot(ax2,spread)@axis_rot(axis,a0)@H;R1=axis_rot(R0@H.T@axis,a1)@R0;R2=axis_rot(R1@H.T@axis,a2)@R1;b0=root+R0@v1;c0=b0+R1@v2;poses=dict(base_poses); dp={a:(R0,root),b:(R1,b0),c:(R2,c0)};poses.update(dp)
        bend=angle(b0-root,c0-b0)
        if bend>110.:continue
        v=skin_subset(m,ids,poses);pairs=geom.intersection_pairs(v[ix]); near=geom.query(v.min(0)-1,v.max(0)+1);ds=point_surface_dist(v[sample],geom.triangles[near]) if len(near) else np.full(len(sample),10.)
        touch=int(np.sum(ds<.3));score=100*len(pairs)+max(0,float(ds.min())-.30)*20+max(0,3-touch)*4+.025*(abs(a0)+abs(a1)+abs(a2)+abs(spread));candidates.append((score,len(pairs),touch,float(ds.min()),(spread,a0,a1,a2),dp))
    # Diverse low-collision solutions, not duplicate distal flex variants.
    ordered=sorted(candidates,key=lambda x:x[0]);picked=[];seen=set()
    for q in ordered:
        key=q[4][:2]
        if key not in seen:picked.append(q);seen.add(key)
        if len(picked)>=8:break
    # Include undeformed digit as an exact baseline candidate if valid.
    neutral=next((q for q in ordered if q[4]==(0,0,0,0)),None)
    if neutral is not None and all(q is not neutral for q in picked):picked.append(neutral)
    return picked

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);args=ap.parse_args()
    root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v15.glb',p/'runtime-v15-scapula/cockpit.txt.bones.csv');rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');results=[]
    names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
    for id,h,tilt,sta,roll,pitch,twist,shift in [(0,[-24,-37,50.35],25,25,30,0,20,1.75),(7,[-36,37,52.2],0,28,20,-15,-20,2.)]:
      f=fits[id];_,parts=load_export(p/'runtime-road-v2-fit-export-null'/f'cockpit.txt.fit-export.{id:02}.bin');geo=parts[7];geom=TriangleHash(geo,cell=2.)
      for side,sign in [('R',-1),('L',1)]:
        r=run(f,rest,np.array(h),tilt,side,np.zeros(3),0,sta,sign*roll,33);w=np.array(r[8]);H=r[-1];S=np.array(r[7]);hn='hand_'+side;U=unit(rest['finger_2_1_'+side]-rest[hn]);V=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);N=np.cross(U,V)*(-1 if side=='L' else 1);a=rest[hn]+5.265*U-2.184*N
        D=axis_rot(H@U,-sign*twist)@axis_rot(H@V,-sign*pitch)@H;pad=S+H@N*shift;ww=pad+D@(rest[hn]-a);wide=D@V
        base={n:(D,ww+D@(rest[n]-rest[hn])) for n in rest if n==hn or n.endswith('_'+side) and n.startswith(('finger_','thumb_'))};palm_tri=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];ids,ix=np.unique(palm_tri,return_inverse=True);v=skin_subset(m,ids,base);palm_cross=int(len(geom.intersection_pairs(v[ix.reshape(-1,3)]))); near=geom.query(v.min(0)-1,v.max(0)+1);dist=point_surface_dist(v,geo[near]);print(NAMES[id],side,'palm',palm_cross,'near',int(np.sum(dist<.3)),flush=True)
        found=[];details={};
        for label,digits in [(name,[f'finger_{j}_{i}_{side}' for i in (1,2,3)]) for j,name in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{i}_{side}' for i in (1,2,3)])]:
            candidates=digit(m,rest,geom,(D,ww),side,digits,wide,base);found.append((label,digits,candidates));print(label,candidates[0][:5],flush=True)
        # Exact inter-digit collision matrix is cached across bounded beam search.
        # Different digit interiors use disjoint dominant groups; shared webs are
        # excluded. Baseline source self crossings are reported separately.
        meshsets=[];hashsets=[];baseline=[]
        for _,digits,candidates in found:
            q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);j0=j0.reshape(-1,3);baseline.append(skin_subset(m,i0,base)[j0]);arr=[]
            for candidate in candidates:
                ps=dict(base);ps.update(candidate[5]);arr.append(skin_subset(m,i0,ps)[j0])
            meshsets.append(arr);hashsets.append([TriangleHash(z,cell=1.) for z in arr])
        baseline_self={}; cache={}
        for j in range(len(found)):
            for i in range(j):
                n=int(len(TriangleHash(baseline[i],cell=1.).intersection_pairs(baseline[j])))
                if n:baseline_self[found[i][0]+'/'+found[j][0]]=n
        def cross(i,a,j,b):
            key=(i,a,j,b)
            if key not in cache:cache[key]=int(len(hashsets[i][a].intersection_pairs(meshsets[j][b])))
            return cache[key]
        # Order thumb/index/middle first, preserve all individual wheel
        # intersections and penalize exact self crossings above contact score.
        order=[4,3,2,1,0];beam=[(0.,{},0)]
        for j in order:
            options=[]
            for score,sel,selfn in beam:
                for b,candidate in enumerate(found[j][2]):
                    added=sum(cross(i,a,j,b) for i,a in sel.items());new=dict(sel);new[j]=b
                    options.append((score+candidate[0]+added*100,new,selfn+added))
            beam=sorted(options,key=lambda t:t[0])[:12]
        best_combo=beam[0];pose=dict(base)
        chosen=[]
        for j,(label,digits,candidates) in enumerate(found):
            best=candidates[best_combo[1][j]];chosen.append((label,digits,best));pose.update(best[5]);details[label]={'crossings':best[1],'sample_contacts':best[2],'min_gap_cm':best[3],'angles_spread_proximal_middle_distal':best[4],'targets_cm':{k:v[1].tolist() for k,v in best[5].items()}}
        alltri=m.triangles[np.all(np.isin(dom[m.triangles],list(base)),axis=1)];ids,ix=np.unique(alltri,return_inverse=True);v=skin_subset(m,ids,pose);contacts=int(len(geom.intersection_pairs(v[ix.reshape(-1,3)])))
        # Disjoint strongly dominated digit interiors, not shared web/transition triangles.
        groups={}
        for label,digits,_ in chosen:
            q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);groups[label]=skin_subset(m,i0,pose)[j0.reshape(-1,3)]
        selfcross={}
        for i,(label,t0) in enumerate(groups.items()):
            for label2,t1 in list(groups.items())[i+1:]:
                n=int(len(TriangleHash(t0,cell=1.).intersection_pairs(t1)))
                if n:selfcross[label+'/'+label2]=n
        row=dict(family=NAMES[id],side=side,palm_crossings=palm_cross,palm_near_vertices=int(np.sum(dist<.3)),palm_min_gap_cm=float(dist.min()),whole_glove_crossings=contacts,nonadjacent_digit_interior_crossings=selfcross,baseline_source_digit_interior_crossings=baseline_self,coupled_beam_score=best_combo[0],cached_pair_checks=len(cache),digits=details,palm_support_cm=pad.tolist(),wrist_cm=ww.tolist());results.append(row);print('WHOLE',row['whole_glove_crossings'],'SELF',selfcross,flush=True)
    with args.out.open('x',encoding='utf-8') as out:json.dump({'limitations':'Actual RFIT/weighted GLB neutral static approximate pose. No skin signed penetration depth/contained solids or dynamic proof; sample contacts are not contact patch force. Coupled bounded beam search across up to 9 diverse choices per digit; actual motion and visual acceptance are not proven.', 'results':results},out,indent=2)
if __name__=='__main__':main()

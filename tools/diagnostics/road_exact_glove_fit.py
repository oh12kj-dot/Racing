"""Read-only bounded exact V15 digit triangle search against RFIT wheel mesh.
Fixed palm pad pose from calibrated neutral sweep. FK rotations preserve
joint lengths; rigid-body skin weights used directly. This is a candidate
screen, not actual runtime contacts/pose or signed penetration proof.
"""
from road_palm_support_sweep import *
from road_v2_geometry import inverse_bind_rest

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

def digit(m,rest,geom,hand,side,digitnames,axis,base_poses,opposition=False,neutral_joints=False):
    names=np.array(m.names); dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]; mask=np.any(np.isin(dom[m.triangles],digitnames),axis=1);tri=m.triangles[mask];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);H,W=hand
    # Anchor each digit at the posed proximal/metacarpal root; flex the three
    # phalanges about anatomical across-palm axis, not arbitrary translocations.
    a,b,c=digitnames;root=W+H@(rest[a]-rest['hand_'+side]); v1=rest[b]-rest[a];v2=rest[c]-rest[b]
    sample=np.arange(len(ids))[::max(1,len(ids)//24)]
    candidates=[]
    ax2=unit(np.cross(axis,H@(rest[a]-rest['hand_'+side])))
    is_thumb=opposition and a.startswith('thumb_');
    if opposition:
        long=H@unit(rest['finger_2_1_'+side]-rest['hand_'+side]);normal=unit(np.cross(long,axis))
        # CMC opposition combines palmar abduction (normal-axis) and axial
        # rotation about the thumb's own proximal direction. Independent flex
        # at MCP/IP uses thumb-specific across axis, not the finger axis.
        if is_thumb:
            ax2=normal; thumb_long=unit(H@v1); axis=unit(np.cross(normal,thumb_long))
        else:ax2=normal
    ranges=((-30,-15,0,15,30),(-30,-15,0,15,30),(-20,0,20),(-15,0,15)) if is_thumb else ((-10,0,10),(-30,-15,0,15,30),(-30,-15,0,15,30),(0,15))
    if neutral_joints and not is_thumb:
        # Absolute flex in a palm anatomical plane: neutral proximal ray is
        # projected into palm plane; MCP fan ±10°, MCP/PIP/DIP bend only
        # toward palmar side, no relative GT3 curled reference offsets.
        palm_u=H@unit(rest['finger_2_1_'+side]-rest['hand_'+side]);palm_v=unit(axis-palm_u*np.dot(axis,palm_u));palm_n=np.cross(palm_u,palm_v)*(-1 if side=='L' else 1)
        straight=unit(H@v1-palm_n*np.dot(H@v1,palm_n));ranges=((-10,0,10),(0,25,50,75),(0,25,50,75,100),(0,30))
    for spread in ranges[0]:
     for a0 in ranges[1]:
      for a1 in ranges[2]:
       # For thumb: a0 is CMC flex, a1 is opposition axial rotation,
       # a2 is MCP/IP flex. For fingers these remain joint flex angles.
       for a2 in ranges[3]:
        if is_thumb:
            R0=axis_rot(ax2,spread)@axis_rot(thumb_long,a1)@axis_rot(axis,a0)@H;R1=axis_rot(R0@H.T@axis,a2)@R0;R2=axis_rot(R1@H.T@axis,a2*.5)@R1
        elif neutral_joints:
            base_dir=unit(axis_rot(palm_n,spread)@straight);flex_axis=unit(np.cross(base_dir,-palm_n));d0=axis_rot(flex_axis,a0)@base_dir;d1=axis_rot(flex_axis,a0+a1)@base_dir;d2=axis_rot(flex_axis,a0+a1+a2)@base_dir
            R0=align(H@v1,d0)@H;R1=align(R0@v2,d1)@R0;R2=align(R1@v2,d2)@R1
        else:R0=axis_rot(ax2,spread)@axis_rot(axis,a0)@H;R1=axis_rot(R0@H.T@axis,a1)@R0;R2=axis_rot(R1@H.T@axis,a2)@R1
        b0=root+R0@v1;c0=b0+R1@v2;poses=dict(base_poses); dp={a:(R0,root),b:(R1,b0),c:(R2,c0)};poses.update(dp)
        bend=angle(b0-root,c0-b0)
        if bend>110.:continue
        v=skin_subset(m,ids,poses);pairs=geom.intersection_pairs(v[ix]); near=geom.query(v.min(0)-1,v.max(0)+1);ds=point_surface_dist(v[sample],geom.triangles[near]) if len(near) else np.full(len(sample),10.)
        touch=int(np.sum(ds<.3)); priority=3 if opposition and (is_thumb or a.startswith(('finger_2_','finger_3_'))) else 1
        score=100*len(pairs)+priority*(max(0,float(ds.min())-.30)*20+max(0,3-touch)*4)+.025*(abs(a0)+abs(a1)+abs(a2)+abs(spread));
        if opposition and a.startswith('finger_2_'):score+=60*max(0,float(ds.min())-.30)
        if opposition and a.startswith('finger_1_'):score+=20*max(0,float(ds.min())-.80)
        candidates.append((score,len(pairs),touch,float(ds.min()),(spread,a0,a1,a2),dp))
    # Diverse low-collision solutions, not duplicate distal flex variants.
    ordered=sorted(candidates,key=lambda x:x[0]);picked=[];seen=set()
    for q in ordered:
        key=q[4][:2]
        if key not in seen:picked.append(q);seen.add(key)
        if len(picked)>=(12 if opposition and is_thumb else 8):break
    # Include undeformed digit as an exact baseline candidate if valid.
    neutral=next((q for q in ordered if q[4]==(0,0,0,0)),None)
    if neutral is not None and all(q is not neutral for q in picked):picked.append(neutral)
    return picked

def pair_detail(t0,t1):
    pairs=TriangleHash(t0,cell=1.).intersection_pairs(t1)
    if not len(pairs):return None
    qa=t1[pairs[:,0]];qb=t0[pairs[:,1]];aa=np.concatenate([qa,qb]);
    # Local span: smaller signed distance excursion across each triangle's
    # counterpart plane, max over pairs. Not true penetration depth.
    def span(a,b):
        n=np.cross(b[:,1]-b[:,0],b[:,2]-b[:,0]);n=n/np.maximum(np.linalg.norm(n,axis=1)[:,None],1e-12);d=np.einsum('nij,nj->ni',a-b[:,0,None,:],n);return np.maximum(0,np.minimum(d.max(1),-d.min(1)))
    return dict(triangle_pairs=len(pairs),aabb_min_cm=aa.min((0,1)).tolist(),aabb_max_cm=aa.max((0,1)).tolist(),local_plane_span_cm=float(np.maximum(span(qa,qb),span(qb,qa)).max()))

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--opposition',action='store_true');ap.add_argument('--representative-only',action='store_true');ap.add_argument('--remaining-only',action='store_true');ap.add_argument('--alternate-palm',action='store_true');ap.add_argument('--glb',type=Path);ap.add_argument('--direct-wheel-palm',action='store_true');ap.add_argument('--inverse-bind-rest',action='store_true');ap.add_argument('--neutral-joints',action='store_true');ap.add_argument('--family',type=int,choices=(0,7));args=ap.parse_args()
    root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(args.glb or p/'driver-crest-v15.glb',None if args.inverse_bind_rest else p/'runtime-v15-scapula/cockpit.txt.bones.csv');rest=m.rest;
    if args.inverse_bind_rest:
        baseline=load_v15(p/'driver-crest-v15.glb',p/'runtime-v15-scapula/cockpit.txt.bones.csv').rest
        unchanged=[n for n in rest if not n.startswith(('finger_','thumb_'))]
        if max(np.linalg.norm(rest[n]-baseline[n]) for n in unchanged)>.01:raise ValueError('non-hand reference changed')
        for side in ('R','L'):
            for stem in [f'finger_{j}_' for j in range(4)]+['thumb_']:
                chain0=[f'{stem}{i}_{side}' for i in (1,2,3)]
                for i,n in enumerate(chain0[:-1]):
                    e=chain0[i+1];
                    if abs(np.linalg.norm(rest[n]-rest[e])-np.linalg.norm(baseline[n]-baseline[e]))>.15:raise ValueError('digit segment length changed: '+n)
    fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');results=[]
    names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
    for id,h,tilt,sta,roll,pitch,twist,shift in [(0,[-24,-37,50.35],25,25,30,0,20,1.75),(7,[-36,37,52.2],0,28,20,-15,-20,2.)]:
      if args.family is not None and id!=args.family:continue
      if args.representative_only and args.family is None and id!=0:continue
      if args.alternate_palm and id==0:pitch,twist,shift=-15,-20,1.5
      f=fits[id];_,parts=load_export(p/'runtime-road-v2-fit-export-null'/f'cockpit.txt.fit-export.{id:02}.bin');geo=parts[7];geom=TriangleHash(geo,cell=2.)
      for side,sign in ([('R',-1)] if args.representative_only else [('R',-1),('L',1)]):
        if args.remaining_only and id==0 and side=='R':continue
        r=run(f,rest,np.array(h),tilt,side,np.zeros(3),0,sta,sign*roll,33);w=np.array(r[8]);H=r[-1];S=np.array(r[7]);hn='hand_'+side;U=unit(rest['finger_2_1_'+side]-rest[hn]);V=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);N=np.cross(U,V)*(-1 if side=='L' else 1);a=rest[hn]+5.265*U-2.184*N
        D=axis_rot(H@U,-sign*twist)@axis_rot(H@V,-sign*pitch)@H;pad=S+H@N*shift;ww=pad+D@(rest[hn]-a);wide=D@V
        if args.direct_wheel_palm:
            # Direct wheel-local frame: proximal palm axis points forward,
            # MCP row follows rim tangent, palmar side faces ring. No GT3 transfer.
            if not args.glb:raise ValueError('direct-wheel-palm requires replacement glove')
            V0=unit(V-U*np.dot(U,V));N0=np.cross(U,V0)*(-1 if side=='L' else 1);refbasis=np.column_stack([U,V0,N0]);wheelQ=rot_y(14.);local=m.vertices[dom==hn]-rest[hn];palm_tri0=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];pid,pix=np.unique(palm_tri0,return_inverse=True);pix=pix.reshape(-1,3);R0=rot_y(-tilt);cl=np.array(h)+R0@rest['clavicle_'+side];sh=np.array(h)+R0@rest['upperarm_'+side];options=[]
            for sta0 in (15,25,35):
             st=axis_rot([1.,0.,0.],sign*sta0);rad=wheelQ@st@np.array([0.,sign,0.]);tangent=wheelQ@st@np.array([0.,0.,1.]);ax=wheelQ@np.array([1.,0.,0.]);
             # For a neutral hand the index is above little: tangent positive
             # Z. Use frame handedness rather than a mirrored rotation matrix.
             for incline in (-15,0,15):
              u0=unit(axis_rot(tangent,incline)@ax);v0=unit(tangent-u0*np.dot(u0,tangent));n0=np.cross(u0,v0)*(-1 if side=='L' else 1);targetbasis=np.column_stack([u0,v0,n0]);DD=targetbasis@refbasis.T
              if np.linalg.det(DD)<.999:continue
              if np.dot(n0,rad)<.5:continue
              vv=math.sin(math.radians(sta0));thumbbum=math.exp(-((abs(vv)-.264)/.167)**2) if id==0 else 0.;rr=f['radius'] if id==0 else 16.92+.38*math.cos(math.radians(sta0))**2;rim0=f['wheel']+wheelQ@st@np.array([-.327*thumbbum,sign*rr,0.]);norm=unit(n0-tangent*np.dot(n0,tangent));aa=1.77+.28*thumbbum if id==0 else 1.48;bb=aa if id==0 else 1.47;thick=1/math.sqrt((np.dot(norm,ax)/aa)**2+(np.dot(norm,rad)/bb)**2);
              for anchorU in (7.,8.2,9.):
               mask=(abs(local@U-anchorU)<1.1)&(abs(local@V)<2.);q=local[mask]
               if not len(q):continue
               a0=rest[hn]+q[np.argmin(q@N0)]
               for ss in (0.,.35,.70,1.05):
                pad0=rim0+norm*(thick+.08+ss);w0=pad0+DD@(rest[hn]-a0);tmp={n:(DD,w0+DD@(rest[n]-rest[hn])) for n in rest if n==hn or n.endswith('_'+side) and n.startswith(('finger_','thumb_'))};vv0=skin_subset(m,pid,tmp);cross=len(geom.intersection_pairs(vv0[pix]));near=geom.query(vv0.min(0)-1,vv0.max(0)+1)
                if cross or not len(near):continue
                ds0=point_surface_dist(vv0,geo[near]);ct=int(np.sum(ds0<.3));arms=[]
                for pro in (0,5):
                 shoulder=cl+axis_rot(R0@np.array([0,0,1]),-sign*pro)@(sh-cl)
                 for pole in (-.45,-.2,.12):
                  sol=bounded_chain(shoulder,w0,np.array([-.42,sign*pole,-1]),33.9,27.2)
                  if sol and sol[2]<=145 and sol[3]<=.3:arms.append((angle(w0-sol[1],DD@U),sol[2],sol[3]))
                if arms and min(arms)[0]<=45 and ct>=3:
                 # Choose genuine proximal contact and low wrist flex; do not
                 # optimize clearance alone via unnecessarily separated palm.
                 score=-ct+ss*.5+abs(incline)*.02+min(arms)[0]*.10
                 options.append((score,DD,pad0,w0,a0,sta0,incline,ss,anchorU,ct,min(arms)))
            if not options:
                print(NAMES[id],side,'direct wheel frame no feasible palm contact',flush=True);results.append(dict(family=NAMES[id],side=side,status='no feasible direct wheel palm'));continue
            _,D,pad,ww,a,sta0,incline,ss,au,ct,arm=min(options,key=lambda z:z[0]);wide=D@V;direct_info=dict(station_deg=sta0,axial_incline_deg=incline,offset_cm=ss,anchorU_cm=au,palm_contact_vertices=ct,wrist_elbow_root=list(arm));print('direct wheel palm',direct_info,flush=True)
        elif args.glb:
            # Anchor the actual central palmar skin sample of the replacement
            # glove to the wheel section, not the old V15 pad projection.
            local=m.vertices[dom==hn]-rest[hn];mask=(abs(local@U-5.265)<1.2)&(abs(local@V)<1.5);q=local[mask];a=rest[hn]+q[np.argmin(q@N)]
            palm_tri0=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];pid,pix=np.unique(palm_tri0,return_inverse=True);pix=pix.reshape(-1,3)
            R0=rot_y(-tilt);cl=np.array(h)+R0@rest['clavicle_'+side];sh=np.array(h)+R0@rest['upperarm_'+side];options=[]
            for pp in (-20,-10,0,10,20):
             for tt in (-20,0,20):
              DD=axis_rot(H@U,-sign*tt)@axis_rot(H@V,-sign*pp)@H
              for ss in (0,.25,.5,.75,1.,1.25,1.5):
               pad0=S+H@N*ss;w0=pad0+DD@(rest[hn]-a);tmp={n:(DD,w0+DD@(rest[n]-rest[hn])) for n in rest if n==hn or n.endswith('_'+side) and n.startswith(('finger_','thumb_'))};vv=skin_subset(m,pid,tmp);cross=len(geom.intersection_pairs(vv[pix]));near=geom.query(vv.min(0)-1,vv.max(0)+1)
               if cross or not len(near):continue
               ds0=point_surface_dist(vv,geo[near]);contacts0=int(np.sum(ds0<.3));arms=[]
               for pro in (0,5):
                shoulder=cl+axis_rot(R0@np.array([0,0,1]),-sign*pro)@(sh-cl)
                for pole in (-.45,-.2,.12):
                 sol=bounded_chain(shoulder,w0,np.array([-.42,sign*pole,-1]),33.9,27.2)
                 if sol and sol[2]<=145 and sol[3]<=.3:arms.append((angle(w0-sol[1],DD@U),sol[2],sol[3]))
               if arms and min(arms)[0]<=45 and contacts0>=3:options.append((-contacts0+ss*.5+abs(pp)*.02+abs(tt)*.02,DD,pad0,w0,pp,tt,ss,contacts0,min(arms)))
            if not options:
                print(NAMES[id],side,'replacement glove no feasible palm contact',flush=True);results.append(dict(family=NAMES[id],side=side,status='no feasible replacement glove palm'));continue
            _,D,pad,ww,pp,tt,ss,ct,arm=min(options,key=lambda z:z[0]);wide=D@V;print('actual replacement palm',pp,tt,ss,'contacts',ct,'arm',arm,flush=True)
        base={n:(D,ww+D@(rest[n]-rest[hn])) for n in rest if n==hn or n.endswith('_'+side) and n.startswith(('finger_','thumb_'))};palm_tri=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];ids,ix=np.unique(palm_tri,return_inverse=True);v=skin_subset(m,ids,base);palm_cross=int(len(geom.intersection_pairs(v[ix.reshape(-1,3)]))); near=geom.query(v.min(0)-1,v.max(0)+1);dist=point_surface_dist(v,geo[near]);print(NAMES[id],side,'palm',palm_cross,'near',int(np.sum(dist<.3)),flush=True)
        found=[];details={};
        for label,digits in [(name,[f'finger_{j}_{i}_{side}' for i in (1,2,3)]) for j,name in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{i}_{side}' for i in (1,2,3)])]:
            candidates=digit(m,rest,geom,(D,ww),side,digits,wide,base,args.opposition,args.neutral_joints);found.append((label,digits,candidates));print(label,candidates[0][:5],flush=True)
        # Exact inter-digit collision matrix is cached across bounded beam search.
        # Different digit interiors use disjoint dominant groups; shared webs are
        # excluded. Baseline source self crossings are reported separately.
        meshsets=[];hashsets=[];baseline=[]
        for _,digits,candidates in found:
            q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);j0=j0.reshape(-1,3);baseline.append(skin_subset(m,i0,base)[j0]);arr=[]
            for candidate in candidates:
                ps=dict(base);ps.update(candidate[5]);arr.append(skin_subset(m,i0,ps)[j0])
            meshsets.append(arr);hashsets.append([TriangleHash(z,cell=1.) for z in arr])
        baseline_self={};baseline_detail={};cache={}
        for j in range(len(found)):
            for i in range(j):
                n=int(len(TriangleHash(baseline[i],cell=1.).intersection_pairs(baseline[j])))
                if n:
                    pairname=found[i][0]+'/'+found[j][0];baseline_self[pairname]=n;baseline_detail[pairname]=pair_detail(baseline[i],baseline[j])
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
            best=candidates[best_combo[1][j]];chosen.append((label,digits,best));pose.update(best[5]);details[label]={'crossings':best[1],'sample_contacts':best[2],'min_gap_cm':best[3],'angles_spread_proximal_middle_distal':best[4], 'angle_convention':'thumb CMC spread/flex/opposition/MCP-IP flex' if args.opposition and label=='thumb' else 'absolute anatomical finger abduction/MCP/PIP/DIP flex' if args.neutral_joints else 'finger spread/proximal/middle/distal flex','targets_cm':{k:v[1].tolist() for k,v in best[5].items()}, 'wheel_local_targets_cm':{k:(rot_y(-14.)@(v[1]-f['wheel'])).tolist() for k,v in best[5].items()}, 'wheel_local_rotation_from_reference':{k:(rot_y(-14.)@v[0]).tolist() for k,v in best[5].items()}}
        alltri=m.triangles[np.all(np.isin(dom[m.triangles],list(base)),axis=1)];ids,ix=np.unique(alltri,return_inverse=True);v=skin_subset(m,ids,pose);contacts=int(len(geom.intersection_pairs(v[ix.reshape(-1,3)])))
        # Disjoint strongly dominated digit interiors, not shared web/transition triangles.
        groups={}
        for label,digits,_ in chosen:
            q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);groups[label]=skin_subset(m,i0,pose)[j0.reshape(-1,3)]
        selfcross={};selfdetail={}
        for i,(label,t0) in enumerate(groups.items()):
            for label2,t1 in list(groups.items())[i+1:]:
                n=int(len(TriangleHash(t0,cell=1.).intersection_pairs(t1)))
                if n:selfcross[label+'/'+label2]=n;selfdetail[label+'/'+label2]=pair_detail(t0,t1)
        row=dict(family=NAMES[id],side=side,direct_wheel_palm=direct_info if args.direct_wheel_palm else None,glb_path=str(args.glb) if args.glb else 'driver-crest-v15.glb',palm_ref_anchor_cm=a.tolist(),palm_crossings=palm_cross,palm_near_vertices=int(np.sum(dist<.3)),palm_min_gap_cm=float(dist.min()),whole_glove_crossings=contacts,nonadjacent_digit_interior_crossings=selfcross,baseline_source_digit_interior_crossings=baseline_self,baseline_source_pair_detail=baseline_detail,selected_pair_detail=selfdetail,coupled_beam_score=best_combo[0],cached_pair_checks=len(cache),digits=details,palm_support_cm=pad.tolist(),wrist_cm=ww.tolist(),wheel_local_palm_support_cm=(rot_y(-14.)@(pad-f["wheel"])).tolist(),wheel_local_wrist_cm=(rot_y(-14.)@(ww-f["wheel"])).tolist(),wheel_local_palm_rotation_from_reference=(rot_y(-14.)@D).tolist());results.append(row);print('WHOLE',row['whole_glove_crossings'],'SELF',selfcross,flush=True)
    with args.out.open('x',encoding='utf-8') as out:json.dump({'limitations':'Actual RFIT/weighted GLB neutral static approximate pose. No skin signed penetration depth/contained solids or dynamic proof; sample contacts are not contact patch force. Coupled bounded beam search across up to 9 diverse choices per digit; actual motion and visual acceptance are not proven.', 'results':results},out,indent=2)
if __name__=='__main__':main()

"""Exact V17 skin / RFIT neutral feasibility for approved low-seat prototypes.
Body and wheel fixed dimensions; seat foam is reshaped only above real floor.
Actual pose/contacts still require UE; this is a bounded static screen.
"""
from road_roof_seat_audit import *
from road_sleeve_clearance import arm_pose
from road_exact_glove_fit import point_surface_dist

def test_candidate(f,parts,model,prof,cand,geometry_only=False):
    rest=model.rest;family=f['family'];h=np.array(cand['pelvis_cm']);tilt=cand['recline_deg'];R=rot_y(-tilt);Q=rot_y(14.);up=lambda n:h+R@rest[n];hn=up('neck')+rest['head']-rest['neck'];poses={n:(R,up(n)) for n in ('spine_lower','spine_upper','chest')};poses['pelvis']=(np.eye(3),h+rest['pelvis']);poses['neck']=(np.eye(3),up('neck'));poses['head']=(np.eye(3),hn)
    arm=[]
    for side in ('R','L'):
        ref=prof[side]['wheel_local_joints'];base={n:(Q@np.asarray(v['rotation_from_reference']),f['wheel']+Q@np.asarray(v['position_cm'])) for n,v in ref.items()};wrot,wrist=base['hand_'+side];choices=[]
        for pro in (0.,5.):
            for pole in (-.45,-.20,.12):
                a=arm_pose(rest,side,h,R,wrist,wrot,pro,pole,-.42)
                if a:choices.append(a)
        if not choices:return dict(status='arm rejected',side=side)
        a=min(choices,key=lambda x:x[1]);poses.update(a[0]);poses.update(base);arm.append(dict(side=side,elbow=a[2],wrist=a[3],rooterr=a[4]))
    if f['manual']:pads=[f['pads'][0].copy(),f['pads'][2].copy()]
    else:
        pads=[f['pads'][-1].copy() if family==5 else np.r_[f['wheel'][0]+42.,f['wheel'][1]-12.,f['floor']+9.,-.1,0.,5.4],f['pads'][1].copy()]
    pads[0][0]-=2.5;pads[0][2]-=3.
    legs=[]
    for side,sign,pad in zip(('R','L'),(-1,1),pads):
        hip,knee,foot=[k+'_'+side for k in ('thigh','shin','foot')];hp=h+rest[hip];q=ankle_for(pad,f['floor'])
        if q is None:return dict(status='foot support rejected',side=side)
        _,ankle,boot=q;sol=chain(hp,ankle,np.array([0.,sign*.12,1.]),43.5,43.)
        if sol is None or not 20<=sol[1]<=160:return dict(status='leg rejected',side=side)
        k,a=sol;poses[hip]=(align(rest[knee]-rest[hip],k-hp),hp);poses[knee]=(align(rest[foot]-rest[knee],ankle-k),k);poses[foot]=(boot,ankle);legs.append(dict(side=side,knee_deg=a,knee=k.tolist(),ankle=ankle.tolist()))
    v=deform_skin(model,poses);t=v[model.triangles];
    if geometry_only:return v,t,h,poses
    floor=f['floor']+.35;source=cand['old_surface_cm'];target=cand['seat_surface_cm'];tr=np.array([cand['translation_x_cm'],0.,cand['delta_z_cm']]);seat=parts[4].astype(float).copy();start=float(seat[:,:,2].min());z=seat[:,:,2];seat[:,:,2]=np.where(z<=source,floor+(z-start)*(target-floor)/(source-start),z+tr[2]);seat[:,:,0]+=tr[0]
    b=parts[5].reshape(-1,3);bottom=b[b[:,2]<b[:,2].min()+2.];pivot=np.array([float(np.median(bottom[:,0])),f['H'][1],float(np.median(bottom[:,2]))]);back=transform(parts[5],R,pivot,tr)
    counts={};areas={}
    for k in (1,2,3,7):
        geom=TriangleHash(parts[k],cell=5);p=geom.intersection_pairs(t);counts[str(k)]=len(p)
        if len(p):
            ids=np.unique(np.asarray(p)[:,0]);vv=t[ids];areas[str(k)]=[vv.min(axis=(0,1)).tolist(),vv.max(axis=(0,1)).tolist()]
    for n,g in [('cushion',seat),('back',back)]:counts[n]=len(TriangleHash(g,cell=5).intersection_pairs(t))
    body_region={};nms=np.array(model.names);dom=nms[model.joints[np.arange(len(model.vertices)),np.argmax(model.weights,axis=1)]]
    for name,g,select in [('cushion',seat,np.isin(dom,['pelvis','thigh_R','thigh_L'])&(v[:,2]<h[2]+5)),('back',back,np.isin(dom,['pelvis','spine_lower','spine_upper','chest'])&(v[:,0]<h[0]-5))]:
        vertices=v[select];geo=TriangleHash(g,cell=3.);gaps=[]
        for q in vertices:
            near=geo.query(q-8.,q+8.)
            if len(near):gaps.append(float(point_surface_dist(q[None,:],g[near])[0]))
        body_region[name]=dict(vertices=len(vertices),near_patch_count=sum(x<=.3 for x in gaps),min_gap=min(gaps,default=99.),median_gap=float(np.median(gaps)) if gaps else 99.)
    hard0=merged(parts,(1,2,3));hard=TriangleHash(hard0,cell=5)
    support_candidates=[]
    if family==10:
        # Source seatback is far behind adult posterior at this low seating
        # position. Move only the visual seatback on its cushion to close gap;
        # taper the bottom below floor using an intact monotone shell map.
        # Keep current seat cushion shape unless exact support proves local
        # upward upholstery contour needed, never move human/exterior.
        backverts=back.copy();bmin=float(backverts[:,:,2].min());z=backverts[:,:,2]
        backverts[:,:,2]=np.where(z<40.,floor+(z-bmin)*(40.-floor)/(40.-bmin),z)
        bselect=np.isin(dom,['pelvis','spine_lower','spine_upper','chest'])&(v[:,0]<h[0]-5); bv=v[bselect]
        for bx in (12.,13.,14.,14.5,15.):
            g=backverts+np.array([bx,0.,0.]);gh=TriangleHash(g,cell=4);pp=gh.intersection_pairs(t);hh=hard.intersection_pairs(g);gaps=[]
            for q in bv:
                near=gh.query(q-5.,q+5.)
                if len(near):gaps.append(float(point_surface_dist(q[None,:],g[near])[0]))
            support_candidates.append(dict(back_shift_x=bx,back_floor_map=[bmin,floor,40.],body_intersections=len(pp),hard_intersections=len(hh),near_count=sum(x<=.3 for x in gaps),min_gap=min(gaps,default=99.)))
        # Actual body envelope local contour of top surface; use original
        # mesh coordinates, all equivalent positions receive identical delta.
        # Only lift near supported gluteal contact where underside exists.
        bh=TriangleHash(t,cell=3.);unique,inv=np.unique(seat.reshape(-1,3),axis=0,return_inverse=True);moved=unique.copy();delta=[]
        for i,q in enumerate(unique):
            if not (h[0]-14<q[0]<h[0]+20 and abs(q[1]-h[1])<18 and q[2]>target-1.5):continue
            hh=bh.vertical_hits(q[0],q[1]);hh=[x for x in hh if x>=floor and x<h[2]+8]
            if not hh:continue
            low=min(hh);dz=low-q[2]-.15
            if .02<dz<=2.:moved[i,2]+=dz;delta.append([q.tolist(),float(dz)])
        cs=moved[inv].reshape(seat.shape);gs=TriangleHash(cs,cell=3.);pp=gs.intersection_pairs(t);hh=hard.intersection_pairs(cs);vv=v[np.isin(dom,['pelvis','thigh_R','thigh_L'])&(v[:,2]<h[2]+5)];gaps=[]
        for q in vv:
            near=gs.query(q-5.,q+5.)
            if len(near):gaps.append(float(point_surface_dist(q[None,:],cs[near])[0]))
        support_candidates.append(dict(cushion_contour=dict(delta=delta,body_intersections=len(pp),hard_intersections=len(hh),near_count=sum(x<=.3 for x in gaps),min_gap=min(gaps,default=99.))))
    sh=np.concatenate([seat,back]);pairs=hard.intersection_pairs(sh);counts['seat_hard']=len(pairs)
    seat_hits=[]
    if len(pairs):
        ids=np.unique(np.asarray(pairs)[:,0]);vv=sh[ids];seat_hits=[vv.min(axis=(0,1)).tolist(),vv.max(axis=(0,1)).tolist(),int((ids<len(seat)).sum()),int((ids>=len(seat)).sum())]
    return dict(status='static candidate only',arm=arm,legs=legs,crossings=counts,body_hit_aabb=areas,seat_support=body_region,support_candidates=support_candidates,seat_hard_hit_aabb_and_parts=seat_hits,seat_floor=floor,source_bottom=start,back_pivot=pivot.tolist())

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--out',type=Path,required=True);ap.add_argument('--families',nargs='+',type=int,default=[10]);a=ap.parse_args();root=Path(__file__).resolve().parents[2];work=root/'target/driver-redesign-20261229';base=work/'runtime-road-v2-fit-export-null';m=load_v15(work/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');src=json.loads((work/'road-roof-seat-audit-v2.json').read_text());out=[]
    for i in a.families:
        _,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');r=next(v for v in src if v['family']==i) if i in (5,10) else (json.loads((work/'road-mc20-roof-seat-v2.json').read_text())[0] if i==12 else next(v for v in json.loads((work/'road-roof-seat-column-v2.json').read_text()) if v['family']==i));prof=load_profile(base,i);model=m if i!=12 else load_v15(work/'driver-crest-v17-mc20-pad.glb')
        candidates=[v for v in r['best'] if v['head_pitch_deg']==0 and v['gaps_cm']['trim'] is not None and v['gaps_cm']['trim']>.3 and not any(v.get('visual_column_shift_cm',[0,0,0]))][:1]
        if i==5:candidates=[v for v in r['best'] if v['translation_x_cm']==12 and v['head_pitch_deg']==0 and v['gaps_cm']['trim'] is not None][:2]
        for c in candidates:
            q=test_candidate(f[i],parts,model,prof,c);out.append(dict(family=i,candidate=c,result=q));print(NAMES[i],c['pelvis_cm'],c['recline_deg'],q,flush=True)
    with a.out.open('x',encoding='utf8') as fo:json.dump(out,fo,indent=2)
if __name__=='__main__':main()

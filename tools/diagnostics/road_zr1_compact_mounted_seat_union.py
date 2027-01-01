"""Independent C8 ZR1 source-shaped GT1-style seat after mounted lower corridor.
2025 OEM 1LZ GT1/Competition Sport, 3LZ GT2/Competition Sport; source trim
does not identify grade. Existing RoadGmArt material/bolsters/head restraint
preserved, no OEM CAD claim. Only run if exact lower corridor is complete.
"""
from road_db11_smooth_transition import *
from road_molded_seat_mounts import rod
from road_molded_seat import clip_polygon
from road_db11_transfer_union_mold import direct_fullcell

def contact_distribution(s,mesh,H):
    v,ix=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);gh=TriangleHash(mesh,3.);near=np.zeros(len(v),dtype=bool);sg=np.full(len(v),np.nan)
    eligible=(abs(v[:,1]-H[1])<=22.)&(v[:,2]<H[2])&(v[:,0]>H[0]-18.)&(v[:,0]<H[0]+26.)
    for i in np.flatnonzero(eligible):
        q=v[i];j=gh.query(q-1.,q+1.)
        if not len(j):continue
        gap=float(point_surface_dist(q[None,:],mesh[j])[0])
        if gap>.30:continue
        hits=gh.vertical_hits(q[0],q[1])
        if not len(hits):continue
        signed=float(q[2]-max(hits));sg[i]=signed
        if signed>=-1.e-5:near[i]=True
    ii=ix[np.all(near[ix],axis=1)];tri=v[ii];area=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)/2.;cent=tri.mean(1);out={}
    for side,sign in [('left',-1),('right',1)]:
        s0=(cent[:,1]-H[1])*sign>0;row={}
        for reg,flag in [('glute',cent[:,0]<=H[0]+3.),('proximal_thigh',cent[:,0]>H[0]+3.)]:
            choose=np.flatnonzero(s0&flag);total=float(area[choose].sum());q=cent[choose]
            edges={};parents={int(k):int(k) for k in choose}
            def find(k):
                while parents[k]!=k:parents[k]=parents[parents[k]];k=parents[k]
                return k
            for k in choose:
                for a,b in ((ii[k,0],ii[k,1]),(ii[k,1],ii[k,2]),(ii[k,2],ii[k,0])):
                    key=tuple(sorted((int(a),int(b))))
                    if key in edges:parents[find(int(k))]=find(edges[key])
                    else:edges[key]=int(k)
            sums={}
            for k in choose:
                root=find(int(k));sums[root]=sums.get(root,0.)+float(area[k])
            row[reg]=dict(area_cm2=total,centroid_cm=(np.average(q,axis=0,weights=area[choose]).tolist() if total else None),largest_contiguous_patch_cm2=max(sums.values(),default=0.),component_count=len(sums),vertices=int(len(np.unique(ii[choose]))),min_signed_vertical_cm=float(np.min(sg[np.unique(ii[choose])])) if len(choose) else None)
        out[side]=row
    out['minimum_near_signed_gap_cm']=float(np.nanmin(sg)) if np.any(np.isfinite(sg)) else None
    return out
def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');H=np.array([-22.,-35.,42.85])
 proof=json.loads((p/'zr1-compact-wall-mounted-transfer-proof.json').read_text());assert proof.get('pass_corridor') and len(proof['rows'])==proof['expected']==78,'not approved lower corridor'
 raw=np.load(p/'zr1-fullbody-lower-clock-skins.npy',mmap_mode='r');low=np.load(p/'zr1-compact-wall-mounted-full-lower-skins.npy',mmap_mode='r')
 names=np.array(m.names)[m.joints];lower=['pelvis']+[a+'_'+s for s in ('R','L') for a in ('thigh','shin','foot')];mask=np.any(np.any((m.weights>0)&np.isin(names,lower),axis=1)[m.triangles],axis=1);assert low.shape[0]==78 and low.shape[1]==int(mask.sum()), (low.shape,mask.sum())
 # Old upper exactly unchanged, old lower EXCLUDED. All actual lower mixed
 # joints included in new 78 states, no old rejected lower geometry in union.
 upper=np.asarray(raw[:,m.triangles[~mask]]);lo=np.array([-93.,-64.,23.]);hi=np.array([6.,-8.,119.]);crop=lambda t:t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]
 union=dedup(np.concatenate([crop(t) for t in [*upper,*low]]));body=TriangleHash(union,3.)
 _,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');trim=np.load(p/'zr1-trim-profile-fit-part2.npy');hard=TriangleHash(np.concatenate([parts[1],trim,parts[3]]),4.);floor=TriangleHash(parts[2],3.)
 source=(p/'RoadZR1MoldedSeatCandidate.inl').read_text();mountold=(p/'RoadZR1SeatMountCandidate.inl').read_text();old={k:read_grid(source,'ZR1Molded'+k) for k in ('Cushion','Back','Head')};results={};new={};mesh={}
 print('complete relevant exact source union',len(union),'new lower',low.shape,'old upper',upper.shape,flush=True)
 # Direct projected cap over entire revised lower envelopes. Old surface is
 # the source-shaped anchor; no upward redesign to exaggerate bolster.
 # Cushion lower only, exact face constraints, physical slope bound.
 for name,axis,thick,slope,lim in [('Cushion',2,3.,1.1,1.4),('Back',0,3.5,1.2,1.75),('Head',0,4.,1.2,1.)]:
  g0=old[name];d=-np.eye(3)[axis];vv,ii=closed_grid(g0,d,thick);t0=vv[ii];before=body.intersection_pairs(t0)
  if name=="Cushion" and len(before):
   # Exact direct full-cell projected constraints on complete revised body union.
   g,diag=direct_fullcell(g0,body,union);g=lower_lipschitz(g,axis,slope);vv,ii=closed_grid(g,d,thick);t=vv[ii];rec=dict(initial_crossings=len(before),full_cell=diag)
  elif len(before):
   g,t,rec=seat_mesh(g0,axis,thick,body,union,lim);g=lower_lipschitz(g,axis,slope);vv,ii=closed_grid(g,d,thick);t=vv[ii]
  else:g=g0.copy();t=t0;rec=dict(initial_crossings=0,remaining=0,max_required_relief_cm=0.)
  # Exact prior lower side support must remain above local floor. This does
  # not alter occupant scale, pelvis, wheel, pedal, shell or OEM trim choice.
  delta=g0[:,:,axis]-g[:,:,axis];rec.update(before=len(before),body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),max_relief_cm=float(delta.max()),changed_nodes=int((delta>1e-7).sum()),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()],max_adjacent_cm=float(max(abs(np.diff(g[:,:,axis],axis=0)).max(),abs(np.diff(g[:,:,axis],axis=1)).max())))
  samples=low if name=='Cushion' else upper
  if name in ('Cushion','Back'):
   # Reuse exact independent poses, each support area measured on actual
   # skin mesh, not bbox. 4 distinct lower endpoints and old upper12.
   ss=[samples[i] for i in ([0,20,21,41] if name=='Cushion' else list(range(len(samples))))]
   rec['support_before']=[support(x,t0,H,name) for x in ss];rec['support_after']=[support(x,t,H,name) for x in ss]
  results[name]=rec;new[name]=g;mesh[name]=t;print(name,{k:v for k,v in rec.items()if 'support'not in k},flush=True)
 if any(q['body'] or q['hard'] or q.get('rejected') for q in results.values()):
  (p/'zr1-compact-mounted-seat-union-proof.json').write_text(json.dumps(dict(results=results,accepted=False),indent=2));return
 # Match physical mounting rails/feet to exact revised cushion underside
 # at the same original track locations. No car floor modification.
 c=new['Cushion'];ch=TriangleHash(mesh['Cushion'],3.);mounts=[];rr=[]
 for x in (-40.,-13.):
  for y in (-48.,-22.):
   xx=np.linspace(x-2.,x+2.,5);yy=np.linspace(y-1.5,y+1.5,5);top=np.zeros((5,5,3));bottom=top.copy();floor_bound=[]
   for i,u in enumerate(xx):
    for j,v in enumerate(yy):
     z=floor.vertical_hits(u,v);z=z[(z>=24.)&(z<=30.)];cs=ch.vertical_hits(u,v);assert len(z) and len(cs);top[i,j]=[u,v,min(cs)+.015];bottom[i,j]=[u,v,max(z)+.03];floor_bound.append(float(max(z)))
   V,I=closed_grid(top,[0,0,-1],1.);V[len(top.reshape(-1,3)):]=bottom.reshape(-1,3);t=V[I]
   row=dict(body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),min_stack_cm=float((top[:,:,2]-bottom[:,:,2]).min()),floor_gap=.03,foam_overlap=.015);rr.append(row);mounts.append(t)
 # Preserve prior head-support actual attachment if back/head local change
 # does not break embedding. Remaining old code uses 4 rail meshes of
 # identical 5×5 topology followed by 2 independent bent posts.
 q=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mountold),dtype=float).reshape(-1,3,3)
 _,ii=closed_grid(np.zeros((5,5,3)),[0,0,-1],1.);posts=q[len(ii)*4:];assert len(posts)==192
 ph=TriangleHash(posts,3.);post=dict(body=len(body.intersection_pairs(posts)),hard=len(hard.intersection_pairs(posts)),back_attachment=len(ph.intersection_pairs(mesh['Back'])),head_attachment=len(ph.intersection_pairs(mesh['Head'])))
 print('mounts',rr,'posts',post,flush=True);results['Rails']=rr;results['HeadPosts']=post
 accepted=all(not x['body'] and not x['hard'] and x['min_stack_cm']>.25 for x in rr) and not post['body'] and not post['hard'] and post['back_attachment']>0 and post['head_attachment']>0
 # The original70% diagnostic comparator used a penetrating old pad, not
 # an actual contract or physically valid support baseline. Report it explicitly.
 distribution=[contact_distribution(low[i],mesh['Cushion'],H) for i in [0,20,21,41]]
 results['Cushion']['bilateral_support']=distribution
 results['Cushion']['invalid_old_penetrating_area_ratio']=[b['face_area_cm2']/a['face_area_cm2'] for a,b in zip(results['Cushion']['support_before'],results['Cushion']['support_after'])]
 for d0 in distribution:
  for side in ('left','right'):
   for reg in ('glute','proximal_thigh'):
    c=d0[side][reg]
    if c['area_cm2']<=0. or c['largest_contiguous_patch_cm2']<=0. or c['min_signed_vertical_cm']<-.00001:accepted=False
  if d0['minimum_near_signed_gap_cm'] is None or d0['minimum_near_signed_gap_cm']<-.00001:accepted=False
 for q in results['Back']['support_after']:
  if q['face_area_cm2']<15.:accepted=False
 print('BILATERAL',distribution,'accepted',accepted,flush=True)
 (p/'zr1-compact-mounted-seat-union-proof.json').write_text(json.dumps(dict(results=results,accepted=bool(accepted),upper_states=len(upper),lower_states=len(low),union_triangles=len(union),note='Old upper pose retained, old rejected lower excluded. C8 GT1-like source profile preserved; exact visual candidate, no OEM CAD/native validation.'),indent=2))
 if not accepted:return
 out=source
 for name,g in new.items():
  if np.array_equal(g,old[name]):continue
  vals='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in x)+'),' for x in g.reshape(-1,3))+'\n';out=re.sub(r'(ZR1Molded'+name+r'Surface\[\]=\{).*?(\};)',lambda m:m[1]+vals+m[2],out,count=1,flags=re.S)
 (p/'RoadZR1CompactMountedSeatCandidate.inl').write_text(out)
 lines=['// Same exact mounted ZR1 visual seat supports; original head posts retained.','static const FVector ZR1SeatMountTriangles[] = {']
 for x in np.concatenate(mounts+[posts]).reshape(-1,3):lines.append('    FVector('+','.join(f'{z:.7f}'for z in x)+'),')
 lines.append('};');(p/'RoadZR1CompactMountedSeatMountCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()



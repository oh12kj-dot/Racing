"""Record bounded Civic/GT-R/Mustang exact RFIT seat diagnosis.
No production edits. Known measured local Civic relief constants and
Mustang relocated headrest are negative candidates, not recommendations.
"""
from road_roof_seat_pose import *
from road_molded_seat import load_skin

def main():
    p=Path('target/driver-redesign-20261229');d=p/'runtime-road-seat-exact-skin';g=p/'runtime-road-seat-supercar-rfit-current';results={}
    for family,name in ((2,'mustang'),(6,'gtr'),(7,'civic')):
        _,parts=load_export(g/f'cockpit.txt.fit-export.{family:02}.bin');b=parts[6][len(parts[4]):].astype(float);c=parts[6][:len(parts[4])].astype(float);hard=TriangleHash(merged(parts,(1,2,3)),5.);files=sorted(d.glob(f'cockpit.txt.skin-export-{name}-*.bin'));skins=[load_skin(f) for f in files];q=[TriangleHash(t,3.) for t in skins]
        rec=dict(frames=[f.name for f in files],baseline={kind:[len(h.intersection_pairs(a)) for h in q] for kind,a in [('cushion',c),('back',b)]},hard_old=[len(hard.intersection_pairs(a)) for a in (c,b)])
        if name=='mustang':
            head=b[5412:]+np.array([-13.33644180297852,0,20.]);rec['headrest_rejected']=dict(translation_cm=[-13.33644180297852,0,20.],headrest_faces=len(head),hard=len(hard.intersection_pairs(head)),body=[len(h.intersection_pairs(head)) for h in q],reason='Original stock modeled headrest stems disconnected by unsupported translation; actual independent tall back and support required. Separate turn shoulder 29 pairs. Ford 2024 owner manual confirms adjustable restraints but not this travel.')
            rec['shoulder_pairs']=[len(h.intersection_pairs(b[:5412])) for h in q]
        if name=='civic':
            candidates={}
            for kind,a,axis,depth in [('cushion',c,2,1.7499),('back',b,0,3.1303)]:
                ii=[j for j in range(3) if j!=axis];pairs=[h.intersection_pairs(a) for h in q];v=np.concatenate([a[x[:,0]].reshape(-1,3) for x in pairs]);lo,hi=v.min(0),v.max(0);dist=np.maximum(np.maximum(lo-a,a-hi),0);i=np.clip(dist[:,:,ii].max(2)/3.,0,1);w=1.-i*i*(3.-2.*i)
                if kind=='cushion':u=np.clip((a[:,:,2]-31.)/10.,0,1);w*=u*u*(3.-2.*u)
                moved=a.copy();moved[:,:,axis]-=depth*w;norm0=np.cross(a[:,1]-a[:,0],a[:,2]-a[:,0]);norm1=np.cross(moved[:,1]-moved[:,0],moved[:,2]-moved[:,0]);winding=np.all(np.einsum('ij,ij->i',norm0,norm1)>0)
                supports=[]
                for t in skins:
                    v,ix=np.unique(t.reshape(-1,3),axis=0,return_inverse=True);ix=ix.reshape(-1,3);sel=(abs(v[:,1]-37)<=15)&((v[:,2]<52.2)&(v[:,0]>-54)&(v[:,0]<-10) if kind=='cushion' else ((v[:,0]<-41)&(v[:,2]>=52.2)&(v[:,2]<96)))
                    h=TriangleHash(moved,3.);near=np.zeros(len(v),dtype=bool);gaps=[]
                    for k in np.where(sel)[0]:
                        pt=v[k];j=h.query(pt-2.,pt+2.)
                        if len(j):
                            gap=float(point_surface_dist(pt[None,:],moved[j])[0]);gaps.append(gap);near[k]=gap<=.30
                    t2=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(t2[:,1]-t2[:,0],t2[:,2]-t2[:,0]),axis=1).sum()/2.) if len(t2) else 0.;supports.append(dict(near=int(near.sum()),min_gap_cm=min(gaps,default=99),area_cm2=area))
                candidates[kind]=dict(depth_cm=depth,bounds=[lo.tolist(),hi.tolist()],body=[len(h.intersection_pairs(moved)) for h in q],hard=len(hard.intersection_pairs(moved)),winding=bool(winding),support=supports)
            rec['rejected_local_pair']=candidates;rec['reason']='Back has flipped winding and no central support despite 0 triangle crossings; preserve current seat until an independent molded design succeeds. Cushion passes representative static body/hard/winding and retains >10cm2 near area.'
        if name=='gtr': rec['reason']='Both body height back contacts and seat-to-hard intersections; independent full shape needed. GT-R turn fallback, no valid live turn skin.'
        results[name]=rec;print(name,rec,flush=True)
    (p/'road-other-seat-bounded-diagnosis.json').write_text(json.dumps(results,indent=2),encoding='utf8')
if __name__=='__main__':main()

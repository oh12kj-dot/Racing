"""Supra physically mounted control proof completion: exact park sole support plate."""
from road_supra_mounted_pedals import *
from road_molded_seat import clip_polygon

def main():
    p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(b/'cockpit.txt.fit-export.00.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);rr,tv,ix=boot_geom(m,'R');A=np.array([40.04094,-49.5,26.35264]);shoe=(tv+A)[ix];bh=TriangleHash(shoe,2.);xs=np.linspace(53.,60.5,12);ys=np.linspace(-52.8,-46.2,11);g=np.zeros((len(xs),len(ys),3));
    # A single physically tilted support plate. Exact lower sole rays constrain
    # all its front-face cells; base remains on actual floor support surface.
    for i,x in enumerate(xs):
        q=[]
        for y in np.linspace(-51.5,-47.5,5):
            hh=[z for z in bh.vertical_hits(x,y) if 20.<z<33.]
            if hh:q.append(min(hh))
        z=(min(q)-.07 if q else 22.0)
        for j,y in enumerate(ys):g[i,j]=[x,y,z]
    v,ix0=closed_grid(g,[0,0,-1],.4);N=g.shape[0]*g.shape[1];flat=g.reshape(-1,3);lower=np.zeros(N)
    for f in ix0[np.max(ix0,axis=1)<N]:
        a=v[f];lo=a.min(0);hi=a.max(0);lo[2]=20.;hi[2]+=.07;maxd=0.
        for k in bh.query(lo,hi):
            b=shoe[k];aa=a[:,:2];bb=b[:,:2];aa1=np.column_stack([aa,np.ones(3)]);bb1=np.column_stack([bb,np.ones(3)]);
            if abs(np.linalg.det(bb1))<1e-10:continue
            poly=clip_polygon(aa,bb)
            if len(poly):maxd=max(maxd,float((np.column_stack([poly,np.ones(len(poly))])@(np.linalg.solve(aa1,a[:,2])-np.linalg.solve(bb1,b[:,2]))).max())+.07)
        lower[f]=np.maximum(lower[f],maxd)
    g[:,:,2]-=lower.reshape(g.shape[:2]);v,edges=closed_grid(g,[0,0,-1],.4);v[N:,2]=20.18;footrest=v[edges];gap=point_surface_dist(rr+A,footrest);q=dict(body=len(bh.intersection_pairs(footrest)),hard=len(hard.intersection_pairs(footrest)),near=int((gap<=.3).sum()),min_gap=float(gap.min()),top_z=[float(g[:,:,2].min()),float(g[:,:,2].max())],floor_base=20.18,max_local_lowering=float(lower.max()),bounds=[v.min(0).tolist(),v.max(0).tolist()]);print(q,flush=True);(p/'road-supra-deadrest-fullcell-proof.json').write_text(json.dumps(q,indent=2));
    if q['body'] or q['hard'] or not q['near'] or q['top_z'][0]<20.18:return
    # Regenerate only exact deterministic moving/fixed geometry already proven
    # in the 21-sample pedal proof, do not repeat its tests.
    prior=json.loads((p/'road-supra-mounted-pedal-travel-proof.json').read_text());assert all(x['pass_travel'] for x in prior['pedals'].values()) and not any(prior['mount_hard'].values());groups={};spec={}
    for k,c,pv,angle0,half,tilt in [(1,np.array([66.5,-37.,31.]),np.array([70.5,-37.,47.5]),-12.,(3.05,3.1,.82),0.),(2,np.array([67.5,-26.,26.]),np.array([70.5,-26.,20.5]),8.,(2.55,5.4,.65),28.61)]:
        pd,face,normal=plate(c,half,tilt);lever=rod(pv,c+normal*half[2],.50 if k==1 else .48);groups[f'Pedal{k}']=np.concatenate([pd,lever]);groups[f'Face{k}']=face;spec[k]=(pv,angle0)
        groups[f'Mount{k}']=box([70.05,-38.7,46.8],[72.95,-35.3,48.2]) if k==1 else box([68.8,-28.85,20.18],[72.4,-23.15,20.6])
    groups['DeadRest']=footrest;lines=['// Supra mounted visual control candidates; exact 21-sample tread/boot proof and source toe-board pocket.']
    for k,(pv,angle0) in spec.items():
        pr='SupraPedal'+str(k);lines+=[f'static const FVector {pr}Pivot=FVector('+','.join(f'{x:.7f}' for x in pv)+');',f'static constexpr double {pr}Travel={angle0};']
    for name,t in groups.items():
        if name.startswith('Face'):continue
        pr='Supra'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadSupraMountedPedalCandidate.inl').write_text('\n'.join(lines)+'\n');np.savez(p/'road-supra-mounted-pedal-meshes.npz',**groups)
if __name__=='__main__':main()

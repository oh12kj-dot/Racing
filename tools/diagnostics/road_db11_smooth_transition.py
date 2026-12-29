"""Remove measured DB11 molded pad sharp transitions with a physical slope bound."""
from road_db11_molded_seat import *
from road_molded_seat_mounts import read_grid

def lower_lipschitz(g,axis,slope):
    # Greatest lower envelope constrained by adjacent physical surface slope.
    # It never raises a face into the body. Other dimensions remain exact.
    o=g.copy();v=g[:,:,axis].copy();ix=[i for i in range(3) if i!=axis];a=np.linalg.norm(np.diff(g[:,:,ix],axis=0),axis=-1)*slope;b=np.linalg.norm(np.diff(g[:,:,ix],axis=1),axis=-1)*slope
    for _ in range(sum(v.shape)):
        w=v.copy();w[1:]=np.minimum(w[1:],v[:-1]+a);w[:-1]=np.minimum(w[:-1],v[1:]+a);w[:,1:]=np.minimum(w[:,1:],v[:,:-1]+b);w[:,:-1]=np.minimum(w[:,:-1],v[:,1:]+b)
        if np.max(abs(w-v))<1e-10:break
        v=w
    o[:,:,axis]=v;return o

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';src=(p/'RoadDb11MoldedSeatCandidate.inl').read_text();prior=json.loads((p/'road-db11-independent-molded-seat-proof.json').read_text());skins=np.load(p/'road-db11-operator-static-skins.npy',mmap_mode='r');union=dedup(np.asarray(skins).reshape(-1,3,3));body=TriangleHash(union,3.);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.11.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.);H=np.array([-21.,-37.,40.35]);result={};grids=[];mounts=[]
    for name,axis,thick,lim in [('Base',2,1.45,None),('Cushion',2,2.2,.95),('Back',0,3.1,1.10),('Head',0,3.5,None)]:
        g=read_grid(src,'Db11Molded'+name);new=lower_lipschitz(g,axis,lim) if lim else g.copy();grids.append((name,new,axis,thick))
        if lim is None:result[name]=dict(prior['results'][name],unchanged=True);continue
        D=-np.eye(3)[axis];v,i=closed_grid(new,D,thick);t=v[i];r=dict(body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),max_lowering_cm=float((g[:,:,axis]-new[:,:,axis]).max()),moved_vertices=int(np.sum(g[:,:,axis]-new[:,:,axis]>1e-8)),max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,axis],axis=0)).max(),abs(np.diff(new[:,:,axis],axis=1)).max())),central_support=[support(s,t,H,name) for s in skins]);print(name,{k:v for k,v in r.items() if k!='central_support'},'support area',[min(x['face_area_cm2'] for x in r['central_support']),max(x['face_area_cm2'] for x in r['central_support'])],flush=True);result[name]=r
    # Re-fit only physical mount mating surfaces to their adjusted foam skin.
    gm={n:g for n,g,a,t in grids};cush=gm['Cushion'];bg=gm['Back'];hg=gm['Head'];railtris=[];dy=H[1]
    for yy in (dy-7.,dy+7.):
        xx=np.linspace(-31.,-4.,18);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
        for i,x in enumerate(xx):
            for j,y in enumerate(yv):z=float(np.interp(x,cush[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in cush]))-2.2;top[i,j]=[x,y,z+.015]
        v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.76;railtris.append(v[ix])
    mounts.append(('BaseRails',np.concatenate(railtris)));zs=np.linspace(84.,94.,15);yv=np.linspace(dy-10.,dy+10.,17);bridge=np.zeros((len(zs),len(yv),3));bc=bg.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),bg[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in bg]))-2.45;hx=float(np.interp(y,hg[0,:,1],hg[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    v,ix=closed_grid(bridge,[-1,0,0],2.3);mounts.append(('UpperBridge',v[ix]))
    for name,t in mounts:
        r=dict(triangles=len(t),body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]);result[name]=r;print(name,r,flush=True)
    proof=dict(previous='road-db11-independent-molded-seat-proof.json',exact_skin_frames=12,results=result,physical_mounts=dict(base_top=27.8,rail_bottom=27.76,rail_foam_overlap=.015,bridge_back_embedded=2.45,bridge_head_embedded=1.1),notes='Only lowering of high foam points, exact slope constraints over actual grid spacing. Base/head exact copied, no additional testing.')
    (p/'road-db11-smoothed-seat-proof.json').write_text(json.dumps(proof,indent=2))
    if any(x.get('body',x.get('remaining',0)) or x['hard'] for x in result.values()):return
    lines=['// DB11 AMR slope-smoothed visual seat, proof against 12 exact static skin samples.']
    for name,g,axis,thick in grids:
        n,k=g.shape[:2];pr='Db11Molded'+name;D=-np.eye(3)[axis];lines +=[f'static constexpr int32 {pr}Rows={n}, {pr}Cols={k};',f'static constexpr double {pr}Thickness={thick};',f'static const FVector {pr}Direction=FVector('+','.join(f'{x:.7f}' for x in D)+');',f'static const FVector {pr}Surface[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in g.reshape(-1,3)]+['};']
    (p/'RoadDb11MoldedSeatSmoothedCandidate.inl').write_text('\n'.join(lines)+'\n');lines=['// Exact revised DB11 molded seat mounting triangle soups.']
    for name,t in mounts:
        pr='Db11Molded'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadDb11MoldedSeatSmoothedMounts.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()

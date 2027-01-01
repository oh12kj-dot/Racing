"""Supra genuine low sport-seat support from 12 whole skins +84 moving leg meshes."""
from road_db11_transfer_union_mold import direct_fullcell
from road_db11_smooth_transition import *
from road_supra_z_toeboard_package import make_toe_board
from road_supra_mounted_pedals import rod

def crop(t,lo,hi):return t[np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1)]

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';ss=np.load(p/'road-supra-mounted-static-skins.npy',mmap_mode='r');ls=np.load(p/'road-supra-mounted-moving-leg-skins.npy',mmap_mode='r');H=np.array([-28.,-37.,42.35]);dy=H[1];S=rot_y(-10.);_,parts=load_export(base/'cockpit.txt.fit-export.00.bin');newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);lo=np.array([-92.,-64.,19.]);hi=np.array([3.,-10.,125.]);union=dedup(np.concatenate([crop(np.asarray(ss).reshape(-1,3,3),lo,hi),crop(np.asarray(ls).reshape(-1,3,3),lo,hi)]));body=TriangleHash(union,3.);local=(union-H)@S+H;lb=TriangleHash(local,3.);rear=TriangleHash(local[:,:,[2,1,0]],3.);print('seat candidate skin union',len(union),'exact cropped relevant triangles',flush=True);results={};grids=[];mount=[]
    xs=np.linspace(-48.,0.,33);ys=np.linspace(dy-22.,dy+22.,29);X,Y=np.meshgrid(xs,ys,indexing='ij');U=abs(Y-dy)/22.;cap=np.full(X.shape,np.inf);anchor=33.0+.12*(X-H[0])+1.2*U**4
    for i in range(X.shape[0]):
        for j in range(X.shape[1]):
            x=X[i,j];y=Y[i,j];q=[z for z in body.vertical_hits(x,y) if 29.<z<55.]
            if q:
                cap[i,j]=min(q)-.085
                if H[0]-16.<x<H[0]+24. and abs(y-dy)<17.:anchor[i,j]=max(anchor[i,j],min(42.,cap[i,j]))
    cush=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor);cush,diag=direct_fullcell(cush,body,union);cush=lower_lipschitz(cush,2,.95);print('cushion fullcell',diag,flush=True)
    BX,BY=np.meshgrid(np.linspace(-44.,-4.,11),np.linspace(dy-14.,dy+14.,11),indexing='ij');baseg=np.stack([BX,BY,np.full_like(BX,28.)],axis=-1)
    # Source RaadCoach seatback width/bolster (18.9 +3.3 Bell -4.8 T²,
    # depth 3.5 U²+2.32 Bell). Backrest follows actual reclined reference frame.
    bz=np.linspace(34.,96.,40);T=np.linspace(0,1,len(bz));bw=18.9+3.3*np.exp(-((T-.67)/.19)**2)-4.8*T*T
    def shaped(zs,ws,head=False):
        U=np.linspace(-1.,1.,27);Z,V=np.meshgrid(zs,U,indexing='ij');Y=dy+ws[:,None]*V;cap=np.full(Z.shape,np.inf);center=[]
        for i,z in enumerate(zs):
            ray=[]
            for y in (dy-3.,dy,dy+3.):
                q=[x for x in rear.vertical_hits(z,y) if -98.<x<H[0]+5.]
                if q:ray.append(min(q)-(1. if head else .10))
            center.append(min(ray) if ray else np.nan)
            for j,y in enumerate(Y[i]):
                q=[x for x in rear.vertical_hits(z,y) if -98.<x<H[0]+5.]
                if q:cap[i,j]=min(q)-(1. if head else .10)
        c=np.asarray(center);ok=np.isfinite(c);c=np.interp(zs,zs[ok],c[ok]);c=np.convolve(np.pad(c,2,mode='edge'),[.10,.20,.40,.20,.10],mode='valid');u=abs(V);anchor=c[:,None]+3.5*u*u+2.32*np.exp(-((u-.782)/.169)**2)
        if head:
            zt=zs.min()+.48*np.ptp(zs);top=float(np.min(cap[(Z>=zt)&np.isfinite(cap)]));nz=(Z-Z.mean())/(np.ptp(Z)/2.);anchor=top-.65*nz*nz-.35*u*u
        return build_molded_grid(np.zeros_like(Z),Y,Z,0,cap,anchor)
    back=shaped(bz,bw);hz=np.linspace(95.,113.,19);hw=12.3*(.85+.15*np.sin(np.pi*(hz-hz.min())/np.ptp(hz)));head=shaped(hz,hw,True)
    for name,g,axis,thick,lim in [('Base',baseg,2,7.85,0.),('Cushion',cush,2,3.5,0.),('Back',back,0,3.5,1.75),('Head',head,0,3.5,.7)]:
        localflag=name in ('Back','Head');h=lb if localflag else body;tgt=local if localflag else union
        if name=='Back':
            g,t,rec=seat_mesh(g,axis,thick,h,tgt,lim);g=lower_lipschitz(g,0,1.10);v,ix=closed_grid(g,[-1,0,0],thick);t=v[ix];rec['remaining']=len(h.intersection_pairs(t))
        else:
            d0=-np.eye(3)[axis];v,ix=closed_grid(g,d0,thick);t=v[ix];rec=dict(remaining=len(h.intersection_pairs(t)))
        d=-np.eye(3)[axis];rec['adjacent_step_cm']=float(max(abs(np.diff(g[:,:,axis],axis=0)).max(),abs(np.diff(g[:,:,axis],axis=1)).max()));localg=g.copy()
        if localflag:g=(g-H)@S.T+H;t=(t-H)@S.T+H;d=S@d
        rec['body']=len(body.intersection_pairs(t));rec['hard']=len(hard.intersection_pairs(t));rec['closure_direction']=d.tolist();rec['bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]
        if name in ('Cushion','Back'):rec['central_support']=[support(s,t,H,name) for s in ss]
        results[name]=rec;grids.append((name,g,d,thick,localg));print(name,{k:v for k,v in rec.items() if k!='central_support'},'support',[(min(x['vertices'] for x in rec['central_support']),max(x['vertices'] for x in rec['central_support'])),(min(x['face_area_cm2'] for x in rec['central_support']),max(x['face_area_cm2'] for x in rec['central_support']))] if 'central_support' in rec else '',flush=True)
    gm={n:(g,lg) for n,g,d,t,lg in grids};cg=gm['Cushion'][0];BL=gm['Back'][1];HL=gm['Head'][1];rail=[]
    for yy in (dy-7.,dy+7.):
        xx=np.linspace(-42.,-7.,20);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
        for i,x in enumerate(xx):
            for j,y in enumerate(yv):z=float(np.interp(x,cg[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in cg]))-3.5;top[i,j]=[x,y,z+.015]
        v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.96;rail.append(v[ix])
    mount.append(('BaseRails',np.concatenate(rail)));zs=np.linspace(87.,95.7,16);yv=np.linspace(dy-10.,dy+10.,17);bridge=np.zeros((len(zs),len(yv),3));bc=BL.shape[1]//2
    for i,z in enumerate(zs):
        w=(z-zs.min())/np.ptp(zs);sm=w*w*(3-2*w)
        for j,y in enumerate(yv):bx=float(np.interp(zs.min(),BL[:,bc,2],[np.interp(y,row[:,1],row[:,0]) for row in BL]))-2.8;hx=float(np.interp(y,HL[0,:,1],HL[0,:,0]))-1.1;bridge[i,j]=[bx+(hx-bx)*sm,y,z]
    v,ix=closed_grid(bridge,[-1,0,0],2.4);mount.append(('UpperBridge',((v-H)@S.T+H)[ix]));posts=[]
    for y in (dy-6.,dy+6.):
        x=float(np.interp(y,HL[0,:,1],HL[0,:,0]))-1.9;posts.append(rod([x,y,94.7],[x,y,99.2],.6))
    mount.append(('HeadPosts',(np.concatenate(posts)-H)@S.T+H))
    for name,t in mount:
        q=dict(body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),triangles=len(t),bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]);results[name]=q;print(name,q,flush=True)
    proof=dict(exact_full_samples=len(ss),exact_leg_samples=len(ls),dedup_relevant_union=len(union),results=results,notes='Visual source-shaped low molded seat, no OEM CAD; source RoadCoach seat back and actual floor, exact body/leg transfer envelope, articulated head posts. Actual dynamic UE proof pending.')
    (p/'road-supra-mounted-coupled-seat-proof.json').write_text(json.dumps(proof,indent=2));
    if any(q['body'] or q['hard'] for q in results.values()):return
    lines=['// Supra visual molded low sport seat based on exact full body and pedal/transfer envelope.']
    for name,g,d,t,lg in grids:
        n,k=g.shape[:2];pr='SupraMolded'+name;lines +=[f'static constexpr int32 {pr}Rows={n}, {pr}Cols={k};',f'static constexpr double {pr}Thickness={t};',f'static const FVector {pr}Direction=FVector('+','.join(f'{x:.9f}' for x in d)+');',f'static const FVector {pr}Surface[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in g.reshape(-1,3)]+['};']
    (p/'RoadSupraMoldedSeatCandidate.inl').write_text('\n'.join(lines)+'\n');lines=['// Exact proposed Supra visual molded seat mount triangle soups.']
    for name,t in mount:
        pr='SupraMolded'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadSupraMoldedSeatMounts.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()

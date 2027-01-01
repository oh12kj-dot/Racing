"""Crest source grip-only fit, V17 neutral: actual dimensions, no runtime proof."""
from road_exact_glove_fit import *
from driver_grip_fit import Z_ROWS,row

def grip_mesh(side):
    p=np.array([[[x,y,z] for x,y in row(z,side)] for z in Z_ROWS])
    return np.array([t for i in range(10) for j in range(16)
                     for t in ((p[i,j],p[i,(j+1)%16],p[i+1,j]),
                               (p[i,(j+1)%16],p[i+1,(j+1)%16],p[i+1,j]))])

def main():
    root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229'
    m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest
    w0=np.array([-4,-28.495,88.5]);hip=np.array([-41,-28.495,34.2718]);h=hip-w0
    names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
    out=[]
    for side,sign in [('R',-1),('L',1)]:
        geom=TriangleHash(grip_mesh(sign),cell=2.)
        hn='hand_'+side;U=unit(rest['finger_2_1_'+side]-rest[hn]);V=unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);V=unit(V-U*np.dot(U,V));N=np.cross(U,V)*(-1 if side=='L' else 1)
        local=m.vertices[dom==hn]-rest[hn];tri=m.triangles[np.all(dom[m.triangles]==hn,axis=1)];pid,pix=np.unique(tri,return_inverse=True);pix=pix.reshape(-1,3);cl=h+rest['clavicle_'+side];sh=h+rest['upperarm_'+side];options=[]
        for incline in (-30,-15,0,15,30):
            u0=unit(axis_rot([0,1,0],incline)@np.array([1.,0,0]));v0=unit(np.array([0.,0,1])-u0*u0[2]);n0=np.cross(u0,v0)*(-1 if side=='L' else 1);D=np.column_stack([u0,v0,n0])@np.column_stack([U,V,N]).T
            if np.linalg.det(D)<.999 or n0[1]*sign<.5:continue
            for z in (-2.,0.,2.,4.):
                end=abs(z+.25)**4/5.87**4;r=1.35+.31*(z/5.9)**2-.57*end;c=np.array([.32*z,sign*(12.18-1.55*end),z]);thick=1/math.sqrt((n0[0]/(1.17*r))**2+(n0[1]/r)**2)
                for anchor in (8.2,9.,10.,11.,12.):
                    q=local[(abs(local@U-anchor)<1.1)&(abs(local@V)<2)]
                    if not len(q):continue
                    a=rest[hn]+q[np.argmin(q@N)]
                    for ss in (0.,.25,.5,.75,1.,1.25):
                        pad=c+n0*(thick+.08+ss);w=pad+D@(rest[hn]-a)
                        poses={n:(D,w+D@(rest[n]-rest[hn])) for n in rest if n==hn or n.endswith('_'+side) and n.startswith(('finger_','thumb_'))}
                        vv=skin_subset(m,pid,poses);near=geom.query(vv.min(0)-1,vv.max(0)+1)
                        if not len(near) or geom.intersects(vv[pix]):continue
                        d=point_surface_dist(vv,geom.triangles[near]);ct=int(sum(d<.3))
                        if ct<3:continue
                        arms=[]
                        for pro in (0,5):
                            shoulder=cl+axis_rot([0,0,1],-sign*pro)@(sh-cl)
                            for pole in (-.45,-.2,.12):
                                sol=bounded_chain(shoulder,w,np.array([-.42,sign*pole,-1]),33.9,27.2)
                                if sol and sol[2]<=145 and sol[3]<=.3:arms.append((angle(w-sol[1],D@U),sol[2],sol[3]))
                        if arms and min(arms)[0]<=45:
                            roots=np.array([poses[f"finger_{k}_1_{side}"][1] for k in range(4)]);gd=point_surface_dist(roots,geom.triangles);score=-ct+ss*.5+abs(incline)*.02+min(arms)[0]*.1+2.*gd.max()+gd.mean();options.append((score,D,w,pad,ct,min(arms),poses))
        if not options:out.append(dict(side=side,status='no feasible palm'));print(side,'no feasible palm',flush=True);continue
        _,D,w,pad,ct,arm,base=min(options,key=lambda z:z[0]);print(side,'palm',ct,'arm',arm,flush=True);found=[]
        for label,digits in [(name,[f'finger_{j}_{i}_{side}' for i in (1,2,3)]) for j,name in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{i}_{side}' for i in (1,2,3)])]:
            candidates=digit(m,rest,geom,(D,w),side,digits,D@V,base,True,True)
            found.append((label,digits,candidates));print(label,candidates[0][:5],flush=True)
        meshsets=[];hashsets=[]
        for _,digits,candidates in found:
            q=m.triangles[np.all(np.isin(dom[m.triangles],digits),axis=1)];i0,j0=np.unique(q,return_inverse=True);j0=j0.reshape(-1,3)
            arr=[skin_subset(m,i0,{**base,**z[5]})[j0] for z in candidates];meshsets.append(arr);hashsets.append([TriangleHash(z,cell=1.) for z in arr])
        cache={}
        def cross(i,a,j,b):
            key=(i,a,j,b)
            if key not in cache:cache[key]=len(hashsets[i][a].intersection_pairs(meshsets[j][b]))
            return cache[key]
        beam=[(0.,{},0)]
        for j in (4,3,2,1,0):
            opts=[]
            for score,sel,selfn in beam:
                for b,z in enumerate(found[j][2]):
                    added=sum(cross(i,a,j,b) for i,a in sel.items());opts.append((score+z[0]+100*added,{**sel,j:b},selfn+added))
            beam=sorted(opts,key=lambda z:z[0])[:12]
        score,sel,selfn=beam[0];pose=dict(base);detail={}
        for j,(label,digits,cs) in enumerate(found):
            q=cs[sel[j]];pose.update(q[5]);detail[label]=dict(crossings=q[1],contacts=q[2],gap=q[3],angles=q[4],targets={k:b.tolist() for k,(a,b) in q[5].items()},rotations={k:a.tolist() for k,(a,b) in q[5].items()})
        alltri=m.triangles[np.all(np.isin(dom[m.triangles],list(base)),axis=1)];ids,ix=np.unique(alltri,return_inverse=True);v=skin_subset(m,ids,pose);whole=len(geom.intersection_pairs(v[ix.reshape(-1,3)]))
        out.append(dict(side=side,palm_contacts=ct,arm=arm,wrist=w.tolist(),palm=pad.tolist(),rotation=D.tolist(),whole_glove_crossings=whole,self_crossings=selfn,digits=detail))
        print(side,'whole',whole,'self',selfn,flush=True)
    (p/'crest-v17-grip-source-fit-refined.json').write_text(json.dumps(dict(limits='source 16-edge 11-row grip only, excludes controls/spokes/end caps and real motion; no full-wheel or signed penetration proof',results=out),indent=2))
if __name__=='__main__':main()



"""Direct DB11 thigh-sweep union mold; exact projected full-cell envelope."""
from road_db11_transfer_cushion import *

def direct_fullcell(grid,hash0,skin):
    # Over each front-face footprint, enforce the upper seat surface no higher
    # than EVERY overlapping body triangle surface. Max affine difference on
    # convex overlap is at a polygon vertex. Then a single conservative vertex
    # lowering enforces every face constraint, not a retreat of existing seats.
    V,I=closed_grid(grid,[0,0,-1],2.2);n=grid.shape[0]*grid.shape[1];ids=I[np.max(I,axis=1)<n];flat=grid.reshape(-1,3);lower=np.zeros(n);count=0
    for face in ids:
        a=V[face];lo=a.min(0);hi=a.max(0);lo[2]=27.9;hi[2]+=.085
        cand=hash0.query(lo-.00001,hi+.00001);m=0.
        for j in cand:
            b=skin[j];blo=b.min(0);bhi=b.max(0)
            if blo[2]>hi[2] or bhi[2]<lo[2] or np.any(blo[:2]>hi[:2]) or np.any(bhi[:2]<lo[:2]):continue
            aa=a[:,:2];bb=b[:,:2];A=np.column_stack([aa,np.ones(3)]);B=np.column_stack([bb,np.ones(3)])
            if abs(np.linalg.det(B))<1e-9:continue
            poly=clip_polygon(aa,bb)
            if not len(poly):continue
            d=np.column_stack([poly,np.ones(len(poly))])@(np.linalg.solve(A,a[:,2])-np.linalg.solve(B,b[:,2]));m=max(m,float(d.max())+.085)
            count+=1
        lower[face]=np.maximum(lower[face],m)
    o=grid.copy();o[:,:,2]-=lower.reshape(grid.shape[:2]);return o,dict(projected_pairs=count,max_fullcell_lowering_cm=float(lower.max()),affected_vertices=int((lower>0).sum()))

def main():
    p=Path.cwd()/'target/driver-redesign-20261229';src=(p/'RoadDb11MoldedSeatSmoothedCandidate.inl').read_text();mountsrc=(p/'RoadDb11MoldedSeatSmoothedMounts.inl').read_text();old=read_grid(src,'Db11MoldedCushion');legs=np.load(p/'road-db11-transfer-seat-leg-skins.npy');skins=np.load(p/'road-db11-operator-static-skins.npy',mmap_mode='r');H=np.array([-21.,-37.,40.35]);dy=H[1];whole=dedup(np.concatenate([np.asarray(skins).reshape(-1,3,3),np.asarray(legs).reshape(-1,3,3)]));body=TriangleHash(whole,3.);print('exact combined unique',len(whole),flush=True);_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.11.bin');hard=TriangleHash(merged(parts,(1,2,3)),5.)
    # Source shaped initial mold, exactly same dimensions/foam constraints as
    # previous DB11, now entire dynamic thigh envelope is included ab initio.
    X=old[:,:,0].copy();Y=old[:,:,1].copy();U=abs(Y-dy)/21.5;cap=np.full(X.shape,np.inf);anchor=31.9+.09*(X-H[0])+1.10*U**4
    for i in range(X.shape[0]):
        for j in range(X.shape[1]):
            x=X[i,j];y=Y[i,j];q=[z for z in body.vertical_hits(x,y) if 28.<z<55.]
            if q:
                cap[i,j]=min(q)-.085
                if H[0]-14.<x<H[0]+19. and abs(y-dy)<17.:anchor[i,j]=max(anchor[i,j],min(41.,cap[i,j]))
    initial=build_molded_grid(X,Y,np.zeros_like(X),2,cap,anchor);direct,diagn=direct_fullcell(initial,body,whole);new=lower_lipschitz(direct,2,.95);V,I=closed_grid(new,[0,0,-1],2.2);t=V[I];newhash=TriangleHash(t,3.);result=dict(projected=diagn,combined_body=len(body.intersection_pairs(t)),hard=len(hard.intersection_pairs(t)),transfer_counts=[len(newhash.intersection_pairs(s)) for s in legs],original_counts=[len(newhash.intersection_pairs(s)) for s in skins],max_adjacent_step_cm=float(max(abs(np.diff(new[:,:,2],axis=0)).max(),abs(np.diff(new[:,:,2],axis=1)).max())),max_delta_from_prior_cm=float(abs(new[:,:,2]-old[:,:,2]).max()),minimum_bottom_cm=float(new[:,:,2].min()-2.2),central_support=[support(s,t,H,'Cushion') for s in skins]);print({k:v for k,v in result.items() if k!='central_support'},'support',min(x['face_area_cm2'] for x in result['central_support']),max(x['face_area_cm2'] for x in result['central_support']),flush=True)
    railtris=[];tops=[]
    for yy in (dy-7.,dy+7.):
        xx=np.linspace(-31.,-4.,18);yv=np.linspace(yy-1.7,yy+1.7,4);top=np.zeros((len(xx),len(yv),3))
        for i,x in enumerate(xx):
            for j,y in enumerate(yv):z=float(np.interp(x,new[:,0,0],[np.interp(y,row[:,1],row[:,2]) for row in new]))-2.2;top[i,j]=[x,y,z+.015]
        v,ix=closed_grid(top,[0,0,-1],1.);v[len(top.reshape(-1,3)):,2]=27.76;railtris.append(v[ix]);tops.append(top)
    rt=np.concatenate(railtris);rr=dict(combined_body=len(body.intersection_pairs(rt)),hard=len(hard.intersection_pairs(rt)),minimum_rail_top=float(np.min(np.concatenate(tops)[:,:,2])),base_top=27.8,rail_bottom=27.76,foam_overlap=.015);result['rails']=rr;print('rails',rr,flush=True);(p/'road-db11-transfer-union-mold-proof.json').write_text(json.dumps(result,indent=2))
    if result['combined_body'] or result['hard'] or rr['combined_body'] or rr['hard'] or rr['minimum_rail_top']<27.76 or result['minimum_bottom_cm']<26.35:return
    text='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in new.reshape(-1,3))+'\n';src=re.sub(r'(Db11MoldedCushionSurface\[\]=\{).*?(\};)',lambda m:m[1]+text+m[2],src,count=1,flags=re.S);(p/'RoadDb11MoldedSeatUnionCandidate.inl').write_text(src);text='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in rt.reshape(-1,3))+'\n';mountsrc=re.sub(r'(Db11MoldedBaseRailsTriangles\[\]=\{).*?(\};)',lambda m:m[1]+text+m[2],mountsrc,count=1,flags=re.S);(p/'RoadDb11MoldedSeatUnionMounts.inl').write_text(mountsrc)
if __name__=='__main__':main()

"""Supra conditional true mounted brake and floor-hinged accelerator, exact boot/tread travel."""
from road_supra_z_toeboard_package import *
from road_exact_pedal_face_fit import ray_first_x
from road_molded_seat_mounts import rod
from road_camaro_lowseat import closed_grid

def box(lo,hi):
    v=np.array([[x,y,z] for z in (lo[2],hi[2]) for y in (lo[1],hi[1]) for x in (lo[0],hi[0])]);i=[[0,1,2],[1,3,2],[4,6,5],[5,6,7],[0,4,1],[1,4,5],[2,3,6],[3,7,6],[0,2,4],[2,6,4],[1,5,3],[3,5,7]];return v[i]

def plate(c,half,tilt):
    # Rounded rectangular shape, actual source size, face and backing in the
    # same manifold. Texture/tread markings are material only, no fake raised pad.
    W,L,T=half;Ry=rot_y(-tilt);N=Ry@np.array([1.,0.,0.]);U=np.array([0.,1.,0.]);V=Ry@np.array([0.,0.,1.]);R=.38;ring=[]
    for sy,sz,start in [(1,1,0.),(-1,1,90.),(-1,-1,180.),(1,-1,270.)]:
        for a in np.linspace(start,start+90.,5,endpoint=False):
            phi=np.radians(a);ring.append((sy*(W-R)+R*np.cos(phi))*U+(sz*(L-R)+R*np.sin(phi))*V)
    ring=np.asarray(ring);fv=c+ring-T*N;bv=c+ring+T*N;front=[];back=[];edges=[];Nn=len(ring)
    for k in range(Nn):
        j=(k+1)%Nn;front.append([c-T*N,fv[j],fv[k]]);back.append([c+T*N,bv[k],bv[j]]);edges.extend([[fv[k],fv[j],bv[k]],[fv[j],bv[j],bv[k]]])
    return np.concatenate([front,back,edges]),np.asarray(front),N

def boot_geom(m,side):
    names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];q='foot_'+side;ids,ix=np.unique(m.triangles[np.all(dom[m.triangles]==q,axis=1)],return_inverse=True);return m.vertices[dom==q]-m.rest[q],m.vertices[ids]-m.rest[q],ix.reshape(-1,3)

def main():
    p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(base/'cockpit.txt.fit-export.00.bin');newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);floor=TriangleHash(parts[2],5.);rel,tv,ix=boot_geom(m,'L');parkrel,ptv,pix=boot_geom(m,'R');park=np.array([40.04094,-49.5,26.35264]);spec={};fixed={};
    for k,c,pv,angle0,half,tilt in [(1,np.array([66.5,-37.,31.]),np.array([70.5,-37.,47.5]),-12.,(3.05,3.1,.82),0.),(2,np.array([67.5,-26.,26.]),np.array([70.5,-26.,20.5]),8.,(2.55,5.4,.65),28.61)]:
        pad,face,N=plate(c,half,tilt)
        lever=rod(pv,c+N*half[2],.50 if k==1 else .48);moving=np.concatenate([pad,lever]);spec[k]=dict(center=c,pivot=pv,travel=angle0,moving=moving,face=face)
        if k==1:fixed[k]=box([70.05,-38.7,46.8],[72.95,-35.3,48.2])
        else:fixed[k]=box([68.8,-28.85,20.18],[72.4,-23.15,20.6])
    # Fixed grounded left footrest: actual boot sole/front region measured
    # under the existing approved park ankle, no moving sill or side wall.
    parkboot=(ptv+park)[pix];bh=TriangleHash(parkboot,2.);xs=np.array([49.,54.,60.]);ys=np.array([-53.,-46.]);top=np.zeros((3,2,3));
    for i,x in enumerate(xs):
        for j,y in enumerate(ys):
            q=[z for z in bh.vertical_hits(x,y) if 20.<z<33.];z=min(q)-.13 if q else 22.;top[i,j]=[x,y,max(20.41,z)]
    sv,si=closed_grid(top,[0,0,-1],.5);sv[len(top.reshape(-1,3)):,2]=20.18;footrest=sv[si];fr=TriangleHash(footrest,2.);park_near=point_surface_dist(parkrel+park,footrest);print('park footrest',len(fr.intersection_pairs(parkboot)),len(hard.intersection_pairs(footrest)),float(park_near.min()),flush=True)
    fixedall=np.concatenate(list(fixed.values())+[footrest]);fh=TriangleHash(fixedall,3.);rec={};allframes={}
    def op(k,t):
        s=spec[k];R=rot_y(s['travel']*t);return ((s['moving']-s['pivot'])@R.T+s['pivot'],(s['face']-s['pivot'])@R.T+s['pivot'])
    def fit(k,t,pitch):
        operator,face=op(k,t);other=op(3-k,0.)[0];Q=rot_y(-pitch);v=rel@Q.T;z=20.15-float(v[:,2].min());heel=z+float(v[rel[:,0]<=10,2].min())-20.;yy=spec[k]['center'][1];vv=v+np.array([0.,yy,z]);front=v[:,0]>v[:,0].max()-5.;hit=ray_first_x(vv[front],face);good=np.isfinite(hit)
        if not good.any() or heel>.8:return None
        x=float(np.min(hit[good]-vv[front,0][good]))-.06;A=np.array([x,yy,z]);b=(tv@Q.T+A)[ix];gap=point_surface_dist(v+A,face);r=dict(t=float(t),pitch=pitch,ankle=A.tolist(),gap=float(gap.min()),near=int((gap<=.3).sum()),heel_gap=heel,active=len(TriangleHash(operator,2.).intersection_pairs(b)),adjacent=len(TriangleHash(other,2.).intersection_pairs(b)),fixed=len(fh.intersection_pairs(b)),hard=len(hard.intersection_pairs(b)),operator_hard=len(hard.intersection_pairs(operator)));return r
    for k in (1,2):
        candidates=[]
        for pitch in (0.,-2.5,2.5,-5.,5.,-7.5,7.5,-10.,10.):
            endpoints=[fit(k,t,pitch) for t in (0.,1.)]
            if not all(endpoints):continue
            if all(x['near'] and x['gap']<=.3 and not (x['active']+x['adjacent']+x['fixed']+x['hard']+x['operator_hard']) for x in endpoints):candidates.append((max(x['gap'] for x in endpoints)+abs(pitch)*.002,pitch))
        candidates.sort();samples=[];chosen=None
        for _,pitch in candidates:
            sample=[fit(k,t,pitch) for t in np.linspace(0.,1.,21)];ok=all(x and x['near'] and x['gap']<=.3 and not (x['active']+x['adjacent']+x['fixed']+x['hard']+x['operator_hard']) for x in sample)
            if ok:chosen=pitch;samples=sample;break
        rec[str(k)]=dict(pass_travel=chosen is not None,pitch=chosen,candidate_endpoint_pitches=[x[1] for x in candidates],samples=samples);allframes[k]=samples;print(k,'PASS',chosen is not None,'pitch',chosen,'max gap',max((x['gap'] for x in samples),default=None),'ankle endpoints',[x['ankle'] for x in samples[::20]],flush=True)
    prov=dict(pocket=toe,layout={str(k):dict(center=v['center'].tolist(),pivot=v['pivot'].tolist(),travel=v['travel'],moving_triangles=len(v['moving']),face_triangles=len(v['face'])) for k,v in spec.items()},pedals=rec,mount_hard={str(k):len(hard.intersection_pairs(t)) for k,t in fixed.items()},park=dict(ankle=park.tolist(),footrest_cross=len(fr.intersection_pairs(parkboot)),footrest_hard=len(hard.intersection_pairs(footrest)),near=int((park_near<=.3).sum()),min_gap=float(park_near.min())),limitations='Source-shaped visual pad dimensions, OEM part mount architecture, not actual OEM CAD or travel values. Exact model toe contact 21 fractions each, no runtime yet.')
    (p/'road-supra-mounted-pedal-travel-proof.json').write_text(json.dumps(prov,indent=2))
    if not all(v['pass_travel'] for v in rec.values()) or any(prov['mount_hard'].values()) or prov['park']['footrest_cross'] or prov['park']['footrest_hard'] or not prov['park']['near']:return
    groups={f'Pedal{k}':v['moving'] for k,v in spec.items()};groups.update({f'Mount{k}':v for k,v in fixed.items()});groups['DeadRest']=footrest
    lines=['// Supra visual mounted controls calibrated to exact modeled boot and toe-pocket geometry.']
    for k,v in spec.items():
        pr='SupraPedal'+str(k);lines+=[f'static const FVector {pr}Pivot=FVector('+','.join(f'{x:.7f}' for x in v['pivot'])+');',f'static constexpr double {pr}Travel={v["travel"]};']
    for name,t in groups.items():
        pr='Supra'+name;lines +=[f'static constexpr int32 {pr}TriangleCount={len(t)};',f'static const FVector {pr}Triangles[]={{']+['    FVector('+','.join(f'{v:.7f}' for v in x)+'),' for x in t.reshape(-1,3)]+['};']
    (p/'RoadSupraMountedPedalCandidate.inl').write_text('\n'.join(lines)+'\n');np.savez(p/'road-supra-mounted-pedal-meshes.npz',**groups)
if __name__=='__main__':main()

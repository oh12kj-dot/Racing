"""One GR86 OEM packaging-diagram-grounded static footwell candidate (not OEM CAD)."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import plate,box,rod,boot_geom
from road_supra_z_toeboard_package import clip1,tri
from road_exact_pedal_face_fit import ray_first_x
from road_gtr_operator_full_static import count
from road_gr86_upright_contact_distance import exact_gap

def board(g):
    wall=np.all(np.isin(g[:,:,0],[62.,64.]),axis=1)
    assert wall.sum()==70
    out=[g[~wall]];new=[]
    # Exact triangular clipping at each y partition, with continuous
    # piecewise-linear forward shift; passenger, outside edges unchanged.
    for t in g[wall]:
        for lo,hi in [(-100.,14.),(14.,21.),(21.,57.),(57.,64.),(64.,100.)]:
            q=clip1(clip1(t,1,lo,True),1,hi,False)
            if len(q)<3:continue
            q=q.copy();w=np.minimum(np.clip((q[:,1]-14.)/7.,0.,1.),np.clip((64.-q[:,1])/7.,0.,1.))
            q[:,0]+=w*(12.+.65*(q[:,2]-20.5))
            new.extend(tri(q))
    out.append(np.array(new))
    return np.concatenate(out),np.array(new)

def main():
    p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[8];_,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.08.bin');orig=parts[2]
    # Current GR86 lower fascia reconstruction from proven prior source patch.
    u=orig[:,:,1]/78.22;h=(orig[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(orig[:,:,0]-xx),axis=1)<.002
    ids0=np.arange(len(orig));cap=(ids0>=24116)&(ids0<=24133);sel=fas|((ids0>=24116)&(ids0<=24203))|((ids0>=25340)&(ids0<=25385));ease=lambda x:np.clip(x,0,1)**2*(3-2*np.clip(x,0,1))
    def bump(v):
        v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
    def radial(src):
        out=[]
        for a,b,c in src:
            for j in range(16):
                t0=j/16;t1=(j+1)/16;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1
                out.append([v,v1,w1]);out.append([v,w1,w]) if j else None
        return np.array(out)
    tr=orig.copy();tr[sel]=bump(tr[sel]);current=np.concatenate([tr[~cap],bump(radial(orig[cap]))]);tags=np.concatenate([ids0[~cap],np.repeat(ids0[cap],31)]); assert len(tags)==len(current); dashids=((tags>=24116)&(tags<=24203))|((tags>=25340)&(tags<=25800))|np.isin(tags,ids0[fas]); p0=current[dashids].copy(); yy=p0[:,:,1]; zz=p0[:,:,2]; w=ease((yy-10.)/6.)*ease((66.-yy)/8.); dz=np.where((zz>=42.)&(zz<70.),60.+(zz-42.)*10./28.-zz,0.); p0[:,:,2]+=w*dz; current[dashids]=p0; newtrim,toe=board(current)
    hard={k:TriangleHash(v,5.) for k,v in [('shell',parts[1]),('trim',newtrim),('glass',parts[3])]}
    floor=TriangleHash(orig,4.);wall=TriangleHash(toe,4.);wh=[];wl=(parts[7]-f['wheel'])@rot_y(14.)
    for n in (1,2):
        log=(p/f'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-{n}').read_text();Q,act,_=parse_pose(log,r);wh.append(TriangleHash(wl@Q.T+f['wheel'],3.))
    # OEM frontal H=39.2 cm at Y=36.15cm. Axle-centered side mannequin
    # H x approximately -18cm. Seat slide can reconcile actual posture.
    H=np.array([-18.,36.15,39.2]); low=False;dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1)for s in ('R','L')}
    # Source pad widths/height and RHD positions retained. 3 suspended
    # visual pedals, no simulation/control physics change.
    layout={0:([73.,25.7,41.],[85.5,25.7,48.],-15.,(3.1,3.2,.6),-30.),
            1:([74.,36.8,40.],[85.5,36.8,48.],-12.,(3.1,3.2,.6),-30.),
            2:([76.,47.7,39.],[85.5,47.7,48.],-8.,(2.5,5.1,.6),-30.)}
    if low: layout={0:([72.,25.7,31.],[85.5,25.7,48.],-15.,(3.1,3.2,.6),-30.),1:([68.5,36.8,31.],[85.5,36.8,48.],-12.,(3.1,3.2,.6),-30.),2:([74.,47.7,27.],[85.5,47.7,48.],-8.,(2.5,5.1,.6),-30.)};
    op={}
    for k,(c,pv,travel,half,tilt) in layout.items():
        c,pv=np.asarray(c),np.asarray(pv);t,face,N=plate(c,half,tilt);moving=np.concatenate([t,rod(pv,c+N*half[2],.48)]);op[k]=(moving,face,pv,travel)
    def pedal(k,u):
        t,face,pv,a=op[k];R=rot_y(a*u);return (t-pv)@R.T+pv,(face-pv)@R.T+pv
    # Toe-board lower slope verified against three active target pad centers.
    records=[];legs={};prior=json.loads((p/'road-gr86-oem-diagram-deep-footwell-screen.json').read_text())
    for s,k in [('R',0),('L',1),('L',2)]:
        rel,tv,ix=boot_geom(m,s);a,b,c=[v+'_'+s for v in ('thigh','shin','foot')];hip=H+r[a];old=act[b][1]-act[a][1]
        for u in np.linspace(0.,1.,21)[1:-1]:
            t,face=pedal(k,u);fh=TriangleHash(face,2.);th=TriangleHash(t,2.);opts=[]
            for pitch in (55.,):
                B=rot_y(-pitch);rv=rel@B.T;A=np.array([0.,layout[k][0][1],0.]);q=rv[rel[:,0]<=10.];# project actual heel support from current carpet around x55
                z=[]
                for v in q:
                    hits=floor.vertical_hits(62.+v[0],A[1]+v[1]);hits=hits[(hits>=14)&(hits<=24.)]
                    if len(hits):z.append(float(max(hits)-v[2]+.06))
                if not z:continue
                A[2]=max(z);vv=rv+A;hh=ray_first_x(vv,face);hit=np.isfinite(hh)
                if not hit.any():continue
                A[0]=float(min(hh[hit]-vv[hit,0]))-.06; x_initial=A[0]; shape=(tv@B.T)[ix];
                # Continuous exact finite-plate contact from separated rear to collision boundary.
                def crossing(x): return len(th.intersection_pairs(shape+np.array([x,A[1],A[2]])))
                if crossing(A[0]):
                    hi=A[0]; lo=hi-2.;
                    if crossing(lo): continue
                    for _ in range(13):
                        md=(lo+hi)*.5
                        if crossing(md): hi=md
                        else: lo=md
                    A[0]=lo-.06
                for pole_delta in (0.,):
                    sol=chain(hip,A,old,43.5,43.)
                    if sol is None:continue
                    K,ka=sol;ps={a:(align(r[b]-r[a],K-hip),hip),b:(align(r[c]-r[b],A-K),K),c:(B,A)};ps['pelvis']=(np.eye(3),H+r['pelvis']); v=deform_skin(m,ps)[m.triangles][lm[s]];boot=(tv@B.T+A)[ix];gap=point_surface_dist(rv+A,face);heel=[]
                    for vv0 in (rv+A)[rel[:,0]<=10.]:
                        z=floor.vertical_hits(vv0[0],vv0[1]);z=z[(z>=14)&(z<=24.)]
                        if len(z):heel.append(float(vv0[2]-max(z)))
                    oth=[len(TriangleHash(pedal(j,0.)[0],2.).intersection_pairs(v))for j in op if j!=k]
                    counts=dict(hard={n:len(ch.intersection_pairs(v))for n,ch in hard.items()},wheel=[len(ch.intersection_pairs(v))for ch in wh],active=len(th.intersection_pairs(v)),other=oth)
                    op_hard={n:len(ch.intersection_pairs(t))for n,ch in hard.items()}; op_pairs=hard['trim'].intersection_pairs(t); opbox=newtrim[np.unique(op_pairs[:,1])].reshape(-1,3); opbox=[opbox.min(0).tolist(),opbox.max(0).tolist()] if len(opbox)else []
                    gap_to_wall=float(point_surface_dist(face.reshape(-1,3),toe).min())
                    rec=dict(side=s,pedal=k,u=u,pitch=pitch,ankle=A.tolist(),knee=K.tolist(),knee_angle=ka,foot_gap=float(gap.min()),heel_gap=min(heel,default=99.),counts=counts,operator_hard=op_hard,pad_to_board_min=gap_to_wall,operator_hit_bounds=opbox)
                    face_gap=exact_gap(boot,face)[3];rec['true_face_gap']=float(face_gap);score=sum(counts['hard'].values())+sum(counts['wheel'])+counts['active']+sum(oth)+sum(op_hard.values())+10000*int(ka>160. or ka<20. or face_gap>.3 or rec['heel_gap']<-.001 or rec['heel_gap']>.3);rec['boundary_retreat_cm']=float(x_initial-A[0]);rec['legal_knee']=20.<=ka<=160.
                    opts.append((score,abs(pitch),rec,v))
            if not opts:records.append(dict(side=s,pedal=k,u=u,failed='no reachable actual face/heel'));continue
            score,_,rec,v=min(opts,key=lambda z:(z[0],z[1]));records.append(rec);legs[(k,u)]=v
            hit=hard['trim'].intersection_pairs(v); tf=newtrim[np.unique(hit[:,1])]; bv=v[np.unique(hit[:,0])]; rec['trim_detail']=dict(source_face_count=len(tf),source_bounds=[tf.reshape(-1,3).min(0).tolist(),tf.reshape(-1,3).max(0).tolist()] if len(tf) else [],body_bounds=[bv.reshape(-1,3).min(0).tolist(),bv.reshape(-1,3).max(0).tolist()] if len(bv) else [],rewritten_board_pairs=int((hit[:,1]>=len(newtrim)-len(toe)).sum()),old_other_pairs=int((hit[:,1]<len(newtrim)-len(toe)).sum())); print(k,round(float(u),2),rec['ankle'],rec['knee_angle'],rec['true_face_gap'],rec['counts'],rec['operator_hard'],rec['heel_gap'],flush=True)
    res=dict(H=H.tolist(),sources=['https://global.toyota/pages/news/images/2021/10/28/0900/014_en.jpg','https://global.toyota/pages/news/images/2021/10/28/0900/015_en.jpg','https://manual.toyota.jp/86/2205/cv/ja_JP/contents/vhch08se010401.php'],board=dict(original_wall_X=[62,64],driver_shift='12+.55*(z-20.5), Y21..57; linear 7cm edge blend',triangles=len(toe)),layout=layout,records=records,limitations='Static lower package screen only; no mount, seat, arms, clutch park/transfer, full signed proof or native. Board derived from illustrative OEM diagram, not CAD.')
    (p/'road-gr86-oem-diagram-upright-finite-travel-interior.json').write_text(json.dumps(res,indent=2));np.save(p/'road-gr86-oem-diagram-upright-finite-travel-toeboard.npy',toe)
if __name__=='__main__':main()









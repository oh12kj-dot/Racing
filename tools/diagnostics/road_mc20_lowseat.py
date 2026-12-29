"""Design one MC20 low-profile upholstered visual seat against exact adult skin.
Original exterior/controls/driver dimensions unchanged. Deterministic regular
surface support from measured lower/rear skin envelope, thickness above floor.
Only emit C++ candidate if both actual geometry surfaces have no crossings.
"""
from road_roof_seat_pose import *

def closed_grid(grid,depth_axis,thickness):
    nr,nc=grid.shape[:2];b=grid+np.asarray(depth_axis)*thickness;allv=np.concatenate([grid.reshape(-1,3),b.reshape(-1,3)]);n=nr*nc;tri=[]
    for i in range(nr-1):
        for j in range(nc-1):
            a=i*nc+j;c=a+nc
            tri.extend([[a,c,a+1],[a+1,c,c+1],[a+n,a+1+n,c+n],[a+1+n,c+1+n,c+n]])
    outer=list(range(nc))+[i*nc+nc-1 for i in range(1,nr)]+[(nr-1)*nc+j for j in range(nc-2,-1,-1)]+[i*nc for i in range(nr-2,0,-1)]
    for a,c in zip(outer,outer[1:]+outer[:1]):tri.extend([[a,a+n,c],[c,a+n,c+n]])
    return allv,np.asarray(tri,dtype=int)

def main():
    p=argparse.ArgumentParser();p.add_argument('--out',type=Path,required=True);p.add_argument('--inl',type=Path,required=True);p.add_argument('--family',type=int,choices=(12,),default=12);p.add_argument('--loaded-r8',type=Path);a=p.parse_args();root=Path(__file__).resolve().parents[2];work=root/'target/driver-redesign-20261229';base=work/'runtime-road-v2-fit-export-null';m=load_v15(work/'driver-crest-v17-mc20-pad.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[a.family];_,parts=load_export(base/f'cockpit.txt.fit-export.{a.family:02}.bin');c=dict(pelvis_cm=[-9.,-37.,40.35],recline_deg=25.,seat_surface_cm=30.);prof=load_profile(base,a.family);v,t,h,poses=test_candidate(f,parts,m,prof,c,geometry_only=True)
    p0=dict(poses);ff=dict(f);ff['wheel']=f['wheel']+np.array([-2.,0.,3.]);baseps=test_candidate(ff,parts,m,prof,c,geometry_only=True)[3]
    rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];rest=m.rest;skins=[];traces=[]
    for pedal,theta in [(1,-25.),(2,-16.)]:
        ps=dict(baseps)
        for side,angle0,k0 in [('R',5.,None),('L',theta,pedal)]:
            cal=next((x for x in rows if x['family_id']==12 and x['pedal']==k0),None);a0,b0,c0=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a0][1];ank=np.array([40.64094,-56.,30.360564649550554]) if cal is None else np.array(cal['neutral_ankle_cm']);boot=p0[c0][0] if cal is None else rot_y(-cal['neutral_pitch_deg']);knee,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),angle0)@(knee-hip);ps[a0]=(align(rest[b0]-rest[a0],k-hip),hip);ps[b0]=(align(rest[c0]-rest[b0],ank-k),k);ps[c0]=(boot,ank)
        vv=deform_skin(m,ps);skins.append(vv);traces.append(vv[m.triangles])
    # Exact support union across both active pedal neutrals, parked foot fixed.
    v=np.concatenate(skins);t=np.concatenate(traces)
    hard=TriangleHash(merged(parts,(1,2,3)),cell=4);body=TriangleHash(t,cell=3);back_body=body;back_t=t
    rear=TriangleHash(back_t[:,:,[2,1,0]],cell=3);target=c['seat_surface_cm'];floor=f['floor']+.35
    # Seat lower shell: width 44cm (original source cushion half-width 22.8),
    # length 42cm, raised thigh support. Sample true pelvis/thigh underside.
    xs=np.linspace(h[0]-16.,h[0]+26.,22);ys=np.linspace(h[1]-22.,h[1]+(21.0 if a.family==5 else 22.),23);bottom=np.zeros((len(xs),len(ys),3));lower=np.zeros(bottom.shape[:2]);valid=np.zeros(bottom.shape[:2],bool)
    for i,x in enumerate(xs):
      for j,y in enumerate(ys):
        q=body.vertical_hits(x,y);q=[z for z in q if floor+1<z<h[2]+9]
        z0=target+.06*(x-h[0])+1.6*(abs(y-h[1])/22.)**4
        if q and abs(x-h[0])<21:
            z0=min(min(q)-.18,z0+2.5);valid[i,j]=True
        lower[i,j]=max(floor+2.,z0);bottom[i,j]=[x,y,lower[i,j]]
    # Backrest face follows the actual posterior at occupant height, preserving
    # a 44->36cm taper and visible gradual seat-shell curvature. No solid body
    # intersects; front and back are independent from immutable cabin.
    zs=np.linspace(target+3.,h[2]+52.,26);back=np.zeros((len(zs),len(ys),3));contact=np.zeros(back.shape[:2],bool)
    for i,z in enumerate(zs):
      row=[]
      for j,y0 in enumerate(ys):
        y=h[1]+(y0-h[1])*(1.-.16*i/(len(zs)-1));q=rear.vertical_hits(z,y);q=[x for x in q if h[0]-(65. if z>80. else 43.)<x<h[0]+6.]
        if q:row.append((j,min(q)-.18));contact[i,j]=True
      if not row:
        center=h[0]-14.-(z-(target+3.))*.30
        row=[(len(ys)//2,center)]
      for j,y0 in enumerate(ys):
        y=h[1]+(y0-h[1])*(1.-.16*i/(len(zs)-1));x=float(np.interp(j,[q[0] for q in row],[q[1] for q in row]));x+=.4*(abs(y-h[1])/22.)**4
        back[i,j]=[x,y,z]
    # Reject actual intersecting mesh. Bounded contact-safety retreat adjusts
    # only occupied support direction in sub-cm increments, not body/controls.
    # Collision-driven local support correction (not a global offset search):
    # for each intersecting front or closure triangle, move its corresponding
    # front grid vertices behind the exact collided body triangle AABB. This
    # preserves near contact elsewhere and retains the existing shell depth.
    for pass_id in range(3):
        vv,ii=closed_grid(back,[-1,0,0],2.2);tri=vv[ii];pairs=back_body.intersection_pairs(tri)
        if not len(pairs):break
        flat=back.reshape(-1,3);n=len(flat);changed=0
        for seatface,bodyface in pairs:
            cap=float(back_t[bodyface,:,0].min())-.12
            for j in ii[seatface]%n:
                if flat[j,0]>cap:flat[j,0]=cap;changed+=1
        print('back local exact correction',pass_id,len(pairs),changed,flush=True)
        if not changed:break
    # Provenance for the persistent seatback crossings before another candidate.
    vv,ii=closed_grid(back,[-1,0,0],2.2);pairs=back_body.intersection_pairs(vv[ii]);ids=np.unique(pairs[:,1]);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
    if len(ids):print('BACK HIT BOUNDS body',back_t[ids].reshape(-1,3).min(0),back_t[ids].reshape(-1,3).max(0),'seat',vv[ii[np.unique(pairs[:,0])]].reshape(-1,3).min(0),vv[ii[np.unique(pairs[:,0])]].reshape(-1,3).max(0),'dominant',np.unique(dom[m.triangles[ids%len(m.triangles)]],return_counts=True),flush=True)
    print('BACK GRID',np.unique(ii[np.unique(pairs[:,0])]%len(back.reshape(-1,3))//back.shape[1]),flush=True)
    out=[];chosen={}
    for kind,g,axis,thick,direction in [('cushion',bottom,[0,0,-1],2.,[0,0,-1]),('back',back,[-1,0,0],2.2,[-1,0,0])]:
      body_sel=(v[:,2]<h[2]+5) if kind=='cushion' else ((v[:,0]<h[0]-5)&(v[:,2]>target+3.))
      for retreat in (0.,.1,.2,.3,.4,.6,1.):
        surface=g+np.array(direction)*retreat
        if kind=='cushion':surface[:,:,2]=np.maximum(surface[:,:,2],floor+2.)
        vv,ii=closed_grid(surface,axis,thick);tri=vv[ii];bodyhit=len((body if kind=='cushion' else back_body).intersection_pairs(tri));hardpairs=hard.intersection_pairs(tri);hardhit=len(hardpairs);gh=TriangleHash(tri,cell=3);gaps=[]
        for q in v[body_sel]:
            near=gh.query(q-1.,q+1.)
            if len(near):gaps.append(float(point_surface_dist(q[None,:],tri[near])[0]))
        rec=dict(kind=kind,retreat_cm=retreat,body_crossings=bodyhit,hard_crossings=hardhit,near_count=sum(x<=.3 for x in gaps),min_gap=min(gaps,default=99.));
        if hardhit and retreat<=.2:rec['hard_detail']=[dict(seat=tri[i].tolist(),cabin=hard.triangles[j].tolist()) for i,j in hardpairs[:10]]
        out.append(rec);print({k:v for k,v in rec.items() if k!='hard_detail'},flush=True)
        if bodyhit==0 and hardhit==0 and rec['near_count']>=3:
            chosen[kind]=(surface,axis,thick,rec);break
    report=dict(candidate=c,checks=out,passing=list(chosen),note='exact static adult/body & RFIT hard shell/trim/glass; runtime still required. No mesh or body scaling.')
    with a.out.open('x',encoding='utf8') as fo:json.dump(report,fo,indent=2)
    if len(chosen)!=2:return
    prefix='MC20';lines=[f'// Exact static {prefix} visual seat from road_mc20_lowseat.py; candidate only.', '// Existing seat/vehicle and default mode untouched; runtime proof required.']
    for k,(g,axis,thick,r) in chosen.items():
        title=k.capitalize();lines+=[f'static constexpr int32 {prefix}{title}Rows={g.shape[0]}, {prefix}{title}Cols={g.shape[1]};',f'static const FVector {prefix}{title}Surface[]={{']
        for q in g.reshape(-1,3):lines.append('    FVector('+','.join(f'{float(x):.7f}' for x in q)+'),')
        lines.append('};')
    a.inl.write_text('\n'.join(lines)+'\n',encoding='utf8')
if __name__=='__main__':main()

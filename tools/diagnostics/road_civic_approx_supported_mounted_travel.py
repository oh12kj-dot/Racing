"""FL5 measured diagram/photographic pedal package, exact finite boot contact."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import plate,box,rod,boot_geom
from road_supra_z_toeboard_package import clip1,tri
from road_exact_pedal_face_fit import ray_first_x
from road_gr86_upright_contact_distance import exact_gap

def mapped_trim(g):
 def arr(a,b):return g[a:b].astype(float).copy()
 def dash(v):
  f=np.clip((94-v[:,:,0])/(94-23),0,1);v[:,:,0]+=35*f;v[:,:,2]+=8*f;return v
 def lower(v):
  x=v[:,:,0].copy();v[:,:,0]=np.interp(x,[25.3,38.,60.],[63.,77.,94.]);v[:,:,2]+=np.clip(57.-v[:,:,2],0,14.);return v
 def toe(v):
  out=[]
  for t in v:
   for a,b in [(-100.,-76.),(-76.,-60.),(-60.,60.),(60.,76.),(76.,100.)]:
    q=clip1(clip1(t,1,a,True),1,b,False)
    if len(q)<3:continue
    q=q.copy();q[:,0]+=42.*np.clip((76.-abs(q[:,1]))/16.,0,1);out.extend(tri(q))
  return np.array(out)
 def console(v):
  x=v[:,:,0].copy();z=v[:,:,2].copy();fx=np.interp(x,[-89.,-42.,0.,38.],[0.,24.,35.8,35.8]);v[:,:,0]+=fx;v[:,:,2]+=12.*(fx/35.8)*np.clip((z-17.6)/(53.12-17.6),0,1);return v
 def translate(v,dx,dz):return v+np.array([dx,0.,dz])
 end=int(np.where((np.arange(len(g))>45500)&(g[:,:,2].min(1)>100.))[0][0])
 floor_ext=np.concatenate([box([75.,-60.,17.6],[84.5,60.,24.62]),box([84.5,-60.,17.6],[104.,60.,24.62])]);floor_ext[:,:,2]=np.where(floor_ext[:,:,2]>20.,np.interp(floor_ext[:,:,0],[75.,84.5,104.],[21.,24.62,24.62]),floor_ext[:,:,2])
 return {'fascia_pad_details':dash(arr(35349,38651)),'lower_dash':lower(arr(38651,38779)),'passenger_lower':lower(arr(38779,38817)),'toe_board':toe(arr(38817,38893)),'side_returns':dash(arr(38893,39593)),'instrument_hood_screen':translate(arr(39593,40109),35.5,12.6),'column':rod([66.,37.,77.2],[41.5,37.,86.6],4.68),'screen_honeycomb_climate':dash(arr(40165,44451)),'console_boot_cups':console(arr(44451,end)),'footwell_extension':floor_ext,'unchanged_before':arr(0,35349),'unchanged_after':arr(end,len(g))}

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[7];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin');g=parts[2];assert len(g)==46101
 trim=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));trim['console_boot_cups']=np.load(p/'civic-oem-console-flank-candidate.npy');newtrim=np.concatenate(list(trim.values()));hard={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',newtrim),('glass',parts[3])]};floor=TriangleHash(np.concatenate([trim['footwell_extension'],trim['unchanged_before']]),4.);toe=trim['toe_board']
 H=np.array([5.,37.,48.6]);W=np.array([41.5,37.,86.6]);path=p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755';Q,old,err=parse_pose(path.read_text(),r);wl=(parts[7]-f['wheel'])@rot_y(14.);raw=rot_y(14.).T@Q;peak=abs(np.degrees(np.arctan2(raw[2,1],raw[1,1])));wh=[TriangleHash(wl@(rot_y(21.)@axis_rot([1,0,0],a)).T+W,3.)for a in (-peak,0.,peak)]
 dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1)for s in ('R','L')}
 # Clutch actual 125–135 mm OEM stroke: chord exactly13cm, derived
 # radius of modeled suspended arm, not arbitrarily short old 3cm.
 cl_c=np.array([89.3,25.7,41.0]);cl_p=np.array([99.3,25.7,65.]);cl_a=-np.degrees(2*np.arcsin(13./(2*np.linalg.norm(cl_c-cl_p))))
 layout={0:(cl_c.tolist(),cl_p.tolist(),float(cl_a),(3.1,3.2,.6),-30.),1:([89.4,36.8,40.4],[99.4,36.8,65.4],-11.,(3.1,3.2,.6),-30.),2:([94.5,47.7,39.],[102.3,47.7,52.],-8.,(2.5,5.1,.6),-30.)}
 op={}
 for k,(c,pv,ang,half,tilt)in layout.items():
  c,pv=np.asarray(c),np.asarray(pv);t,face,N=plate(c,half,tilt); stem=rod(pv,c+N*half[2],.48);
  if k==2:
   path=[pv,np.array([102.,47.7,47.]),np.array([100.5,47.7,41.5]),c+N*half[2]];stem=np.concatenate([rod(a,b,.42)for a,b in zip(path,path[1:])])
  op[k]=(np.concatenate([t,stem]),face,pv,ang)
 def pedal(k,u):
  t,face,pv,a=op[k];B=rot_y(a*u);return (t-pv)@B.T+pv,(face-pv)@B.T+pv
 records=[]
 for s,k in [('R',0),('L',1),('L',2)]:
  a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];hip=H+r[a];pole=old[b][1]-old[a][1];rel,tv,ix=boot_geom(m,s)
  for u in np.linspace(0.,1.,21)[1:-1]:
   t,face=pedal(k,u);th=TriangleHash(t,2.);opts=[]
   for pitch in (55.-(15. if k==0 else 10. if k==1 else 0.)*u,):
    B=rot_y(-pitch);rv=rel@B.T;shape=(tv@B.T)[ix];A=np.array([0.,layout[k][0][1],24.68-float(rv[:,2].min())])
    def cross(x,z):return len(th.intersection_pairs(shape+np.array([x,A[1],z])))
    def xfit(z):
     vv=rv+np.array([0.,A[1],z]);hits=ray_first_x(vv,face);hit=np.isfinite(hits)
     if not hit.any():return None
     x=float(min(hits[hit]-vv[hit,0]))-.06;initial=x
     if cross(x,z):
      hi=x;lo=hi-6.
      if cross(lo,z):return None
      for _ in range(13):
       md=(lo+hi)*.5
       if cross(md,z):hi=md
       else:lo=md
      x=lo-.06
     return x,initial
    def support(x):
     z0=[]
     for q in rv[rel[:,0]<=10.]:
      xx=x+q[0];yy=A[1]+q[1]
      if 75<=xx<=104 and abs(yy)<=60:
       zsurf=21.+3.62*np.clip((xx-75.)/9.5,0.,1.)
       z0.append(zsurf-q[2]+.06)
      elif xx<75:
       zz=floor.vertical_hits(xx,yy);zz=zz[(zz>=17.6)&(zz<=25.)]
       if len(zz):z0.append(float(max(zz)-q[2]+.06))
     return max(z0)if z0 else None
    for _ in range(5):
     sol0=xfit(A[2])
     if sol0 is None:break
     A[0],xinitial=sol0;znew=support(A[0])
     if znew is None:break
     errz=znew-A[2];A[2]=znew
     if abs(errz)<.006:break
    else:sol0=xfit(A[2])
    if sol0 is None or znew is None:continue
    sol0=xfit(A[2])
    if sol0 is None:continue
    A[0],xinitial=sol0;zz=support(A[0])
    if zz is None:continue
    heel=[float(A[2]-zz+.06)]
    sol=chain(hip,A,pole,43.5,43.)
    if sol is None:
     opts.append((100000.,dict(pedal=k,u=u,pitch=pitch,ankle=A.tolist(),heel_gap=min(heel),unreachable=float(np.linalg.norm(A-hip)))));continue
    K,ka=sol;ps={'pelvis':(np.eye(3),H+r['pelvis']),a:(align(r[b]-r[a],K-hip),hip),b:(align(r[c]-r[b],A-K),K),c:(B,A)};v=deform_skin(m,ps)[m.triangles][lm[s]];boot=shape+A
    gap=exact_gap(boot,face)[3];counts=dict(hard={n:len(ch.intersection_pairs(v))for n,ch in hard.items()},wheel=[len(ch.intersection_pairs(v))for ch in wh],active=len(th.intersection_pairs(v)),other=[len(TriangleHash(pedal(j,0.)[0],2.).intersection_pairs(v))for j in op if j!=k]);op_hard={n:len(ch.intersection_pairs(t))for n,ch in hard.items()}
    rr=dict(pedal=k,u=u,side=s,pitch=pitch,ankle=A.tolist(),knee=K.tolist(),knee_angle=ka,heel_gap=min(heel),true_face_gap=gap,hard_board_gap=float(point_surface_dist(face.reshape(-1,3),toe).min()),counts=counts,operator_hard=op_hard,retreat=xinitial-A[0])
    score=sum(counts['hard'].values())+sum(counts['wheel'])+counts['active']+sum(counts['other'])+sum(op_hard.values())+10000*int(not (20<=ka<=160 and gap<=.3 and 0<=min(heel)<=.3))
    opts.append((score+abs(pitch-55)*.001,rr))
   if opts:
    score,rr=min(opts,key=lambda z:z[0]);rr['score']=score;print(k,round(float(u),2),rr.get('score'),rr.get('true_face_gap'),rr.get('heel_gap'),rr.get('knee_angle'),rr.get('counts'),rr.get('operator_hard'),flush=True);records.append(rr)
   else:records.append(dict(pedal=k,u=u,failure='finite supported foot no solution'));print(records[-1],flush=True)
 (p/'civic-approx-supported-mounted-travel-interior.json').write_text(json.dumps(dict(H=H.tolist(),W=W.tolist(),wheel_peak=peak,layout=layout,clutch_chord=13.,records=records,limitations='Independent static lower endpoint, using db11 mapped prototype. No OEM CAD, clutch nominal 13cm per actual spec, brake and gas proposed visual arcs; no final mount/transfer/seat/upper/native.'),indent=2))
if __name__=='__main__':main()




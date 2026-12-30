"""GR86 OEM H-point 38.5–45cm and neutral 26° low seat package screen."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import boot_geom
from road_exact_pedal_face_fit import nominal,ray_first_x,HULL
from road_roof_seat_pose import arm_pose
from scipy.optimize import minimize_scalar
from road_gtr_operator_full_static import count
def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-camaro-gr86-partition';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[8];_,parts=load_export(b/'cockpit.txt.fit-export.08.bin');wheel0=(parts[7]-f['wheel'])@rot_y(14.)
 # Current GR86 source measured positive-Y fascia/vent/upper loft recess.
 trim=parts[2];u=trim[:,:,1]/78.22;h=(trim[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(trim[:,:,0]-xx),axis=1)<.002
 ids0=np.arange(len(trim));cap=(ids0>=24116)&(ids0<=24133);sel=fas|((ids0>=24116)&(ids0<=24203))|((ids0>=25340)&(ids0<=25385))
 ease=lambda x:np.clip(x,0,1)**2*(3-2*np.clip(x,0,1))
 def bump(v):
  v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
 def radial(src):
  out=[]
  for a,b,c in src:
   for j in range(16):
    t0=j/16;t1=(j+1)/16;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1
    out.append([v,v1,w1]);out.append([v,w1,w]) if j else None
  return np.array(out)
 tr=trim.copy();tr[sel]=bump(tr[sel]);current=np.concatenate([tr[~cap],bump(radial(trim[cap]))]);hard={k:TriangleHash(t,5.) for k,t in [('shell',parts[1]),('trim',current),('glass',parts[3])]};floor=TriangleHash(trim,4.);H=np.array([-24.,37.,43.35]);oldH=np.array([-24.,37.,53.0885]);seat=rot_y(-26.);kp=json.loads((rf/'exact-glove-v17-gr86-knob-reuse.json').read_text())['knob_local_joints'];wp=json.loads((rf/'exact-glove-v17-gr86-batch.json').read_text())['hands'];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];dt=dom[m.triangles];am={s:np.all(np.char.endswith(dt,'_'+s)&(np.char.startswith(dt,'upperarm')|np.char.startswith(dt,'forearm')|np.char.startswith(dt,'hand')|np.char.startswith(dt,'finger')|np.char.startswith(dt,'thumb')),axis=1)for s in ('R','L')};lm={s:np.all(np.isin(dt,[a+'_'+s for a in ('thigh','shin','foot')]),axis=1)for s in ('R','L')};fm={s:am[s]&~np.any(np.char.startswith(dt,'upperarm'),axis=1)for s in ('R','L')};torso=np.all(np.isin(dt,['pelvis','spine_lower','spine_upper','chest','neck','head']),axis=1)
 paths=[('normal1',p/'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-1'),('normal2',p/'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-2'),('held',p/'runtime-road-mc20-gr86-final-samples/cockpit.txt.gr86-shift')]
 records=[];skins=[]
 def operator(k,t):
  c,half,piv=nominal(f,k);rot=rot_y((8. if k==2 else -12.)*t);q=(parts[9+k]-piv)@rot.T+piv;return q,c,half,piv
 for name,path in paths:
  log=path.read_text();Q,old,err=parse_pose(log,r);reach=float(re.search(' reach=('+NUM+')',log)[1]);held=reach>.99;load=np.array([float(re.search('load_'+k+'=('+NUM+')',log)[1]) if re.search('load_'+k+'=('+NUM+')',log) else 0. for k in ('x','y','z')]);pp=np.clip(load[0]*(.024 if load[0]>=0 else .12),-1.8,.36);rr=np.clip(-load[1]*.12,-1.8,1.8);B=rot_y(-pp+3.*reach)@axis_rot([1.,0.,0.],-rr)@seat;hh=H+seat@r['spine_lower']-B@r['spine_lower'];ps0={k:(B,hh+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);look=rot_y(-3.*reach);nk=hh+B@r['neck'];ps0['neck']=(look,nk);ps0['head']=(look,nk+look@(r['head']-r['neck']))
  gasm=re.search('gas_input=('+NUM+')',log)
  if gasm:gas=float(gasm[1])
  else:
   c,half,piv=nominal(f,2);target=old['foot_L'][1][0]+HULL[:,0].max();gas=float(minimize_scalar(lambda z:(piv+rot_y(8.*z)@(c-piv-np.array([half[0]+.1,0,0])))[0].__sub__(target)**2,bounds=(0,1),method='bounded').x)
  pressure=[1. if held else 0.,0.,gas];ops=[operator(k,t) for k,t in enumerate(pressure)];oph=[TriangleHash(o[0],2.) for o in ops];legs=[]
  for s,k in [('R',0),('L',2)]:
   a,bn,c=[q+'_'+s for q in ('thigh','shin','foot')];A=old[c][1].copy();bootQ=old[c][0];rel,tv,ix=boot_geom(m,s);rv=rel@bootQ.T
   # Actual local carpet support, using heel and whole boot sole projected
   # floor rays, not hardcoded floor-top nominal.
   under=[]
   for q in rv[rel[:,0]<=10.]:
    hits=floor.vertical_hits(A[0]+q[0],A[1]+q[1]);hits=hits[(hits>=14)&(hits<=24.)]
    if len(hits):under.append(float(max(hits)-q[2]+.06))
   assert under
   A[2]=max(under)
   if held or k==2:
    q=ops[k][0];vv=rv+np.array([0.,A[1],A[2]]);hits=ray_first_x(vv,q);hit=np.isfinite(hits);assert hit.any();A[0]=float(np.min(hits[hit]-vv[hit,0]))-.06
   hip=H+r[a];pole=old[bn][1]-old[a][1];kn,ka=chain(hip,A,pole,43.5,43.);ps0.update({a:(align(r[bn]-r[a],kn-hip),hip),bn:(align(r[c]-r[bn],A-kn),kn),c:(bootQ,A)})
   shoe=(tv@bootQ.T+A)[ix];gap=point_surface_dist(rv+A,ops[k][0]);hhg=[]
   for q in rv[rel[:,0]<=10.]+A:
    hit=floor.vertical_hits(q[0],q[1]);hit=hit[(hit>=14)&(hit<=24.)]
    if len(hit):hhg.append(float(q[2]-max(hit)))
   legs.append(dict(side=s,k=k,ankle=A.tolist(),knee=ka,knee_z=float(kn[2]),toe_gap=float(gap.min()),heel_gap_min=min(hhg,default=99.),operator_cross=[len(o.intersection_pairs(shoe))for o in oph]))
  wc=wheel0@Q.T+f['wheel'];wh=TriangleHash(wc,3.);gate=np.array([float(x)for x in re.search('gate=('+NUM+'),('+NUM+')',log).groups()]);stem=np.array([1.1,0.,-10.]);axis=np.r_[gate-stem[:2],0.];axis[2]=np.sqrt(stem.dot(stem)-axis.dot(axis));KC=f['selector']+stem+axis;KQ=align(-stem,axis);kg=TriangleHash((parts[8]-f['selector'])@KQ.T+KC,3.)
  lower=deform_skin(m,ps0)[m.triangles];legmesh=lower[lm['R']|lm['L']];lh=TriangleHash(legmesh,3.);tt=lower[torso];th=TriangleHash(tt,3.);opts={};res={}
  print(name,'leg anchors',legs,'wheel',len(wh.intersection_pairs(legmesh)),'hard',{n:len(v.intersection_pairs(legmesh))for n,v in hard.items()},flush=True)
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC)if held and s=='R' else (wp[s]['wheel_local_joints'],Q,f['wheel']);grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm']))for n,z in ref.items()};wr,w=grip['hand_'+s];options=[];allopt=[]
   for pro in (0.,5.):
    for po in (-.45,-.20,.12):
     a=arm_pose(r,s,hh,B,w,wr,pro,po,-.42)
     if a is None:continue
     ps=dict(ps0);ps.update(a[0]);ps.update(grip);v=deform_skin(m,ps)[m.triangles];at=v[am[s]];count0=dict(hard=sum(len(x.intersection_pairs(at))for x in hard.values()),wheel=len(wh.intersection_pairs(at)),selector=len(kg.intersection_pairs(at)),legs=len(lh.intersection_pairs(at)),torso=len(th.intersection_pairs(v[fm[s]])));q=dict(side=s,pro=pro,pole=po,elbow=a[2],wrist=a[3],counts=count0);allopt.append(q)
     if not any(count0.values()):options.append((a[1],a[0],grip,at,q))
   print(name,s,'legal clear options',len(options),'least',min(allopt,key=lambda x:sum(x['counts'].values()),default=None),flush=True);opts[s]=options;res[s]=allopt
  pairs=[(a[0]+b[0],a,b) for a in opts['R']for b in opts['L']if not count(a[3],b[3])];rec=dict(scene=name,reach=reach,gas=gas,legs=legs,lower_wheel=len(wh.intersection_pairs(legmesh)),lower_hard={k:len(v.intersection_pairs(legmesh))for k,v in hard.items()},options=res,feasible_arms=len(pairs))
  if pairs:
   _,aa,bb=min(pairs,key=lambda x:x[0]);ps=dict(ps0);ps.update(aa[1]);ps.update(aa[2]);ps.update(bb[1]);ps.update(bb[2]);t=deform_skin(m,ps)[m.triangles];cnt=dict(hard={k:len(v.intersection_pairs(t))for k,v in hard.items()},wheel=len(wh.intersection_pairs(t)),selector=len(kg.intersection_pairs(t)),interleg=count(t[lm['R']],t[lm['L']]),arms_legs=count(t[am['R']|am['L']],t[lm['R']|lm['L']]),operator=[len(o.intersection_pairs(t[lm['R']|lm['L']]))for o in oph]);rec['full']=cnt;rec['chosen']=[aa[4],bb[4]];skins.append(t.astype(np.float32));print(name,'full',cnt,flush=True)
  records.append(rec)
 (p/'road-gr86-oem-low-seat-package-screen.json').write_text(json.dumps(dict(pelvis=H.tolist(),recline=26,source='Toyota OEM H-point front405–450 rear385–430 mm, recline neutral26°, track240mm',records=records,limits='Current visual controls fixed. Actual load/head gaze for held log not available, head upright/nod approximation; seat still needs actual supported mold. No native run.'),indent=2))
if __name__=='__main__':main()



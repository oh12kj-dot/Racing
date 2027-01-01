"""GT3 styles 1 and 4 real outer/cage first; fixed V17 anthropometry and exact grip."""
from road_roof_seat_pose import *
import sys,csv,time
p=Path('target/driver-redesign-20261229');sys.path.insert(0,str(p.resolve()))
from gt3_allfit_rest_screen import read_gt3
from road_civic_approx_supported_mounted_endpoints import boot_geom
m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest
names=np.array(m.names)[m.joints]; lower_names=['pelvis']+[a+'_'+s for s in ('R','L')for a in ('thigh','shin','foot')]
low=np.any(np.any((m.weights>1e-8)&np.isin(names,lower_names),axis=1)[m.triangles],axis=1)
upper=np.all(np.sum(np.isin(names,[n for n in m.names if not n.startswith(('thigh','shin','foot'))])*m.weights,axis=1)[m.triangles]>.9999,axis=1)
arms=np.all(np.sum(np.isin(names,[n for n in m.names if n.startswith(('clavicle','upperarm','forearm','hand','finger','thumb'))])*m.weights,axis=1)[m.triangles]>.9999,axis=1)
boots={s:boot_geom(m,s)for s in ('R','L')}
def main():
 out=[]
 for st,prof,configs in [(1,'bilateral',[(-29,34.27,-3,88.5,0),(-23,34.27,1,88.5,0),(-23,34.27,1,88.5,5),(-23,32.5,1,86.5,0)]),(4,'plane-separate',[(17,24,51,78,0),(20,24,54,78,0),(17,23,51,77,-5),(20,24,54,78,5)])]:
  _,H0,W0,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin'); hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')}; wl=g['wheel_neutral']-W0
  profile=json.loads((p/f'gt3-v17-wheel-contact-style{st}-{prof}.json').read_text())['hands']; slot={1:2,4:5}[st]; angles=[0.]
  for turn in ('turnpos','turnneg'):
   cs=next(q for q in csv.DictReader((p/f'runtime-gt3-allpose-export/cockpit.allpose.s{slot}-{turn}.controls.csv').open())if int(q['style'])==st and int(q['kind'])==0)
   angles.append(np.degrees(2*np.arctan2(float(cs['qx']),float(cs['qw']))))
  print(st,'angles',angles,flush=True)
  for hx,hz,wx,wz,lean in configs:
   H=np.array([hx,W0[1],hz]);W=np.array([wx,W0[1],wz]);B=rot_y(lean);HH=H+r['spine_lower']-B@r['spine_lower'];ps={'pelvis':(np.eye(3),H+r['pelvis'])}
   ps.update({n:(B,HH+B@r[n])for n in ('spine_lower','spine_upper','chest')});nk=HH+B@r['neck'];ps['neck']=(np.eye(3),nk);ps['head']=(np.eye(3),nk+r['head']-r['neck'])
   # Ensure supported heel on actual external floor and full unchanged leg.
   # GT3 race car has independent feet at present pedal separation; actual
   # source driver heel-rest and floor are not retained if under outer skin.
   lp=None
   pole_opts=[np.array([.8,sg*.12,1.])for sg in (-1,1)]
   for ax in (hx+61,hx+65):
    for pitch in (40.,55.):
     legpose={};ankles=[];knees=[]
     for s,sg,pole in zip(('R','L'),(-1,1),pole_opts):
      a,b,c=[z+'_'+s for z in ('thigh','shin','foot')];h=H+r[a];rel,_,_=boots[s];rv=rel@rot_y(-pitch).T
      ay=H[1]+sg*9.5;zz=[]
      for q in rv[rel[:,0]<=10.]:
       z=hard['body'].vertical_hits(ax+q[0],ay+q[1]);z=z[(z>5)&(z<30)]
       if len(z):zz.append(float(min(z))-q[2]+.7) # .7cm visual carpet/flat platform support
      if not zz:break
      T=np.array([ax,ay,max(zz)]);sol=chain(h,T,pole,43.5,43.)
      if not sol:break
      K,ka=sol
      if not 20<=ka<=160:break
      legpose.update({a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],T-K),K),c:(rot_y(-pitch),T)});ankles.append(T.tolist());knees.append(ka)
     if len(ankles)!=2:continue
     t=deform_skin(m,{**ps,**legpose})[m.triangles][low]
     cnt={k:len(q.intersection_pairs(t))for k,q in hard.items()}
     if lp is None or sum(cnt.values())<sum(lp['counts'].values()):lp=dict(pose=legpose,ankles=ankles,knees=knees,pitch=pitch,counts=cnt)
     if not any(cnt.values()):break
    if lp is not None and not any(lp['counts'].values()):break
   rec=dict(style=st,H=H.tolist(),W=W.tolist(),lean=lean,lower={k:v for k,v in lp.items()if k!='pose'}if lp else None,upper=[])
   for angle0 in angles:
    Q=axis_rot([1,0,0],angle0);wh=TriangleHash(wl@Q.T+W,3.);aps={};details={}
    for s in ('R','L'):
     gp={n:(Q@np.asarray(q['rotation_from_reference']),W+Q@np.asarray(q['position_cm']))for n,q in profile[s]['wheel_local_joints'].items()};wr,w=gp['hand_'+s];opts=[]
     for pro,pole in [(0.,-.45),(0.,-.20),(5.,-.45),(5.,-.20)]:
      arm=arm_pose(r,s,HH,B,w,wr,pro,pole,-.42)
      if arm:opts.append((arm[1],arm,pro,pole))
     if not opts:break
     _,arm,pro,pole=min(opts,key=lambda q:q[0]);aps.update(arm[0]);aps.update(gp);details[s]=dict(elbow=arm[2],wrist=arm[3],pro=pro,pole=pole)
    if len(details)!=2:rec['upper'].append(dict(angle=angle0,failed='arms_unreachable'));continue
    ts=deform_skin(m,{**ps,**aps,**(lp['pose']if lp else {})})[m.triangles];t=ts[upper];ct={k:len(q.intersection_pairs(t))for k,q in hard.items()};ct['wheel']=len(wh.intersection_pairs(t));ct['lower_wheel']=len(wh.intersection_pairs(ts[low]))if lp else None
    hits={}
    for k in ('body','roll_cage'):
     pair=hard[k].intersection_pairs(t)
     if len(pair):
      a=t[np.unique(pair[:,0])].reshape(-1,3);hits[k]=[a.min(0).tolist(),a.max(0).tolist()]
    rec['upper'].append(dict(angle=angle0,details=details,counts=ct,hits=hits))
   out.append(rec); print(rec,flush=True);(p/'gt3-style1-4-grounded-package-screen.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

"""FL5 combined exact leg/upper/transfer proof, approved approximate pedals."""
from road_civic_approx_supported_mounted_endpoints import *
from road_gtr_operator_full_static import count
from road_gr86_upright_pedal_mount import prism
from road_exact_glove_fit import skin_subset

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[7];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin')
 pr=json.loads((p/'civic-approx-mounted-pedal-63-proof.json').read_text());geo=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));geo['console_boot_cups']=np.load(p/'civic-oem-console-flank-candidate.npy');newtrim=np.concatenate(list(geo.values()));hard={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',newtrim),('glass',parts[3])]};floor=TriangleHash(np.concatenate([geo['footwell_extension'],geo['unchanged_before']]),4.);meshes=dict(np.load(p/'civic-approx-mounted-pedal-geometry.npz'));fixed=TriangleHash(np.concatenate([meshes['Mount'+str(k)]for k in range(3)]),3.)
 H=np.asarray(pr['H']);W=np.asarray(pr['W']);rf=p/'runtime-road-v2-fit-export-null';wp=json.loads((rf/'exact-glove-v17-civic-refined.json').read_text())['hands'];kp=json.loads((rf/'exact-glove-v17-civic-knob-far-cupped.json').read_text())['knob_local_joints'];Q,old,err=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r);wl=(parts[7]-f['wheel'])@rot_y(14.);raw=rot_y(14.).T@Q;peak=abs(np.degrees(np.arctan2(raw[2,1],raw[1,1])));kn0=parts[8]-f['selector'];N=np.array([40.,0.,75.]);stem=np.array([1.1,0.,-10.])
 names=np.array(m.names)[m.joints];low=['pelvis']+[a+'_'+s for s in ('R','L')for a in ('thigh','shin','foot')];mixed=np.any(np.any((m.weights>1e-8)&np.isin(names,low),axis=1)[m.triangles],axis=1);pure={s:np.all((np.sum(np.isin(names,[a+'_'+s for a in ('thigh','shin','foot')])*m.weights,axis=1)>.9999)[m.triangles],axis=1)for s in ('R','L')};armnames=[k for k in m.names if k.startswith(('upperarm','forearm','hand','finger','thumb'))];armmask=np.all(np.sum(np.isin(names,armnames)*m.weights,axis=1)[m.triangles]>.9999,axis=1)
 # Exact upper normal and four H-pattern corners, including actual recorded
 # held 428 torso and wheel. Retain selected original source hand transforms.
 upcases=[]
 Qhold,hold,_=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.car-3-428').read_text(),r);holdB=hold['clavicle_L'][0];Rh=rot_y(7.)@Qhold
 scenes=[('neutral',rot_y(21.),np.eye(3),None),('negative',rot_y(21.)@axis_rot([1,0,0],-peak),np.eye(3),None),('positive',rot_y(21.)@axis_rot([1,0,0],peak),np.eye(3),None)]+[(f'held-{x}-{y}',Rh,holdB,(x,y))for x,y in [(0.281,-4.1),(-2.7,-4.1),(2.7,-4.1),(-2.7,4.1),(2.7,4.1)]]
 for label,wQ,B,g in scenes:
  HH=H+r['spine_lower']-B@r['spine_lower'];ps={'pelvis':(np.eye(3),H+r['pelvis'])};ps.update({n:(B,HH+B@r[n])for n in ('spine_lower','spine_upper','chest')});nk=HH+B@r['neck'];ps['neck']=(np.eye(3),nk);ps['head']=(np.eye(3),nk+r['head']-r['neck'])
  gate=np.asarray(g if g else [0.,0.]);axis=np.r_[gate-stem[:2],0.];axis[2]=np.sqrt(stem.dot(stem)-axis.dot(axis));KQ=align(-stem,axis);KC=N+stem+axis;wh=TriangleHash(wl@wQ.T+W,3.);kh=TriangleHash(kn0@KQ.T+KC,3.);opts={}
  for s in ('R','L'):
   ref,rot,ctr=(kp,KQ,KC)if g and s=='R' else (wp[s]['wheel_local_joints'],wQ,W);grip={n:(rot@np.asarray(z['rotation_from_reference']),ctr+rot@np.asarray(z['position_cm']))for n,z in ref.items()};wr,w=grip['hand_'+s];o=[]
   for pro in (0.,5.):
    for pole in (-.45,-.20,.12):
     a=arm_pose(r,s,HH,B,w,wr,pro,pole,-.42)
     if a is not None:o.append((a[1],a,grip,pro,pole))
   if not o: raise RuntimeError('no upper pose '+label+s)
   if g:
    # Existing static accepted actual 428 pro/pole choices; fixed exact grip.
    po=-.45 if s=='L' or (g[0]>0 and g[1]>0) else -.20
    chosen=next((z for z in o if z[3]==0. and z[4]==po),min(o,key=lambda z:z[0]))
   else:chosen=min(o,key=lambda z:z[0])
   _,a,gr,pro,pole=chosen;ps.update(a[0]);ps.update(gr);opts[s]=dict(pro=pro,pole=pole,elbow=a[2],wrist=a[3])
  upperface=np.all(np.sum(np.isin(names,[n for n in m.names if not n.startswith(('thigh','shin','foot'))])*m.weights,axis=1)[m.triangles]>.9999,axis=1);v=deform_skin(m,ps)[m.triangles];upper=v[upperface];cnt={k:len(ch.intersection_pairs(upper))for k,ch in hard.items()};cnt.update(wheel=len(wh.intersection_pairs(upper)),selector=len(kh.intersection_pairs(upper)),mount=len(fixed.intersection_pairs(upper)))
  print(label,opts,cnt,flush=True);upcases.append(dict(label=label,ps=ps,wh=wh,kh=kh,arms=TriangleHash(v[armmask],3.),counts=cnt,opts=opts))
 upperout=[dict(label=q['label'],counts=q['counts'],arms=q['opts'],upper={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y) in q['ps'].items()})for q in upcases]
 (p/'civic-approx-coupled-upper-proof.json').write_text(json.dumps(upperout,indent=2))
 # Lower exact source poles, all pressure states already proven single leg.
 ep={(q['pedal'],round(q['u'],6)):q for q in pr['records']};B=rot_y(-55.);boots={s:boot_geom(m,s)for s in ('R','L')}
 def anchor(s,x,y):
  rel,tv,ix=boots[s];rv=rel@B.T;zz=[]
  for q in rv[rel[:,0]<=10.]:
   xx=x+q[0];yy=y+q[1]
   if 75<=xx<=104 and abs(yy)<=60:z=21.+3.62*np.clip((xx-75.)/9.5,0.,1.);zz.append(z-q[2]+.06)
   elif xx<75:
    hits=floor.vertical_hits(xx,yy);hits=hits[(hits>=14.)&(hits<=25.)]
    if len(hits):zz.append(float(max(hits)-q[2]+.06))
  return np.array([x,y,max(zz)]) if zz else None
 def leg(s,A,pitch):
  a,b,c=[x+'_'+s for x in ('thigh','shin','foot')];h=H+r[a];sol=chain(h,A,old[b][1]-old[a][1],43.5,43.)
  if not sol:return None
  K,ka=sol;return {a:(align(r[b]-r[a],K-h),h),b:(align(r[c]-r[b],A-K),K),c:(rot_y(-pitch),A)},ka
 def smooth(t):t=np.clip(t,0.,1.);return float(t*t*(3.-2.*t))
 def operator(k,u):
  c,pv,ang,half,tilt=pr['layout'][str(k)];pv=np.asarray(pv);R=rot_y(ang*u);return (meshes['Pedal'+str(k)]-pv)@R.T+pv
 def check(label,A,C,pR,pL,pressure,full_upper=False):
  aa=leg('R',A,pR);bb=leg('L',C,pL)
  if aa is None or bb is None:return dict(label=label,failed='unreachable'),None
  ps=dict(upcases[0]['ps']);ps.update(aa[0]);ps.update(bb[0]);v=deform_skin(m,ps)[m.triangles];vv=v[mixed];rr=v[pure['R']];ll=v[pure['L']]
  op=[TriangleHash(operator(k,u),2.)for k,u in enumerate(pressure)]
  cnt=dict(hard={k:len(ch.intersection_pairs(vv))for k,ch in hard.items()},wheel=[len(q['wh'].intersection_pairs(vv))for q in upcases[:3]],interleg=count(rr,ll),fixed=len(fixed.intersection_pairs(vv)),pedals=[len(ch.intersection_pairs(vv))for ch in op],arms=[len(x['arms'].intersection_pairs(np.concatenate([rr,ll])))for x in upcases])
  transforms={n:{'rotation_from_reference':x.tolist(),'position_cm':y.tolist()}for n,(x,y)in {**aa[0],**bb[0]}.items()}
  rec=dict(label=label,A=A.tolist(),C=C.tolist(),pitch=[pR,pL],pressure=pressure,knees=[aa[1],bb[1]],counts=cnt,lower=transforms)
  print(label,{k:v for k,v in cnt.items() if k!='arms'},'arms',cnt['arms'],flush=True);return rec,vv.astype(np.float32)
 def bad(q):
  if 'failed'in q:return True
  c=q['counts'];return any(c['hard'].values()) or any(c['wheel']) or c['interleg'] or c['fixed'] or any(c['pedals']) or any(c['arms']) or not all(20<=x<=160 for x in q['knees'])
 ar=np.asarray(ep[(0,0.)]['ankle']);ga=np.asarray(ep[(2,0.)]['ankle']);br=np.asarray(ep[(1,0.)]['ankle']);park=anchor('R',ar[0]-3.,ar[1]-2.);safe=min(ga[0],br[0])-3.
 rows=[];skins=[]
 def append(*a):
  q,v=check(*a);rows.append(q)
  if v is not None:skins.append(v)
  return not bad(q)
 # Physical ready-rest: heel planted, foot not touching clutch. OEM separate
 # deadrest geometry can be added once path known, no claim of mounted rest now.
 for i in range(9):
  t=i/8;d=smooth(t);A=park+(ar-park)*d;A=anchor('R',A[0],A[1]);A=ar if i==8 else A
  if not append(f'clutch-ready-{i}',A,ga,55.,55.,[0.,0.,0.]):break
 for i in range(13):
  t=i/12;d=smooth((t-.25)/.5);x=ga[0]+(safe-ga[0])*smooth(t/.25) if t<.25 else safe+(br[0]-safe)*smooth((t-.75)/.25) if t>.75 else safe;C=anchor('L',x,ga[1]+(br[1]-ga[1])*d)
  if i==0:C=ga
  if i==12:C=br
  if not append(f'transfer-{i}',ar,C,55.,55.,[0.,0.,0.]):break
 path=dict(H=H.tolist(),W=W.tolist(),park=park.tolist(),safe=safe,rows=rows,bad=[x for x in rows if bad(x)],upper=upperout,limits='Exact mixed lower and pure upper/leg contact, no native. Ready-rest not mounted dead pedal. Upper actual gate approximations source proof. Full coupled pressure proof next.')
 (p/'civic-approx-coupled-transfer-proof.json').write_text(json.dumps(path,indent=2))
 if not path['bad'] and len(rows)==22 and all(not any(q['counts'].values())for q in upcases):np.save(p/'civic-approx-coupled-transfer-skins.npy',np.asarray(skins))
if __name__=='__main__':main()

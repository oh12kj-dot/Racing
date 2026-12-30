"""Bounded exact-source held Z and partial Cayman shift lean diagnosis."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_exact_glove_fit import skin_subset
from scipy.spatial.transform import Rotation,Slerp
from scipy.optimize import minimize_scalar

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;names=np.array(m.names);records=[]
 for car,f,recline,H,centre,stem in [(7,1,20,[-24,-37,50.512],[4,0,56],'z'),(8,1,20,[-24,-37,50.512],[4,0,56],'z'),(13,4,30,[-24,-37,49.2853],[2,0,56],'cayman'),(14,4,30,[-24,-37,49.2853],[2,0,56],'cayman')]:
  log=(p/f'runtime-road-zr1-final-legal-arm-actual/cockpit.txt.first-bad-{car}').read_text();g=np.array([float(re.search('load_'+q+'=('+NUM+')',log)[1])for q in ('x','y','z')]);gate=np.array([float(x) for x in re.search('gate=('+NUM+'),('+NUM+')',log).groups()]);reach=float(re.search(' reach=('+NUM+')',log)[1]);oldel=list(map(float,re.search('elbow=('+NUM+'),('+NUM+')',log).groups()));oldwr=list(map(float,re.search('wrist=('+NUM+'),('+NUM+')',log).groups()));oldpro=list(map(float,re.search('selected_pro=('+NUM+'),('+NUM+')',log).groups()));oldpo=list(map(float,re.search('selected_pole=('+NUM+'),('+NUM+')',log).groups()))
  H=np.array(H);S=rot_y(-recline);stem0=np.array([1.1,0.,-10.]);base=-stem0;piv=np.array(centre)+stem0;a=np.r_[gate-stem0[:2],0.];a[2]=np.sqrt(base.dot(base)-a.dot(a));C=piv+a;K=align(base,a);kp=json.loads((rf/f'exact-glove-v17-{stem}-knob-reuse.json').read_text())['knob_local_joints'];wp=json.loads((rf/(f'exact-glove-v17-{stem}-'+('index-refined.json' if f==1 else 'batch.json'))).read_text())['hands'];wheelC=np.array([6.,-37.,74.]);pp=float(np.clip(g[0]*(.024 if g[0]>=0 else .12),-1.8,.36));rr=float(np.clip(-g[1]*.12,-1.8,1.8))
  def transforms(lean):B=rot_y(-pp+lean*reach)@axis_rot([1.,0.,0.],-rr)@S;h=H+S@r['spine_lower']-B@r['spine_lower'];return B,h
  def wrist(s,roll):
   si=1 if s=='L' else -1;Re=reach if s=='L' else 0.;hand='hand_'+s;U=unit(r['finger_2_1_'+s]-r[hand]);V=unit(r['finger_3_1_'+s]-r['finger_0_1_'+s]);RefPad=r[hand]+5.265*U-np.cross(U,V)*(-1 if si>0 else 1)*1.815
   Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);w=wp[s]['wheel_local_joints'][hand];DQ=Q@np.asarray(w['rotation_from_reference']);W=wheelC+Q@np.asarray(w['position_cm']);pw=W+DQ@(RefPad-r[hand])
   if not Re:return W,DQ,pw,U,V
   k=kp[hand];DK=K@np.asarray(k['rotation_from_reference']);WK=C+K@np.asarray(k['position_cm']);pk=WK+DK@(RefPad-r[hand]);delta=Slerp([0,1],Rotation.from_matrix([DQ,DK]))([Re]).as_matrix()[0]
   support=(1-Re)*pw+Re*pk+np.array([-6.5,si*4.,4.1])*(4*Re*(1-Re));W0=support+delta@(r[hand]-RefPad);return W0,delta,support,U,V
  def solve(lean,s,roll,pro,pole,skin=False):
   B,h=transforms(lean);si=1 if s=='L' else -1;cl=h+B@r['clavicle_'+s];sh=h+B@r['upperarm_'+s];SQ=axis_rot(B@[0,0,1.],-si*pro);S0=cl+SQ@(sh-cl)
   if pro>5 and (s!='L' or reach<.8 or np.linalg.norm(S0-sh)>2.):return None
   W,D,support,U,V=wrist(s,roll);u=D@U;across=D@V;root,e,el,err=bounded_chain(S0,W,np.array([-.42,si*pole,-1.]),33.9,27.2)
   along=unit(W-e);raw=np.degrees(np.arctan2(np.dot(along,np.cross(u,across)),np.dot(along,u)));pal=float(np.clip(-.8*raw,-20,20))*float(np.clip((reach if s=='L' else 0.)/.15,0,1))
   if s=='L':pal*=float(np.clip((1.-reach)/.15,0,1))
   # Source thumb reach guard, same fixed dimensions.
   hand='hand_'+s;RP=r[hand]+5.265*U-np.cross(U,V)*(-1 if si>0 else 1)*1.815;T0,T1,T2=[k+'_'+s for k in ('thumb_0','thumb_1','thumb_2')]
   if T0 in r:
    tr=np.linalg.norm(r[T0]-r[T1])+np.linalg.norm(r[T1]-r[T2])-.03
    for _ in range(5):
     a0=support+axis_rot(across,pal)@D@(r[T0]-RP);a2=support+D@(r[T2]-RP)
     if np.linalg.norm(a0-a2)<=tr:break
     pal*=.5
   P=axis_rot(across,pal);W=support+P@(W-support);D=P@D;root,e,el,err=bounded_chain(S0,W,np.array([-.42,si*pole,-1.]),33.9,27.2);wa=angle(W-e,D@U);score=wa+100*err+max(0.,el-145)*3+max(0.,20-el)*3+abs(pole+.25)*4+pro*.6
   q=dict(pro=pro,pole=pole,elbow=el,wrist=wa,root_err=err,actual_span=float(np.linalg.norm(W-S0)),palm_roll=pal,legal=bool(err<=2 and 15<=el<=150 and wa<=60),score=score)
   if not skin:return q
   # Partial Cayman hand and finger art not reconstructed: only upper/forearm
   # plus torso for collision diagnosis. Full Z held grip exact.
   h0=cl+SQ@(sh-cl);ru=align(r['forearm_'+s]-r['upperarm_'+s],e-root);rl=align(r['hand_'+s]-r['forearm_'+s],W-e);along=unit(W-e);pp0=lambda x:unit(x-along*np.dot(x,along));tw=np.clip(signed_axis(along,pp0(rl@V),pp0(D@V)),-70,70);rl=axis_rot(along,tw)@rl;ha=unit(e-root);rn=ru@unit(np.cross(r['forearm_'+s]-r['upperarm_'+s],r['hand_'+s]-r['forearm_'+s]));en=unit(np.cross(e-root,W-e));ar=np.clip(signed_axis(ha,rn,en)-.45*tw,-45,45);ru=axis_rot(ha,ar)@ru
   ps={f'clavicle_{s}':(SQ@B,cl),f'upperarm_{s}':(ru,root),f'forearm_{s}':(rl,e),'pelvis':(np.eye(3),H+r['pelvis'])};ps.update({k:(B,h+B@r[k])for k in ('spine_lower','spine_upper','chest')})
   if s=='L' and reach==1.:ps.update({n:(K@np.asarray(v['rotation_from_reference']),C+K@np.asarray(v['position_cm']))for n,v in kp.items()})
   valid=np.sum(np.isin(names[m.joints],list(ps))*m.weights,axis=1)>.99999;tr=m.triangles[np.all(valid[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);return q,skin_subset(m,ids,ps)[ix.reshape(-1,3)]
  # Failed logs omit wheel quaternion. Infer roll from the other (fixed on-wheel)
  # arm's recorded selected pole/protraction and exact elbow/wrist; require close match.
  def err(roll):
   q=solve(3.,'R',roll,oldpro[0],oldpo[0]);return (q['elbow']-oldel[0])**2+(q['wrist']-oldwr[0])**2
  grid=np.arange(-80.,81.,1.);best=min(grid,key=err);fit=minimize_scalar(err,bounds=(best-1,best+1),method='bounded');roll=float(fit.x)
  baseline=solve(3.,'L',roll,oldpro[1],oldpo[1]);right=solve(3.,'R',roll,oldpro[0],oldpo[0]);residual=dict(right_elbow=right['elbow']-oldel[0],right_wrist=right['wrist']-oldwr[0],left_elbow=baseline['elbow']-oldel[1],left_wrist=baseline['wrist']-oldwr[1])
  print('baseline',car,'inferred roll',roll,'residual',residual,flush=True)
  parts_file=p/('runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin' if f==4 else 'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.01.bin');_,parts=load_export(parts_file);hard={n:TriangleHash(parts[k],4.) for n,k in [('shell',1),('trim',2),('glass',3)]};knob=(parts[8]-np.array(centre))@K.T+C;hard['selector']=TriangleHash(knob,2.5)
  # Current Z seat source is translated, reclined from actual RFIT. Current
  # Cayman independently molded seat source if installed, read exact geometry.
  if f==1:
   hard['seat_cushion']=TriangleHash(parts[4]+[12.,0,0],3.);hard['seat_back']=TriangleHash(transform(parts[5],rot_y(-20.),np.array([-49.4565,-37.,38.1621]),np.array([12.,0.,0.])),3.)
  else:
   src=Path('ue/Source/RaceSpectator/RoadCaymanMoldedSeat.inl')
   if src.exists():
    st=src.read_text()
    for n,dd in [('Base',[0,0,-1]),('Cushion',[0,0,-1]),('Back',[-1,0,0]),('Head',[-1,0,0])]:
     pre='CaymanMolded'+n;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',st).groups());t0=float(re.search(pre+r'Thickness=('+NUM+r')',st)[1]);di=np.array(list(map(float,re.search(pre+r'Direction=FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',st).groups())));v=np.array(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',st,re.S)[1]),dtype=float).reshape(nr,nc,3);V,I=closed_grid(v,di,t0);hard['seat_'+n]=TriangleHash(V[I],3.)
  rows=[]
  for lean in (3.,4.,5.,6.,7.):
   opt=[z for pro in (0.,5.,8.) for po in (-.45,-.20,.12) if (z:=solve(lean,'L',roll,pro,po)) is not None];legal=[z for z in opt if z['legal']];best=min(legal or opt,key=lambda q:q['score']);out=dict(lean_deg=lean,legal_count=len(legal),**best)
   if legal and lean>3.:
    q,t=solve(lean,'L',roll,best['pro'],best['pole'],skin=True);out['partial_skin_triangles']=len(t);out['counts']={k:len(gh.intersection_pairs(t)) for k,gh in hard.items()}
   rows.append(out)
  rec=dict(car=car,family=f,frame=int(re.search(r'frame=(\d+)',log)[1]),reach=reach,inferred_roll=roll,baseline_residual=residual,rows=rows,limits='No actual wheel quaternion in first-bad log: roll inferred from opposite fixed arm metrics, Cayman partial blend approximate because reach rounded. No gaze, other arm collision or lower fit claim; Z full grasp exact, Cayman partial fingers omitted.')
  records.append(rec);print('lean',car,[(q['lean_deg'],q['elbow'],q['wrist'],q['legal_count'],q.get('counts'))for q in rows],flush=True)
 (p/'road-z-cayman-held-reach-lean-proof.json').write_text(json.dumps(records,indent=2))
if __name__=='__main__':main()


"""Single new V22 human operator feasibility in actual Cayman geometry.
Canonical A rest, true measured internal centers; no old seat/arm proof reused.
One physically grounded curved spine, exact source controls and geometry.
"""
from gt3_v21_cayman_station_neutral import *
from scipy.optimize import brentq
from road_supra_mounted_pedals import plate,ray_first_x
from road_exact_glove_fit import point_surface_dist
Z22=np.load(p/'v22-single-adult-whole-neutral-bootfit.npz');M22=SkinModel(Z22['vertices'],Z22['triangles'],Z22['joints'],Z22['weights'],tuple(Z22['names']),Z22['rest_positions'],tuple(Z22['parent_names']),Z22['materials'])
R=M22.rest;I22=M22.triangles;V=M22.vertices;tag22=Z22['garment_tags'];G=Z22['garment_triangles'];M=M22.materials
cal=json.loads((p/'v22-single-adult-whole-neutral-proof.json').read_text());armL=cal['internal_arm_length_cm'];legL=cal['internal_leg_length_cm'];GLO=cal['V17_exact_glove_rebind']
# Source anatomical trunk segments articulated in a realistic road seat:
# pelvis/lumbar 20/25deg, thorax settling upright 22/18, neck 10deg,
# head level. These are driving pose design estimates constrained by actual
# MRI seated20/25 evidence, not individual measured angles.
angles=[20.,25.,22.,18.,10.]
def trunk(H):
 O={};keys=['pelvis','spine_lower','spine_upper','chest','neck','head'];pos=H.copy()
 for k,a,n in zip(keys,angles,keys[1:]):
  Q=rot_y(-a);O[k]=(Q,pos);pos=pos+Q@(R[n]-R[k])
 O['head']=(np.eye(3),pos)
 for side in 'RL':
  c='clavicle_'+side;u='upperarm_'+side;B,cp=O['chest'];O[c]=(B,cp+B@(R[c]-R['chest']));O[u]=(B,cp+B@(R[u]-R['chest']))
 return O
def head_mesh(P):
 ids=np.flatnonzero(np.isin(M,[2,6,7]));return deform_skin(M22,P)[I22[ids]]
def roof_h(H,geo):
 P=trunk(H);t=head_mesh(P);head=t.reshape(-1,3)
 # Source actual outer/glass surfaces only; inner trim checked independently.
 hh=TriangleHash(np.concatenate([geo['shell'],geo['glass']]),5.);rays=[]
 for q in head[::3]:
  a=hh.vertical_hits(q[0],q[1]);a=a[a>70.]
  if len(a):rays.append((float(min(a[-2:])-q[2]),q.tolist(),a.tolist()))
 if not rays:raise ValueError('Missing actual roof ray evidence')
 worst=min(rays,key=lambda x:x[0]);H1=H+np.array([0.,0.,worst[0]-.3])
 return H1,dict(valid=len(rays),samples=len(head[::3]),worst=worst,H_initial=H.tolist(),H_derived=H1.tolist(),head_hard={k:len(TriangleHash(geo[k],5.).intersection_pairs(head_mesh(trunk(H1))))for k in ('shell','glass','trim')})
def old_to_new_grip(profile,Q,W):
 O={}
 for s in 'RL':
  a=GLO[s];Rg=np.array(a['V17_old_to_A_rotation']);d=np.array(a['old_wrist_to_true_cm'])
  for n,(B,pt)in unpack(profile[s]).items():
   b=Q@B;x=W+Q@pt
   if n=='hand_'+s:x=x+b@d
   O[n]=(b@Rg.T,x)
 return O
def reach_interval(Q,W,local,P,root,profile):
 shaft=unit(root-W);grip=old_to_new_grip(profile,Q,W);top=section(local,np.pi/2.)[0]
 dist=lambda e:np.sqrt(armL[0]**2+armL[1]**2-2*armL[0]*armL[1]*np.cos(np.radians(e)))
 out=[]
 for s in 'RL':
  G0=P['upperarm_'+s][1];hand=grip['hand_'+s][1];D=hand-G0;v=W+Q@top-G0;rng=joint_shift_interval(D,shaft,dist(95.),dist(120.));up=shift_to_distance(v,shaft,dist(150.));out.append(dict(side=s,neutral_reach=float(np.linalg.norm(D)),upper_rim_distance=float(np.linalg.norm(v)),axis_interval=rng,upper_rim_max_axis=up,GH=G0.tolist()))
 if any(x['axis_interval']is None or x['upper_rim_max_axis']is None for x in out):return None,out
 lo=max(x['axis_interval'][0]for x in out);hi=min(min(x['axis_interval'][1],x['upper_rim_max_axis'])for x in out)
 return (lo,hi),out
def natural_arm(P,s,Wpose):
 # Solve true lengths on exact elbow circle. Choose modest downward/
 # outward upper arm; exclude shoulder-elevated anatomical errors.
 G0=P['upperarm_'+s][1];n,u,l=[k+'_'+s for k in ('hand','upperarm','forearm')];wr,w=Wpose[n];d=np.linalg.norm(w-G0);aa,bb=armL
 if not abs(aa-bb)<d<aa+bb:return None
 d0=unit(w-G0);z=(aa*aa-bb*bb+d*d)/(2*d);cr=G0+d0*z;rr=np.sqrt(aa*aa-z*z)
 D=unit(np.array([0.,0.,-1.])-d0*np.dot([0,0,-1],d0));F0=unit(np.cross(d0,D));sg=-1 if s=='R'else 1;lat=np.array([0.,sg,0.]);palm=wr@unit(R['finger_2_1_'+s]-R[n]);across=wr@unit(R['finger_3_1_'+s]-R['finger_0_1_'+s])
 raw=[]
 # Analytic circle roots for anatomically mildly abducted neutral upper arm.
 def roots(vec,bound):
  vv=np.array([rr*(D@vec),rr*(F0@vec)]);delta=bound-(cr@vec);ln=np.linalg.norm(vv)
  if ln<1.e-8 or abs(delta)>ln:return []
  f=np.arctan2(vv[1],vv[0]);a=np.arccos(np.clip(delta/ln,-1,1));return [f-a,f+a]
 seeds=[0.]+roots(lat,G0@lat)+roots(lat,G0@lat+aa*np.sin(np.radians(7.)))+roots(lat,G0@lat+aa*np.sin(np.radians(18.)))+roots(palm,w@palm-bb*np.cos(np.radians(60.)))
 for th in seeds:
  E=cr+rr*(np.cos(th)*D+np.sin(th)*F0);el=angle(G0-E,w-E);wa=angle(w-E,palm);ab=float((E-G0)@lat)
  if E[2]>G0[2]-.2 or ab<-.05 or ab>aa*np.sin(np.radians(25.))+.05 or not(15<=el<=150 and wa<=60.0001):continue
  ru=align(R[l]-R[u],E-G0);rl=align(R[n]-R[l],w-E);long=unit(w-E);rv=unit(R['finger_3_1_'+s]-R['finger_0_1_'+s]);pp=lambda x:unit(x-long*np.dot(x,long));tw=np.clip(signed_axis(long,pp(rl@rv),pp(across)),-70,70);rl=axis_rot(long,tw)@rl;hn=unit(E-G0);rrn=ru@unit(np.cross(R[l]-R[u],R[n]-R[l]));en=unit(np.cross(E-G0,w-E));roll=np.clip(signed_axis(hn,rrn,en)-.45*tw,-45,45);ru=axis_rot(hn,roll)@ru
  score=abs(ab-aa*np.sin(np.radians(7.)))+.006*wa+.01*E[2]
  raw.append((score,{u:(ru,G0),l:(rl,E)},dict(elbow=el,wrist=wa,outward=ab,shoulder=G0.tolist(),elbow_pos=E.tolist(),wrist_pos=w.tolist(),lengths=[float(np.linalg.norm(E-G0)),float(np.linalg.norm(w-E))])))
 return min(raw,key=lambda x:x[0])if raw else None
def foot_block(s):
 mask=np.flatnonzero(np.isin(M,[4,5])&np.all((M22.joints[I22]>=0),axis=(1,2)));jj=I22[mask];ids=np.unique(jj);nm=np.asarray(M22.names)[M22.joints[ids]];good=np.all((M22.weights[ids]<1e-9)|(nm=='foot_'+s),axis=1);si=ids[good];t=jj[np.all(np.isin(jj,si),axis=1)];u,i=np.unique(t,return_inverse=True);return V[u]-R['foot_'+s],i.reshape(-1,3)
def boots(geo):
 proof=json.loads((p/'road-cayman-mounted-pedal-brake-forward-proof.json').read_text());layout=proof['layout'];meshes=np.load(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz');hard=TriangleHash(np.concatenate([geo['shell'],geo['glass'],geo['trim']]),5.);floor=TriangleHash(geo['trim'],3.)
 def op(k,t):
  o=layout[str(k)];pv=np.array(o['pivot']);return (meshes['Pedal'+str(k)]-pv)@rot_y(o['travel']*t).T+pv
 def contact(s,k,t):
  o=layout[str(k)];c=np.array(o['center']);pv=np.array(o['pivot']);_,face,N=plate(c,(3.0 if k==2 else 3.24,5.8 if k==2 else 3.5,.65 if k==2 else .82),29 if k==2 else 0.);face=(face-pv)@rot_y(o['travel']*t).T+pv
  # Exact old operator pitch relative original toe-up boot, corrected canonical flat boot.
  pitch=float(proof['pedals'][str(k)][0]['pitch'])+float(np.degrees(np.arctan2(1.2,22.4)))
  Q=rot_y(-pitch);v,ix=foot_block(s);vv=v@Q.T;z=18.05-float(vv[:,2].min());y=c[1];basis=vv+[0.,y,z];front=vv[:,0]>vv[:,0].max()-5.;hits=ray_first_x(basis[front],face);ok=np.isfinite(hits)
  if not ok.any():return None
  A=np.array([float(np.min(hits[ok]-basis[front,0][ok]))-.055,y,z]);w=vv+A;boot=w[ix];gap=float(point_surface_dist(w,face).min());heel=w[(v[:,0]<8)&(v[:,2]<v[:,2].min()+1.2)];h=[]
  for pt in heel:
   a=floor.vertical_hits(pt[0],pt[1]);a=a[(a>=13.)&(a<=22.)]
   if len(a):h.append(float(pt[2]-max(a)))
  other=np.concatenate([op(j,0.)for j in (0,1,2)if j!=k]+[meshes['Mount'+str(j)]for j in (0,1,2)]);out=dict(k=k,pressure=t,pitch=pitch,ankle=A.tolist(),gap=gap,hard=len(hard.intersection_pairs(boot)),active=len(TriangleHash(op(k,t),2.).intersection_pairs(boot)),adjacent=len(TriangleHash(other,2.).intersection_pairs(boot)),heel_gap=min(h,default=999.),heel_samples=len(h),heel_near=sum(0.<=q<=.3 for q in h))
  return A,Q,out
 def park():
  v,ix=foot_block('R');Q=rot_y(-(2.5+float(np.degrees(np.arctan2(1.2,22.4)))));vv=v@Q.T;A=np.array([54.,-54.5,18.05-float(vv[:,2].min())]);w=vv+A;boot=w[ix];return A,Q,dict(ankle=A.tolist(),hard=len(hard.intersection_pairs(boot)),pedals=sum(len(TriangleHash(op(j,0.),2.).intersection_pairs(boot))for j in (0,1,2)),height_low=float(w[:,2].min()))
 return contact,park,op,meshes
def legs(P,H,s,A,Q,oldP):
 h=H+R['thigh_'+s];oldH=oldP['thigh_'+s][1];oldK=oldP['shin_'+s][1];oldAn=oldP['foot_'+s][1];dr=unit(A-h);oldD=unit(oldAn-oldH);pole=align(oldD,dr)@unit(oldK-oldH-oldD*((oldK-oldH)@oldD))
 K,ang=chain(h,A,pole,*legL)
 out={}
 for k,q,a,b in [('thigh',h,R['shin_'+s]-R['thigh_'+s],K-h),('shin',K,R['foot_'+s]-R['shin_'+s],A-K)]:
  out[k+'_'+s]=(align(a,b),q)
 out['foot_'+s]=(Q,A)
 return out,dict(knee=ang,hip=h.tolist(),knee_pos=K.tolist(),ankle=A.tolist(),lengths=[float(np.linalg.norm(K-h)),float(np.linalg.norm(A-K))])
def assess(P,g):
 v=deform_skin(M22,P);tri=v[I22];body=tri[:len(G)];rr={}
 for s in 'RL':
  i=np.flatnonzero(tag22==s);j=np.flatnonzero(np.isin(tag22,['T','Rhip','Lhip','Rleg','Lleg']));pair=TriangleHash(body[j],4.).intersection_pairs(body[i]);ds=[]
  for x,y in pair:
   if np.intersect1d(G[i[x]],G[j[y]]).size:continue
   a,_=measure(body[i[x]],body[j[y]],1.);b,_=measure(body[j[y]],body[i[x]],1.);ds.append(max(a,b))
  rr[s]=dict(pairs=len(ds),max_span=max(ds,default=0),over03=sum(z>.3 for z in ds))
 hard={k:len(TriangleHash(t,5.).intersection_pairs(tri))for k,t in g.items()}
 return dict(arm_torso=rr,hard=hard,opposite_arm=len(TriangleHash(body[tag22=='R'],3.).intersection_pairs(body[tag22=='L'])),leg_leg=len(TriangleHash(body[np.isin(tag22,['Rleg','Rhip'])],3.).intersection_pairs(body[np.isin(tag22,['Lleg','Lhip'])]))),tri
def main():
 P,geo,meta,Q0,W0,local,log=read_road_neutral('cayman');H0=P['pelvis'][1].copy();H,roof=roof_h(H0,geo);N=trunk(H);print('ROOF',roof,flush=True)
 root=np.array([33.,-37.,72.]);profile=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-cayman-batch.json').read_text())['hands'];shaft=unit(root-W0);ans,info=reach_interval(Q0,W0,local,N,root,profile);print('STATION',ans,info,flush=True)
 dtilt=0.;Q=Q0
 if ans is None or ans[0]>ans[1]:
  # One direct analytic bracket for measured independent wheel rake, not a sweep.
  def f(x):
   q,_=reach_interval(rot_y(x)@Q0,W0,local,N,root,profile);return -999. if q is None else q[1]-q[0]
  roots=[brentq(f,min(0.,x),max(0.,x))for x in (-5.,5.)if f(x)>=0]
  if not roots:return dict(status='REJECT upper-rim+neutral reach incompatibility',roof=roof,station=info)
  dtilt=min(roots,key=abs)+np.sign(min(roots,key=abs))*.1;Q=rot_y(dtilt)@Q0;ans,info=reach_interval(Q,W0,local,N,root,profile)
 dx=float(np.clip(0.,ans[0],ans[1]));W=W0+dx*shaft;Gpose=old_to_new_grip(profile,Q,W);arms={}
 for s in 'RL':
  a=natural_arm(N,s,Gpose)
  if a is None:return dict(status='REJECT anatomically natural neutral elbow',side=s,roof=roof,station=info,adjusted_W=W.tolist(),shaft_delta=dx,rake=dtilt)
  N.update(a[1]);arms[s]=a[2]
 N.update(Gpose);print('ARM',arms,flush=True)
 contact,park,op,meshes=boots(geo);L=contact('L',2,0.);R0=park();print('FEET',[L[2]if L else None,R0[2]],flush=True)
 if L is None:return dict(status='REJECT exact boot-pad contact',roof=roof,station=info,arms=arms)
 for s,f in [('L',L),('R',R0)]:
  po,aa=legs(N,H,s,*f[:2],P);N.update(po);print('LEG',s,aa,flush=True)
 # Exact source steering column attachment and physically supported base.
 oldshaft=source_rod(root,W0,4.59,16,1.);err,idx=match(oldshaft,geo['trim']);assert max(err)<1.e-3
 keep=np.ones(len(geo['trim']),bool);keep[idx]=False;newtrim=geo['trim'][keep];sh=source_rod(root,W,4.59,16,1.);wheel=local@Q.T+W
 g={k:v for k,v in geo.items()if k not in ('Cushion','Back','Head','Base','BaseRails','trim','wheel')};g.update(trim=newtrim,shaft=sh,wheel=wheel)
 g=controls('cayman',g,dict(gas=0.,brake=0.))
 r,skin=assess(N,g);print('FULL',r,flush=True)
 base=None
 try:base=low_base(skin[:len(G)][np.isin(tag22,['Rhip','Lhip','Rleg','Lleg'])],geo)[2]
 except ValueError as e:base={'reject':str(e)}
 mount=dict(shaft_hard=len(TriangleHash(np.concatenate([geo['shell'],geo['glass']]),5.).intersection_pairs(sh)),shaft_dash_attach=len(TriangleHash(newtrim,3.).intersection_pairs(sh)),wheel_shaft_attach=len(TriangleHash(wheel,3.).intersection_pairs(sh)))
 print('BASE',base,'MOUNT',mount,flush=True)
 result=dict(status='DIAGNOSTIC; no seat or actual dynamic acceptance',roof=roof,station=info,new_W=W.tolist(),shaft_delta=dx,rake=dtilt,arms=arms,feet=[L[2],R0[2]],base=base,mount=mount,exact=r,H=H.tolist(),pose=enc(N));np.savez_compressed(p/'v22-cayman-neutral-static-witness.npz',skin=skin)
 return result
if __name__=='__main__':
 try:r0=main()
 except Exception as e:
  import traceback;traceback.print_exc();r0=dict(status='REJECT input/geometry',error=repr(e))
 (p/'v22-cayman-true-neutral-proof.json').write_text(json.dumps(r0,indent=2));print(r0['status'],flush=True)


"""Actual deep turn source root, fixed pelvis/controls, single ±5 degree lumbar yaw."""
from road_roof_seat_pose import *
from road_sleeve_clearance import arm_pose
from road_knee_clearance import parse_pose
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;rows=[]
 for car,H,prof,C,recline in [(20,[-9,-37,40.35],'exact-glove-v17-296gtb-clock-grip.json',[22,-37,72.5],25),(22,[-48,-37,45.2999789],'exact-glove-v17-camaro-palm-constrained.json',[2,-37,83],0)]:
  txt=(p/f'runtime-road-deep-and-wrist-diagnostic/cockpit.txt.deep-{car}').read_text();load=np.array([float(re.search('load_'+k+'=([-\\d.]+)',txt)[1]) for k in 'xyz']);roll=float(re.search('wheel_roll_deg=([-\\d.]+)',txt)[1]);wp=json.loads((rf/prof).read_text())['hands'];H=np.array(H);C=np.array(C);seat=rot_y(-recline);pp=float(np.clip(load[0]*(.024 if load[0]>=0 else .12),-1.8,.36));rr=float(np.clip(-load[1]*.12,-1.8,1.8));records=[];poses=[]
  for yaw in (0.,-5.):
   for rs in (roll,-roll):
    Q=rot_y(14.)@axis_rot([1.,0.,0.],-rs);B=axis_rot([0.,0.,1.],yaw if rs<0 else -yaw)@rot_y(-pp)@axis_rot([1.,0.,0.],-rr)@seat;hp=H+seat@r['spine_lower']-B@r['spine_lower'];out=[];ps={'pelvis':(np.eye(3),H+r['pelvis'])};ps.update({n:(B,hp+B@r[n])for n in ('spine_lower','spine_upper','chest')});ps['neck']=(np.eye(3),hp+B@r['neck']);ps['head']=(np.eye(3),ps['neck'][1]+r['head']-r['neck'])
    for s,sign in [('R',-1),('L',1)]:
     grip={n:(Q@np.array(v['rotation_from_reference']),C+Q@np.array(v['position_cm']))for n,v in wp[s]['wheel_local_joints'].items()};D,W=grip['hand_'+s];cl=hp+B@r['clavicle_'+s];sh=hp+B@r['upperarm_'+s];rad=np.linalg.norm((sh-cl)-(B@[0,0,1])*np.dot(sh-cl,B@[0,0,1]));ex=min(8.,np.degrees(2*np.arcsin(1/rad)))-1e-6;opts=[]
     for pro in (0.,5.,ex):
      if pro==ex and any(not q[0]for q in opts):continue
      ss=cl+axis_rot(B@[0,0,1],-sign*pro)@(sh-cl)
      for po in (-.45,-.2,.12):
       root,e,el,err=bounded_chain(ss,W,np.array([-.42,sign*po,-1]),33.9,27.2);wr=angle(W-e,D@unit(r['finger_2_1_'+s]-r['hand_'+s]));legal=err<=2 and 15<=el<=150 and wr<=60;score=wr+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(po+.25)*4+pro*.6;opts.append((not legal,score,el,wr,err,pro,po))
     a=min(opts);out.append(dict(valid=not a[0],elbow=a[2],wrist=a[3],err=a[4],pro=a[5],pole=a[6]));
     if not a[0]:
      arm=arm_pose(r,s,hp,B,W,D,a[5],a[6],-.42);assert arm is not None;ps.update(arm[0]);ps.update(grip)
    row=dict(roll=rs,yaw=yaw if rs<0 else -yaw,arms=out);records.append(row);print(car,row,flush=True)
    if all(a['valid']for a in out) and yaw:poses.append((row,ps,Q))
  if car==22 and len(poses)==2:
   # Actual neutral legs from unchanged low-seat Camaro RFIT. The exact failed
   # loaded frame has no rendered skin; this is a static approximation, not
   # a runtime claim. Source upper geometry and recorded load are exact.
   _,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.10.bin');_,old,e=parse_pose((p/'runtime-road-camaro-gr86-partition/cockpit.txt.camaro-neutral').read_text(),r);assert e<.01
   src=Path('ue/Source/RaceSpectator/RoadCamaroLowSeat.inl').read_text()
   def sg(key):
    nr,nc=map(int,re.search(r'Camaro'+key+r'Rows=(\d+), Camaro'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'Camaro'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0]if key=='Back'else[0,0,-1],2.2 if key=='Back'else 2.);return v[i]
   hard=TriangleHash(merged(parts,(1,2,3)),5.);back=TriangleHash(sg('Back'),3.);cush=TriangleHash(sg('Cushion'),3.);wheel=(parts[7]-C)@rot_y(14.);names=np.array(m.names)[m.joints];w=lambda a:np.sum(np.isin(names,a)*m.weights,axis=1);u=w([n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))]);l=w([x+'_L'for x in ('thigh','shin','foot')]);rt=w([x+'_R'for x in ('thigh','shin','foot')]);dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
   for row,ps,Q in poses:
    for n in (x+'_'+s for s in ('L','R')for x in ('thigh','shin','foot')):ps[n]=old[n]
    v=deform_skin(m,ps);t=v[m.triangles];wh=TriangleHash(wheel@Q.T+C,3.);ah=TriangleHash(t[np.any(u[m.triangles]>1e-6,axis=1)],3.);counts=dict(hard=len(hard.intersection_pairs(t)),back=len(back.intersection_pairs(t)),cushion=len(cush.intersection_pairs(t)),wheel=len(wh.intersection_pairs(t)),arm_left_leg=len(ah.intersection_pairs(t[np.any(l[m.triangles]>1e-6,axis=1)])),arm_right_leg=len(ah.intersection_pairs(t[np.any(rt[m.triangles]>1e-6,axis=1)])));p0=back.intersection_pairs(t);row['static_counts']=counts;row['back_groups']=dict(zip(*[x.tolist()for x in np.unique(dom[m.triangles[p0[:,0]]],return_counts=True)]))if len(p0)else{};print('static with actual neutral legs',row,flush=True)
  rows.append(dict(car=car,records=records))
 (p/'road-deep-lumbar-yaw-proof.json').write_text(json.dumps(dict(results=rows,limitations='One fixed ±5deg anatomical twist. Actual recorded upper load and source arms; Camaro neutral actual leg anchors, neutral head, no dynamic or native proof.'),indent=2))
if __name__=='__main__':main()
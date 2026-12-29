"""Cayman adjustable seat-track +1.2cm, fixed existing pedal package.
Discriminating full-body and ROM check before any lengthy travel/padding proof.
"""
from road_cayman_mounted_pedals import *
from road_sleeve_clearance import arm_pose
from formula_ax26_adult_candidate import rod as source_rod
from formula_ax26_native_paddle_exact_audit import match
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[4];_,parts=load_export(p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.04.bin');trim,_=make_pocket(parts[2]);oldshaft=source_rod([33,-37,72],[6,-37,74],4.59,16,1.);err,idx=match(oldshaft,trim);assert len(set(idx))==64 and max(err)<1e-4;mask=np.ones(len(trim),bool);mask[idx]=False;move=2.*unit(np.array([-27.,0.,2.]));C=f['wheel']+move;shaft=source_rod([33,-37,72],C,4.59,16,1.);hard0=TriangleHash(np.concatenate([parts[1],parts[3],trim[mask]]),5.);hard=TriangleHash(np.concatenate([hard0.triangles,shaft]),5.);fixedmesh=np.load(p/'road-cayman-mounted-pedal-brake-forward-meshes.npz');fixed=TriangleHash(np.concatenate([fixedmesh[f'Mount{k}']for k in(0,1,2)]),3.);proof=json.loads((p/'road-cayman-mounted-pedal-brake-forward-proof.json').read_text());pd=proof['pedals'];H=np.array([-22.8,-37.,49.2853]);seat=rot_y(-30.);ns=np.array(m.names);names=ns[m.joints];dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];wl=(parts[7]-f['wheel'])@rot_y(14.);knob=parts[8]-f['selector'];rf=p/'runtime-road-v2-fit-export-null';wp=json.loads((rf/'exact-glove-v17-cayman-batch.json').read_text())['hands'];kp=json.loads((rf/'exact-glove-v17-cayman-knob-reuse.json').read_text())['knob_local_joints'];park=np.array([54.,-54.5,24.03567349646038]);rows=[]
 # Sliding seat's already-approved back/cushion/head, including support
 # geometry. Treat stale seat contours as independent support gate below.
 s=(Path('ue/Source/RaceSpectator')/'RoadCaymanMoldedSeat.inl').read_text();mount=(Path('ue/Source/RaceSpectator')/'RoadCaymanMoldedSeatMounts.inl').read_text();st=[]
 for n in('Base','Cushion','Back','Head'):
  pref='CaymanMolded'+n;g=read_grid(s,pref);th=float(re.search(pref+r'Thickness=('+NUM+')',s)[1]);D=[0,0,-1]if n in('Base','Cushion')else[-.866025404,0,-.5];v,i=closed_grid(g,D,th);st.append(v[i]+[1.2,0,0])
 for n in('BaseRails','UpperBridge','HeadPosts'):
  mo=re.search('CaymanMolded'+n+r'Triangles\[\]=\{(.*?)\};',mount,re.S)
  if mo:st.append(np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mo[1])]).reshape(-1,3,3)+[1.2,0,0])
 seatgeo=TriangleHash(np.concatenate(st),3.);print('shifted seat hard',len(hard.intersection_pairs(np.concatenate(st))),flush=True)
 def op(k,t):
  d=proof['layout'][str(k)];pv=np.array(d['pivot']);return(fixedmesh[f'Pedal{k}']-pv)@rot_y(d['travel']*t).T+pv
 def ank(k,t):
  rs=pd[str(k)];i=min(19,int(t*20));u=t*20-i;return np.array(rs[i]['ankle'])*(1-u)+np.array(rs[i+1]['ankle'])*u,rs[0]['pitch']
 def leg(s,A,pitch):
  hip,knee,foot=[x+'_'+s for x in('thigh','shin','foot')];h=H+r[hip];k,ang=chain(h,A,np.array([0.,-.12 if s=='R'else .12,1.]),43.5,43.);return {hip:(align(r[knee]-r[hip],k-h),h),knee:(align(r[foot]-r[knee],A-k),k),foot:(rot_y(-pitch),A)},ang
 # Exact lower and upper joins. Opposite limb pairs exclude their shared
 # pelvis/chest topology but include all mixed weight leg or arm triangles.
 weights=lambda ns0:np.sum(np.isin(names,ns0)*m.weights,axis=1);lw=weights([x+'_L'for x in('thigh','shin','foot')]);rw=weights([x+'_R'for x in('thigh','shin','foot')]);uw=weights([n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))]);lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];rt=m.triangles[np.any(rw[m.triangles]>1e-6,axis=1)];lo=m.triangles[np.all(lw[m.triangles]>.9999,axis=1)];ro=m.triangles[np.all(rw[m.triangles]>.9999,axis=1)];ut=m.triangles[np.any(uw[m.triangles]>1e-6,axis=1)]
 for label,k,t,cl,roll in [('brake-full',1,1.,0.,-30.),('brake-full',1,1.,0.,30.)]:
  Q=rot_y(14.)@axis_rot([1,0,0],roll);B=rot_y(3.-30.)if cl else seat;hp=H+seat@r['spine_lower']-B@r['spine_lower'];upper=lambda n:hp+B@r[n];ps={n:(B,upper(n))for n in('spine_lower','spine_upper','chest')};ps['pelvis']=(np.eye(3),H+r['pelvis']);ps['neck']=(np.eye(3),upper('neck'));ps['head']=(np.eye(3),upper('neck')+r['head']-r['neck']);lp,la=leg('L',*ank(k,t));rp,ra=leg('R',*(ank(0,1.)if cl else(park,2.5)));ps.update(lp);ps.update(rp);arms={};details={};v0=deform_skin(m,ps);legL=TriangleHash(v0[lt],3.);legR=TriangleHash(v0[rt],3.)
  KQ=np.eye(3);KC=f['selector']
  if cl:
   base=np.array([1.1,0,-10.]);u=np.array([.281-1.1,-4.1,0]);u[2]=np.sqrt(max(0,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  for side in('R','L'):
   j,q,c=(kp,KQ,KC)if cl and side=='L'else(wp[side]['wheel_local_joints'],Q,C);grip={n:(q@np.asarray(v['rotation_from_reference']),c+q@np.asarray(v['position_cm']))for n,v in j.items()};wr,w=grip['hand_'+side];armside=[n for n in m.names if n.endswith('_'+side)and n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))];aw=weights(armside);at=m.triangles[np.any(aw[m.triangles]>1e-6,axis=1)];aid,aix=np.unique(at,return_inverse=True);aix=aix.reshape(-1,3);wg=TriangleHash(wl@Q.T+C,3.);kg=TriangleHash(knob@KQ.T+KC,3.);choices=[];rr=[]
   for pro in(0.,5.):
    for pole in(-.45,-.2,.12):
     a=arm_pose(r,side,hp,B,w,wr,pro,pole,-.42)
     if a is None:rr.append(dict(pro=pro,pole=pole,rom='rejected'));continue
     pp=dict(ps);pp.update(a[0]);pp.update(grip);tr=skin_subset(m,aid,pp)[aix];cc=dict(hard=len(hard.intersection_pairs(tr)),wheel=len(wg.intersection_pairs(tr)),knob=len(kg.intersection_pairs(tr)),left_leg=len(legL.intersection_pairs(tr)),right_leg=len(legR.intersection_pairs(tr)));info=dict(pro=pro,pole=pole,elbow=a[2],wrist=a[3],reach=a[4],counts=cc);rr.append(info);choices.append((sum(cc.values()),a[1],a,info))
   details[side]=rr
   if not choices:break
   best=min(choices,key=lambda a:(a[0],a[1]))
   print(side,'candidates',rr,'best',best[3],flush=True)
   if best[0]:break
   a=best[2];ps.update(a[0]);ps.update(grip);arms[side]=best[3]
  if len(arms)!=2:rows.append(dict(label=label,roll=roll,failed='arm collision or reach',arms=arms,knees=[ra,la],candidates=details));print(rows[-1],flush=True);break
  v=deform_skin(m,ps);tri=v[m.triangles];uh=TriangleHash(v[ut],3.);counts=dict(hard=len(hard.intersection_pairs(tri)),fixed=len(fixed.intersection_pairs(tri)),wheel=len(TriangleHash(wl@Q.T+C,3.).intersection_pairs(tri)),knob=len(TriangleHash(knob@KQ.T+KC,3.).intersection_pairs(tri)),pedals=[len(TriangleHash(op(n,cl if n==0 else t if n==k else 0.),2.).intersection_pairs(tri))for n in(0,1,2)],arm_left_leg=len(uh.intersection_pairs(v[lt])),arm_right_leg=len(uh.intersection_pairs(v[rt])),legleg=len(TriangleHash(v[ro],3.).intersection_pairs(v[lo])),seat=len(seatgeo.intersection_pairs(tri)));counts['wheel_hard_nonshaft']=len(hard0.intersection_pairs(wl@Q.T+C));pair=uh.intersection_pairs(v[lt]);crossdetail=dict(arm_groups=np.unique(dom[ut[pair[:,1]]],return_counts=True)[0].tolist(),leg_groups=np.unique(dom[lt[pair[:,0]]],return_counts=True)[0].tolist(),arm_hit_bounds=[v[ut[pair[:,1]]].min((0,1)).tolist(),v[ut[pair[:,1]]].max((0,1)).tolist()],leg_hit_bounds=[v[lt[pair[:,0]]].min((0,1)).tolist(),v[lt[pair[:,0]]].max((0,1)).tolist()]) if len(pair) else {};row=dict(label=label,roll=roll,arms=arms,knees=[ra,la],counts=counts,candidates=details,arm_left_leg_detail=crossdetail,wheel_shaft_attachment=len(TriangleHash(shaft,2.).intersection_pairs(wl@Q.T+C)),original_wheel_hard_nonshaft=len(hard0.intersection_pairs(wl@Q.T+f['wheel'])));rows.append(row);print(row,flush=True)
  if max(ra,la)>160 or any(counts[x]for x in('hard','fixed','wheel','knob','arm_left_leg','arm_right_leg','legleg','wheel_hard_nonshaft'))or any(counts['pedals']):break
 (p/'road-cayman-arm-plane-proof.json').write_text(json.dumps(dict(H=H.tolist(),wheel=C.tolist(),shaft_move=move.tolist(),source_shaft_match_max_cm=float(max(err)),shaft_attachment_to_hard=len(hard0.intersection_pairs(shaft)),original_shaft_attachment_to_hard=len(hard0.intersection_pairs(oldshaft)),results=rows,shifted_seat_hard=len(hard.intersection_pairs(np.concatenate(st))),limits='One +1.2cm track correction within documented adjustable seat; current old seat contour translated including mount only as screening; static source FK with current mounted pedals and fixed wheel, no native proof. Stop at first hard/ROM failure.'),indent=2))
if __name__=='__main__':main()
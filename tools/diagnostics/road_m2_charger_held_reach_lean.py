"""M2/Charger held manual shift: exact actual failed grip and load, bounded torso reach.
No failed-frame wheel quaternion or rendered skin exists; other arm/head intentionally unclaimed.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_exact_glove_fit import skin_subset,pair_detail
from road_molded_seat import load_skin
import hashlib

def geom(p,f):
 if f==3:
  q=p/'runtime-road-m2-cayman-seat-export/cockpit.txt.fit-export.03.bin';_,parts=load_export(q)
  src=Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_text();mount=Path('ue/Source/RaceSpectator/RoadM2MoldedSeatMounts.inl').read_text();seats={}
  for k,d in [('Base',[0,0,-1]),('Cushion',[0,0,-1]),('Back',[-1,0,0]),('Head',[-1,0,0])]:
   s='M2Molded'+k;nr,nc=map(int,re.search(s+r'Rows=(\d+), '+s+r'Cols=(\d+)',src).groups());t=float(re.search(s+r'Thickness=('+NUM+r')',src)[1]);g=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(s+r'Surface\[\]=\{(.*?)\};',src,re.S)[1]),dtype=float).reshape(nr,nc,3);v,ix=closed_grid(g,d,t);seats[k]=v[ix]
  seats['Mounts']=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mount),dtype=float).reshape(-1,3,3)
  # Only new M2 toe pocket is changed in hard trim, x58+ below Z53;
  # our exact upper subset is checked above the pocket. Keep original hard
  # for the intersection counterexample: no affected hard geometry omitted.
 else:
  q=p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.16.bin';_,parts=load_export(q);b=parts[6][len(parts[4]):].astype(float);c=parts[6][:len(parts[4])].astype(float);assert len(b)==1642 and len(c)==274
  lo=np.array([0.,-43.34000778,70.69802856]);hi=np.array([0.,-30.67554665,82.11354828]);dist=np.maximum(np.maximum(lo-b,b-hi),0);i=np.clip(np.maximum(dist[:,:,1],dist[:,:,2])/3.,0,1);w=1.-i*i*(3.-2.*i);b[:,:,0]-=.5877*w;seats=dict(Cushion=c,Back=b)
 hard={name:TriangleHash(parts[k],4.)for k,name in [(1,'shell'),(2,'trim'),(3,'glass')]}
 hard.update({f'seat_{k}':TriangleHash(v,3.)for k,v in seats.items()})
 return parts,hard,str(q)

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];out=[];partials=[];back_class=[]
 for car,f,recline,H,centre,stem in [(11,3,0,[-36,-37,49.2853],[2,0,56],'m2'),(12,3,0,[-36,-37,49.2853],[2,0,56],'m2'),(19,16,15,[-28,-37,57.69],[2,0,65],'charger')]:
  path=p/f'runtime-road-zr1-final-legal-arm-actual/cockpit.txt.first-bad-{car}';log=path.read_text();G=np.array([float(re.search('load_'+q+'=('+NUM+')',log)[1])for q in ('x','y','z')]);gate=np.array([float(x)for x in re.search('gate=('+NUM+'),('+NUM+')',log).groups()]);h=np.array(H);S=rot_y(-recline);stem0=np.array([1.1,0.,-10.]);rest=-stem0;pivot=np.array(centre)+stem0;axis=np.r_[gate-stem0[:2],0.];axis[2]=np.sqrt(rest.dot(rest)-axis.dot(axis));C=pivot+axis;K=align(rest,axis);profile=rf/f'exact-glove-v17-{stem}-knob-reuse.json';prof=json.loads(profile.read_text())['knob_local_joints'];q=prof['hand_L'];W=C+K@np.array(q['position_cm']);D=K@np.array(q['rotation_from_reference']);RefU=unit(r['finger_2_1_L']-r['hand_L']);pp=float(np.clip(G[0]*(.024 if G[0]>=0 else .12),-1.8,.36));rr=float(np.clip(-G[1]*.12,-1.8,1.8));parts,hard,geometry=geom(p,f);knob=(parts[8]-np.array(centre))@K.T+C;hard['selector']=TriangleHash(knob,2.5);rows=[]
  for lean in (3.,4.,5.,6.,7.):
   B=rot_y(-pp+lean)@axis_rot([1.,0.,0.],-rr)@S;H2=h+S@r['spine_lower']-B@r['spine_lower'];cl=H2+B@r['clavicle_L'];sh=H2+B@r['upperarm_L'];opts=[]
   for pro in (0.,5.,8.):
    ss=cl+axis_rot(B@[0.,0.,1.],-pro)@(sh-cl)
    if pro>5 and np.linalg.norm(ss-sh)>2:continue
    for pole in (-.45,-.2,.12):
     root,k,el,err=bounded_chain(ss,W,np.array([-.42,pole,-1]),33.9,27.2);wr=angle(W-k,D@RefU);score=wr+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(pole+.25)*4+pro*.6;legal=err<=2 and 15<=el<=150 and wr<=60;opts.append((not legal,score,el,wr,err,pro,pole,float(np.linalg.norm(W-ss))))
   best=min(opts);row=dict(lean_deg=lean,elbow=best[2],wrist=best[3],root_err=best[4],pro=best[5],pole=best[6],span=best[7],legal_count=sum(not x[0]for x in opts),neck_cm=(H2+B@r['neck']).tolist())
   # Selected arm pose reconstructs exact legal candidate; skip illegal
   # deformation, because runtime exited and never rendered it.
   if not best[0]:
    a=arm_pose(r,'L',H2,B,W,D,best[5],best[6],-.42);assert a is not None and abs(a[2]-best[2])<1e-5 and abs(a[3]-best[3])<1e-5
    ps=dict(a[0]);ps.update({n:(K@np.array(v['rotation_from_reference']),C+K@np.array(v['position_cm']))for n,v in prof.items()});ps['pelvis']=(np.eye(3),h+r['pelvis']);ps.update({n:(B,H2+B@r[n])for n in ('spine_lower','spine_upper','chest')})
    known=np.sum(np.isin(names[m.joints],list(ps))*m.weights,axis=1)>.99999;mask=np.all(known[m.triangles],axis=1);tr=m.triangles[mask];ids,ix=np.unique(tr,return_inverse=True);mesh=skin_subset(m,ids,ps)[ix.reshape(-1,3)];row.update(triangles=len(mesh),counts={k:len(g.intersection_pairs(mesh))for k,g in hard.items()})
    if f==3 and lean==5.:
     bk=hard['seat_Back'];hits=bk.intersection_pairs(mesh);ii=np.unique(hits[:,0]);jj=np.unique(hits[:,1]);n,c=np.unique(dom[tr[ii]],return_counts=True);d=pair_detail(bk.triangles,mesh);back_class.append(dict(car=car,pairs=len(hits),body_bones=dict(zip(n.tolist(),c.tolist())),body_bounds=[mesh[ii].reshape(-1,3).min(0).tolist(),mesh[ii].reshape(-1,3).max(0).tolist()],seat_bounds=[bk.triangles[jj].reshape(-1,3).min(0).tolist(),bk.triangles[jj].reshape(-1,3).max(0).tolist()],plane_span=d['local_plane_span_cm']));partials.append(mesh)
    # Fixed grip/arm body exact, missing wheel/head and opposite hand.
   rows.append(row)
  old=float(re.search('elbow=('+NUM+'),('+NUM+')',log)[2]);assert abs(rows[0]['elbow']-old)<.001 and not rows[0]['legal_count'];rec=dict(car=car,family=f,frame=int(re.search(r'frame=(\d+)',log)[1]),actual_elbow=old,gate=gate.tolist(),knob=C.tolist(),wrist=W.tolist(),load=G.tolist(),H=h.tolist(),recline=recline,profile_sha256=hashlib.sha256(profile.read_bytes()).hexdigest(),geometry=geometry,rows=rows);out.append(rec);print(json.dumps(rec,indent=2),flush=True)
 np.save(p/'road-m2-held-reach-lean5-partial-skins.npy',np.asarray(partials))
 (p/'road-m2-held-reach-lean5-back-classification.json').write_text(json.dumps(back_class,indent=2))
 (p/'road-m2-charger-held-reach-lean-proof.json').write_text(json.dumps(dict(records=out,limits='No failed-frame actual wheel quaternion/raw skin or gaze: exact held knob-side upper skin, pelvis/chest, stationary authored hard and seat only. No other arm/head/leg or complete dynamic claim.'),indent=2))
if __name__=='__main__':main()

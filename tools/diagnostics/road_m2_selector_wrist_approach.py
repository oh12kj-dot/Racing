"""M2 fixed anatomical selector grasp: one contact-directed wrist approach."""
from road_palm_pivot_constraints import *
import re
from road_m2_charger_held_reach_lean import geom
from road_sleeve_clearance import arm_pose

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;profile=rf/'exact-glove-v17-m2-knob-reuse.json';data=json.loads(profile.read_text());base={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm']))for n,v in data['knob_local_joints'].items()}
 H=np.array([-36.,-37.,49.2853]);C0=np.array([2.,0.,56.]);stem=np.array([1.1,0.,-10.]);parts,hard,geometry=geom(p,3);S=Solver(m,parts[8]-C0);U=unit(r['finger_2_1_L']-r['hand_L']);cases=[]
 for file in [p/'runtime-road-deep-and-wrist-diagnostic/cockpit.txt.deep-11',p/'runtime-road-deep-and-wrist-diagnostic/cockpit.txt.deep-12',p/'runtime-road-m2-mounted-actual/cockpit.txt.m2-hold']:
  text=file.read_text();gate=np.array([float(x)for x in re.search(r'gate=([-\d.]+),([-\d.]+)',text).groups()]);G=np.array([float(re.search(r'load_'+q+r'=([-\d.]+)',text)[1])for q in ('x','y','z')]);axis=np.r_[gate-stem[:2],0.];axis[2]=np.sqrt(stem.dot(stem)-axis.dot(axis));K=align(-stem,axis);C=C0+stem+axis;pp=float(np.clip(G[0]*(.024 if G[0]>=0 else .12),-1.8,.36));rr=float(np.clip(-G[1]*.12,-1.8,1.8));B=rot_y(-pp+5.)@axis_rot([1.,0.,0.],-rr);H2=H+r['spine_lower']-B@r['spine_lower'];cases.append((file.name,C,K,H2,B))
 def arm(pose,row):
  name,C,K,H2,B=row;Q,W=pose['hand_L'];D=K@Q;W=C+K@W;cl=H2+B@r['clavicle_L'];sh=H2+B@r['upperarm_L'];opts=[]
  for pro in (0.,5.,8.):
   ss=cl+axis_rot(B@[0.,0.,1.],-pro)@(sh-cl)
   if pro>5. and np.linalg.norm(ss-sh)>2.:continue
   for po in (-.45,-.2,.12):
    rt,e,el,err=bounded_chain(ss,W,np.array([-.42,po,-1.]),33.9,27.2);along=unit(W-e);wr=angle(along,D@U);legal=err<=2 and 15<=el<=150 and wr<=60;score=wr+100*err+max(0,el-145)*3+max(0,20-el)*3+abs(po+.25)*4+pro*.6;opts.append((not legal,score,el,wr,err,pro,po,K.T@along))
  b=min(opts,key=lambda x:x[:7]);return dict(name=name,valid=not b[0],elbow=b[2],wrist=b[3],err=b[4],pro=b[5],pole=b[6],along=b[7].tolist(),legal_count=sum(not q[0]for q in opts))
 old=[arm(base,c)for c in cases];print('baseline',old,flush=True)
 assert abs(old[0]['wrist']-62.085)<.003 and abs(old[1]['wrist']-62.021)<.003
 target=unit(np.mean([np.array(x['along'])for x in old[:2]],axis=0));u=base['hand_L'][0]@U;axis=unit(np.cross(u,target));rows=[];winner=None
 # Direct causal direction; small rigid rotation first, then one contact-
 # preserving MCP pivot with same angle, distal joints retained.
 piv=np.mean([base[S.groups['L'][g][0]][1]for g in ('little','ring','middle','index')],axis=0)
 for deg in (5.,10.,15.):
  R=axis_rot(axis,deg);q={n:(R@D,R@v)for n,(D,v)in base.items()}
  for method,x in [('whole_on_knob',q),('MCP_pivot',palm_pivot(S,base,'L',piv,R,np.zeros(3),1.)[0])]:
   if x is None:continue
   arms=[arm(x,c)for c in cases];rec=S.stats(x,'L');contacts={a:rec['contacts'][a]['min_gap_cm']for a in ('palm','middle','index','thumb')};good=rec['wheel_crossings']==0 and not rec['self'] and max(contacts.values())<=.3 and all(a['valid']for a in arms);row=dict(deg=deg,method=method,arms=arms,whole_knob=rec['wheel_crossings'],self=rec['self'],contacts=contacts,pass_candidate=good);rows.append(row);print(row,flush=True)
   if good:winner=(x,rec,row);break
  if winner:break
 out=dict(baseline=old,axis_local=axis.tolist(),rows=rows,pass_candidate=bool(winner),limited='Exact static selector mesh; both actual failed wrists and one known held gate only, no complete upper/body or motion proof.')
 if winner:
  x,rec,row=winner;out['candidate']=rec
  # Same fixed profile throughout the actual H-gate (no switching on contact).
  # Source paths run forward/rearward per column and cross laterally at X=0.
  gate_rows=[]
  for ci,orig in enumerate(cases[:2]):
   _,_,_,H2,B=orig
   for gx,gy in [(xx,yy) for yy in (-4.1,0.,4.1)for xx in (-2.7,-1.35,0.,1.35,2.7)]+[(0.,yy)for yy in (-2.05,2.05)]:
    ax=np.array([gx-stem[0],gy,0.]);ax[2]=np.sqrt(stem.dot(stem)-ax.dot(ax));K=align(-stem,ax);C=C0+stem+ax;q=arm(x,(f'load{ci}',C,K,H2,B));gate_rows.append(dict(gate=[gx,gy],baseline=arm(base,(f'load{ci}',C,K,H2,B)),**q))
  out['held_gate_rows']=gate_rows;out['all_sampled_gates_pass']=all(q['valid']for q in gate_rows)
  print('gate domain',len(gate_rows),'failed',[q for q in gate_rows if not q['valid']],'max wrist',max(q['wrist']for q in gate_rows),'max elbow',max(q['elbow']for q in gate_rows),flush=True)
  # Partial upper skin on the two exact failing frames against actual
  # stationary cabin and actual moving knob (other limb/head not available).
  partial=[];psrows=[];ns=np.array(m.names);names=ns[m.joints]
  for ca,a in zip(cases,row['arms']):
   name,C,K,H2,B=ca;D,W=x['hand_L'];D=K@D;W=C+K@W;h=arm_pose(r,'L',H2,B,W,D,a['pro'],a['pole'],-.42)
   assert h is not None
   ps=h[0].copy();ps.update({n:(K@D,C+K@v)for n,(D,v)in x.items()});ps['pelvis']=(np.eye(3),H+r['pelvis']);ps.update({n:(B,H2+B@r[n])for n in ('spine_lower','spine_upper','chest')})
   known=np.sum(np.isin(names,list(ps))*m.weights,axis=1)>.99999;tr=m.triangles[np.all(known[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);mesh=skin_subset(m,ids,ps)[ix.reshape(-1,3)];partial.append(mesh);checks={k:len(g.intersection_pairs(mesh))for k,g in hard.items()};checks['selector']=len(TriangleHash((parts[8]-C0)@K.T+C,2.5).intersection_pairs(mesh));psrows.append(dict(case=name,triangles=len(mesh),counts=checks));print('actual source partial',psrows[-1],flush=True)
  out['partial_skin']=psrows
  if out['all_sampled_gates_pass'] and all(not any(z['counts'].values())for z in psrows):
   newdata=dict(data);newdata.update(knob_local_joints=rec['wheel_local_joints'],contacts=rec['contacts'],whole_glove_crossings=rec['wheel_crossings'],digit_self_crossings=0,revision='Fixed 5deg contact-directed rotation; static held gate and failed frame known partial upper-skin pass. Approach/release native untested.');(rf/'exact-glove-v17-m2-knob-wrist-safe-candidate.json').write_text(json.dumps(newdata,indent=2));np.save(p/'road-m2-selector-wrist-approach-partial-skins.npy',np.asarray(partial))

 (p/'road-m2-selector-wrist-approach-proof.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()
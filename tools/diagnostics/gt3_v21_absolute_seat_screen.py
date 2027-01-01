"""One ergonomic re-definition of absolute torso angle based on actual seat
source and OEM upper-wheel wrist reach. Analytic reach roots and exact helmet
/seat mount/foot geometry before any actual new operator solve.
"""
from gt3_v21_driver_station_root import *
# Import above script currently executes its small diagnosis; use retained
# actual sources only in this new package below.
Z21=np.load(p/'v21-nonslimming-landmark-diagnostic.npz');I21=Z21['triangles'];M21=SkinModel(Z21['vertices'],I21,Z21['joints'],Z21['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(I21),int));tags=Z21['tags']
dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];head_tri=m.triangles[np.isin(m.materials,[6,7])|((m.materials==2)&np.all(np.isin(dom[m.triangles],['head','neck']),axis=1))]
def read_road_neutral(name):
 P,geo,meta=pose_source(name);Q,W,_=control_frame(name);local=(geo['wheel']-W)@Q
 f=(p/'runtime-road-approx-six-focused-physical/cockpit.txt.car-23-0')if name=='revuelto'else(p/'runtime-road-approx-seven-focused-physical/cockpit.txt.car-13-0');log=f.read_text();QN,PN,_=body_pose(log,vector(log,'pelvis'));WN=vector(log,'wheel');assert np.linalg.norm(WN-W)<.001
 return PN,geo,meta,QN,WN,local,log
def base_angles(P,absolute,H):
 # Original reference recline20deg. Absolute target25 not another +25.
 B=rot_y(-(absolute-20.));positions={n:(B,H+B@r[n])for n in ('spine_lower','spine_upper','chest')};positions['pelvis']=(np.eye(3),H+r['pelvis']);positions['neck']=(np.eye(3),H+B@r['neck']);positions['head']=(np.eye(3),positions['neck'][1]+r['head']-r['neck']);out={**P,**positions}
 for s in 'RL':
  cl,a,b,c=[k+'_'+s for k in ('clavicle','upperarm','forearm','hand')];out[cl]=(B,H+B@r[cl]);out[a]=(B,H+B@r[a])
 return out,B
def vertical_roof(geo,pts):
 # Vertical top enclosure: classify missing rays; use outermost roof and
 # near-inner layer if available. Not a substitute for exact hard crossings.
 gh=TriangleHash(np.concatenate([geo['shell'],geo['glass'],geo['trim']]),5.);vals=[]
 for q in pts[::3]:
  hits=gh.vertical_hits(q[0],q[1]);hits=hits[hits>70.]
  if len(hits):vals.append([float(max(hits)-q[2]),q.tolist(),hits.tolist()])
 return dict(valid=len(vals),samples=len(pts[::3]),min_worst=sorted(vals,key=lambda x:x[0])[:3])
def joint_shift_interval(d,a,lo,hi):
 # d·axis positive on relevant branch; compute near roots for target
 # reachable neutral elbow distances, and restrict to forward-facing branch.
 l=shift_to_distance(d,a,lo);h=shift_to_distance(d,a,hi);return (min(l,h),max(l,h))if l is not None and h is not None else None
if __name__=='__main__':
 rows=[]
 for name in ('cayman','revuelto'):
  P,geo,meta,Q,W,local,log=read_road_neutral(name);H=P['pelvis'][1];absolute=25.;N,B=base_angles(P,absolute,H)
  hs=deform_skin(m,N)[head_tri];head=hs.reshape(-1,3);g={k:geo[k]for k in ('shell','glass','trim')};hh={k:TriangleHash(v,5.)for k,v in g.items()};top=section(local,np.pi/2.);topw=W+Q@top[0];a=Q[:,0];constraints=[]
  for s in 'RL':
   S=N['upperarm_'+s][1];d=P['hand_'+s][1]-S;interval=joint_shift_interval(d,a,dist_elbow(95),dist_elbow(120));topt=shift_to_distance(topw-S,a,60.5)
   constraints.append(dict(side=s,shoulder=S.tolist(),current_top_rim_dist_cm=float(np.linalg.norm(topw-S)),neutral_reach=float(np.linalg.norm(d)),neutral_elbow_range_shift=interval,top_rim_60_5_shift=topt))
  interval=[max(r['neutral_elbow_range_shift'][0]for r in constraints),min(min(r['neutral_elbow_range_shift'][1],r['top_rim_60_5_shift'])for r in constraints)];dx=min(max(0.,interval[0]),interval[1])if interval[0]<=interval[1]else None
  # New H unchanged for this first root: actual geometry tells whether a
  # lower H is physically needed. Existing lower skin/foot unchanged.
  hard={k:len(v.intersection_pairs(hs))for k,v in hh.items()};roof=vertical_roof(g,head);rec=dict(name=name,absolute_recline_deg=absolute,original_source_recline_deg=15.42 if name=='cayman' else 21.16,visual_H=H.tolist(),new_shoulder_center=((N['upperarm_R'][1]+N['upperarm_L'][1])/2.).tolist(),head_bounds=[head.min(0).tolist(),head.max(0).tolist()],head_hard=hard,roof_rays=roof,neutral_constraints=constraints,combined_axis_shift_interval_cm=interval,closest_shift_cm=dx,combined_new_W=(W+dx*a).tolist()if dx is not None else None,source='OEM wrist upper wheel and slightly bent elbows; source original seatback Rod delta(-16,58) Cayman or 24/62 Rev. Absolute 25deg diagnostic not OEM exact seat travel.')
  print(rec,flush=True);rows.append(rec)
 (p/'v21-absolute-seat-ergonomic-screen.json').write_text(json.dumps(rows,indent=2))
 
 

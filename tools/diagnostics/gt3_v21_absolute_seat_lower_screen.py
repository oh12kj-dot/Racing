"""Derive necessary H lowering from measured existing inner roof witness,
then test one actual physically fixed-foot candidate; no wheel/seat geometry
modification. Real shaft axis, not wheel normal, for reach envelope."""
from gt3_v21_absolute_seat_screen import *
from gt3_v20_regrasp_seat_track import controls
if __name__=='__main__':
 prior=json.loads((p/'v21-absolute-seat-ergonomic-screen.json').read_text())
 rows=[]
 for rec in prior:
  name=rec['name'];P,geo,meta,Q,W,local,log=read_road_neutral(name);H0=P['pelvis'][1];absolute=rec['absolute_recline_deg'];roof=rec['roof_rays']['min_worst']
  # Measured two upper skin layers separated <2cm. Conservative inner
  # clearance +.3cm from actual crown witness (not OEM tolerance).
  dz=max(q[1][2]-min(q[2][-2:])+.3 for q in roof);H=H0-np.array([0.,0.,dz]);N,B=base_angles(P,absolute,H);angles={}
  for s in 'RL':
   a,b,c=[k+'_'+s for k in ('thigh','shin','foot')];hp=H+r[a];hp0=P[a][1];oldK=P[b][1];ank=P[c][1];u=unit(ank-hp);v0=unit(ank-hp0);p0=unit(oldK-hp0-v0*np.dot(oldK-hp0,v0));pole=align(v0,u)@p0;sol=chain(hp,ank,pole,43.5,43.)
   if not sol:raise ValueError(name+' fixed foot unreachable')
   K,ka=sol;N[a]=(align(oldK-hp0,K-hp)@P[a][0],hp);N[b]=(align(ank-oldK,ank-K)@P[b][0],K);angles[s]=dict(knee=ka,lengths=[float(np.linalg.norm(K-hp)),float(np.linalg.norm(ank-K))],ankle=ank.tolist())
  # Actual pressure controls as recorded neutral, keep mount/structural base;
  # original rejected foam omitted only for this feasibility test.
  meta['brake']=scalar(log,'brake_input');meta['gas']=scalar(log,'gas_input');soft=('Cmesh','Bmesh','Hmesh')if name=='revuelto'else('Cushion','Back','Head');g=controls(name,{k:v for k,v in geo.items()if k not in soft and k!='wheel'},meta)
  hs=deform_skin(m,N)[head_tri];vv=deform_skin(M21,N);t=vv[I21[np.isin(tags,['Rhip','Lhip','Rleg','Lleg'])]];boot=deform_skin(m,N)[m.triangles[np.isin(m.materials,[4,5])]];hh={k:TriangleHash(v,5.)for k,v in g.items()};hc={k:len(h.intersection_pairs(hs))for k,h in hh.items()};lc={k:len(h.intersection_pairs(t))for k,h in hh.items()};bc={k:len(h.intersection_pairs(boot))for k,h in hh.items()}
  # True fixed column root/shaft from measured model, not tilted rim normal.
  root=np.array([33.,-37.,72.])if name=='cayman'else np.array([38.5,-37.,70.8]);a=unit(root-W);top=section(local,np.pi/2.);topw=W+Q@top[0];cons=[]
  for s in 'RL':
   S=N['upperarm_'+s][1];d=P['hand_'+s][1]-S;inter=joint_shift_interval(d,a,dist_elbow(95),dist_elbow(120));tt=shift_to_distance(topw-S,a,60.5);cons.append(dict(side=s,shoulder_cm=S.tolist(),neutral_range_axis_cm=inter,top_rim_max_axis_cm=tt,current_top_cm=float(np.linalg.norm(topw-S))))
  lo=max(q['neutral_range_axis_cm'][0]for q in cons);hi=min(min(q['neutral_range_axis_cm'][1],q['top_rim_max_axis_cm'])for q in cons);dx=min(max(0.,lo),hi)if lo<=hi else None;newW=W+dx*a if dx is not None else None
  # Classify direct actual lower-body floor penetration bounds by triangle pair.
  hit={}
  for k in ('shell','trim','Base','BaseRails','FloorTracks','mounts'):
   if k not in hh or not lc[k]:continue
   v=t[np.unique(hh[k].intersection_pairs(t)[:,0])];hit[k]=[v.min((0,1)).tolist(),v.max((0,1)).tolist()]
  q=dict(name=name,source_absolute_recline_deg=absolute,required_H_lower_cm=dz,H=H.tolist(),fixed_feet_and_knees=angles,head_hard=hc,lower_hard=lc,lower_hit_aabb=hit,retained_boot_hard=bc,source_shaft_axis=a.tolist(),source_root=root.tolist(),source_shaft_length=float(np.linalg.norm(root-W)),neutral_reach_constraints=cons,combined_axis_interval=[lo,hi],new_W=newW.tolist()if newW is not None else None,new_shaft_length=float(np.linalg.norm(root-newW))if newW is not None else None,limitation='Head roof lowering from actual worst sampled two upper layers then exact skin. Lower geometry uses full adult fixed ankle; old foam excluded, actual source frame/mounts fixed. Not acceptable until full operator and real seat support. No OEM travel dimension inferred.')
  rows.append(q);print(q,flush=True)
 (p/'v21-absolute-seat-lower-source-root-proof.json').write_text(json.dumps(rows,indent=2))
 

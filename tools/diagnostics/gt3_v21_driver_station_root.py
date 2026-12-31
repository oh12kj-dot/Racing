"""Actual shoulder-elbow driver station root diagnosis. No new pose solve.
Road native neutral and signed actual frames; GT3 retained prior exact static
candidate neutral/turn. Compare common geometric internal elbow angle and
humerothoracic projected direction (NOT ISB GH Euler angles)."""
from gt3_v20_simultaneous_solver import *
from gt3_v20_regrasp_endpoint import control_frame
from road_cross_section_transfer import section
ax=unit(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);F=-np.cross(ax,Y)
L1,L2=33.9,27.2
def dist_elbow(e):return float(np.sqrt(L1**2+L2**2-2*L1*L2*np.cos(np.radians(e))))
def shift_to_distance(d,a,target):
 # Move fixed wrist station along actual visual column axis. Both quadratic
 # roots; near displacement is minimum. Positive = forward into dashboard.
 b=float(d@a);disc=b*b-(d@d-target*target)
 if disc<0:return None
 roots=[-b+np.sqrt(disc),-b-np.sqrt(disc)];return float(min(roots,key=abs))
def local_metrics(P,Q,W,local_wheel,label):
 B,C=P['spine_lower'];h=C-B@r['spine_lower'];M=B@np.column_stack([F,Y,ax]);to=lambda z:(z-h)@M
 theta=np.pi/2.;rim=section(local_wheel,theta);top=W+Q@rim[0] if rim is not None else None;axis=Q[:,0];o={}
 for s in 'RL':
  S=P['upperarm_'+s][1];E=P['forearm_'+s][1];J=P['hand_'+s][1];R=P['hand_'+s][0];sg=1 if s=='L'else -1.;u=(E-S)@M;v=(J-E)@M;D=J-S;wrist=angle(J-E,R@unit(r['finger_2_1_'+s]-r['hand_'+s]));dist=float(np.linalg.norm(D));a=angle(S-E,J-E)
  o[s]=dict(shoulder_world=S.tolist(),elbow_world=E.tolist(),wrist_world=J.tolist(),shoulder_local=to(S).tolist(),elbow_local=to(E).tolist(),wrist_local=to(J).tolist(),upperarm_local_forward_lateral_up=u.tolist(),forearm_local_forward_lateral_up=v.tolist(),humerus_sagittal_elevation_deg=float(np.degrees(np.arctan2(u[0],-u[2]))),humerus_signed_abduction_proxy_deg=float(np.degrees(np.arcsin(np.clip(sg*u[1]/np.linalg.norm(u),-1.,1.)))),elbow_outward_from_shoulder_cm=float(sg*u[1]),internal_elbow_deg=a,wrist_angle_deg=wrist,reach_cm=dist,extension_fraction=dist/(L1+L2),wrist_top_rim_reach_cm=float(np.linalg.norm(top-S))if top is not None else None,column_shift_cm_to_internal_elbow_95_110_120={str(e):shift_to_distance(D,axis,dist_elbow(e))for e in (95,110,120)})
 return dict(label=label,head_to_pelvis=to(P['head'][1]).tolist()if 'head'in P else None,center=to(W).tolist(),column_axis_torso=axis@M,arms=o,top_rim_world=top.tolist()if top is not None else None,rim_top_section=tuple(x.tolist()for x in rim)if rim is not None else None)
if __name__=='__main__':
 out=[]
 for name in ('revuelto','cayman','ion','crest'):
  P,geo,meta=pose_source(name);Q,W,_=control_frame(name);local=(geo['wheel']-W)@Q
  if name in ('revuelto','cayman'):
   f=(p/'runtime-road-approx-six-focused-physical/cockpit.txt.car-23-0')if name=='revuelto'else(p/'runtime-road-approx-seven-focused-physical/cockpit.txt.car-13-0');log=f.read_text();QN,PN,_=body_pose(log,vector(log,'pelvis'));WN=vector(log,'wheel');assert np.linalg.norm(WN-W)<.001
  elif name=='ion':
   q=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());rr=next(x for x in q if x['angles']==0.);PN=dict(P);PN.update(dec(rr['upper_poses']));QN=np.eye(3);WN=W
  else:
   q=json.loads((p/'crest-v17-native-fullbody-turn-proposal.json').read_text());PN=dec(next(x for x in q if x['label']=='neutral')['pose']);f=p/'runtime-gt3-allpose-export/cockpit.allpose.neutral.controls.csv';cs=next(rr for rr in csv.DictReader(f.open())if int(rr['style'])==0 and int(rr['kind'])==0);QN=Rotation.from_quat([float(cs[k])for k in ('qx','qy','qz','qw')]).as_matrix();WN=np.array([float(cs[k])for k in ('x','y','z')])
  q=dict(name=name,neutral=local_metrics(PN,QN,WN,local,'neutral'),turn=local_metrics(P,Q,W,local,'signed witness'),source=meta,neutral_source=str(f)if name!='ion'else 'gt3-style4-reclined-outboard-proof.json',target_internal_angle_dist_cm={str(e):dist_elbow(e)for e in (95,110,120)},limitation='Projected humerothoracic angle proxies, not clinical GH Euler. Real manufacturer training supports wrist-to-top-wheel reach and shoulders supported, primary simulator observed 95/120 elbow outperform70/145/160; not universal racing/F1 gate. Column shifts are geometric requirements only, not OEM travel or collision-free instructions.')
  q['neutral']['column_axis_torso']=q['neutral']['column_axis_torso'].tolist();q['turn']['column_axis_torso']=q['turn']['column_axis_torso'].tolist();out.append(q)
  for k in ('neutral','turn'):
   print(name,k,'center',q[k]['center'],'axis',q[k]['column_axis_torso'],'arms',[(s,{j:round(x,3)if isinstance(x,float)else x for j,x in a.items()if j in ('internal_elbow_deg','humerus_sagittal_elevation_deg','humerus_signed_abduction_proxy_deg','elbow_outward_from_shoulder_cm','reach_cm','wrist_top_rim_reach_cm','column_shift_cm_to_internal_elbow_95_110_120')})for s,a in q[k]['arms'].items()],flush=True)
 (p/'v21-driver-station-biomechanical-root.json').write_text(json.dumps(out,indent=2))
 

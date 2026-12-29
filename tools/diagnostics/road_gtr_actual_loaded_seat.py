"""Reproduce actual GT-R turn1231 seat intersections using logged limb bones
and known source body Lean transform. Unknown neck/head/gaze excluded (no
speculative inferred pose), but actual hit ranges are torso/thigh below neck.
"""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose
from road_exact_glove_fit import skin_subset
from road_gtr_operator_full_static import readgrids
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;log=(p/'runtime-road-seat-operator-final/cockpit.txt.gtr-turn').read_text();Q,poses,err=parse_pose(log,rest);H=np.array([-18.,-38.,44.0355]);pitch=float(re.search('inertial_pitch_deg=('+NUM+r')',log)[1]);ly=float(re.search('load_y=('+NUM+r')',log)[1]);roll=np.clip(-ly*.12,-1.8,1.8);B=rot_y(-pitch)@axis_rot([1.,0.,0.],-roll);P=H+rest['spine_lower'];up=lambda n:P+B@(rest[n]-rest['spine_lower']);base=np.eye(3);poses['pelvis']=(base,H+rest['pelvis']);poses.update({n:(B,up(n)) for n in ('spine_lower','spine_upper','chest')});root_error=[float(np.linalg.norm(up('clavicle_'+s)-poses['clavicle_'+s][1])) for s in ('R','L')];print('reference error',err,'body clav roots',root_error,'pitch',pitch,'roll',roll,flush=True)
 # Actual hand skeletal joints can follow the validated fixed wheel-local
 # calibration, but head/neck and their blends genuinely aren't logged.
 C=np.array([31.,-38.,83.3]);prof=json.loads((p/'runtime-road-v2-fit-export-null/exact-glove-v17-gt-r-operator-clock.json').read_text())['hands']
 for s in ('R','L'):
  for n,v in prof[s]['wheel_local_joints'].items():
   if n=='hand_'+s:continue
   poses[n]=(Q@np.asarray(v['rotation_from_reference']),C+Q@np.asarray(v['position_cm']))
 candidate='--pedal-candidate' in __import__('sys').argv
 if candidate:
  gas=float(re.search('gas_input=('+NUM+r')',log)[1]);ankles={'R':np.array([46.201,-58.7,28.361445288312]),'L':np.array([51.121203514452+(51.571015663019-51.121203514452)*gas,-28.9,29.652634218281])}
  for side,A in ankles.items():
   a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=poses[a][1];k,ang=chain(hip,A,np.array([0.,-.12 if side=='R' else .12,1.]),43.5,43.);poses[a]=(align(rest[b]-rest[a],k-hip),hip);poses[b]=(align(rest[c]-rest[b],A-k),k);poses[c]=(np.eye(3),A);print('New pedal',side,gas,A.tolist(),ang,flush=True)
 names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];known=np.sum(np.isin(names[m.joints],list(poses))*m.weights,axis=1)>.99999;mask=np.all(known[m.triangles],axis=1);tri=m.triangles[mask];ii,ix=np.unique(tri,return_inverse=True);tt=skin_subset(m,ii,poses)[ix.reshape(-1,3)];excluded=m.vertices[m.triangles[~mask]];print('known triangles',len(tt),'excluded reference bounds',excluded.reshape(-1,3).min(0),excluded.reshape(-1,3).max(0),flush=True)
 seats=readgrids(p);src=(p/'RoadGtrOperatorMoldedBack.inl').read_text();nr,nc=map(int,re.search(r'GtrMoldedBackRows=(\d+), GtrMoldedBackCols=(\d+)',src).groups());g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'GtrMoldedBackSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0],4.);seats['Back']=v[i];src=(p/'RoadGtrOperatorUpperBridge.inl').read_text();seats['UpperBridge']=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',src)]).reshape(-1,3,3)
 if candidate:
  src=(p/'RoadGtrPedalCushionLocal.inl').read_text();nr,nc=map(int,re.search(r'GtrMoldedCushionRows=(\d+), GtrMoldedCushionCols=(\d+)',src).groups());g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'GtrMoldedCushionSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[0,0,-1],2.5);seats['Cushion']=v[i]
 rows=[]
 for name,t in seats.items():
  h=TriangleHash(t,3.);q=h.intersection_pairs(tt);x=tt[q[:,0]].reshape(-1,3);y=t[q[:,1]].reshape(-1,3);row=dict(part=name,triangles=len(t),count=len(q),skin_bounds=[x.min(0).tolist(),x.max(0).tolist()] if len(q) else [],seat_bounds=[y.min(0).tolist(),y.max(0).tolist()] if len(q) else []);rows.append(row);print(row,flush=True)
 c=sum(r['count'] for r in rows if r['part'] in ('Base','Cushion','BaseRails'));b=sum(r['count'] for r in rows if r['part'] in ('Back','Head','UpperBridge'));rec=dict(logged=[17,72],reconstructed=[c,b],reference_error=err,source_clavicle_root_error=root_error,known_triangles=len(tt),total_triangles=len(m.triangles),parts=rows,limitations='Exact logged limb transforms rounding to .001cm, source torso from actual loaded input; neck/head/mixed unknown excluded. No geometry change.');(p/('road-gtr-actual-loaded-seat-pedal-candidate.json' if candidate else 'road-gtr-actual-loaded-seat-reconstruction.json')).write_text(json.dumps(rec,indent=2));
 if c==17 and b==72 and max(root_error)<.005:np.save(p/'road-gtr-actual-turn-known-skin.npy',tt.astype(np.float32))
if __name__=='__main__':main()

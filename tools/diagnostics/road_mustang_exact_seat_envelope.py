"""Regenerate already measured Mustang exact static and mixed lower skin arrays."""
from road_mustang_mounted_final import *

def main():
 p=Path('target/driver-redesign-20261229');b=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[2];prior=json.loads((p/'road-mustang-mounted-coupled-proof.json').read_text());op=json.loads((p/'road-mustang-mounted-pedal-travel-final.json').read_text());bundle=json.loads((p/'road-mustang-mounted-source-candidate-bundle.json').read_text());prof=json.loads((b/'exact-glove-v17-mustang-batch.json').read_text())['hands'];kp=json.loads((b/'exact-glove-v17-mustang-knob-reuse.json').read_text())['knob_local_joints'];H=np.array(prior['pelvis']);C=np.array(prior['wheel']);B=np.eye(3);poles={k:np.array(v) for k,v in prior['poles'].items()}
 ps0={k:(B,H+B@r[k]) for k in ('spine_lower','spine_upper','chest')};ps0['pelvis']=(np.eye(3),H+r['pelvis']);ps0['neck']=(np.eye(3),H+B@r['neck']);ps0['head']=(np.eye(3),H+B@r['neck']+r['head']-r['neck'])
 def leg(s,ank,yaw=0.,pitch=0.):
  a,b0,c=[k+'_'+s for k in ('thigh','shin','foot')];hip=H+r[a];k,ang=chain(hip,np.array(ank),poles[s],43.5,43.);return {a:(align(r[b0]-r[a],k-hip),hip),b0:(align(r[c]-r[b0],np.array(ank)-k),k),c:(axis_rot([0,0,1.],yaw)@rot_y(-pitch),np.array(ank))}
 arms=[]
 for row in prior['cases']:
  roll=row['roll'];gate=row['gate'];Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);KC=f['selector'];KQ=np.eye(3)
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  ps=dict(ps0)
  for s in ('R','L'):
   ref,qq,cc=(kp,KQ,KC) if gate is not None and s=='L' else (prof[s]['wheel_local_joints'],Q,C);grip={n:(qq@np.asarray(z['rotation_from_reference']),cc+qq@np.asarray(z['position_cm'])) for n,z in ref.items()};wr,w=grip['hand_'+s];o=next(q for q in row['arms'] if q['side']==s);a=arm_pose(r,s,H,B,w,wr,o['pro'],o['pole'],-.42);assert a;ps.update(a[0]);ps.update(grip)
  arms.append(ps)
 ep={(int(k),j):leg('R' if k=='0' else 'L',q[j]['ankle']) for k,q in op['samples'].items() for j in (0,20)};ss=[];labels=[]
 for i,upper in enumerate(arms):
  for a,v in ep.items():
   if a[0]!=0:continue
   for z,w in ep.items():
    if z[0]==0:continue
    ps=dict(upper);ps.update(v);ps.update(w);ss.append(deform_skin(m,ps)[m.triangles].astype(np.float32));labels.append(dict(event=i,roll=prior['cases'][i]['roll'],gate=prior['cases'][i]['gate'],clutch=a,right=z))
 names=np.array(m.names);jointnames=names[m.joints];lower=['pelvis']+[a+'_'+s for s in ('R','L') for a in ('thigh','shin','foot')]
 mask=np.any(np.any((m.weights>0)&np.isin(jointnames,lower),axis=1)[m.triangles],axis=1)
 # Include every face influenced by either leg or pelvis, including the
 # mixed seam triangles excluded by the earlier region diagnostics.
 ids,ix=np.unique(m.triangles[mask],return_inverse=True);ix=ix.reshape(-1,3);lr=[];ml=[]
 def lower_pose(a,s,ank,yaw=0.,pitch=0.):
  ps=dict(arms[0]);ps.update(ep[(0,0)]);ps.update(ep[(1,0)]);ps.update(leg(s,ank,yaw,pitch));return skin_subset(m,ids,ps)[ix].astype(np.float32)
 for k,rows in op['samples'].items():
  for q in rows:
   lr.append(lower_pose(k,'R' if k=='0' else 'L',q['ankle']));ml.append(dict(k=k,t=q['t'],ankle=q['ankle'],yaw=0.,pitch=0.))
 for q in bundle['transfer']:
  lr.append(lower_pose('transfer','L',q['ankle'],q['yaw'],q['pitch']));ml.append(dict(k='transfer',pressure=q['pressure'],t=q['t'],ankle=q['ankle'],yaw=q['yaw'],pitch=q['pitch']))
 np.save(p/'road-mustang-mounted-static-skins.npy',np.asarray(ss));np.save(p/'road-mustang-mounted-moving-lower-skins.npy',np.asarray(lr))
 (p/'road-mustang-exact-seat-envelope-labels.json').write_text(json.dumps(dict(static=labels,moving=ml,static_triangles=len(ss[0]),mixed_lower_triangles=len(ix),note='Includes every vertex-weighted pelvis/thigh/shin/foot face; opposite foot fixed at brake/clutch neutral for single-leg motion geometry. Static endpoint samples include all combinations. Clutch foot parking not included.'),indent=2))
 print('static',np.shape(ss),'moving',np.shape(lr),flush=True)
if __name__=='__main__':main()

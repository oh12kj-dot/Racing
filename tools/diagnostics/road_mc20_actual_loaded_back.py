"""Reconstruct logged MC20 loaded torso and correct only exact seatback hits."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_knee_clearance import parse_pose

def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');r=m.rest;prof=json.loads((base/'exact-glove-v17-mc20-lower-clock-reach.json').read_text())['hands'];h=np.array([-9.,-37.,40.35]);S=rot_y(-25.);C=np.array([21.,-37.,77.]);p0=test_candidate(f,parts,m,load_profile(base,12),{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard=TriangleHash(merged(parts,(1,2,3)),5.);src=(p/'RoadMC20RealStyleBackCandidate.inl').read_text();nr,nc=map(int,re.search(r'MC20RealStyleBackRows=(\d+), MC20RealStyleBackCols=(\d+)',src).groups());old=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'MC20RealStyleBackSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);g=old.copy();v0,i0=closed_grid(old,[-1,0,0],2.2);t0=v0[i0];oldhash=TriangleHash(t0,3.);traces=[];skins=[];results=[]
 for n in ('neutral','brake','turn'):
  log=(p/f'runtime-road-mc20-realstyle-lower-clock/cockpit.txt.mc20-{n}').read_text();Q,act,err=parse_pose(log,r);pitch=float(re.search(r'inertial_pitch_deg=('+NUM+r')',log)[1]);ly=float(re.search(r'load_y=('+NUM+r')',log)[1]);roll=float(np.clip(-ly*.12,-1.8,1.8));B=rot_y(-pitch)@axis_rot([1.,0.,0.],-roll)@S;pivot=h+S@r['spine_lower'];up=lambda n:pivot+B@(r[n]-r['spine_lower']);err_root=float(np.linalg.norm(up('clavicle_R')-act['clavicle_R'][1]));ps=dict(p0)
  for key in ('spine_lower','spine_upper','chest'):ps[key]=(B,up(key))
  ps['neck']=(np.eye(3),up('neck'));ps['head']=(np.eye(3),up('neck')+r['head']-r['neck']);ps.update(act)
  for side in ('R','L'):
   for key,z in prof[side]['wheel_local_joints'].items():
    if key!='hand_'+side:ps[key]=(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm']))
  v=deform_skin(m,ps);tri=m.triangles[~np.any(np.isin(dom[m.triangles],["neck","head"]),axis=1)];t=v[tri];hit=oldhash.intersection_pairs(t);i=np.unique(hit[:,0]);u,ct=np.unique(dom[tri[i]],return_counts=True);bounds=[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()] if len(i) else [];rec=dict(event=n,reference_error=err,clavicle_root_error=err_root,count=len(hit),bounds=bounds,bones={str(k):int(x) for k,x in zip(u,ct)});print(rec,flush=True);results.append(rec);traces.append(t);skins.append(v)
 if results[-1]['count']==0 or results[-1]['clavicle_root_error']>.05:raise ValueError('actual collision not reproduced; no correction')
 # Use exact posterior rays for local vertices rather than the conservative
 # full-triangle min-X, which can exaggerate retreat in inclined faces.
 alltri=np.concatenate(traces);body=TriangleHash(alltri,3.);flat=g.reshape(-1,3);ray=TriangleHash(alltri[:,:,[2,1,0]],3.)
 for repeat in range(5):
  vs,ix=closed_grid(g,[-1,0,0],2.2);hits=body.intersection_pairs(vs[ix]);print('union',repeat,len(hits),flush=True)
  if not len(hits):break
  js=np.unique(ix[np.unique(hits[:,0])].ravel()%(nr*nc));updates=[]
  for j in js:
   x,y,z=flat[j];hh=[a for a in ray.vertical_hits(z,y) if x-3.<a<x+8.]
   cap=min(hh)-.08 if hh else x-.20
   updates.append((j,min(x-.10,max(x-.40,cap))))
  for j,cap in updates:flat[j,0]=cap
 vs,ix=closed_grid(g,[-1,0,0],2.2);tt=vs[ix];cand=TriangleHash(tt,3.);delta=old[:,:,0]-g[:,:,0];idx=np.unravel_index(np.argmax(delta),delta.shape)
 def support(v,g0,t0):
  sel=(np.abs(v[:,1]-h[1])<=13)&(v[:,0]<h[0]-5.)&np.isin(dom,['pelvis','spine_lower','spine_upper','chest']);ids=np.where(sel)[0];gaps={}
  for ii in ids:
   x=v[ii];near=g0.query(x-2.,x+2.)
   if len(near):gaps[int(ii)]=float(point_surface_dist(x[None,:],t0[near])[0])
  ok=np.zeros(len(v),dtype=bool);ok[[i for i,d in gaps.items() if d<=.3]]=True;tri=m.triangles[np.all(ok[m.triangles],axis=1)];area=float(np.linalg.norm(np.cross(v[tri[:,1]]-v[tri[:,0]],v[tri[:,2]]-v[tri[:,0]]),axis=1).sum()/2) if len(tri) else 0.
  return dict(near=int(ok.sum()),min_gap=min(gaps.values(),default=99.),area_cm2=area)
 summary=dict(max_retreat_cm=float(delta[idx]),max_retreat_position=old[idx].tolist(),moved_vertices=int((delta>.01).sum()),body_crosses=len(body.intersection_pairs(tt)),hard_crosses=len(hard.intersection_pairs(tt)),actual=[dict(event=n,initial=results[i],after=len(cand.intersection_pairs(t)),before=support(v,oldhash,t0),support=support(v,cand,tt)) for i,(n,t,v) in enumerate(zip(('neutral','brake','turn'),traces,skins))]);print(summary,flush=True);(p/'road-mc20-actual-loaded-back-torso-proof.json').write_text(json.dumps(summary,indent=2))
 if summary['body_crosses'] or summary['hard_crosses']:return
 lines=['// Loaded actual MC20 torso fit candidate; runtime proof required.',f'static constexpr int32 MC20LoadedBackRows={nr}, MC20LoadedBackCols={nc};','static const FVector MC20LoadedBackSurface[]={']
 lines+=['    FVector('+','.join(f'{float(x):.7f}' for x in q)+'),' for q in g.reshape(-1,3)];lines+=['};'];(p/'RoadMC20LoadedTorsoBackCandidate.inl').write_text('\n'.join(lines)+'\n')
if __name__=='__main__':main()

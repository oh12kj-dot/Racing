"""Reconstruct actual logged DB11 torso and relieve only the measured upper backrest."""
from road_db11_smooth_transition import *
from road_knee_clearance import parse_pose

def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[11];_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.11.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;prof=load_profile(base,11);h=np.array([-21.,-37.,40.35]);S=rot_y(0.);C=f['wheel']+np.array([-2.,0.,0.]);f=dict(f);f['wheel']=C;p0=test_candidate(f,parts,m,prof,{'pelvis_cm':h.tolist(),'recline_deg':0.},geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 src=(root/'ue/Source/RaceSpectator/RoadDb11MoldedSeat.inl').read_text();mount=(root/'ue/Source/RaceSpectator/RoadDb11MoldedSeatMounts.inl').read_text();old=read_grid(src,'Db11MoldedBack');nr,nc=old.shape[:2];V,I=closed_grid(old,[-1,0,0],3.1);back=V[I];v,i=closed_grid(read_grid(src,'Db11MoldedHead'),[-1,0,0],3.5);head=v[i];bridge=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'Db11MoldedUpperBridgeTriangles\[\]=\{(.*?)\};',mount,re.S)[1])]).reshape(-1,3,3);full=np.concatenate([back,head,bridge]);oldhash=TriangleHash(full,3.);print('seat triangle groups',len(back),len(head),len(bridge),len(full),flush=True);traces=[];results=[]
 for n in ('neutral','brake','turn'):
  log=(p/f'runtime-road-db11-civic-gtr-charger/cockpit.txt.db11-{n}').read_text();Q,act,err=parse_pose(log,r);pitch=float(re.search(r'inertial_pitch_deg=('+NUM+r')',log)[1]);ly=float(re.search(r'load_y=('+NUM+r')',log)[1]);roll=float(np.clip(-ly*.12,-1.8,1.8));B=rot_y(-pitch)@axis_rot([1.,0.,0.],-roll)@S;pivot=h+S@r['spine_lower'];up=lambda n:pivot+B@(r[n]-r['spine_lower']);err_root=float(np.linalg.norm(up('clavicle_R')-act['clavicle_R'][1]));ps=dict(p0)
  for key in ('spine_lower','spine_upper','chest'):ps[key]=(B,up(key))
  ps['neck']=(np.eye(3),up('neck'));ps['head']=(np.eye(3),up('neck')+r['head']-r['neck']);ps.update(act)
  for side in ('R','L'):
   for key,z in prof[side]['wheel_local_joints'].items():
    if key!='hand_'+side:ps[key]=(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm']))
  v=deform_skin(m,ps);tri=m.triangles[~np.any(np.isin(dom[m.triangles],['neck','head']),axis=1)];t=v[tri];hit=oldhash.intersection_pairs(t);ii=np.unique(hit[:,0]);u,ct=np.unique(dom[tri[ii]],return_counts=True);bounds=[t[ii].reshape(-1,3).min(0).tolist(),t[ii].reshape(-1,3).max(0).tolist()] if len(ii) else [];rec=dict(event=n,reference_error=err,clavicle_root_error=err_root,count=len(hit),bounds=bounds,components=[len(TriangleHash(q,3.).intersection_pairs(t)) for q in (back,head,bridge)],bones={str(k):int(x) for k,x in zip(u,ct)},foot_L=act['foot_L'][1].tolist());print(rec,flush=True);results.append(rec);traces.append(t)
 if results[-1]['count']!=35 or results[-1]['clavicle_root_error']>.05:raise ValueError('exact observed collision not reproduced; no correction')
 g=old.copy();alltri=np.concatenate(traces);body=TriangleHash(alltri,3.);flat=g.reshape(-1,3);ray=TriangleHash(alltri[:,:,[2,1,0]],3.)
 for repeat in range(5):
  v,i=closed_grid(g,[-1,0,0],3.1);hits=body.intersection_pairs(v[i]);print('loaded back',repeat,len(hits),flush=True)
  if not len(hits):break
  js=np.unique(i[np.unique(hits[:,0])].ravel()%(nr*nc));updates=[]
  for j in js:
   x,y,z=flat[j];hh=[a for a in ray.vertical_hits(z,y) if x-3.<a<x+8.];cap=min(hh)-.08 if hh else x-.20;updates.append((j,min(x-.10,max(x-.40,cap))))
  for j,cap in updates:flat[j,0]=cap
 g=lower_lipschitz(g,0,1.10);v,i=closed_grid(g,[-1,0,0],3.1);new=v[i];cand=TriangleHash(np.concatenate([new,head,bridge]),3.);delta=old[:,:,0]-g[:,:,0];st=np.load(p/'road-db11-operator-static-skins.npy',mmap_mode='r');legs=np.load(p/'road-db11-transfer-seat-leg-skins.npy');hard=TriangleHash(merged(parts,(1,2,3)),5.);proof=dict(before=results,after=[len(cand.intersection_pairs(t)) for t in traces],max_retreat_cm=float(delta.max()),moved_vertices=int((delta>.00001).sum()),hard=len(hard.intersection_pairs(new)),static=[len(cand.intersection_pairs(s)) for s in st],transfer=[len(cand.intersection_pairs(s)) for s in legs],support_before=[support(s,back,h,'Back') for s in st],support_after=[support(s,new,h,'Back') for s in st]);print({k:v for k,v in proof.items() if not k.startswith('support')},flush=True);(p/'road-db11-actual-loaded-back-proof.json').write_text(json.dumps(proof,indent=2))
 if any(proof['after']+proof['static']+proof['transfer']) or proof['hard'] or proof['max_retreat_cm']>.8:return
 text='\n'+'\n'.join('    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in g.reshape(-1,3))+'\n';src=re.sub(r'(Db11MoldedBackSurface\[\]=\{).*?(\};)',lambda m:m[1]+text+m[2],src,count=1,flags=re.S);(p/'RoadDb11MoldedSeatLoadedCandidate.inl').write_text(src)
if __name__=='__main__':main()

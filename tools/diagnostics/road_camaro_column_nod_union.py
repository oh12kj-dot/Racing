"""Camaro measured column candidate: exact pose union and natural nod screen."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[10];rest=m.rest;wp=load_profile(rf,10);kp=json.loads((rf/'exact-glove-v17-camaro-knob-reuse.json').read_text())['knob_local_joints'];_,parts=load_export(rf/'cockpit.txt.fit-export.10.bin');c=next(x for x in json.loads((p/'road-roof-seat-audit-v2.json').read_text()) if x['family']==10)['best'][1];_,_,h,neutral=test_candidate(f,parts,m,wp,c,geometry_only=True)
 s=(root/'ue/Source/RaceSpectator/RoadCamaroLowSeat.inl').read_text()
 def grid(key):
  nr,nc=map(int,re.search(r'Camaro'+key+r'Rows=(\d+), Camaro'+key+r'Cols=(\d+)',s).groups());return np.array([list(map(float,g)) for g in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'Camaro'+key+r'Surface\[\]=\{(.*?)\};',s,re.S)[1])]).reshape(nr,nc,3)
 hard=TriangleHash(merged(parts,(1,2,3)),cell=5.);g0=grid('Back');g1=grid('Cushion');v0,i0=closed_grid(g0,[-1,0,0],2.2);v1,i1=closed_grid(g1,[0,0,-1],2.);back=TriangleHash(v0[i0],5.);cush=TriangleHash(v1[i1],5.)
 wheel_local=(parts[7]-f['wheel'])@rot_y(14.);knob_local=parts[8]-f['selector'];rows=json.loads((p/'camaro-column-reach-audit.json').read_text());cand=next(x for x in rows if x['pass_ik']);dx,dz,lean=[cand[k] for k in ('dx','dz','lean')];results=[];poses=[];allv=[];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];heads=m.triangles[np.any(dom[m.triangles]=='head',axis=1)];headids,hix=np.unique(heads,return_inverse=True);hix=hix.reshape(-1,3)
 for row in [cand['tests'][0],cand['tests'][1],cand['tests'][2],next(t for t in cand['tests'] if t['gate']==[-2.7,-4.1])]:
  gate=row['gate'];roll=row['roll'];B=rot_y(lean if gate is not None else 0.);hp=h+rest['spine_lower']-B@rest['spine_lower'];ps=dict(neutral);upper=lambda n:hp+B@rest[n]
  for n in ('spine_lower','spine_upper','chest'):ps[n]=(B,upper(n))
  ps['neck']=(np.eye(3),upper('neck'));ps['head']=(np.eye(3),upper('neck')+rest['head']-rest['neck'])
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);C=f['wheel']+np.array([dx,0.,dz]);KQ=np.eye(3);KC=f['selector']
  if gate is not None:
   base=np.array([1.1,0.,-10.]);u=np.array([gate[0]-1.1,gate[1],0.]);u[2]=np.sqrt(max(0.,np.dot(base,base)-np.dot(u,u)));KQ=align(-base,u);KC=f['selector']+base+u
  for side in ('R','L'):
   if gate is not None and side=='L':j,q,g=kp,KQ,KC
   else:j,q,g=wp[side]['wheel_local_joints'],Q,C
   grip={n:(q@np.asarray(v['rotation_from_reference']),g+q@np.asarray(v['position_cm'])) for n,v in j.items()};wr,w=grip['hand_'+side];choices=[]
   for pro in (0.,5.,8.):
    if pro>5 and (gate is None or side!='L'):continue
    for pole in (-.45,-.2,.12):
     a=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
     if a is not None:choices.append(a)
   if not choices:raise ValueError('arm')
   a=min(choices,key=lambda x:x[1]);ps.update(a[0]);ps.update(grip)
  nod=[]
  for pitch in ([0,5,10,15,20,-10] if gate is not None else [0]):
   p0=dict(ps);R=rot_y(pitch);n=upper('neck');p0['neck']=(R,n);p0['head']=(R,n+R@(rest['head']-rest['neck']));ht=skin_subset(m,headids,p0)[hix];hits=len(hard.intersection_pairs(ht));nod.append(dict(pitch=pitch,head_hard=hits))
  print('nod',roll,gate,nod,flush=True)
  best=next((x for x in nod if x['head_hard']==0),None)
  if best is None:results.append(dict(roll=roll,gate=gate,nod=nod,status='head not clear'));continue
  R=rot_y(best['pitch']);n=upper('neck');ps['neck']=(R,n);ps['head']=(R,n+R@(rest['head']-rest['neck']));v=deform_skin(m,ps);tri=v[m.triangles];wc=wheel_local@Q.T+C;kc=knob_local@KQ.T+KC;counts={k:len(g.intersection_pairs(tri)) for k,g in [('hard',hard),('back',back),('cushion',cush),('knob',TriangleHash(kc,5.))]};wpairs=TriangleHash(wc,5.).intersection_pairs(tri);counts['wheel']=len(wpairs);bone={} 
  if len(wpairs): u0,n0=np.unique(dom[m.triangles[np.unique(wpairs[:,0])]],return_counts=True);bone={str(k):int(v) for k,v in zip(u0,n0)}
  print('counts',counts,'wheel bone',bone,flush=True);results.append(dict(roll=roll,gate=gate,nod=nod,selected=best,counts=counts,wheel_bones=bone));poses.append(tri);allv.append(v)
 # One exact source local back contour against all accepted static torso poses.
 tr=np.concatenate(poses);body=TriangleHash(tr,3.);g=g0.copy()
 for n in range(3):
  v,i=closed_grid(g,[-1,0,0],2.2);pairs=body.intersection_pairs(v[i])
  if not len(pairs):break
  flat=g.reshape(-1,3);count=len(flat)
  for sf,bf in pairs:
   lim=float(tr[bf,:,0].min())-.12
   for j in i[sf]%count:
    if flat[j,0]>lim:flat[j,0]=lim
  print('back union correction',n,len(pairs),flush=True)
 vv,ix=closed_grid(g,[-1,0,0],2.2);tt=vv[ix];delta=g0[:,:,0]-g[:,:,0];idx=np.unravel_index(np.argmax(delta),delta.shape);surface=TriangleHash(tt,3.);original=TriangleHash(v0[i0],3.);central=[];supported=[]
 for v in allv:
  sel=(np.abs(v[:,1]-h[1])<=13.)&(v[:,0]<h[0]-5.)&np.isin(dom,['pelvis','spine_lower','spine_upper','chest']);points=v[sel]
  def gaps_for(hash0,t0):
   gaps=[]
   for x in points:
    near=hash0.query(x-2.,x+2.)
    if len(near):gaps.append(float(point_surface_dist(x[None,:],t0[near])[0]))
   return dict(near=sum(q<=.3 for q in gaps),min_gap=min(gaps,default=99.),count=len(points))
  central.append(dict(before=gaps_for(original,v0[i0]),after=gaps_for(surface,tt)))
 summary=dict(body_crosses=len(body.intersection_pairs(tt)),hard_crosses=len(hard.intersection_pairs(tt)),max_retreat_cm=float(delta[idx]),max_retreat_original=g0[idx].tolist(),max_retreat_after=g[idx].tolist(),moved_vertices=int(np.sum(delta>.01)),central_max_retreat=float(delta[np.abs(g0[:,:,1]-h[1])<=13.].max()),central_contact=central);print(summary,flush=True)
 with (p/'camaro-column-nod-union-support-audit.json').open('x') as o:json.dump(dict(candidate=cand,results=results,back_union=summary),o,indent=2)
if __name__=='__main__':main()

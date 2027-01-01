"""GT-R actual RFIT pedal faces, true floor and current calibrated seat/wheel.
No source/geometry modification: solve grounded operator at fixed hip and adult limbs.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_exact_pedal_face_fit import nominal
from road_gtr_operator_full_static import readgrids
from road_knee_clearance import parse_pose
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');wp=p/'runtime-road-v2-fit-export-null';cp=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(cp/'cockpit.txt.fit-export.06.bin');_,old=load_export(wp/'cockpit.txt.fit-export.06.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[6];H=np.array([-18.,-38.,44.0355]);C=np.array([31.,-38.,83.3]);originalC=np.array([33.,-38.,83.3]);wl=(parts[7]-originalC)@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14)@axis_rot([1,0,0],a)).T+C,2.5) for a in [-36.72255,0.,36.72255]];hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);seats=readgrids(p)
 # Replace only the current approved revised back and bridge.
 src=(p/'RoadGtrOperatorMoldedBack.inl').read_text();nr,nc=map(int,re.search(r'GtrMoldedBackRows=(\d+), GtrMoldedBackCols=(\d+)',src).groups());g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'GtrMoldedBackSurface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0],4.);seats['Back']=v[i];src=(p/'RoadGtrOperatorUpperBridge.inl').read_text();seats['UpperBridge']=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',src)]).reshape(-1,3,3);seat=TriangleHash(np.concatenate(list(seats.values())),3.)
 skins=np.load(p/'road-gtr-new-operator-static-skins.npy');ui=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))])*m.weights,axis=1)>.9999;um=np.all(ui[m.triangles],axis=1);upper=[TriangleHash(s[um],2.5) for s in skins]
 _,actual,_=parse_pose((p/'runtime-road-seat-exact-skin/cockpit.txt.skin-export-gtr-neutral').read_text(),rest);actual_park=actual['foot_R'][1];print('actual park',actual_park,'floor table',f['floor'],'source equal pedal',[np.array_equal(parts[k],old[k]) for k in (10,11)],flush=True)
 rel={s:m.vertices[dom=='foot_'+s]-rest['foot_'+s] for s in ('R','L')};tr={};vv={}
 for side in ('R','L'):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);tr[side]=(ii,ix.reshape(-1,3));boottri=m.triangles[np.all(dom[m.triangles]==c,axis=1)];ii,ix=np.unique(boottri,return_inverse=True);vv[side]=(m.vertices[ii]-rest[c],ix.reshape(-1,3))
 def leg(side,A,theta):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=actual[a][1];sol=chain(hip,A,np.array([0.,-.12 if side=='R' else .12,1.]),43.5,43.)
  if sol is None:return None
  k,ang=sol;k=hip+axis_rot(unit(A-hip),theta)@(k-hip);pose={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],A-k),k),c:(np.eye(3),A)};ii,ix=tr[side];t=skin_subset(m,ii,pose)[ix];return t,ang
 def floor_support(side,A):
  r=rel[side];heel=r[(r[:,0]<8)&(r[:,2]<r[:,2].min()+1.2)];zs=[];heights=[]
  for a in heel:
   z=floor.vertical_hits(A[0]+a[0],A[1]+a[1]);z=z[(z>19)&(z<30)]
   if len(z):zs.append(float(z.max()));heights.append(float(A[2]+a[2]-z.max()))
  return dict(samples=len(heights),expected=len(heel),gap_min=min(heights,default=-99.),gap_max=max(heights,default=99.),near=sum(0<=x<=.30 for x in heights),floor_min=min(zs,default=-99.),floor_max=max(zs,default=99.))
 def hit(g,t):
  lo=g.lo.min(0);hi=g.hi.max(0);sel=np.all(t.max(1)>=lo,axis=1)&np.all(t.min(1)<=hi,axis=1);return len(g.intersection_pairs(t[sel]))
 def geom(t):return dict(hard=hit(hard,t),seat=hit(seat,t),wheel=[hit(w,t) for w in wheels],upper=[hit(u,t) for u in upper])
 def nok(x):return x['hard']+x['seat']+sum(x['wheel'])+sum(x['upper'])
 def groundok(q):return q['samples']>=.8*q['expected'] and q['gap_min']>=0. and q['near']>0
 data=json.loads((wp/'exact-road-pedal-travel-priority-v17.json').read_text());gtr=next(x for x in data['results'] if x['family_id']==6);P={x['pedal']:x for x in gtr['pedals']};checks={};stages=[]
 if '--locate' in __import__('sys').argv:
  from road_molded_seat import pair_relief
  A=np.asarray(P[1]['full']['ankle_cm']);t,ang=leg('L',A,0.);ii,ix=tr['L'];hits=[]
  for name,source in seats.items():
   q=TriangleHash(source,3.).intersection_pairs(t)
   for a,b in q:
    vv=t[a];ss=source[b];d=pair_relief(ss,vv,2) if name=='Cushion' else pair_relief(ss,vv,0);ids=ii[ix[a]];hits.append(dict(part=name,skin_tri=int(a),seat_tri=int(b),skin=vv.tolist(),seat=ss.tolist(),bones=dom[ids].tolist(),projected_depth_cm=d))
  print(hits,flush=True);(p/'road-gtr-brake-seat-local-contact.json').write_text(json.dumps(hits,indent=2));return
 if '--coupled' in __import__('sys').argv:
  from road_molded_seat import pair_relief,load_skin
  gsrc=(p/'RoadGtrMoldedSeatCandidate.inl').read_text();tag='GtrMoldedCushion';nr,nc=map(int,re.search(tag+r'Rows=(\d+), '+tag+r'Cols=(\d+)',gsrc).groups());g=np.array([list(map(float,q)) for q in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(tag+r'Surface\[\]=\{(.*?)\};',gsrc,re.S)[1])]).reshape(nr,nc,3);v,ix=closed_grid(g,[0,0,-1],2.5);mesh=v[ix];assert np.array_equal(mesh,seats['Cushion']);A=np.asarray(P[1]['full']['ankle_cm']);t,ang=leg('L',A,0.);pairs=TriangleHash(mesh,3.).intersection_pairs(t);assert len(pairs)==1
  local=np.zeros(nr*nc)
  # One rectangular cell, both exact constituent faces, not a repeated
  # projection of only one triangular half. Last proof showed the second
  # half contacts identical thigh face at 95/100 percent pressure.
  for pr in (.95,1.):
   A=(1-pr)*np.asarray(P[1]['neutral']['ankle_cm'])+pr*np.asarray(P[1]['full']['ankle_cm']);tt,_=leg('L',A,0.)
   for a,b in ((4849,2432),(4849,2433)):
    d=pair_relief(mesh[b],tt[a],2)+.06
    for i in ix[b]%(nr*nc):local[i]=max(local[i],d)
  assert local.max()<.3;delta=local.reshape(nr,nc);pp=np.pad(delta,1,mode='edge');sm=(pp[:-2,1:-1]+pp[2:,1:-1]+pp[1:-1,:-2]+pp[1:-1,2:])/4;delta=np.maximum(delta,.5*sm);g[:,:,2]-=delta;v,ix=closed_grid(g,[0,0,-1],2.5);mesh=v[ix];ch=TriangleHash(mesh,3.);oldmesh=seats['Cushion'];seats['Cushion']=mesh;seat=TriangleHash(np.concatenate(list(seats.values())),3.)
  live=[load_skin(f0) for f0 in sorted((p/'runtime-road-seat-exact-skin').glob('cockpit.txt.skin-export-gtr-*.bin'))];states=[*live,*skins];defects=[hit(ch,s) for s in states];hard_cushion=hit(hard,mesh);changed=np.nonzero(delta);bounds=[g[changed].min(0).tolist(),g[changed].max(0).tolist()]
  if '--local-after' in __import__('sys').argv:
   hits=[]
   for pr in (.95,1.):
    A=(1-pr)*np.asarray(P[1]['neutral']['ankle_cm'])+pr*np.asarray(P[1]['full']['ankle_cm']);t,ang=leg('L',A,0.)
    for name,source in seats.items():
     q=TriangleHash(source,3.).intersection_pairs(t)
     for a,b in q:
      vv=t[a];ss=source[b];depth=pair_relief(ss,vv,2 if name=='Cushion' else 0);hits.append(dict(pressure=pr,part=name,seat_tri=int(b),skin_tri=int(a),depth_cm=depth,seat=ss.tolist(),skin=vv.tolist()))
   print('after',hits,flush=True);(p/'road-gtr-pedal-residual-contact.json').write_text(json.dumps(hits,indent=2));return
  # Preserve exact central load support; calculate polygon area of skin faces
  # whose vertices remain within .3 cm, before and after local correction.
  def support(s,tri):
   v,i=np.unique(s.reshape(-1,3),axis=0,return_inverse=True);i=i.reshape(-1,3);sel=(abs(v[:,1]+38)<=13)&(v[:,2]<H[2])&(v[:,0]>H[0]-15)&(v[:,0]<H[0]+23);h=TriangleHash(tri,3.);near=np.zeros(len(v),dtype=bool)
   for j in np.where(sel)[0]:
    q=v[j];k=h.query(q-2,q+2)
    if len(k):near[j]=float(point_surface_dist(q[None,:],tri[k])[0])<=.3
   t=v[i[np.all(near[i],axis=1)]];return float(np.linalg.norm(np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]),axis=1).sum()/2.) if len(t) else 0.
  supports=[[support(s,oldmesh),support(s,mesh)] for s in live];proof=dict(local_max_relief_cm=float(delta.max()),changed_grid_nodes=int(np.count_nonzero(delta)),bounds=bounds,prior_body=defects,hard_cushion=hard_cushion,actual_support_before_after_cm2=supports);print('Relief',proof,flush=True)
  parkA=np.array([46.201,-58.7,28.36144528831164]);parkT,parkAngle=leg('R',parkA,0.);parkH=TriangleHash(parkT,2.5);parkRec=geom(parkT);parkRec.update(floor=floor_support('R',parkA),ankle=parkA.tolist(),theta=0.,angle=parkAngle);print('Park',parkRec,flush=True)
  op={};faces={};hashes={};src={};angles={};pivots={};masks={}
  bootv,bootix=vv['L'];
  for k in (1,2):
   centre,half,pivot=nominal(f,k);source=parts[9+k];src[k]=source;pivots[k]=pivot;angles[k]=8. if centre[2]>pivot[2] else -12.;c=source.mean(1);masks[k]=(abs(c[:,1]-centre[1])<=half[1]+.7)&(abs(c[:,2]-centre[2])<=half[2]+.7)
  def operator(k,pr):
   key=(k,round(pr,4))
   if key not in op:
    a=pivots[k]+(src[k]-pivots[k])@rot_y(angles[k]*pr).T;op[key]=a;faces[key]=a[masks[k]];hashes[key]=TriangleHash(a,2.)
   return faces[key],hashes[key]
  def anchor(k,t):return (1.-t)*np.asarray(P[k]['neutral']['ankle_cm'])+t*np.asarray(P[k]['full']['ankle_cm'])
  def assess(A,b,g,active=None):
   t,ang=leg('L',A,0.);r=geom(t);r.update(floor=floor_support('L',A),ankle=A.tolist(),angle=ang,interleg=hit(parkH,t));boot=(bootv+A)[bootix];r['pedals']={}
   for k,pr in ((1,b),(2,g)):
    face,h=operator(k,pr);r['pedals'][str(k)]=dict(cross=hit(h,boot),gap=float(point_surface_dist(rel['L']+A,face).min()))
   r['pass']=bool(nok(r)==0 and r['interleg']==0 and groundok(r['floor']) and not any(x['cross'] for x in r['pedals'].values()) and (active is None or r['pedals'][str(active)]['gap']<=.30));return r
  active=[];transfer=[]
  for k in (1,2):
   for pr in np.linspace(0.,1.,21):
    r=assess(anchor(k,pr),pr if k==1 else 0.,pr if k==2 else 0.,k);r.update(pedal=k,pressure=float(pr));active.append(r)
   print('Active',k,'pass',sum(r['pass'] for r in active if r['pedal']==k),'/21',flush=True)
  # Three independent recorded pressure endpoint pairs, heel retained and
  # longitudinal withdrawal before lateral crossing (same causal path as R8).
  safe=min(anchor(1,0.)[0],anchor(2,0.)[0])-.75;smooth=lambda t:np.clip(t,0.,1.)**2*(3.-2.*np.clip(t,0.,1.))
  for b,gp in ((0.,0.),(1.,0.),(0.,1.)):
   B=anchor(1,b);G=anchor(2,gp)
   for u in np.linspace(0.,1.,21):
    x=G[0]+(safe-G[0])*smooth(u/.25) if u<.25 else safe+(B[0]-safe)*smooth((u-.75)/.25) if u>.75 else safe;y=G[1]+(B[1]-G[1])*smooth((u-.25)/.5);A=np.array([x,y,G[2]-.02*np.sin(np.pi*u)]);r=assess(A,b,gp,2 if u==0 else 1 if u==1 else None);r.update(brake=b,gas=gp,progress=float(u));transfer.append(r)
   print('Transfer',b,gp,'pass',sum(r['pass'] for r in transfer if r['brake']==b and r['gas']==gp),'/21',flush=True)
  proof.update(park=parkRec,active=active,transfer=transfer,safe_X=float(safe),pass_all=not(any(defects) or hard_cushion or nok(parkRec)) and all(r['pass'] for r in active+transfer));(p/'road-gtr-pedal-local-coupled-proof.json').write_text(json.dumps(proof,indent=2));print('FINAL',proof['pass_all'],'active',sum(r['pass'] for r in active),'transfer',sum(r['pass'] for r in transfer),flush=True)
  if not proof['pass_all']:return
  n,k=g.shape[:2]
  # g is overwritten by pressure? Preserve grid in variable from surface above.
  lines=['// Exact local GT-R left thigh contact relief; replace only GtrMoldedCushion.',f'static constexpr int32 GtrMoldedCushionRows={nr}, GtrMoldedCushionCols={nc};','static constexpr double GtrMoldedCushionThickness=2.5;','static const FVector GtrMoldedCushionDirection=FVector(0,0,-1);','static const FVector GtrMoldedCushionSurface[]={']+['    FVector('+','.join(f'{z:.7f}' for z in q)+'),' for q in g.reshape(-1,3)]+['};'];(p/'RoadGtrPedalCushionLocal.inl').write_text('\n'.join(lines)+'\n');return
 # Old exact neutral/full contact anchor proof, verify current RFIT face bytes
 # and actual parked heel floor. Do not move actual pedal/hub, only ankle.
 for k in (1,2):
  for t0 in (0.,1.):
   ep=P[k]['neutral' if t0==0 else 'full'];A=np.asarray(ep['ankle_cm']);q=floor_support('L',A);rows=[]
   for theta in (0.,2.,5.):
    item=leg('L',A,theta)
    if item is None:continue
    t,ang=item;r=geom(t);r.update(theta=theta,knee_angle=ang);rows.append((r,t))
   rows.sort(key=lambda z:(nok(z[0]),abs(z[0]['theta'])));checks[(k,t0)]=(A,q,rows);print('Active endpoint',k,t0,A.tolist(),q, [r for r,t in rows],flush=True)
 # Park on actual flat carpet, no fictional clutch. Current dead pedal can be
 # retained as inactive footrest; don't claim left contact if boot below it.
 parkopts=[]
 for x in (actual_park[0],actual_park[0]-2.):
  for y in (actual_park[1],-56.,-54.):
   A=np.array([x,y,29.652634218280795]);q=floor_support('R',A)
   if q['samples']>=.8*q['expected']: A[2]-=q['gap_min']-.12;q=floor_support('R',A)
   print('Park floor',A.tolist(),q,flush=True)
   if not groundok(q):continue
   for theta in (0.,5.,10.):
    item=leg('R',A,theta)
    if item is None:continue
    t,ang=item;r=geom(t)
    if nok(r):continue
    r.update(ankle=A.tolist(),theta=theta,knee_angle=ang,floor=q);hh=TriangleHash(t,2.5);r['endpoint_interleg']=[min(len(hh.intersection_pairs(tt)) for a,tt in rs if not nok(a)) if any(not nok(a) for a,tt in rs) else 999 for A0,q0,rs in checks.values()];parkopts.append((r,t))
 parkopts.sort(key=lambda z:(sum(z[0]['endpoint_interleg']),abs(z[0]['ankle'][0]-actual_park[0])+abs(z[0]['ankle'][1]-actual_park[1]),abs(z[0]['theta'])));print('Park candidates',[(r['ankle'],r['theta'],r['endpoint_interleg']) for r,t in parkopts[:5]],flush=True)
 proof=dict(source_parts_equal={str(k):bool(np.array_equal(parts[k],old[k])) for k in (10,11)},actual_park=actual_park.tolist(),active={str(k):dict(ankle=A.tolist(),floor=q,options=[r for r,t in rs]) for k,(A,q,rs) in checks.items()},park=[r for r,t in parkopts],limitations='Static current exact RFIT, fixed adult hips, current seat/steering and reconstructed upper body, not runtime. Floor uses actual RFIT rays.')
 (p/'road-gtr-grounded-pedal-endpoints-proof.json').write_text(json.dumps(proof,indent=2));
 if not parkopts or sum(parkopts[0][0]['endpoint_interleg']):return
if __name__=='__main__':main()

"""ZR1 source-wall compact mounted module, bounded exact counterexample.
GM genuine 84963780 lists 220mm overall assembly length; OEM XYZ unavailable.
Candidate dimensions modeled against RFIT wall, floor and unchanged adult/wheel/seat.
"""
from road_supra_mounted_pedals import plate,box,rod,boot_geom,ray_first_x
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_camaro_lowseat import closed_grid

def main():
 p=Path('target/driver-redesign-20261229');rf=p/'runtime-road-v2-fit-export-null';f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');H=np.array([-22.,-35.,42.85]);rest=m.rest
 trim=np.load(p/'zr1-trim-profile-fit-part2.npy');hard=TriangleHash(np.concatenate([parts[1],trim,parts[3]]),4.);floor=TriangleHash(parts[2],3.);toe=trim[trim[:,:,0].min(1)>85.]
 C=f['wheel'];wl=(parts[7]-C)@rot_y(14.);V=np.load(p/'zr1-fullbody-lower-clock-skins.npy');names=np.array(m.names);lw=np.sum(np.isin(names[m.joints],['thigh_L','shin_L','foot_L'])*m.weights,axis=1);lt=m.triangles[np.any(lw[m.triangles]>1e-6,axis=1)];ids,ix=np.unique(lt,return_inverse=True);ix=ix.reshape(-1,3);upper=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))])*m.weights,axis=1);ut=m.triangles[np.all(upper[m.triangles]>.9999,axis=1)]
 wp=json.loads((rf/'exact-glove-v17-zr1-lower-clock-reach.json').read_text())['hands'];base=test_candidate(f,parts,m,wp,dict(pelvis_cm=H.tolist(),recline_deg=15.),geometry_only=True)[3]
 # The production C8 has two hanging/source-wall modules. GM catalog
 # dimensions constrain overall modeled compact accelerator module height,
 # but not the exact OEM pad face position, pivot or shaft.
 spec={};fixed=[]
 for k,y in ((1,-39.),(2,-31.)):
  # Source cowl ray~95.1; pivot at91, ~4cm max bracket reach. Depth
  # and height derive from a compact diagonal pedal and true floor.
  c=np.array([78.,y,34.5 if k==1 else 34.]);pv=np.array([91.,y,47.]);half=(2.75,3.4 if k==1 else 5.1,.70)
  pad,face,N=plate(c,half,0.);moving=np.concatenate([pad,rod(pv,c+N*half[2],.48)])
  spec[k]=dict(c=c,pv=pv,moving=moving,face=face)
  for s in (-1,1):
   yy=np.sort(y+s*np.array([.75,1.55]));zz=[46.25,47.75];pts=np.array([[0.,a,b]for a in np.linspace(*yy,3)for b in np.linspace(*zz,3)]);end=ray_first_x(pts,toe).min()-.04
   fixed.append(box([90.9,yy[0],zz[0]],[end,yy[1],zz[1]]))
 fh=TriangleHash(np.concatenate(fixed),3.);rel,tv,bi=boot_geom(m,'L')
 src=(p/'RoadZR1MoldedSeatCandidate.inl').read_text();seats=[]
 for k,d,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+k;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);vv,ii=closed_grid(g,d,t);seats.append(vv[ii])
 seats.append(np.load(p/'zr1-seat-support-triangles.npy'));seat=TriangleHash(np.concatenate(seats),3.)
 # Broad original-style inclined deadrest must align with compact module
 # and actual carpet. Left parked ankle x55.36, not old x47; true heel support.
 park=json.loads((p/'zr1-deadpedal-static-screen.json').read_text());pitch=15.;theta=10.;x,y=55.36,-52.;parkrel,parktv,parkbi=boot_geom(m,'R');R=rot_y(-pitch);rv=parkrel@R.T
 def floorz(x,y):
  z=floor.vertical_hits(x,y);z=z[(z>=24)&(z<=30)];return float(z.max())if len(z)else np.nan
 heels=rv[(parkrel[:,0]<8)&(parkrel[:,2]<parkrel[:,2].min()+1.2)];zs=np.array([floorz(x+q[0],y+q[1])-q[2]for q in heels]);A=np.array([x,y,float(np.nanmax(zs)+.10)]);parkboot=(parktv@R.T+A)[parkbi];hp=H+rest['thigh_R'];kn,knee_park=chain(hp,A,np.array([0,-.12,1.]),43.5,43.);kn=hp+axis_rot(unit(A-hp),theta)@(kn-hp);base.update({'thigh_R':(align(rest['shin_R']-rest['thigh_R'],kn-hp),hp),'shin_R':(align(rest['foot_R']-rest['shin_R'],A-kn),kn),'foot_R':(R,A)})
 wr=np.sum(np.isin(names[m.joints],['thigh_R','shin_R','foot_R'])*m.weights,axis=1);rt=m.triangles[np.all(wr[m.triangles]>.9999,axis=1)];parkleg=TriangleHash(deform_skin(m,base)[rt],2.5)
 bv=rv+A;slope=np.tan(np.radians(pitch));x0,x1=x+6.,x+18.;y0,y1=y-4.5,y+4.5;v=bv[(bv[:,0]>=x0)&(bv[:,0]<=x1)&(bv[:,1]>=y0)&(bv[:,1]<=y1)];z0=float(np.min(v[:,2]-slope*(v[:,0]-x0))-.08);z1=z0+slope*(x1-x0)
 top=np.array([[x0,y0,z0],[x0,y1,z0],[x1,y0,z1],[x1,y1,z1]]);fs=[floorz(xx,yy)for xx in np.linspace(x0,x1,5)for yy in np.linspace(y0,y1,5)];b0=float(np.nanmax(fs)+.03)
 if z0<b0:raise ValueError(f'new deadrest below floor {z0} < {b0}')
 bot=top.copy();bot[:,2]=b0;dtri=np.concatenate([top,bot])[[[0,2,1],[1,2,3],[4,5,6],[5,7,6],[0,1,4],[4,1,5],[1,3,5],[5,3,7],[3,2,7],[7,2,6],[2,0,6],[6,0,4]]];dead=TriangleHash(dtri,2.5)
 # Actual floor-supported feet at all four corners, no arbitrary suspension.
 drmount=[]
 for xx in (x0+.5,x1-.5):
  for yy in (y0+.5,y1-.5):
   fs0=[floorz(a,b)for a in np.linspace(xx-.3,xx+.3,3)for b in np.linspace(yy-.3,yy+.3,3)];zbase=float(np.nanmax(fs0)+.02)
   if zbase<b0:drmount.append(box([xx-.3,yy-.3,zbase],[xx+.3,yy+.3,b0]))
 if drmount:dead=TriangleHash(np.concatenate([dtri,*drmount]),2.5)
 park_proof=dict(ankle=A.tolist(),pitch=pitch,theta=theta,knee=float(knee_park),heel_min=float(A[2]-np.nanmax(zs)),face_gap=float(point_surface_dist(bv,top[[[0,2,1],[1,2,3]]]).min()),park_cross=len(dead.intersection_pairs(parkboot)),hard_cross=len(hard.intersection_pairs(dead.triangles)),top=top.tolist(),base=b0,mounts=len(drmount))
 print('park',park_proof,flush=True)
 if park_proof['park_cross']or park_proof['hard_cross']or park_proof['face_gap']>.3:raise ValueError('new deadrest support invalid')
 wheels=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+C,2.5)for a in(-30.,0.,30.)];arms=[TriangleHash(V[i*4][ut],2.5)for i in range(3)]
 def op(k,t):
  v=spec[k];Q=rot_y(-12.*t);return (v['moving']-v['pv'])@Q.T+v['pv'],(v['face']-v['pv'])@Q.T+v['pv']
 def heel(v,x,y):
  pts=v[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];zs=[]
  for pt in pts:
   q=floor.vertical_hits(x+pt[0],y+pt[1]);q=q[(q>=24)&(q<=30)]
   if len(q):zs.append(float(max(q)-pt[2]))
  return (max(zs)+.10,len(zs))if zs else(None,0)
 rows=[];skins=[]
 for k in (2,1):
  for t in (0.,1.):
   s=spec[k];mesh,face=op(k,t);adj,_=op(3-k,0.);opg=TriangleHash(mesh,2.5);adjg=TriangleHash(adj,2.5);y=s['c'][1];xx=55.;v=rel
   for i in range(3):
    z,n=heel(v,xx,y)
    if z is None:break
    vv=v+np.array([0.,y,z]);fr=v[:,0]>v[:,0].max()-6.;x=ray_first_x(vv[fr],face);good=np.isfinite(x)
    if not good.any():z=None;break
    xx=float(np.min(x[good]-vv[fr,0][good]))-.08
   if z is None:rows.append(dict(pedal=k,t=t,reject='no heel / face ray'));break
   A=np.array([xx,y,z]);boot=(tv+A)[bi];b=H+rest['thigh_L'];sol=chain(b,A,np.array([0,.12,1.]),43.5,43.)
   if sol is None:rows.append(dict(pedal=k,t=t,ankle=A.tolist(),reject='reach'));break
   kn,angle=sol;theta=-20. if k==2 else -25.;kn=b+axis_rot(unit(A-b),theta)@(kn-b);ps=dict(base);ps.update({'thigh_L':(align(rest['shin_L']-rest['thigh_L'],kn-b),b),'shin_L':(align(rest['foot_L']-rest['shin_L'],A-kn),kn),'foot_L':(np.eye(3),A)})
   body=skin_subset(m,ids,ps)[ix];g=float(point_surface_dist(v+A,face).min())
   r=dict(pedal=k,t=t,center=s['c'].tolist(),pivot=s['pv'].tolist(),ankle=A.tolist(),heel_vertices=n,knee=angle,gap=g,operator_hard=len(hard.intersection_pairs(mesh)),active=len(opg.intersection_pairs(boot)),adjacent=len(adjg.intersection_pairs(boot)),mount=len(fh.intersection_pairs(body)),hard=len(hard.intersection_pairs(body)),seat=len(seat.intersection_pairs(body)),seat_parts=[len(TriangleHash(q,3.).intersection_pairs(body)) for q in seats],park_leg=len(parkleg.intersection_pairs(body)),deadrest=len(dead.intersection_pairs(body)),wheel=[len(q.intersection_pairs(body))for q in wheels],arm=[len(q.intersection_pairs(body))for q in arms]);rows.append(r);skins.append(body);print(r,flush=True)
   if angle>160 or g>.3 or any(r[x]for x in ('operator_hard','active','adjacent','mount','hard','park_leg','deadrest')) or any(r['wheel']+r['arm']):break
  else:continue
  break
 # Only if all four exact endpoints clear non-seat physical constraints.
 def nonseat(r):
  return 'reject'in r or r['knee']>160 or r['gap']>.3 or any(r[x]for x in ('operator_hard','active','adjacent','mount','hard','park_leg','deadrest')) or any(r['wheel']+r['arm'])
 if len(rows)==4 and not any(nonseat(r)for r in rows):
  np.savez(p/'zr1-compact-wall-mounted-control-meshes.npz',Pedal1=spec[1]['moving'],Pedal2=spec[2]['moving'],Mounts=np.concatenate(fixed),DeadRest=dead.triangles)
  # All moving and stationary lower skin including mixed pelvis/waist boundary.
  lower_weights=np.sum(np.isin(names[m.joints],[n+'_'+side for n in ('thigh','shin','foot')for side in ('L','R')])*m.weights,axis=1);seat_weights=np.sum(np.isin(names[m.joints],['pelvis'])*m.weights,axis=1)
  ltri=m.triangles[np.any((lower_weights+seat_weights)[m.triangles]>1e-6,axis=1)];legmask=np.any(lower_weights[ltri]>1e-6,axis=1);li,lix=np.unique(ltri,return_inverse=True);lix=lix.reshape(-1,3)
  
  # True active geometry with calibrated contact and floor, not AABB target.
  def active(k,t):
   s=spec[k];mesh,face=op(k,t);y=s['c'][1];xx=55.36
   for i in range(3):
    z,n=heel(rel,xx,y)
    if z is None:return None
    vv=rel+np.array([0.,y,z]);fr=rel[:,0]>rel[:,0].max()-6.;x=ray_first_x(vv[fr],face);good=np.isfinite(x)
    if not good.any():return None
    xx=float(np.min(x[good]-vv[fr,0][good]))-.08
   return np.array([xx,y,z]),n,mesh,face
  pres={k:[active(k,t)for t in np.linspace(0,1,21)]for k in (1,2)}
  safe=min(pres[1][0][0][0],pres[2][0][0][0])-.9
  smooth=lambda x:np.clip(x,0.,1.)**2*(3.-2.*np.clip(x,0.,1.))
  def pose(A,theta):
   h=H+rest['thigh_L'];sol=chain(h,A,np.array([0,.12,1.]),43.5,43.)
   if sol is None:return None
   kn,angle=sol;kn=h+axis_rot(unit(A-h),theta)@(kn-h);ps=dict(base);ps.update({'thigh_L':(align(rest['shin_L']-rest['thigh_L'],kn-h),h),'shin_L':(align(rest['foot_L']-rest['shin_L'],A-kn),kn),'foot_L':(np.eye(3),A)})
   return ps,angle
  ds=[];low=[];moving_skins=[];seq=[]
  sweep=[]
  for k in (1,2):
   for t in np.linspace(0,1,21):
    mesh,_=op(k,t);adj,_=op(3-k,0.);sweep.append([k,float(t),len(fh.intersection_pairs(mesh)),len(dead.intersection_pairs(mesh)),len(TriangleHash(adj,2.5).intersection_pairs(mesh))])
  (p/'zr1-compact-wall-mounted-operator-sweep-proof.json').write_text(json.dumps(sweep,indent=2))
  assert np.max(np.array(sweep)[:,2:])==0
  for k in (1,2):
   for j,t in enumerate(np.linspace(0,1,21)):
    aa=pres[k][j]
    if aa is None:raise ValueError('active pressure contact failed')
    A,n,mesh,face=aa;seq.append((dict(pedal=k,pressure=float(t)),A,-25. if k==1 else -20.,t if k==1 else 0.,t if k==2 else 0.,k))
  for pb in (0.,1.):
   for pg in (0.,1.):
    g=pres[2][int(pg*20)][0];b=pres[1][int(pb*20)][0]
    for t in np.linspace(0,1,9):
     u=smooth((t-.25)/.5);x=g[0]+(safe-g[0])*smooth(t/.25)if t<.25 else safe+(b[0]-safe)*smooth((t-.75)/.25)if t>.75 else safe;y=g[1]+(b[1]-g[1])*u;z,n=heel(rel,x,y);A=np.array([x,y,z]);seq.append((dict(phase=float(t),pb=pb,pg=pg),A,-20.-5.*u,pb,pg,2 if t==0. else 1 if t==1. else None))
  for meta,A,theta,pb,pg,k in seq:
   ps,ang=pose(A,theta);body=skin_subset(m,ids,ps)[ix];full=skin_subset(m,li,ps)[lix]
   bmesh=(tv+A)[bi];b1,f1=op(1,pb);b2,f2=op(2,pg);b1h=TriangleHash(b1,2.5);b2h=TriangleHash(b2,2.5);gap=float(point_surface_dist(rel+A,f1 if k==1 else f2).min()) if k else None
   heel_gaps=[]
   for pt in (rel+A)[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]:
    z=floor.vertical_hits(pt[0],pt[1]);z=z[(z>=24)&(z<=30)]
    if len(z):heel_gaps.append(float(pt[2]-max(z)))
   r=dict(**meta,ankle=A.tolist(),knee=float(ang),gap=gap,heel_min=min(heel_gaps,default=-999),heel_count=len(heel_gaps),hard=len(hard.intersection_pairs(full)),mount=len(fh.intersection_pairs(full)),deadrest=len(dead.intersection_pairs(body)),interleg=len(parkleg.intersection_pairs(body)),wheel=[len(q.intersection_pairs(full))for q in wheels],arm=[len(q.intersection_pairs(full[legmask]))for q in arms],brake=len(b1h.intersection_pairs(full)),gas=len(b2h.intersection_pairs(full)),operator_hard=len(hard.intersection_pairs(b1))+len(hard.intersection_pairs(b2)))
   ds.append(r);low.append(full.astype(np.float32));moving_skins.append(body.astype(np.float32))
   failed=ang>160 or r['heel_min']<0 or r['heel_min']>.3 or (gap is not None and gap>.3)or any(r[x]for x in ('hard','mount','deadrest','interleg','brake','gas','operator_hard'))or any(r['wheel']+r['arm'])
   if failed:print('FIRST FULL LOWER FAIL',r,flush=True);break
   if len(ds)%10==0:print('lower union',len(ds),'/',len(seq),'clear',flush=True)
  (p/'zr1-compact-wall-mounted-transfer-proof.json').write_text(json.dumps(dict(rows=ds,expected=len(seq),safe_x=safe,park=park_proof,pass_corridor=len(ds)==len(seq) and not failed),indent=2))
  np.save(p/'zr1-compact-wall-mounted-full-lower-skins.npy',np.asarray(low));np.save(p/'zr1-compact-wall-mounted-moving-skins.npy',np.asarray(moving_skins));print('full lower',len(ds),'/',len(seq),'pass',len(ds)==len(seq) and not failed,flush=True)
 result=dict(reference='GM Genuine 84963780 220mm listed length https://parts.gmparts.com/product/gm-genuine-parts-accelerator-pedal-assembly-84963780 ; exact OEM XYZ not available',layout={str(k):{'center':v['c'].tolist(),'pivot':v['pv'].tolist()}for k,v in spec.items()},mount_hard=len(hard.intersection_pairs(np.concatenate(fixed))),park=park_proof,rows=rows,note='One bounded hanging compact module, original H/body/wheel and previously retained corrected interior/seat/deadrest; stop on first non-seat physical counterexample; seat contour conflict kept separate. No runtime claims.')
 np.save(p/'zr1-compact-wall-mounted-lower-endpoints.npy',np.asarray(skins));(p/'zr1-compact-wall-mounted-pedal-screen.json').write_text(json.dumps(result,indent=2),encoding='utf8')
if __name__=='__main__':main()

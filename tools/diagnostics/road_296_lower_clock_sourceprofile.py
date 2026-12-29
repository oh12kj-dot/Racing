"""Quick exact 296 lower-grip body check at current accepted seat/column.
Neutral actual hip/leg bone anchors, source neutral torso, new calibrated grip
and source arm scoring; exact whole skinned human against RFIT hard/seat/wheel.
No body load, motion or UE runtime claim.
"""
from road_296_column_exact import *
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--baseline',action='store_true');a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[13];rest=m.rest;wp=json.loads((rf/('exact-glove-v17-296gtb-clock-grip.json' if a.baseline else 'exact-glove-v17-296gtb-lower-clock-reach.json')).read_text())['hands'];_,parts=load_export(rf/'cockpit.txt.fit-export.13.bin');log=(p/'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral').read_text();Q0,actual,err=parse_pose(log,rest);assert err<.01
 h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);hp=h;pose=dict(actual);up=lambda n:hp+B@rest[n]
 for n in ('spine_lower','spine_upper','chest'):pose[n]=(B,up(n))
 pose['pelvis']=(np.eye(3),h+rest['pelvis']);pose['neck']=(np.eye(3),up('neck'));pose['head']=(np.eye(3),up('neck')+rest['head']-rest['neck'])
 src=(root/'ue/Source/RaceSpectator/Road296LowSeat.inl').read_text()
 def seat(key):
  nr,nc=map(int,re.search(r'F296'+key+r'Rows=(\d+), F296'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'F296'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return v[i]
 union=[];verts=[];geom={k:TriangleHash(v,cell=5.) for k,v in [('hard',merged(parts,(1,2,3))),('cushion',seat('Cushion')),('back',seat('Back'))]};wheel_local=(parts[7]-f['wheel'])@rot_y(14.);out=[];ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 from collections import Counter
 for roll in ((0.,) if a.baseline else (-.11875*255,0.,.11875*255)):
  Q=Q0@axis_rot([1.,0.,0.],roll);C=f['wheel'];ps=dict(pose);arms={}
  for side in ('R','L'):
   grip={n:(Q@np.array(v['rotation_from_reference']),C+Q@np.array(v['position_cm'])) for n,v in wp[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];choices=[]
   for pro in (0.,5.):
    for pole in (-.45,-.2,.12):
     a=arm_pose(rest,side,hp,B,w,wr,pro,pole,-.42)
     if a is not None:choices.append(a)
   if not choices:raise RuntimeError('no arm at sampled roll')
   r=min(choices,key=lambda x:x[1]);ps.update(r[0]);ps.update(grip);arms[side]=dict(elbow_deg=r[2],wrist_deg=r[3],root_error_cm=r[4])
  v=deform_skin(m,ps);tri=v[m.triangles];union.append(tri);verts.append(v);wheel=wheel_local@Q.T+C;test={**geom,'wheel':TriangleHash(wheel,cell=5.)};counts={};groups={}
  for k,g in test.items():
   pairs=g.intersection_pairs(tri);counts[k]=len(pairs);groups[k]=dict(Counter('/'.join(sorted(set(dom[m.triangles[ii]]))) for ii,jj in pairs))
  rec=dict(roll=roll,counts=counts,groups=groups,arms=arms);out.append(rec);print(rec,flush=True)

 nr,nc=map(int,re.search(r'F296BackRows=(\d+), F296BackCols=(\d+)',src).groups())
 match=re.search(r'F296BackSurface\[\]=\{(.*?)\};',src,re.S)
 orig=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',match[1])]).reshape(nr,nc,3)

 # RoadAdd4.h Add4Road::Seat BackAt has the same bounded front cross-section
 # (4.4+3.5*Bell(...)*side^2)*depth+4.4*side^2, unlike custom extrapolated wings.
 # Ferrari official press kit confirms contoured diapason-style seat; no CAD dimensions.
 # Use exact authored width and height profile as upper bound, retaining current
 # measured central back support and all other axes. No globally retreating shell.
 g=orig.copy();bodytri=np.concatenate(union);bh=TriangleHash(bodytri,cell=4.)
 srcproj=[];oldproj=[];capproj=[]
 for i in range(nr):
  t=(orig[i,0,2]-32.)/62.;center=orig[i,nc//2,0];width=13.6+9.4*np.exp(-((t-.46)/.34)**2)-6.2*(lambda u:u*u*(3-2*u))(np.clip((t-.77)/.23,0,1))
  side=np.minimum(1.,np.abs(orig[i,:,1]-h[1])/width);depth=np.maximum(0.,1.-side**(2/.60))**(.72/2)
  cap=(4.4+3.5*np.exp(-((t-.45)/.32)**2)*side**2)*depth+4.4*side**2-4.4
  outer=np.abs(orig[i,:,1]-h[1])>13.
  g[i,outer,0]=np.minimum(g[i,outer,0],center+cap[outer])
  srcproj.append(float(cap.max()));oldproj.append(float((orig[i,:,0]-center).max()));capproj.append(float((g[i,:,0]-center).max()))
 pre=g.copy();n=nr*nc;hist=[]
 for k in range(3):
  vv,ii=closed_grid(g,[-1,0,0],2.2);pairs=bh.intersection_pairs(vv[ii]);hist.append(len(pairs));print('source cap exact',k,len(pairs),flush=True)
  if not len(pairs):break
  flat=g.reshape(-1,3)
  for sf,bf in pairs:
   cap=float(bodytri[bf,:,0].min())-.12
   for j in ii[sf]%n:
    if abs(flat[j,1]-h[1])>13.:flat[j,0]=min(flat[j,0],cap)
 vv,ii=closed_grid(g,[-1,0,0],2.2);tri=vv[ii];v0,i0=closed_grid(orig,[-1,0,0],2.2);t0=v0[i0];oldg=TriangleHash(t0,3.);newg=TriangleHash(tri,3.)
 def support(v,gg,tt):
  select=(abs(v[:,1]-h[1])<=13.)&(v[:,0]<h[0]-5.)&np.isin(dom,['pelvis','spine_lower','spine_upper','chest'])
  near=np.zeros(len(v),dtype=bool);mind=99.
  for j in np.where(select)[0]:
   pt=v[j];nn=gg.query(pt-2,pt+2)
   if len(nn):
    gap=float(point_surface_dist(pt[None,:],tt[nn])[0]);mind=min(mind,gap);near[j]=gap<=.3
  t=m.triangles[np.all(near[m.triangles],axis=1)];area=float(np.linalg.norm(np.cross(v[t[:,1]]-v[t[:,0]],v[t[:,2]]-v[t[:,0]]),axis=1).sum()/2) if len(t) else 0.
  return dict(min_gap=mind,near=int(near.sum()),area_cm2=area)
 delta=orig[:,:,0]-g[:,:,0];contact=[dict(before=support(v,oldg,t0),after=support(v,newg,tri)) for v in verts]
 result=dict(source_projection_max=max(srcproj),old_projection_max=max(oldproj),capped_projection_max=max(capproj),central_max_retreat=float(delta[np.abs(orig[:,:,1]-h[1])<=13].max()),max_postcap_local_retreat=float((pre[:,:,0]-g[:,:,0]).max()),max_total_retreat=float(delta.max()),body_crossings=len(bh.intersection_pairs(tri)),hard_crossings=len(geom['hard'].intersection_pairs(tri)),central_contact=contact,history=hist,poses=out,reference='RoadAdd4.h Add4Road::Seat BackAt; official Ferrari 296GTB press kit p13, diapason-shaped seat. No CAD or exact OEM dimensions.')
 print(result,flush=True)
 (p/'296-lower-clock-sourceprofile-seat-screen.json').write_text(json.dumps(result,indent=2))
 if not result['body_crossings'] and not result['hard_crossings'] and not result['central_max_retreat'] and all(x['after']['area_cm2']>=.95*x['before']['area_cm2'] for x in contact):
  lines='\n'+''.join('    FVector('+','.join(f'{float(x):.7f}' for x in q)+'),\n' for q in g.reshape(-1,3))
  (p/'Road296LowerClockSourceProfileCandidate.inl').write_text(src[:match.start(1)]+lines+src[match.end(1):])
if __name__=='__main__':main()

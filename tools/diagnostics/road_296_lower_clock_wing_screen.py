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
 g=orig.copy();bodytri=np.concatenate(union);bh=TriangleHash(bodytri,cell=5.)
 # shoulder wings only: preserve midback and the central spinal pad.
 allowed=(np.abs(g[:,:,1]-h[1])>=10.)&(g[:,:,2]>=69.)
 hist=[]
 for step in range(3):
  vv,ii=closed_grid(g,[-1,0,0],2.2);pairs=bh.intersection_pairs(vv[ii]);hist.append(len(pairs))
  if not len(pairs):break
  dest=g.reshape(-1,3);n=nr*nc
  for sf,bf in pairs:
   cap=float(bodytri[bf,:,0].min())-.12
   for j in ii[sf]%n:
    if allowed.flat[j]:dest[j,0]=min(dest[j,0],cap)
  print('local',step,len(pairs),'max',float((orig[:,:,0]-g[:,:,0]).max()),flush=True)
  if float((orig[:,:,0]-g[:,:,0]).max())>2.5:break
 vv,ii=closed_grid(g,[-1,0,0],2.2);tri=vv[ii]
 result=dict(rearward_max_cm=float((orig[:,:,0]-g[:,:,0]).max()),changed_vertices=int(np.sum(orig[:,:,0]!=g[:,:,0])),central_unchanged=bool(np.array_equal(g[~allowed],orig[~allowed])),steps=hist,body_crossings=len(bh.intersection_pairs(tri)),hard_crossings=len(geom['hard'].intersection_pairs(tri)),reference='Ferrari 296GTB official press kit p13 describes diapason-style seat with contrasting grooves; no shoulder bolster dimensional spec. Max 2.5cm local upper lateral upholstery change used as conservative provisional engineering bound, not factory dimension.',poses=out)
 print(result,flush=True)
 (p/'296-lower-clock-wing-seat-screen.json').write_text(json.dumps(result,indent=2))
 if result['rearward_max_cm']<=2.5 and result['central_unchanged'] and not result['body_crossings'] and not result['hard_crossings']:
  lines='\n'+''.join('    FVector('+','.join(f'{float(x):.7f}' for x in q)+'),\n' for q in g.reshape(-1,3))
  (p/'Road296LowerClockWingCandidate.inl').write_text(src[:match.start(1)]+lines+src[match.end(1):])
if __name__=='__main__':main()

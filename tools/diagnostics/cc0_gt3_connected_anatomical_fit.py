from pathlib import Path
import sys,numpy as np,json,itertools,time
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference';d=p/'official-base-human-cc0';sys.path[:0]=[str(p),'tools/diagnostics'];from gt3_allfit_rest_screen import read_gt3;from road_exact_glove_fit import point_surface_dist,skin_subset,digit,unit,axis_rot,angle,bounded_chain;from road_v2_geometry import TriangleHash,SkinModel
s=np.load(q/'single-178-approved-grip-v2-source.npz');gmask=s['materials']==3;f=s['triangles'][gmask];ids,ix=np.unique(f,return_inverse=True);M=SkinModel(s['vertices'][ids],ix.reshape(-1,3),s['joints'][ids],s['weights'][ids],tuple(s['names']),s['rest_positions'],tuple(s['parent_names']),s['materials'][gmask]);r=M.rest;dom=np.array(M.names)[M.joints[np.arange(len(M.vertices)),np.argmax(M.weights,axis=1)]];ref=json.loads((d/'cc0-crest-connected-hand-replay.json').read_text())['samples']['neutral']['pose'];W0=np.array([-.6614020855206522,-28.494998931884766,87.4316486673666]);old={n:(np.asarray(a['rotation_from_reference']),np.asarray(a['position_cm'])-W0)for n,a in ref.items()};out=[];styles=[int(t) for t in sys.argv[1:]] or [0,1,2,3,4]
for style in styles:
 _,_,W,_,_,parts=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{style}.bin');G=parts['wheel_neutral']-W;results=[];start=time.monotonic()
 for side,sign in [('R',-1),('L',1)]:
  began=time.monotonic();g=G[G[:,:,1].mean(1)*sign>7];geom=TriangleHash(g,2.);h='hand_'+side;U=unit(r['finger_2_1_'+side]-r[h]);V0=r['finger_3_1_'+side]-r['finger_0_1_'+side];V=unit(V0-U*np.dot(U,V0));N=np.cross(U,V)*(-1 if side=='L' else 1);u0=unit(np.array([1.,0.,-.32]));v0=unit(np.array([0.,0.,1.])-u0*u0[2]);mask=np.all(dom[M.triangles]==h,axis=1);tri=M.triangles[mask];pid,pix=np.unique(tri,return_inverse=True);pix=pix.reshape(-1,3);local=M.vertices[dom==h]-r[h];sh=old['upperarm_'+side][1];opts=[]
  # Actual source rim target from measured cross-section near grip side.
  for incl in (-25,-12,0,12,25):
   u=unit(axis_rot([0,1,0],incl)@np.array([1.,0,0]));v=unit(np.array([0.,0,1])-u*u[2]);n=np.cross(u,v)*(-1 if side=='L' else 1);D=np.column_stack([u,v,n])@np.column_stack([U,V,N]).T
   if n[1]*sign<.5:continue
   for zz in (-3,-1,1,3):
    # At this z slice use the furthest wheel material point along lateral side.
    pts=g.reshape(-1,3);vtx=pts[(abs(pts[:,2]-zz)<.8)&(pts[:,1]*sign>9)&(abs(pts[:,0]-.32*zz)<2.8)];
    if not len(vtx):continue
    x0=.32*zz;y0=sign*max(abs(vtx[:,1]));target=np.array([x0,y0,zz]);
    for anchor in (5.,6.5,8.,9.5):
     a=local[(abs(local@U-anchor)<1.1)&(abs(local@V)<2)];
     if not len(a):continue
     a= r[h]+a[np.argmin(a@N)]
     for ss in (0.,.25,.5,.9):
      w=target+n*ss+D@(r[h]-a);poses={k:(D,w+D@(r[k]-r[h]))for k in r if k==h or k.endswith('_'+side)and k.startswith(('finger_','thumb_'))};vv=skin_subset(M,pid,poses);near=geom.query(vv.min(0)-1,vv.max(0)+1)
      if not len(near)or geom.intersects(vv[pix]):continue
      ds=point_surface_dist(vv,geom.triangles[near]);ct=int(sum(ds<.3));
      arm=bounded_chain(sh,w,np.array([-.42,sign*.3,-1]),28.895,28.95)
      if ct<2 or not arm or arm[2]>150:continue
      wrist=angle(w-arm[1],D@U)
      if wrist>60:continue
      opts.append((-ct+.3*ss+.02*abs(incl)+.1*wrist,D,w,ct,poses))
  if not opts:print(style,side,'NO PALM',flush=True);results.append(dict(side=side,status='no palm'));continue
  _,D,w,ct,base=min(opts,key=lambda z:z[0]);print(style,side,'palm',ct,'w',w.tolist(),flush=True);found=[]
  for j,ns in enumerate([[f'finger_{i}_{k}_{side}'for k in(1,2,3)]for i in range(4)]+[[f'thumb_{k}_{side}'for k in(1,2,3)]]):
   cs=digit(M,r,geom,(D,w),side,ns,D@V,base,True,True);found.append((ns,cs));print(' digit',j,cs[0][:5],flush=True)
  # Select a mutually compatible digit combination; independent contact fits
  # can cause real index/thumb and ring/little finger intersections.
  meshes=[];hashes=[];localcost=[]
  def selfcount(T,F):
   pa=TriangleHash(T,1.).intersection_pairs(T);pa=pa[pa[:,0]<pa[:,1]];return int(sum(~np.any(F[pa[:,0],:,None]==F[pa[:,1],None,:],axis=(1,2))))
  palm_faces=M.triangles[np.all(dom[M.triangles]==h,axis=1)];pids,pix=np.unique(palm_faces,return_inverse=True);Palm=skin_subset(M,pids,base)[pix.reshape(-1,3)];ph=TriangleHash(Palm,1.)
  for ns,cs in found:
   F=M.triangles[np.all(np.isin(dom[M.triangles],ns),axis=1)];ii,ix=np.unique(F,return_inverse=True);ff=ix.reshape(-1,3);T=[skin_subset(M,ii,{**base,**c[5]})[ff]for c in cs];meshes.append(T);hashes.append([TriangleHash(a,1.)for a in T]);localcost.append([c[0]+25*selfcount(a,ff)+20*len(ph.intersection_pairs(a))for a,c in zip(T,cs)])
  cache={}
  def cross(i,a,j,b):
   k=(i,a,j,b)
   if k not in cache:cache[k]=len(hashes[i][a].intersection_pairs(meshes[j][b]))
   return cache[k]
  beam=[(0.,{})]
  for j in (4,3,2,1,0):
   opts=[]
   for cost0,sel in beam:
    for b,_ in enumerate(found[j][1]):opts.append((cost0+localcost[j][b]+35*sum(cross(i,a,j,b)for i,a in sel.items()),{**sel,j:b}))
   beam=sorted(opts,key=lambda z:z[0])[:16]
  pose=dict(base)
  for j,(ns,cs)in enumerate(found):pose.update(cs[beam[0][1][j]][5])
  names=[h]+[n for ns,_ in found for n in ns];ids,ix=np.unique(M.triangles[np.all(np.isin(dom[M.triangles],names),axis=1)],return_inverse=True);v=skin_subset(M,ids,pose);cross=len(geom.intersection_pairs(v[ix.reshape(-1,3)]));near=geom.query(v.min(0)-1,v.max(0)+1);dist=point_surface_dist(v,geom.triangles[near]);contact=int(sum(dist<.3));results.append(dict(side=side,palm_contacts=ct,whole_cross=cross,contacts=contact,pose={n:{'rotation_from_reference':pose[n][0].tolist(),'position_cm':(pose[n][1]+W0).tolist()}for n in names}));print(style,side,'whole',cross,contact,'sec',round(time.monotonic()-began,1),flush=True)
 out.append(dict(style=style,hands=results,seconds=time.monotonic()-start))
(p/('gt3-connected-beam-fit-'+''.join(map(str,styles))+'.json')).write_text(json.dumps(out,indent=2));print('DONE')

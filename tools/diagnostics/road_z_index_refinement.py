"""Nissan Z: targeted index-only retarget from Supra calibrated wheel-local grip.
Actual V17 GLB and RFIT wheel; no body/arm/vehicle/runtime claim."""
from road_exact_glove_fit import *

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null'
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest
 f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[1]
 _,parts=load_export(wp/'cockpit.txt.fit-export.01.bin')
 geo=(parts[7]-f['wheel'])@rot_y(14.);gh=TriangleHash(geo,cell=2)
 hands=json.loads((wp/'exact-glove-v17-supra-refined-middle.json').read_text())['hands']
 ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 out={}
 for side,data in hands.items():
  base={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in data['wheel_local_joints'].items()}
  H,W=base['hand_'+side];dn=[f'finger_3_{k}_{side}' for k in (1,2,3)]
  a,b,c=dn;rp=W+H@(rest[a]-rest['hand_'+side]);v1=rest[b]-rest[a];v2=rest[c]-rest[b]
  U=H@unit(rest['finger_2_1_'+side]-rest['hand_'+side]);V=H@unit(rest['finger_3_1_'+side]-rest['finger_0_1_'+side]);V=unit(V-U*np.dot(U,V));N=np.cross(U,V)*(-1 if side=='L' else 1)
  straight=unit(H@v1-N*np.dot(H@v1,N));tri=m.triangles[np.any(np.isin(dom[m.triangles],dn),axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);inter=m.triangles[np.all(np.isin(dom[m.triangles],dn),axis=1)];ii,jj=np.unique(inter,return_inverse=True);jj=jj.reshape(-1,3);others=m.triangles[np.all(np.isin(dom[m.triangles],[n for n in base if n not in dn and n!='hand_'+side]),axis=1)];i0,j0=np.unique(others,return_inverse=True);oh=TriangleHash(skin_subset(m,i0,base)[j0.reshape(-1,3)],cell=1.);vid=np.flatnonzero(np.isin(dom,dn))
  rows=[]
  for fan in (-15,-7.5,0,7.5,15):
   for mcp in (0,20,40,60,80):
    for pip in (0,25,50,75,100):
     for dip in (0,30,60):
      ray=unit(axis_rot(N,fan)@straight);axis=unit(np.cross(ray,-N));d0=axis_rot(axis,mcp)@ray;d1=axis_rot(axis,mcp+pip)@ray;d2=axis_rot(axis,mcp+pip+dip)@ray
      R0=align(H@v1,d0)@H;R1=align(R0@v2,d1)@R0;R2=align(R1@v2,d2)@R1;b0=rp+R0@v1;c0=b0+R1@v2;ps={**base,a:(R0,rp),b:(R1,b0),c:(R2,c0)}
      x=skin_subset(m,ids,ps)
      if gh.intersects(x[ix]):continue
      if oh.intersects(skin_subset(m,ii,ps)[jj]):continue
      v=skin_subset(m,vid,ps);near=gh.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.);ct=int(sum(ds<=.3))
      rows.append((float(ds.min()),-ct,(fan,mcp,pip,dip),ps))
  rows.sort(key=lambda z:(z[0]>.3,z[1],z[0]));best=rows[0] if rows else None
  if best is None:out[side]={'status':'no collision-free candidate'};continue
  pose=best[-1];tri=m.triangles[np.all(np.isin(dom[m.triangles],list(pose)),axis=1)];i,j=np.unique(tri,return_inverse=True);v=skin_subset(m,i,pose);wc=len(gh.intersection_pairs(v[j.reshape(-1,3)]));contacts={};groups={}
  for lab,nn in [('palm',['hand_'+side])]+[(lab,[f'finger_{k}_{j}_{side}' for j in (1,2,3)]) for k,lab in enumerate(('little','ring','middle','index'))]+[('thumb',[f'thumb_{j}_{side}' for j in (1,2,3)])]:
   vi=np.flatnonzero(np.isin(dom,nn));v=skin_subset(m,vi,pose);near=gh.query(v.min(0)-2,v.max(0)+2);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.);contacts[lab]=dict(near_le_0_3=int(sum(ds<=.3)),min_gap_cm=float(ds.min()))
   tt=m.triangles[np.all(np.isin(dom[m.triangles],nn),axis=1)];i0,j0=np.unique(tt,return_inverse=True);groups[lab]=skin_subset(m,i0,pose)[j0.reshape(-1,3)]
  selfc={}
  for i,(lab,t) in enumerate(groups.items()):
   if lab=='palm':continue
   for lab2,t2 in list(groups.items())[i+1:]:
    hit=pair_detail(t,t2)
    if hit:selfc[lab+'/'+lab2]=hit
  out[side]=dict(wheel_crossings=wc,self=selfc,contacts=contacts,angles=best[2],pass_candidates=sum(z[0]<=.3 for z in rows),wheel_local_joints={n:dict(rotation_from_reference=D.tolist(),position_cm=v.tolist()) for n,(D,v) in pose.items()})
  print(side,'index',contacts['index'],'pass candidates',out[side]['pass_candidates'],'whole',wc,'self',selfc,flush=True)
 with (wp/'exact-glove-v17-z-index-refined.json').open('x',encoding='utf-8') as w:json.dump(dict(hands=out,limits='actual RFIT static wheel only, no motion/arm/cabin validation; index-only bounded anatomical FK'),w,indent=2)
if __name__=='__main__':main()

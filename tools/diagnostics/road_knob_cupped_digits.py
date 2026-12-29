"""FL5 V17 selector relaxed cupped guiding digits; exact RFIT knob-local geometry.
Keep calibrated palm/thumb/index/middle unchanged. No runtime claim.
"""
from road_exact_glove_fit import *

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null'
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest
 f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[7];_,parts=load_export(wp/'cockpit.txt.fit-export.07.bin')
 geo=parts[8]-f['selector'];gh=TriangleHash(geo,cell=1.5)
 result=json.loads((wp/'exact-glove-v17-civic-knob-far-refined.json').read_text())
 base={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in result['knob_local_joints'].items()}
 ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 H,W=base['hand_R'];U=H@unit(rest['finger_2_1_R']-rest['hand_R']);V=H@unit(rest['finger_3_1_R']-rest['finger_0_1_R']);V=unit(V-U*np.dot(U,V));N=np.cross(U,V)
 dnames={k:[f'finger_{j}_{i}_R' for i in (1,2,3)] for j,k in enumerate(('little','ring','middle','index'))}
 dnames['thumb']=[f'thumb_{i}_R' for i in (1,2,3)]
 fixed=[n for n in base if n not in dnames['little']+dnames['ring'] and n!='hand_R']
 def mesh(nn,pose,any_group=False):
  mask=np.isin(dom[m.triangles],nn);tri=m.triangles[(np.any if any_group else np.all)(mask,axis=1)];i,j=np.unique(tri,return_inverse=True)
  return skin_subset(m,i,pose)[j.reshape(-1,3)]
 fixedgeo=TriangleHash(mesh(fixed,base),cell=1.)
 cand={}
 for label in ('ring','little'):
  dn=dnames[label];a,b,c=dn;rp=W+H@(rest[a]-rest['hand_R']);v1=rest[b]-rest[a];v2=rest[c]-rest[b];straight=unit(H@v1-N*np.dot(H@v1,N))
  tri=m.triangles[np.any(np.isin(dom[m.triangles],dn),axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3)
  inter=m.triangles[np.all(np.isin(dom[m.triangles],dn),axis=1)];ii,jj=np.unique(inter,return_inverse=True);jj=jj.reshape(-1,3);vid=np.flatnonzero(np.isin(dom,dn));rows=[]
  for fan in (-10,0,10):
   for mcp in (20,35,50,65):
    for pip in (15,30,45,60):
     for dip in (10,20,30):
      ray=unit(axis_rot(N,fan)@straight);axis=unit(np.cross(ray,-N));d0=axis_rot(axis,mcp)@ray;d1=axis_rot(axis,mcp+pip)@ray;d2=axis_rot(axis,mcp+pip+dip)@ray
      R0=align(H@v1,d0)@H;R1=align(R0@v2,d1)@R0;R2=align(R1@v2,d2)@R1;b0=rp+R0@v1;c0=b0+R1@v2;changes={a:(R0,rp),b:(R1,b0),c:(R2,c0)};ps={**base,**changes}
      x=skin_subset(m,ids,ps);own=skin_subset(m,ii,ps)[jj]
      if gh.intersects(x[ix]) or fixedgeo.intersects(own):continue
      v=skin_subset(m,vid,ps);near=gh.query(v.min(0)-3,v.max(0)+3);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.)
      # Distance to knob and retain relaxed flex proportions, not a forced grasp.
      score=float(np.quantile(ds,.3))+.005*(abs(mcp-35)+abs(pip-35)+abs(dip-20))
      rows.append((score,(fan,mcp,pip,dip),changes,own,float(ds.min()),TriangleHash(own,cell=1.)))
  cand[label]=sorted(rows,key=lambda x:x[0])[:20]
  print(label,'collision-free options',len(rows),'best',[(x[0],x[1],x[4]) for x in cand[label][:3]],flush=True)
 if not all(cand.values()):print('no candidate');return
 pairs=[]
 for ring in cand['ring']:
  for little in cand['little']:
   if ring[5].intersects(little[3]):continue
   # Neighboring tips tend to be near each other, not outward-splayed.
   rd=ring[2]['finger_1_3_R'][1];ld=little[2]['finger_0_3_R'][1];md=base['finger_2_3_R'][1]
   score=ring[0]+little[0]+.15*(np.linalg.norm(ld-rd)+np.linalg.norm(rd-md))
   pairs.append((score,ring,little))
 if not pairs:print('no coupled candidate');return
 _,ring,little=min(pairs,key=lambda x:x[0]);pose={**base,**ring[2],**little[2]}
 whole=mesh(list(pose),pose);wc=len(gh.intersection_pairs(whole));contacts={};groups={}
 for lab,nn in [('palm',['hand_R'])]+list(dnames.items()):
  v=skin_subset(m,np.flatnonzero(np.isin(dom,nn)),pose);near=gh.query(v.min(0)-3,v.max(0)+3);ds=point_surface_dist(v,geo[near]) if len(near) else np.full(len(v),10.)
  contacts[lab]=dict(vertex_count=len(v),near_le_0_3=int(sum(ds<=.3)),min_gap_cm=float(ds.min()));groups[lab]=mesh(nn,pose)
 selfc={}
 for i,(lab,t) in enumerate(groups.items()):
  if lab=='palm':continue
  for lab2,t2 in list(groups.items())[i+1:]:
   hit=pair_detail(t,t2)
   if hit:selfc[lab+'/'+lab2]=hit
 result.update(contacts=contacts,whole_glove_crossings=wc,digit_self_crossings=sum(v['triangle_pairs'] for v in selfc.values()),knob_local_joints={n:dict(rotation_from_reference=D.tolist(),position_cm=v.tolist()) for n,(D,v) in pose.items()})
 result['angles'].update(ring=ring[1],little=little[1]);result['relaxed_cupped_refinement']=dict(coupled_candidates=len(pairs),self_detail=selfc,limits='static exact authored selector, not dynamic or visual proof')
 with (wp/'exact-glove-v17-civic-knob-far-cupped.json').open('x',encoding='utf-8') as w:json.dump(result,w,indent=2)
 print('final',wc,selfc,'angles',ring[1],little[1],'contacts',contacts,flush=True)
if __name__=='__main__':main()

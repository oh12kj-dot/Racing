"""296/Camaro actual recovered turn: exact signed low-seat front contact depth/area."""
from road_m2_held_actual_lumbar_depth_area import polygon_clip_positive,polygon_area,union_area
from road_roof_seat_pose import *
from road_molded_seat import load_skin,clip_polygon
from road_camaro_lowseat import closed_grid
import hashlib

def surface(src,key):
 nr,nc=map(int,re.search(key+r'Rows=(\d+), '+key+r'Cols=(\d+)',src).groups());a=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1]),dtype=float).reshape(nr,nc,3);return a

def support(raw,fg,H):
 # True body surface proximity area: all three vertices within 0.3cm of
 # actual front upholstery, central 26cm width and posterior seat zone.
 # Does not imply material force pressure.
 v,inv=np.unique(raw.reshape(-1,3),axis=0,return_inverse=True);ix=inv.reshape(-1,3);h=TriangleHash(fg,3.);sel=(abs(v[:,1]-H[1])<=13)&(v[:,0]<H[0]-5)&(v[:,2]>=H[2])&(v[:,2]<=fg[:,:,2].max()+.3);near=np.zeros(len(v),dtype=bool);gaps=[]
 for i in np.flatnonzero(sel):
  q=v[i];j=h.query(q-.5,q+.5)
  if len(j):
   d=float(point_surface_dist(q[None,:],fg[j])[0]);gaps.append(d);near[i]=d<=.3
 t=v[ix[np.all(near[ix],axis=1)]];area=float(np.linalg.norm(np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]),axis=1).sum()/2.)if len(t)else 0.
 return dict(vertices=int(near.sum()),min_gap_cm=min(gaps,default=99.),face_area_cm2=area)

def assess(raw,fg,thick):
 proj=raw[:,:,[1,2,0]];ph=TriangleHash(proj,3.);maxx=0.;maxnorm=0.;area=0.;projection_area=0.;poly_count=0;face_count=0;maxarea_diff=0.;sumarea=0.;worst=None;positive_bounds=[];deep_count=0
 for k,a in enumerate(fg):
  aa=a[:,1:];A=np.column_stack([aa,np.ones(3)])
  if abs(np.linalg.det(A))<1e-10:continue
  af=np.linalg.solve(A,a[:,0]);normal_x=1./np.sqrt(1.+np.dot(af[:2],af[:2]));cand=ph.query(np.r_[aa.min(0)-1e-6,-1e3],np.r_[aa.max(0)+1e-6,1e3]);polys=[]
  for j in cand:
   b=raw[j];bb=b[:,1:]
   if b[:,0].min()>=a[:,0].max()or np.any(bb.min(0)>aa.max(0))or np.any(bb.max(0)<aa.min(0)):continue
   B=np.column_stack([bb,np.ones(3)])
   if abs(np.linalg.det(B))<1e-10:continue
   poly=clip_polygon(aa,bb)
   if len(poly)<3 or polygon_area(poly)<1e-10:continue
   bf=np.linalg.solve(B,b[:,0]);d=af-bf;dd=np.column_stack([poly,np.ones(len(poly))])@d;dep=float(dd.max())
   if dep<=1e-7:continue
   if dep>maxx:
    q=poly[dd.argmax()];maxx=dep;worst=dict(seat_front_face=k,body_face=int(j),yz=q.tolist(),seat_x=float(np.r_[q,1.]@af),body_x=float(np.r_[q,1.]@bf),normal_depth_at_point_cm=dep*normal_x)
   maxnorm=max(maxnorm,dep*normal_x)
   if dep>thick:deep_count+=1
   poly=polygon_clip_positive(poly,d)
   if polygon_area(poly)>1e-10:polys.append(poly);poly_count+=1;positive_bounds.append(poly)
  if polys:
   a0=sum(polygon_area(x)for x in polys);a1=union_area(polys);assert a1<=a0+1e-6 and a1<=polygon_area(aa)+1e-6
   projection_area+=a1;area+=a1/normal_x;sumarea+=a0;maxarea_diff=max(maxarea_diff,a0-a1);face_count+=1
 bounds=np.concatenate(positive_bounds)if positive_bounds else np.zeros((1,2))
 return dict(max_signed_forward_depth_cm=maxx,max_signed_perpendicular_depth_cm=maxnorm,positive_projected_yz_area_cm2=projection_area,positive_seat_front_surface_area_cm2=area,positive_body_polygons=poly_count,front_facets=face_count,projected_sum_before_planar_union_cm2=sumarea,max_overlap_removed_on_facet_cm2=maxarea_diff,penetration_yz_bounds=[bounds.min(0).tolist(),bounds.max(0).tolist()],deep_beyond_foam_count=deep_count,worst=worst)

def main():
 p=Path('target/driver-redesign-20261229');rr=p/'runtime-road-bounded-reach-actual';rows=[]
 for car,expected,prefix,file,H in [(20,26,'F296','Road296LowSeat.inl',[-9,-37,40.35]),(22,75,'Camaro','RoadCamaroLowSeat.inl',[-48,-37,45.2999789])]:
  path=Path('ue/Source/RaceSpectator')/file;src=path.read_text();g=surface(src,prefix+'Back');cg=surface(src,prefix+'Cushion');v,ix=closed_grid(g,[-1,0,0],2.2);t=v[ix];cv,ci=closed_grid(cg,[0,0,-1],2.);n=g.shape[0]*g.shape[1];front=np.all(ix<n,axis=1);rear=np.all(ix>=n,axis=1);side=~(front|rear);fg=t[front];raw=load_skin(rr/f'cockpit.txt.skin-export-first-bad-{car}.bin');pairs=TriangleHash(t,3.).intersection_pairs(raw);assert len(t)==2388 and len(pairs)==expected,(car,len(pairs),expected);counts=dict(front=int(np.sum(front[pairs[:,1]])),rear=int(np.sum(rear[pairs[:,1]])),side=int(np.sum(side[pairs[:,1]])),cushion=len(TriangleHash(cv[ci],3.).intersection_pairs(raw)))
  rec=dict(car=car,family=prefix,actual_pairs=len(pairs),components=counts,**assess(raw,fg,2.2),support=support(raw,fg,np.array(H)),source_sha256=hashlib.sha256(path.read_bytes()).hexdigest());rec['within_contract']=rec['max_signed_forward_depth_cm']<=.3 and not rec['deep_beyond_foam_count']and counts['rear']==counts['side']==counts['cushion']==0
  rows.append(rec);print(rec,flush=True)
 result=dict(results=rows,all_pass=all(r['within_contract']for r in rows),back_thickness_cm=2.2,native_source='RoadCarGrid.cpp MeasuredLowSeat builds 2.2cm closed Fabric-front Hide-rear low back panels; actual seat4 2388 triangles exactly correspond, no independent mounts in this mesh. Native shell/trim/glass0 from source report.',note='Signed X front face depth and exact polygon union area across entire actual seat front. Perpendicular is plane projection, conservative X gate. No force/contact pressure or all-frame guarantee.')
 (p/'road-296-camaro-actual-lowseat-depth-area-proof.json').write_text(json.dumps(result,indent=2));print('PASS',result['all_pass'],flush=True)
if __name__=='__main__':main()

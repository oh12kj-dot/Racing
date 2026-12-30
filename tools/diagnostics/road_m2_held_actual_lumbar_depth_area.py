"""Exact M2 actual held-shift cloth/back-foam signed depth and area.
No mesh modification. Back front and rear are explicit closed-grid surfaces.
"""
from road_m2_mounted_cushion_union import *
from road_molded_seat import clip_polygon
import hashlib

def polygon_clip_positive(poly,v):
 out=[]
 old=poly[-1];od=float(np.dot(np.r_[old,1.],v))
 for cur in poly:
  cd=float(np.dot(np.r_[cur,1.],v))
  if (od>=0)!=(cd>=0):out.append(old+od/(od-cd)*(cur-old))
  if cd>=0:out.append(cur)
  old,od=cur,cd
 return np.asarray(out)

def polygon_area(poly):
 return abs(float(np.dot(poly[:,0],np.roll(poly[:,1],-1))-np.dot(poly[:,1],np.roll(poly[:,0],-1))))*.5 if len(poly)>=3 else 0.

def union_area(polys):
 # Exact union of planar polygons via vertical integration. At every vertex
 # x and edge/edge crossing x, all interval endpoints are affine between
 # events, so interval-union length at midpoint integrates exactly.
 edges=[];xs=[]
 for poly in polys:
  for a,b in zip(poly,np.roll(poly,-1,axis=0)):
   xs.append(float(a[0]));d=b-a
   if abs(d[0])<1e-12:continue
   lo,hi=sorted([float(a[0]),float(b[0])]);s=float(d[1]/d[0]);edges.append((lo,hi,s,float(a[1]-s*a[0])))
 for k,e in enumerate(edges):
  for f in edges[k+1:]:
   if abs(e[2]-f[2])<1e-10:continue
   x=(f[3]-e[3])/(e[2]-f[2])
   if max(e[0],f[0])+1e-10<x<min(e[1],f[1])-1e-10:xs.append(x)
 xs=sorted(set(xs));area=0.
 for l,h in zip(xs,xs[1:]):
  if h-l<1e-10:continue
  x=(l+h)*.5;intervals=[]
  for poly in polys:
   ys=[]
   for a,b in zip(poly,np.roll(poly,-1,axis=0)):
    if min(a[0],b[0])<=x<=max(a[0],b[0])and abs(b[0]-a[0])>1e-12:ys.append(float(a[1]+(x-a[0])*(b[1]-a[1])/(b[0]-a[0])))
   if len(ys)>=2:intervals.append((min(ys),max(ys)))
  if not intervals:continue
  intervals.sort();y0,y1=intervals[0];union=0.
  for a,b in intervals[1:]:
   if a>y1:union+=y1-y0;y0,y1=a,b
   else:y1=max(y1,b)
  union+=y1-y0;area+=(h-l)*union
 return area

def main():
 import argparse
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--case-dir',default='runtime-road-bounded-reach-actual');ap.add_argument('--case',action='append',nargs=2,metavar=('NAME','EXPECTED_PAIRS'));ap.add_argument('--out',default='road-m2-held-actual-lumbar-depth-area-proof.json');args=ap.parse_args();cases=[(n,int(c))for n,c in args.case]if args.case else [('first-bad-11',44),('first-bad-12',54),('m2-held',44)]
 p=Path('target/driver-redesign-20261229');H=np.array([-36.,-37.,49.2853]);rr=p/args.case_dir;src=Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_text();ms=Path('ue/Source/RaceSpectator/RoadM2MoldedSeatMounts.inl').read_text();g=read_grid(src,'M2MoldedBack');v,ix=closed_grid(g,[-1,0,0],4.);t=v[ix];n=g.shape[0]*g.shape[1];front=np.all(ix<n,axis=1);rear=np.all(ix>=n,axis=1);side=~(front|rear);fg=t[front];head=read_grid(src,'M2MoldedHead');hv,hi=closed_grid(head,[-1,0,0],4.);others={'head':hv[hi]}
 for name in ('UpperBridge','HeadPosts','BaseRails'):
  ss=re.search('M2Molded'+name+r'Triangles\[\]=\{(.*?)\};',ms,re.S)[1];others[name]=np.asarray(re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',ss),dtype=float).reshape(-1,3,3)
 tg=TriangleHash(t,3.);rows=[]
 for name,want in cases:
  raw=load_skin(rr/f'cockpit.txt.skin-export-{name}.bin');pairs=tg.intersection_pairs(raw);assert len(pairs)==want,(name,len(pairs),want)
  counts=dict(front=int(np.sum(front[pairs[:,1]])),rear=int(np.sum(rear[pairs[:,1]])),side=int(np.sum(side[pairs[:,1]])),**{k:len(TriangleHash(v,3.).intersection_pairs(raw))for k,v in others.items()})
  # Entire front-foam surface, not crossing-only vertices. Include all
  # overlapping body triangles along X (even fully contained regions).
  proj=raw[:,:,[1,2,0]];ph=TriangleHash(proj,3.);maxx=0.;maxnorm=0.;area=0.;projection_area=0.;poly_count=0;face_count=0;maxarea_diff=0.;sumarea=0.;worst=None;positive_bounds=[];total=0.;deep_count=0
  for k,a in enumerate(fg):
   aa=a[:,1:];A=np.column_stack([aa,np.ones(3)]);det=np.linalg.det(A)
   if abs(det)<1e-10:continue
   af=np.linalg.solve(A,a[:,0]);normal_x=1./np.sqrt(1.+np.dot(af[:2],af[:2]));cand=ph.query(np.r_[aa.min(0)-1e-6,-1e3],np.r_[aa.max(0)+1e-6,1e3]);polys=[]
   for j in cand:
    b=raw[j];bb=b[:,1:]
    if b[:,0].min()>=a[:,0].max():continue
    if np.any(bb.min(0)>aa.max(0))or np.any(bb.max(0)<aa.min(0)):continue
    B=np.column_stack([bb,np.ones(3)])
    if abs(np.linalg.det(B))<1e-10:continue
    poly=clip_polygon(aa,bb)
    if len(poly)<3 or polygon_area(poly)<1e-10:continue
    bf=np.linalg.solve(B,b[:,0]);d=af-bf;dd=np.column_stack([poly,np.ones(len(poly))])@d;dep=float(dd.max())
    if dep<=1e-7:continue
    # Exact signed depth to plane. Positive along forward +X is an upper
    # bound to signed perpendicular penetration for this facet.
    if dep>maxx:
     q=poly[dd.argmax()];maxx=dep;worst=dict(seat_front_face=k,body_face=int(j),yz=q.tolist(),seat_x=float(np.r_[q,1.]@af),body_x=float(np.r_[q,1.]@bf),normal_depth_at_point_cm=dep*normal_x)
    maxnorm=max(maxnorm,dep*normal_x)
    if dep>4.:deep_count+=1
    poly=polygon_clip_positive(poly,d)
    if polygon_area(poly)>1e-10:polys.append(poly);poly_count+=1;positive_bounds.append(poly)
   if polys:
    a0=sum(polygon_area(x)for x in polys);a1=union_area(polys);assert a1<=a0+1e-6 and a1<=polygon_area(aa)+1e-6
    projection_area+=a1;area+=a1/normal_x;sumarea+=a0;maxarea_diff=max(maxarea_diff,a0-a1);face_count+=1
  # Exact actual upholstery support by all raw skin, same earlier 0.30cm
  # proximity surface metric: not a force/compression simulation.
  supp=support(raw,t,H,'Back');bounds=np.concatenate(positive_bounds)if positive_bounds else np.zeros((1,2))
  rec=dict(frame=name,native_pairs=len(pairs),components=counts,max_signed_forward_depth_cm=maxx,max_signed_perpendicular_depth_cm=maxnorm,positive_projected_yz_area_cm2=projection_area,positive_seat_front_surface_area_cm2=area,positive_body_polygons=poly_count,front_facets=face_count,projected_sum_before_planar_union_cm2=sumarea,max_overlap_removed_on_facet_cm2=maxarea_diff,penetration_yz_bounds=[bounds.min(0).tolist(),bounds.max(0).tolist()],deep_beyond_4cm_count=deep_count,nearest_support=supp,worst=worst)
  rec['within_contract']=maxx<=.3 and counts['rear']==counts['side']==counts['UpperBridge']==counts['HeadPosts']==counts['BaseRails']==counts['head']==0 and deep_count==0
  rows.append(rec);print(rec,flush=True)
 proof=dict(results=rows,all_pass=all(x['within_contract']for x in rows),back_thickness_cm=4.,source_sha256=hashlib.sha256(Path('ue/Source/RaceSpectator/RoadM2MoldedSeat.inl').read_bytes()).hexdigest(),note='Signed front plane projection over each triangle overlap and exact union of positive polygons per disjoint seat front facet; +X depth conservative relative to normal, full foam rear/cap/hardware checks. No closed solid material compression or force claims. Source 0.3cm allowed at specified body/seat points.')
 (p/args.out).write_text(json.dumps(proof,indent=2));print('PASS',proof['all_pass'],flush=True)
if __name__=='__main__':main()

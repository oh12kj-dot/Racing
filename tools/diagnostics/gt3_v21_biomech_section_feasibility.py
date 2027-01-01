"""V21 exact recorded-pose anatomical overlap sections.
Measure necessary tissue displacement area before proposing deformation.
No model edits, optimizer, compression or native execution. Source chest
quadrant data from primary movement-scanning study is a context, not a
local steering-specific displacement bound.
"""
from gt3_v20_simultaneous_solver import *
from scipy.spatial import ConvexHull
from collections import defaultdict,Counter
Z21=np.load(p/'v21-nonslimming-landmark-diagnostic.npz');I21=Z21['triangles'];tags=Z21['tags'];W21=Z21['vertices'];M21=SkinModel(W21,I21,Z21['joints'],Z21['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(I21),int))
axis=unit(r['neck']-r['pelvis']);length=np.linalg.norm(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);X=np.cross(axis,Y)
def polygon_area(p):
 if len(p)<3:return 0.
 return float(.5*abs(np.dot(p[:,0],np.roll(p[:,1],-1))-np.dot(p[:,1],np.roll(p[:,0],-1))))
def slice_loops(P,F,z):
 # Column 0 lateral, column1 anterior-positive (the cross(axis,Y) is
 # posterior-positive in UE), column2 vertical trunk axis.
 s=P[:,2]-z;ad=defaultdict(set);pos={};segs=[]
 for t in F:
  v=s[t]
  if v.min()>=0. or v.max()<=0.:continue
  edge=[]
  for a,b in zip(t,np.roll(t,-1)):
   da,db=s[a],s[b]
   if da*db<0:
    key=tuple(sorted((int(a),int(b))));q=P[a]+da/(da-db)*(P[b]-P[a]);pos[key]=q[:2];edge.append(key)
  if len(edge)==2:ad[edge[0]].add(edge[1]);ad[edge[1]].add(edge[0])
 unseen=set(ad);out=[];opened=0
 while unseen:
  a=unseen.pop();g={a};st=[a]
  while st:
   for b in ad[st.pop()]:
    if b in unseen:unseen.remove(b);g.add(b);st.append(b)
  if any(len(ad[n])!=2 for n in g):opened+=1;continue
  start=next(iter(g));order=[start];prev=None;n=start
  while True:
   b=next(k for k in ad[n]if k!=prev)
   if b==start:break
   order.append(b);prev,n=n,b
  if len(order)==len(g):out.append(np.array([pos[k]for k in order]))
  else:opened+=1
 return out,opened
def signed_area(p):return float(.5*(np.dot(p[:,0],np.roll(p[:,1],-1))-np.dot(p[:,1],np.roll(p[:,0],-1))))
def orient(p):return p if signed_area(p)>0 else p[::-1]
def clip_half(poly,axis0,sg):
 if len(poly)==0:return poly
 out=[];a=poly[-1];da=sg*a[axis0]
 for b in poly:
  db=sg*b[axis0]
  if (da>=0)!=(db>=0):out.append(a+da/(da-db)*(b-a))
  if db>=0:out.append(b)
  a,da=b,db
 return np.array(out).reshape(-1,2)
def quadrants(poly):
 q={}
 for side,ss in [('R',-1),('L',1)]:
  for ap,ds in [('F',1),('B',-1)]:q[ap+side]=polygon_area(clip_half(clip_half(poly,0,ss),1,ds))
 return q
def cross_sections(pts,F,z):
 torso,opened=slice_loops(pts,F[tags=='T'],z)
 if len(torso)!=1 or opened:return dict(z=z,status='torso section open/ambiguous',closed=len(torso),open=opened)
 tor=orient(torso[0]);h=ConvexHull(tor);hull=orient(tor[h.vertices]);A=polygon_area(tor);err=(float(h.volume)-A)/max(A,1.e-10);qA=quadrants(tor)
 # Strictly separate from geometric extrapolation; reject non-convex core
 # rather than using its hull as an erroneous real body.
 if err>.01:return dict(z=z,status='non-convex core no exact clipping',hull_area_error=err)
 rows={}
 for s in 'RL':
  arms,op=slice_loops(pts,F[tags==s],z);tot=defaultdict(float);lower=defaultdict(float);cnt=0;dv=0.;Ah=0.;hull_excess=0.
  for a in arms:
   a=orient(a);h0=ConvexHull(a);A0=polygon_area(a);ar=float(h0.volume)
   if ar-A0>.02*max(A0,1.e-10):cnt+=1;continue
   aa=orient(a[h0.vertices]);poly=clip_polygon(aa,hull);q=quadrants(poly)
   for k,x in q.items():tot[k]+=x;lower[k]=max(lower[k],max(x-(ar-A0)-(float(h.volume)-A),0.))
   hull_excess+=max(ar-A0,0.)+max(float(h.volume)-A,0.)
   if len(poly):dv=max(dv,float(np.ptp(poly[:,0])));Ah+=polygon_area(poly)
  rows[s]=dict(closed_loops=len(arms),open_loops=op,omitted_nonconvex=cnt,overlap_cm2=Ah,overlap_quadrants_cm2=dict(tot),quadrant_hull_overlap_pct={k:100*x/max(qA[k],1.e-10)for k,x in tot.items()},quadrant_removed_lower_bound_pct={k:100*x/max(qA[k],1.e-10)for k,x in lower.items()},hull_excess_cm2=hull_excess,overlap_transverse_extent_cm=dv)
 return dict(z=z,axial_t=z/length,status='closed torso',core_area_cm2=A,torso_hull_error_pct=100*err,torso_quadrant_cm2=qA,arms=rows)
def classify(P):
 B,C=P['spine_lower'];h=C-B@r['spine_lower'];v=deform_skin(M21,P);t=v[I21];local=(v-h)@B@np.column_stack([Y,-X,axis]);torids=np.flatnonzero(np.isin(tags,['T','Rhip','Lhip','Rleg','Lleg']));tor=t[torids];hh=TriangleHash(tor,3.);rows={};ranges=[]
 nms=np.array(m.names);dom=nms[M21.joints[np.arange(len(v)),np.argmax(M21.weights,axis=1)]]
 for s in 'RL':
  aid=np.flatnonzero(tags==s);a=t[aid];pairs=hh.intersection_pairs(a);recs=[]
  for i,j in pairs:
   d1,ar1=measure(a[i],tor[j],1.);d2,ar2=measure(tor[j],a[i],1.);ita,itb=aid[i],torids[j];c=local[I21[itb]].mean(0);quad=('F'if c[1]>=0 else 'B')+('R'if c[0]<0 else 'L');zs=local[I21[itb],2];reg='/'.join(sorted(set(dom[I21[ita]])))
   recs.append(dict(max_plane_depth_cm=max(d1,d2),projected_area_sum_cm2=ar1+ar2,arm_region=reg,torso_tag=str(tags[itb]),torso_quadrant=quad,torso_axial_range_cm=[float(zs.min()),float(zs.max())],torso_local_center=c.tolist()))
  recs.sort(key=lambda q:q['max_plane_depth_cm'],reverse=True);top=recs[:5];ranges.extend([q['torso_local_center'][2]for q in top])
  rows[s]=dict(pairs=len(recs),top=top,quadrants=dict(Counter(q['torso_quadrant']for q in recs)),arm_regions=dict(Counter(q['arm_region']for q in recs)))
 # Evaluate only anatomically interpretable chest/waist planes; exact top
 # local depths outside the closed torso slice are explicitly unmeasured.
 zs=sorted(set([round(float(z),2)for z in ranges if .15*length<z<.79*length]+[.20*length,.44*length,.68644*length,.76821*length]));sections=[cross_sections(local,I21,z)for z in zs]
 return rows,sections
def main():
 rows=[]
 for name in ('revuelto','cayman','ion','crest'):
  ps,geo,meta=pose_source(name);c,s=classify(ps);r0=dict(name=name,source=meta,exact_crossing_regions=c,cross_sections=s);rows.append(r0)
  best=[]
  for a in s:
   if a['status']=='closed torso':
    for side,b in a['arms'].items():
     if b['overlap_cm2']>0:best.append((max(b['quadrant_removed_lower_bound_pct'].values(),default=0.),side,a['z'],b['overlap_cm2'],b['quadrant_removed_lower_bound_pct']))
  print(name,'worst',[(k,v['top'][:1],v['quadrants'])for k,v in c.items()],'closed overlap',sorted(best,reverse=True)[:4],flush=True)
  (p/'v21-biomech-actual-overlap-sections.json').write_text(json.dumps(rows,indent=2))
if __name__=='__main__':main()


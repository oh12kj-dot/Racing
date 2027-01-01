"""Measure exact V20 mesh neutral axial cross-sections and source shape
non-uniqueness. No deformation or fit attempt. Hip proxies explicitly not
standing/sitting ANSUR measurement because source pose is reclined."""
from gt3_style1_4_grounded_package import *
from scipy.spatial import ConvexHull
from scipy.optimize import brentq
from collections import defaultdict
p=Path('target/driver-redesign-20261229');q=json.loads((p/'v21-anatomical-landmark-source-audit.json').read_text());Z=np.load(p/'v20-whole-garment-diagnostic.npz');I=Z['triangles'];tag=Z['tags'];V=Z['vertices'];VN=Z['neutral_vertices'];axis=unit(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);X=np.cross(axis,Y);length=np.linalg.norm(r['neck']-r['pelvis'])
def cross(V,z,ax=axis):
 val=V@ax-z;segs=[]
 for t in I:
  vv=val[t]
  if vv.min()>=0 or vv.max()<=0:continue
  edge=[]
  for a,b in zip(t,np.roll(t,-1)):
   s0,s1=val[a],val[b]
   if s0*s1<0:edge.append(V[a]+s0/(s0-s1)*(V[b]-V[a]))
  if len(edge)==2:segs.append(edge)
 if not segs:return None
 # Closed section graph; count disconnected loops. Hull approximates taut tape.
 segs=np.asarray(segs);u,iv=np.unique(np.round(segs.reshape(-1,3),5),axis=0,return_inverse=True);adj=defaultdict(list)
 for a,b in iv.reshape(-1,2):adj[a].append(b);adj[b].append(a)
 unseen=set(adj);components=[]
 while unseen:
  n=unseen.pop();ss={n};stack=[n]
  while stack:
   for k in adj[stack.pop()]:
    if k in unseen:unseen.remove(k);ss.add(k);stack.append(k)
  components.append(np.array(list(ss)))
 X0=np.cross(ax,Y);cs=u@np.column_stack([Y,X0]);h=ConvexHull(cs)
 return dict(width_cm=float(np.ptp(cs[:,0])),depth_cm=float(np.ptp(cs[:,1])),convex_tape_cm=float(h.area),hull_area_cm2=float(h.volume),closed_section_components=[len(s)for s in components],extent=cs.min(0).tolist()+cs.max(0).tolist())
levels={n:float(q['landmark_levels'][n]['source_t'])*length for n in ('chestheight','waistheightomphalion','buttockheight','trochanterionheight','crotchheight','axillaheight')}
out={'source_V20_slices':{n:{'axial_cm':z,'neutral_mixed_pose':cross(VN,z),'seated_pose':cross(V,z)}for n,z in levels.items()}}
# Direct torso circumference slice is no longer polluted by lower triangles
# at chest/waist; axilla could include sleeves and is reported with loop count.
# Actual deltoid silhouette in source seated and neutral A-pose: compare
# measurement only in appropriate posture. For standardized arm-down proxy,
# source upper arm has cross section radius5.5, bone center Y +/-21.085.
# Max deltoid below head near shoulder is bounded, not exact ANSUR pose.
u=np.unique(I[np.isin(tag,['R','L','RJ','LJ'])]);sh=(r['upperarm_R']+r['upperarm_L'])/2;out['shoulders']=dict(bone_breadth_cm=float(np.linalg.norm(r['upperarm_R']-r['upperarm_L'])),source_vertical_arm_radius_diameter_proxy_cm=42.17+2*5.5,source_seated_top_15cm_width_cm=float(np.ptp(V[u[np.abs((V[u]-sh)@axis)<15],1])),source_neutral_A_top_15cm_width_cm=float(np.ptp(VN[u[np.abs((VN[u]-sh)@axis)<15],1])),warning='Bideltoid measurement sitting erect arms relaxed at sides; A pose or driver bent arms are not same condition.')
# Exact source anterior/posterior central meridian length along original
# torso contour to suprasternal/cervicale proxies. Cervicale lies above last
# torso ring, close to neck; cannot claim back length without neck landmarks.
Z19=np.load(p/'gt3-v19-neutral-garment-candidate.npz');rings=Z19['vertices'][:18*48].reshape(18,48,3);ts=np.asarray([-.155,-.133,-.103,-.07,0,.12,.25,.34,.44,.56,.68,.80,.89,.96,1.015,1.065,1.105,1.14])
def meridian(t0,t1):
 t=np.r_[t0,ts[(ts>t0)&(ts<t1)],t1];rows=[]
 for tt in t:
  i=min(len(ts)-2,max(0,np.searchsorted(ts,tt)-1));a=(tt-ts[i])/(ts[i+1]-ts[i]);P=(1-a)*rings[i]+a*rings[i+1];rows.append([P[np.argmax(P[:,0])],P[np.argmin(P[:,0])]])
 a=np.asarray(rows);return np.linalg.norm(np.diff(a,axis=0),axis=2).sum(0).tolist()
t0=q['landmark_levels']['waistheightomphalion']['source_t'];t1=q['landmark_levels']['suprasternaleheight']['source_t'];out['trunk_curve']={'source_navel_to_neckfront_proxy_cm':meridian(t0,t1)[0],'source_navel_to_top_torso_rear_proxy_cm':meridian(t0,1.14)[1],'source_vertical_cervicale_beyond_last_torso_ring_cm':(q['landmark_levels']['cervicaleheight']['source_t']-1.14)*length,'warning':'Central source meridian approximates path but no actual suprasternale/cervicale anatomical marker; cannot validate true surface lengths from proxy.'}
th=np.linspace(0,2*np.pi,10001)
def contour(w,d,e):
 pts=np.column_stack([w/2*np.sign(np.cos(th))*np.abs(np.cos(th))**(2/e),d/2*np.sign(np.sin(th))*np.abs(np.sin(th))**(2/e)])
 return float(np.linalg.norm(np.diff(pts,axis=0),axis=1).sum()),float(.5*abs(np.dot(pts[:-1,0],pts[1:,1])-np.dot(pts[1:,0],pts[:-1,1])))
out['cross_section_identifiability']={}
for lab,field in [('chest','chestheight'),('waist','waistheightomphalion')]:
 target=q['stats_cm'][lab+'circumference']['mean'];d0=q['stats_cm'][lab+'depth']['mean'];src=q['landmark_levels'][field]['source'];w=src['breadth_cm'];d=src['depth_cm'];corr=brentq(lambda e:contour(w,d,e)[0]-target,2,15)
 options=[dict(exponent=e,required_width_at_measured_depth_cm=brentq(lambda a:contour(a,d0,e)[0]-target,15,70))for e in (2.,2.5,3.,3.5,4.,6.,8.)]
 out['cross_section_identifiability'][lab]=dict(source_width=w,source_depth=d,source_hull=src['tape_hull_circumference_cm'],target_tape=target,same_width_depth_superellipse_exponent=corr,same_width_depth_area_before_after=[contour(w,d,2.)[1],contour(w,d,corr)[1]],shape_family_nonunique=options,warning='Mathematical shape examples, not measured core geometry. No envelope narrowing/shape adoption.')
(p/'v21-anatomical-section-identifiability.json').write_text(json.dumps(out,indent=2));print(json.dumps(out,indent=2))

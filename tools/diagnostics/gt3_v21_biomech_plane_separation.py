"""Read existing overlap witness maxima and calculate planar separating
translation for closed convex-hull contours. Diagnostic only, not a new
body pose or tissue deformation. Convex hull translation slightly
overestimates tiny nonconvex errors; actual polygon errors reported.
"""
from gt3_v21_biomech_section_feasibility import *
def sat(a,b,dir):
 # Exact interval of translations causing intersection along fixed direction.
 # Start t=0 inside if currently intersecting. The far endpoint is first
 # nonintersecting position in [0,+inf). Include both polygon edge normals.
 lo=-np.inf;hi=np.inf
 for x in (a,b):
  e=np.roll(x,-1,axis=0)-x
  for n in np.column_stack([-e[:,1],e[:,0]]):
   nn=np.linalg.norm(n)
   if nn<1.e-8:continue
   n=n/nn;A=a@n;B=b@n;v=dir@n
   low=A.min()-B.max();high=A.max()-B.min()
   if abs(v)<1.e-9:
    if low>0 or high<0:return 0.
    continue
   t0,t1=sorted((low/v,high/v));lo=max(lo,t0);hi=min(hi,t1)
 if lo>0 or hi<0:return 0.
 return float(max(0.,hi))
def mtv(a,b):
 q=[]
 for x in (a,b):
  e=np.roll(x,-1,axis=0)-x
  for n in np.column_stack([-e[:,1],e[:,0]]):
   if np.linalg.norm(n)<1.e-8:continue
   n=unit(n);A=a@n;B=b@n;v0=float(A.max()-B.min());v1=float(B.max()-A.min());q.extend([(v0,n),(v1,-n)])
 d,n=min(q,key=lambda z:z[0]);return max(0.,d),n.tolist()
res=json.loads((p/'v21-biomech-actual-overlap-sections.json').read_text());out=[]
for case in res:
 options=[]
 for a in case['cross_sections']:
  if a['status']!='closed torso':continue
  for s,b in a['arms'].items():
   if b['overlap_cm2']>0:options.append((max(b['quadrant_removed_lower_bound_pct'].values(),default=0.),s,a['z']))
 pct,s,z=max(options);P,_,_=pose_source(case['name']);B,C=P['spine_lower'];h=C-B@r['spine_lower'];v=deform_skin(M21,P);local=(v-h)@B@np.column_stack([Y,-X,axis]);T,_=slice_loops(local,I21[tags=='T'],z);A,_=slice_loops(local,I21[tags==s],z);core=orient(T[0][ConvexHull(T[0]).vertices]);rows=[]
 for a in A:
  h0=ConvexHull(a);arm=orient(a[h0.vertices]);area=polygon_area(clip_polygon(arm,core))
  if area<=0.:continue
  d,n=mtv(core,arm);rows.append(dict(overlap_hull_cm2=area,min_planar_separating_translation_cm=d,unit_direction_lateral_anterior=n,lateral_outward_cm=sat(core,arm,np.array([-1.,0.])if s=='R'else np.array([1.,0.])),anterior_cm=sat(core,arm,np.array([0.,1.])),arm_hull_extra_cm2=float(h0.volume-polygon_area(a))))
 q=dict(case=case['name'],side=s,axial_z_cm=z,minimum_quadrant_area_to_vacate_pct=pct,plane_contours=rows,warning='Planar noninterpenetration displacement of contours, NOT a GH or elbow shift measurement; actual linked 3D chain, hard surfaces, fixed hands, and deformation needed.')
 out.append(q);print(q,flush=True)
(p/'v21-biomech-plane-separation-proof.json').write_text(json.dumps(out,indent=2))

"""Exact proximal V22 sectional overlap in actual saved posed GH planes.
No tissue or skeleton edits, diagnostic only."""
from road_v22_cayman_true_neutral import *
from scipy.spatial import ConvexHull
from collections import defaultdict
src=Path('tools/diagnostics/gt3_v21_biomech_section_feasibility.py').read_text()
exec(src[src.index('def polygon_area'):src.index('def cross_sections')])
def ring(q,F,h):
 a,opened=slice_loops(q,F,h)
 rows=[]
 for x in a:
  x=orient(x);h0=ConvexHull(x);hull=orient(x[h0.vertices]);area=polygon_area(x);rows.append((x,hull,area,float(h0.volume)-area))
 return rows,opened
def examine(file):
 j=json.loads((p/file).read_text());P={n:(np.asarray(a.get('rotation_from_reference',a.get('rotation'))),np.asarray(a['position_cm']))for n,a in j['pose'].items()};vv=deform_skin(M22,P);out={}
 for s in 'RL':
  a=P['upperarm_'+s][1];b=P['forearm_'+s][1];u=unit(b-a);y=unit(np.cross(u,np.array([1.,0.,0.])));x=unit(np.cross(y,u));Q=np.column_stack([x,y,u]);local=(vv-a)@Q;rows=[]
  for z0 in [2.,4.,6.,8.,10.,12.,14.]:
   arm,ao=ring(local,G[tag22==s],z0);tor,to=ring(local,G[tag22=='T'],z0)
   if len(arm)!=1 or len(tor)!=1 or ao or to:
    rows.append(dict(z=z0,status='open/unidentified separate section',closed_arm=len(arm),open_arm=ao,closed_torso=len(tor),open_torso=to));continue
   A,T=arm[0],tor[0];ap,ah,aa,ae=A;tp,th,ta,te=T
   if ae>.02*aa or te>.02*ta:rows.append(dict(z=z0,status='nonconvex section ambiguous',arm_error=ae/aa,torso_error=te/ta));continue
   overlap=polygon_area(clip_polygon(ah,th));lo=max(overlap-ae-te,0)
   rows.append(dict(z=z0,status='closed nearconvex',arm_area=aa,torso_area=ta,hull_overlap=overlap,overlap_lower=lo,arm_fraction_pct=100*lo/aa,torso_fraction_pct=100*lo/ta,arm_hullerr_pct=100*ae/aa,torso_hullerr_pct=100*te/ta))
  out[s]=rows
 print(file,out,flush=True);return out
out={n:examine(n)for n in ['formula-ax26-v22-arched-neutral-proof.json','crest-v22-low-fixed-seat-neutral-proof.json']};(p/'v22-proximal-arm-section-overlap-proof.json').write_text(json.dumps(out,indent=2))

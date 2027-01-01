"""Bounded photo-derived wheel polish; original exact source candidate never overwritten."""
from pathlib import Path
P=Path('target/driver-redesign-20261229');base=Path('tools/diagnostics/cc0_ax26_photo_metrology_wheel_candidate.py').read_text(encoding='utf-8-sig')
start=base.index('def loft(q,stations,col,g):');end=base.index('def mirror_left',start)
replacement='''from scipy.interpolate import PchipInterpolator
profile_max_deviation={}
def smooth_contour(q,maxdev=.10):
 out=[];dmax=0.;mn=q.min(0);mx=q.max(0)
 for i,p in enumerate(q):
  a=q[i-1];b=p;c=q[(i+1)%len(q)];d=q[(i+2)%len(q)];out.append(b)
  for t in (.25,.5,.75):
   lin=b+(c-b)*t;cur=.5*((2*b)+(-a+c)*t+(2*a-5*b+4*c-d)*t*t+(-a+3*b-3*c+d)*t*t*t);dv=cur-lin;n=np.linalg.norm(dv);cur=lin+dv*min(1.,maxdev/max(n,1e-12));cur=np.clip(cur,mn,mx);n=np.linalg.norm(cur-lin)
   if n>1e-5 and abs(cross(c-b,cur-b))/max(np.linalg.norm(c-b),1e-12)>1e-5:out.append(cur);dmax=max(dmax,float(n))
 return np.asarray(out),dmax
def loft(q,stations,col,g):
 q=np.asarray(q,float)
 if area(q)<0:q=q[::-1]
 cen=q.mean(0);isround=g.startswith(('rubber_grip','rear_mono','rear_clutch','rear_hub')) or g in ('carbon_shell','screen_bezel')
 if isround:
  q,md=smooth_contour(q,.10);profile_max_deviation[g]=md
  # Preserve original max section outline and measured axial extrema; taper cap transitions to round the molded edge.
  stations=list(stations)
  if g.startswith('rubber_grip'):
   x,a=stations[0];y,b=stations[-1];stations=[(x,.67),(x+.06,a)]+stations[1:-1]+[(y-.06,b),(y,.65)]
  elif g.startswith(('rear_mono','rear_clutch','rear_hub')):
   x,a=stations[0];y,b=stations[-1];stations=[(x,a*.975),(x+.025,a)]+stations[1:-1]+[(y-.025,b),(y,b*.975)]
  xs=np.asarray(stations)[:,0];ss=np.asarray(stations)[:,1];assert np.all(np.diff(xs)>0)
  interp=PchipInterpolator(xs,ss);xx=np.sort(np.r_[xs,(xs[1:]+xs[:-1])/2]);stations=list(zip(xx,interp(xx)))
 f=ear(q);rings=[np.c_[np.full(len(q),x),cen+(q-cen)*scale] for x,scale in stations];ts=[]
 ts.extend(rings[0][f[:,::-1]]);ts.extend(rings[-1][f])
 for a,b in zip(rings,rings[1:]):
  for i in range(len(q)):
   j=(i+1)%len(q);ts.extend([[a[i],a[j],b[j]],[a[i],b[j],b[i]]])
 emit(ts,col,g)
'''
base=base[:start]+replacement+base[end:];base=base.replace("if min(u,r,ss)>1e-9:","if min(u,r,ss)>=-1e-10:")
# Add fasteners only where actual front/rear photos show them. Exclude unverified decorative holes.
anchor="T=np.asarray(T);C=np.asarray(C,np.uint8);G=np.asarray(G)"
assert base.count(anchor)==1
fast='''# Visible fastener centres digitized from the same original source photos, ±4 px.
# Manual p35 LED22/23/24/25 physical extra dark lenses; not the screw above.
for px in [(249,278),(273,288),(727,288),(751,278)]:fr_cyl(px,-1.91,.26,.10,[27,31,33],'led_aux_manual_p35',ns=14)
front_screws=[(246,248),(755,248),(315,645),(687,645)]
rear_screws=[(277,323),(721,323),(411,397),(586,397),(303,542),(374,557),(614,502),(700,558),(380,657),(383,689)]
def screw(px,view,x,r):
 y,z=(front([px]) if view=='front' else rear([px]))[0];sg=-1 if view=='front' else 1;lab=view+'_visible_fastener';cylinder([x,y,z],[1,0,0],r,.12,[121,125,128],lab,20);cylinder([x+.085*sg,y,z],[1,0,0],r*.57,.05,[44,46,48],lab+'_recess_visual',12);cylinder([x+.12*sg,y,z],[1,0,0],r*.32,.035,[93,96,98],lab+'_recess_base',6)
for px in front_screws:screw(px,'front',-1.69,.31)
for i,px in enumerate(rear_screws):screw(px,'rear',3.46 if i>=8 else 1.63,.30)
'''
base=base.replace("led_published_total=25,led_photo_visible_modeled=21,led_unverified_locations_omitted=4","led_published_total=25,led_photo_visible_modeled=25,led_unverified_locations_omitted=0");base=base.replace(anchor,fast+anchor).replace("'photo-metrology-wheel-candidate.npz'","'photo-metrology-wheel-polished-candidate.npz'").replace("'photo-metrology-wheel-candidate-proof.json'","'photo-metrology-wheel-polished-candidate-proof.json'").replace("candidate_extent_cm=np.ptp(T,axis=(0,1)).tolist()","polish_profile_max_deviation_cm=profile_max_deviation,front_fastener_photo_px=front_screws,rear_fastener_photo_px=rear_screws,original_candidate_unchanged=True,candidate_extent_cm=np.ptp(T,axis=(0,1)).tolist()")
exec(compile(base,'photo_metrology_polished_generated.py','exec'))
# Render-ready smooth weighted normals from actual mesh topology shared per group.
import math
N=np.zeros_like(T);smooth=[]
for g in np.unique(G):
 idx=np.flatnonzero(G==g);tri=T[idx];v,i=np.unique(np.round(tri.reshape(-1,3),8),axis=0,return_inverse=True);i=i.reshape(-1,3);raw=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]);raw/=np.maximum(np.linalg.norm(raw,axis=1)[:,None],1e-12);acc=np.zeros_like(v)
 for k in range(3):
  u=tri[:,(k+1)%3]-tri[:,k];w=tri[:,(k+2)%3]-tri[:,k];u/=np.maximum(np.linalg.norm(u,axis=1)[:,None],1e-12);w/=np.maximum(np.linalg.norm(w,axis=1)[:,None],1e-12);angle=np.arccos(np.clip((u*w).sum(1),-1,1));np.add.at(acc,i[:,k],raw*angle[:,None])
 acc/=np.maximum(np.linalg.norm(acc,axis=1)[:,None],1e-12);N[idx]=acc[i]
 planar=np.abs(raw[:,0])>.99999;N[idx[planar]]=raw[planar,None,:]
 # Avoid hiding actual sharp edges in fasteners/control spokes; shell and molded elastomer are genuinely smoothed.
 if g.startswith(('generic_rotary_tick','led_')):N[idx]=raw[:,None,:]
np.savez_compressed(R/'photo-metrology-wheel-polished-candidate.npz',triangles=T,colors=C,groups=G,normals=N,front_origin_px=np.array([500,600]),front_cm_per_px=s,reference_width_cm=28.)







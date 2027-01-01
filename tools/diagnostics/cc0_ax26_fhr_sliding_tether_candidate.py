"""Visual-only continuous sliding tether candidate on fixed native FHR and measured yaw.
Uses the existing source ribbon width/anchors, rigid post transport, and one total fixed
webbing length. Not a real mechanical or regulatory design. No body/yoke/pad change.
"""
from pathlib import Path
import time
start=time.perf_counter();p=Path('target/driver-redesign-20261229');s=Path('tools/diagnostics/cc0_ax26_actual_yaw_fhr_screen.py').read_text(encoding='utf8');exec(s[:s.index('result=[]; meshes={}')]);
from scipy.interpolate import PchipInterpolator
from scipy.optimize import brentq
# Source two neutral outer band routes retained, with a continuous rear connector
# across the stationary existing crown. Guide eyes already documented in source.
ends={k:np.array(v['post_end']) for k,v in endpoints.items()};eyes={k:np.array(v['collar_eye']) for k,v in endpoints.items()}
S0={}
for side,sg in [('R',-1),('L',1)]:
 q=np.array([eyes[side],[-21.5,sg*11.5,70.5],[-18.5,sg*11.8,68.7],ends[side]])
 u=np.r_[0,np.cumsum(np.linalg.norm(np.diff(q,axis=0),axis=1))];S0[side]=PchipInterpolator(u,q,axis=0)(np.linspace(0,u[-1],81))
length=lambda q:float(np.linalg.norm(np.diff(q,axis=0),axis=1).sum())
# Top rear surface of actual authored collar, with centerline above rear edge by
# one original ribbon half-width plus a nominal .15cm visual offset. Existing
# eye/end positions kept rather than relocated; intended passage at eyes isolated.
y=np.linspace(-7.5,7.5,81);r=np.abs(y)/13.;x=-16.5+8.5*r**3-6.5-.4;z=60.66+.35*(1-r*r)+13.4+.65
center=np.column_stack([x,y,z]);center[0]=eyes['R'];center[-1]=eyes['L'];
# Smooth short transition into original guide eye with affine endpoint correction.
u=np.clip(1-np.abs(y)/7.5,0,1);w=np.clip(u/.20,0.,1.);w=w*w*(3-2*w)
# centerline along outer collar curve, fixed in all frames. Blend the two end sections.
for j in range(1,len(y)-1):
 side='R' if y[j]<0 else 'L';e=eyes[side];delta=e-np.array([-16.5+8.5*(7.5/13)**3-6.5-.4,e[1],60.66+.35*(1-(7.5/13)**2)+13.4+.65]);center[j]+=delta*(1-w[j])
neutral_total=length(S0['R'])+length(center)+length(S0['L'])
# A smooth chord-relative bow retains the neutral curve's material path.
# A single scalar preserves the combined external arc length; individual sides
# exchange free length through stationary center path, no separate stretching.
t=np.linspace(0,1,81)[:,None]
bow={k:S0[k]-((1-t)*eyes[k]+t*ends[k]) for k in ends}
def path(k,b,a):return (1-t)*eyes[k]+t*b+a*bow[k]
def ribbon(q):
 # width 1cm fixed, native source ribbon width. Continuous frame follows curve.
 d=np.gradient(q,axis=0);d/=np.linalg.norm(d,axis=1)[:,None];e=np.cross(d,[1,0,0]);e/=np.linalg.norm(e,axis=1)[:,None];v=q[:,None]+np.linspace(-.5,.5,5)[None,:,None]*e[:,None];a=v[:-1,:-1];b=v[1:,:-1];c=v[1:,1:];d=v[:-1,1:];return np.stack((np.stack((a,b,c),axis=-2),np.stack((a,c,d),axis=-2)),axis=-3).reshape(-1,3,3),v
out=[]; meshes={}
for label,theta in [('neutral',0.),('negative',float(yaw.min())),('positive',float(yaw.max()))]:
 P,Q=pose(theta,0.,0.,0.);Vn=deform_skin(M,P);T=Vn[F];B={k:head+Q@(ends[k]-head) for k in ends}
 a=brentq(lambda aa:length(path('R',B['R'],aa))+length(path('L',B['L'],aa))+length(center)-neutral_total,0.,2.)
 R=path('R',B['R'],a);L=path('L',B['L'],a);q=np.concatenate([R[::-1],center[1:],L[1:]])
 web,grid=ribbon(q);fixedparts={k:v for k,v in native.items() if k not in (133,134,135,136,137,138)}
 # Collar eye passages have intentional attachment contact, count separately only
 # if *all* crossing strap triangles lie within 0.75cm of either eye; elsewhere fail.
 actual={};guide_only=[]
 for k,v in fixedparts.items():
  inter=TriangleHash(v,3.).intersection_pairs(web)
  if not len(inter):continue
  if k==130:
   ii=np.unique(inter[:,0]);g=web[ii];near=np.minimum(np.linalg.norm(g-eyes['R'],axis=2),np.linalg.norm(g-eyes['L'],axis=2));good=ii[near.max(1)<=.75];sel=np.isin(inter[:,0],good);guide_only=inter[sel].tolist();inter=inter[~sel]
  if len(inter):actual[str(k)]=len(inter)
 # Existing helmet anchor/post geometry moves as a rigid part about exact head pivot.
 posts={str(k):(native[k]-head)@Q.T+head for k in (133,134,136,137)}
 helmet=T[helmet]; helmet_hash=TriangleHash(helmet,3.);body_hits=len(TriangleHash(T,3.).intersection_pairs(web));post_body={k:len(TriangleHash(T,3.).intersection_pairs(v)) for k,v in posts.items()}
 # Independent exact helmet contact and fixed hardware clearance, excluding intended strap/post endpoint junction.
 post_hard={k:{str(j):len(TriangleHash(v,3.).intersection_pairs(post)) for j,v in fixedparts.items() if len(TriangleHash(v,3.).intersection_pairs(post))} for k,post in posts.items()}
 row={'label':label,'yaw_deg':theta,'total_cm':length(q),'neutral_total_cm':neutral_total,'length_error_cm':abs(length(q)-neutral_total),'side_R_cm':length(R),'side_L_cm':length(L),'middle_cm':length(center),'bow_factor':a,'anchor_gaps_cm':[float(np.linalg.norm(q[0]-B['R'])),float(np.linalg.norm(q[-1]-B['L']))],'min_width_cm':float(np.linalg.norm(grid[:,0]-grid[:,-1],axis=1).min()),'max_width_cm':float(np.linalg.norm(grid[:,0]-grid[:,-1],axis=1).max()),'strap_body_pairs':body_hits,'strap_helmet_pairs':len(helmet_hash.intersection_pairs(web)),'strap_fixed_hard':actual,'collar_eye_contact_only_pairs':len(guide_only),'post_body_pairs':post_body,'post_fixed_hard':post_hard}
 out.append(row);meshes[label+'_web']=web;meshes[label+'_curve']=q;meshes[label+'_helmet']=helmet;print(json.dumps(row),flush=True)
 if body_hits or actual or any(post_body.values()) or any(post_hard.values()):break
 # restore helmet index variable shadowing after local output
 helmet=np.flatnonzero(np.isin(Z['materials'],[6,7]))
proof={'scope':'One visual sliding strap/helmet-anchor envelope using existing actual FHR geometry and recorded yaw. No material stretch; body/seat/yoke/pad unchanged. Existing collar eye passages visually represented but actual carrier hardware requires verified source contour. Not a real FHR or safety simulation. Stop at first hard/body violation; no head acceptance.','rows':out,'seconds':time.perf_counter()-start}
(D/'cc0-ax26-fhr-sliding-tether-candidate-proof.json').write_text(json.dumps(proof,indent=2),encoding='utf8');np.savez(D/'cc0-ax26-fhr-sliding-tether-candidate-samples.npz',**meshes,collar=native[130])

"""Re-anchor one standardized 178 cm V22 adult using explicit surface landmarks
and internal joint centers. Diagnostic source/neutral skin, no vehicle fit.
Anthropometry is a synthetic mean-height profile, not an individual scan.
"""
from gt3_v20_simultaneous_solver import *
from scipy.spatial import ConvexHull
from collections import Counter
Z=np.load(p/'v22-true-joint-single-adult-diagnostic.npz')
A=json.loads((p/'v21-anatomical-landmark-source-audit.json').read_text())
Jcal=json.loads((p/'v22-true-joint-single-adult-calibration.json').read_text())
Lcal=json.loads((p/'anthropometry-178cm-landmark-audit.json').read_text())
st=A['stats_cm']; nms=tuple(Z['names']); n=lambda a:nms.index(a)
def mean(key):return Lcal['cm'][key]['mean']
# Heights in centimeters above barefoot floor. Neutral anatomical projections.
H=mean('trochanterionheight')+.32
Ac=mean('acromialheight');K=47.591+3.425
An=mean('lateralmalleolusheight') if 'lateralmalleolusheight' in Lcal['cm'] else 7.388
# Ankle center height approximated by external malleolus plane, not de Leva medial correction.
print('height inputs',H,Ac,K,An,flush=True)
axis=unit(r['neck']-r['pelvis']);up=np.array([0.,0.,1.]);Y=np.array([0.,1.,0.]);U=align(axis,up)
d=Ac-H-48.5
V=Z['vertices'].copy();Apose=Z['neutral_A_garment'].copy();Draw=Z['standard_hanging_garment'].copy()
Ngar=len(Apose);F=Z['garment_triangles'];tags=Z['garment_tags'];J=Z['joints'];WT=Z['weights'];T=Z['triangles'];materials=Z['materials'];old=Z['rest_positions'];src=old.copy()
D=np.zeros_like(V);D[:Ngar]=Draw@U.T
N=np.zeros_like(V);N[:Ngar]=Apose@U.T
# Torso shoulder/sleeve/clavicle region is re-anchored on same measured
# acromion-relative height stations, not globally scaled.
V[:2144]+=d*axis;D[:2144]+=d*up;N[:2144]+=d*up
# Torso bone axes are explicit from pelvis to shoulder. Source seated reference
# retains 20 deg overall spine tilt only as bind pose, not final driving.
for k,t in [('pelvis',0.),('spine_lower',.26),('spine_upper',.56),('chest',.86),('neck',1.)]:
 src[n(k)]=axis*(Ac-H)*t
standing=src@U.T;stdA=standing.copy()
# True head bone is a pivot at old neck top, not helmet geometric centroid.
# Original helmet uses top ring +14.4 cm and estimated naked head top +11.5 cm.
shellids=np.unique(T[materials==6]);hc0=float(V[shellids,2].max()-14.4)
head_center_target=178.-H-11.5
pivot_height=head_center_target-(hc0-old[n('head'),2])
# Upright head orientation retained. Neck root below upper pivot; C7 is a
# posterior surface landmark rather than directly equating it to that pivot.
src[n('head')]=src[n('neck')]+np.array([-1.8,0.,pivot_height-(Ac-H)])
standing[n('head')]=np.array([-1.8,0.,pivot_height]);stdA[n('head')]=standing[n('head')]
# Existing glove and finger geometry moves rigidly with source arm per prior
# exact wrist-center contact proof. Explicit source/standard transformations.
for s in 'RL':
 ids=[i for i,k in enumerate(nms)if k.endswith('_'+s)and k.startswith(('clavicle','upperarm','forearm','hand','finger','thumb'))]
 src[ids]+=d*axis
 mark=Jcal['marker_definitions'][s]
 for k,v in [('upperarm',mark['GH_standard']),('forearm',mark['elbow_center_standard']),('hand',mark['wrist_center_standard'])]:
  standing[n(k+'_'+s)]=U@np.asarray(v)+d*up
 for k,v in [('upperarm',mark['neutral_A_true_centers']['GH']),('forearm',mark['neutral_A_true_centers']['elbow']),('hand',mark['neutral_A_true_centers']['wrist'])]:
  stdA[n(k+'_'+s)]=U@np.asarray(v)+d*up
 for B in (standing,stdA):B[n('clavicle_'+s)]=src[n('clavicle_'+s)]@U.T
 # Reference hand palm axis and reference wrist. Preserve glove dimensions.
 oldW=old[n('hand_'+s)];oldPalm=unit(old[n('finger_2_1_'+s)]-oldW)
 for B,flag in [(standing,'down'),(stdA,'A')]:
  # In anatomical down pose fingers point along forearm; A stance relaxed
  # fingers and forearm share long axis. Use same rotation for hand and digits.
  newLong=unit(B[n('hand_'+s)]-B[n('forearm_'+s)])
  R=align(oldPalm,newLong)
  for i in ids:
   if nms[i].startswith(('finger','thumb')): B[i]=B[n('hand_'+s)]+R@(old[i]-oldW)
 # Equipment vertices: pure glove weights and the same rigid transform.
 vv=np.flatnonzero((np.arange(len(V))>=Ngar)&np.all((WT<1e-9)|((np.char.endswith(np.asarray(nms)[J],'_'+s))&(np.char.startswith(np.asarray(nms)[J],'hand')|np.char.startswith(np.asarray(nms)[J],'thumb')|np.char.startswith(np.asarray(nms)[J],'finger'))),axis=1))
 srcW=src[n('hand_'+s)]; V[vv]+=d*axis
 for B,Q in [(standing,D),(stdA,N)]:
  R=align(oldPalm,unit(B[n('hand_'+s)]-B[n('forearm_'+s)]))
  Q[vv]=B[n('hand_'+s)]+(V[vv]-srcW)@R.T
# Head/neck retained geometry: rigid helmet/head pieces translated to correct
# nude marker, neck-weighted skin follows the explicit collar/head pivots.
rr=np.asarray(nms)[J];headmask=(np.arange(len(V))>=Ngar)&np.all((WT<1.e-9)|np.isin(rr,['head','neck']),axis=1)
vh=np.flatnonzero(headmask)
dhead=src[n('head')]-old[n('head')];dneck=src[n('neck')]-old[n('neck')]
wh=(WT[vh]*(rr[vh]=='head')).sum(1)
base=V[vh].copy();V[vh]+=wh[:,None]*dhead+(1-wh[:,None])*dneck
for B,Q in [(standing,D),(stdA,N)]:
 # Head rigid world upright; neck contour transferred to standard upright body.
 Q[vh]=wh[:,None]*(base-old[n('head')]+B[n('head')])+(1-wh[:,None])*((base-old[n('neck')])@U.T+B[n('neck')])
# The retained neck material may have small chest/torso weights despite a
# head/neck-dominant triangle. Transfer every retained mixed vertex, never
# leave unassigned zero positions (actual 93 source vertices).
mix=np.flatnonzero((np.arange(len(V))>=Ngar)&~headmask&np.any(np.isin(rr,['head','neck']),axis=1))
for vi in mix:
 base=Z['vertices'][vi]
 V[vi]=0.;D[vi]=0.;N[vi]=0.
 for bi,w in zip(J[vi],WT[vi]):
  if w<=1.e-9:continue
  nn=nms[bi]
  V[vi]+=w*(base+src[bi]-old[bi])
  Rot=np.eye(3)if nn=='head'else U
  D[vi]+=w*(Rot@(base-old[bi])+standing[bi]);N[vi]+=w*(Rot@(base-old[bi])+stdA[bi])
# Standard neutral stance explicit, no inferred exact measured AP positions:
# both centers on frontal plane, hip spacing prior source18 cm, knee centers
# ±10.2, ankle ±11.2 chosen normal hip-width standing stance approximate. Lateral external epicondyle
# and malleolus marker coordinates use Reed internal offset, not body width.
tarC=mean('crotchheight')-H if 'crotchheight' in Lcal['cm'] else st['crotchheight']['mean']-H
Trows=[.25,.36,.57,.76,.92,1.];Lrows=[.06,.20,.36,.58,.78,.94,1.04]
proj1=H-K;proj2=K-An
L1=float(np.hypot(proj1,1.2));L2=float(np.hypot(proj2,1.0))
# Keep source reference seated lower joint directions but corrected true lengths.
# Preserve same section perimeters; re-loft axial levels from external height
# intervals. Distal boot pose stays exact shape after translation.
for s,j in [('R',0),('L',1)]:
 sg=-1 if s=='R' else 1
 h0=old[n('thigh_'+s)];k0=old[n('shin_'+s)];a0=old[n('foot_'+s)]
 # Identify bridge ordering by actual part tags vertex dominance, not side assumption.
 starts=2155+j*(2+6+7)*36
 idx=np.arange(starts+72,starts+(2+6+7)*36)
 # Source V20 loop may use opposite ordering. Determine from actual ring location.
 if np.mean(Z['vertices'][idx[:36],1])*sg<0:
  starts=2155+(1-j)*(2+6+7)*36;idx=np.arange(starts+72,starts+(2+6+7)*36)
 assert np.mean(Z['vertices'][idx[:36],1])*sg>0
 hd=np.array([0.,sg*9.,0.]);kd=np.array([0.,sg*10.2,-proj1]);ad=np.array([0.,sg*11.2,-proj1-proj2])
 hs=h0.copy();ks=hs+L1*unit(k0-h0);ank=ks+L2*unit(a0-k0)
 for k,q,b in [('thigh',hs,hd),('shin',ks,kd),('foot',ank,ad)]:
  src[n(k+'_'+s)]=q;standing[n(k+'_'+s)]=b;stdA[n(k+'_'+s)]=b
 oS=np.asarray([h0+(k0-h0)*t for t in Trows]+[k0+(a0-k0)*t for t in Lrows])
 oldBN=h0+unit(np.array([0.,sg*.14,-1.]))*43.5;oldCN=oldBN+unit(np.array([0.,sg*.04,-1.]))*43.
 oN=np.asarray([h0+(oldBN-h0)*t for t in Trows]+[oldBN+(oldCN-oldBN)*t for t in Lrows])
 # External trochanter/epicondyle/malleolus vertical projection stations.
 tro=.32;ep=H-49.939
 stn=np.r_[[tro+(ep-tro)*t for t in Trows],[ep+((H-An)-ep)*t for t in Lrows]]
 def centers(h,k,a):
  return np.asarray([h+(k-h)*q/proj1 if q<=proj1 else k+(a-k)*(q-proj1)/proj2 for q in stn])
 def tangent(c,i):return unit(c[min(i+1,len(c)-1)]-c[max(0,i-1)])
 cS=centers(hs,ks,ank);cD=centers(hd,kd,ad)
 for i in range(13):
  jj=idx[i*36:(i+1)*36]
  V[jj]=cS[i]+(Z['vertices'][jj]-oS[i])@align(tangent(oS,i),tangent(cS,i)).T
  N[jj]=cD[i]+(Z['neutral_A_garment'][jj]-oN[i])@align(tangent(oN,i),tangent(cD,i)).T
  D[jj]=N[jj]
  # True knee blend centered around physical joint, not the exterior condyle.
  u=np.clip((stn[i]-proj1+4.)/8.,0.,1.);u=u*u*(3.-2.*u)
  pe=.12*max(0.,1.-i/3.); j0=[n('pelvis'),n('thigh_'+s),n('shin_'+s),n('foot_'+s)];j1=[pe,(1-pe)*(1-u),(1-pe)*u,0.]
  J[jj]=j0;WT[jj]=j1
 # Existing boot geometry exact rigid external shape; neutral sole tilt
 # removes source toe-up angle, but naked malleolus marker not inferred from boot.
 vv=np.flatnonzero((np.arange(len(V))>=Ngar)&np.all((WT<1e-9)|(rr=='foot_'+s),axis=1))
 V[vv]+=ank-a0
 # Preserve source flat longitudinal sole geometry (source foot longitudinal +X with 1.2cm toe rise).
 Q=align(unit(np.array([22.4,0.,1.2])),np.array([1.,0.,0.]))
 for B,RV in [(standing,D),(stdA,N)]:RV[vv]=B[n('foot_'+s)]+(Z['vertices'][vv]-a0)@Q.T
# Correct the demonstrable boot outsole problem. Old sole occupied Z3.392
# to5.392cm above barefoot ground while BootUpper reached +.935cm. It was
# not an outsole, but an internal bar. Keep heel-toe and breadth exactly,
# preserve shape above ankle, relocate the sole below the foot and taper
# only lower upper shell to the top of genuine thin outsole.
# 0.8cm construction thickness is an explicit visual design estimate,
# not published OEM racing boot CAD. Ground barefoot z=-H, sole underside
# -0.4cm (equipment). This changes boot contour/contact; no old pedal proof.
shoe_floor=-H-.4;shoe_top=-H+.4
boot_data=[]
for s in 'RL':
 side_mask=np.all((WT<1.e-9)|(rr=='foot_'+s),axis=1)
 iv0=np.unique(T[materials==4]);iv0=iv0[side_mask[iv0]]
 iv1=np.unique(T[materials==5]);iv1=iv1[side_mask[iv1]]
 allv=np.r_[iv0,iv1];ank=standing[n('foot_'+s)]
 before=D[allv].copy()
 z0=float(D[iv0,2].min());z1=float(D[iv1,2].min());z2=float(D[iv1,2].max())
 # Upper low skin extends to honest outsole upper; its original
 # ankle and above remain exact. No X/Y reshaping.
 for xx in np.unique(np.round(D[iv0,0],3)):
  row=iv0[np.abs(D[iv0,0]-xx)<.001];lo=float(D[row,2].min());hi=float(D[row,2].max());u=(D[row,2]-lo)/(hi-lo);uh=np.clip((u-.30)/.70,0.,1.);uh=uh*uh*(3.-2.*uh);D[row,2]=(shoe_top-.2)+(hi-(shoe_top-.2))*uh
 D[iv1,2]=shoe_floor+(D[iv1,2]-z1)/(z2-z1)*(shoe_top-shoe_floor)
 N[allv]=D[allv]
 delta=D[allv]-before;R=align(unit(np.array([22.4,0.,1.2])),np.array([1.,0.,0.]))
 V[allv]+=delta@R
 boot_data.append(dict(side=s,old_upper_bottom=z0+H,old_sole_limits=[z1+H,z2+H],new_upper_bottom=float(D[iv0,2].min()+H),new_sole_limits=[float(D[iv1,2].min()+H),float(D[iv1,2].max()+H)],max_XY_delta=float(abs(delta[:,:2]).max()),source_boot_long_cm=float(np.ptp(D[allv,0])),source_boot_width_cm=float(np.ptp(D[allv,1]))))
# Crotch seam exterior landmark re-anchoring, then recreate branches from
# exact topology and their new thigh ring centers. No arbitrary global scale.
arc=np.arange(2144,2155)
for Rv,az in [(V,axis),(D,up),(N,up)]:
 Rv[arc]+=d*az
 # Preserve original V21 curved seam, now shifted by correct H reference.
 # Root sagittal edge from torso waist and shared 11 intermediate vertices.
 waist=Rv[5*48:6*48];ends=sorted(np.argsort(abs(waist[:,1]))[:2].tolist());seqs=[list(range(5*48+ends[0],5*48+ends[1]+1))+arc[::-1].tolist(),list(range(5*48+ends[1],6*48))+list(range(5*48,5*48+ends[0]+1))+arc.tolist()]
 delta=tarC-float((Rv[arc]@az).min());Rv[arc]+=delta*az
 for j,seq in enumerate(seqs):
  start=2155+j*15*36
  for i,t in enumerate((1./3,2./3)):Rv[start+i*36:start+(i+1)*36]=(1-t)*Rv[seq]+t*Rv[start+72:start+108]
# A genuine A-pose rig, not source old cramped seat bind. Standard
# anthropometric relaxed arms-down posture can have modest outward
# abduction because the deltoid/outer torso touch; no external length change.
# Use one symmetric 15 deg anatomical relaxed hanging position (not ANSUR measurement pose) and preserve
# all sections under a single proper rigid rotation about GH.
for s,sidebase in [('R',864),('L',1504)]:
 sg=-1 if s=='R'else 1
 gh=standing[n('upperarm_'+s)].copy()
 Rot=axis_rot([1.,0.,0.],sg*15.)
 ids=np.arange(sidebase+64,sidebase+640)
 D[ids]=gh+(D[ids]-gh)@Rot.T
 for k in nms:
  if k.endswith('_'+s)and k.startswith(('forearm','hand','finger','thumb')):standing[n(k)]=gh+Rot@(standing[n(k)]-gh)
 vv=np.flatnonzero((np.arange(len(V))>=Ngar)&np.all((WT<1e-9)|((np.char.endswith(rr,'_'+s))&(np.char.startswith(rr,'hand')|np.char.startswith(rr,'finger')|np.char.startswith(rr,'thumb'))),axis=1))
 D[vv]=gh+(D[vv]-gh)@Rot.T
 c0=0 if s=='R'else 24
 seq=[11*48+k%48 for k in range(c0-6,c0+7)]+[i*48+(c0+6)%48 for i in range(12,16)]+[15*48+k%48 for k in range(c0+5,c0-7,-1)]+[i*48+(c0-6)%48 for i in range(14,11,-1)]
 for i,t in enumerate((1./3,2./3)):D[sidebase+i*32:sidebase+(i+1)*32]=(1-t)*D[seq]+t*D[sidebase+64:sidebase+96]
# Measured buttock cross-section deficit at exact real landmark:
# depth21.76/girth98.14 vs 24.706/102.806cm. Increase AP without narrowing
# lateral width. Fit depth first and round the local perimeter if required.
from scipy.optimize import brentq
hb=st['buttockheight']['mean']-H
def section(q,h):
 tri=q[F];d0=tri[:,:,2]-h;pts=[]
 for k in range(3):
  j=(k+1)%3;good=d0[:,k]*d0[:,j]<0
  a=tri[good,k];b=tri[good,j];u=(h-a[:,2])/(b[:,2]-a[:,2]);pts.extend((a+u[:,None]*(b-a))[:,:2])
 return np.asarray(pts)
def metric(q):
 v=section(q,hb);return np.array([np.ptp(v[:,1]),np.ptp(v[:,0]),ConvexHull(v).area])
hip0=N.copy();before=metric(hip0)
ids=np.unique(F[np.isin(tags,['Rhip','Lhip','Rleg','Lleg'])]);ids=np.unique(np.r_[ids,np.arange(288)])
def sculpt(q,k):
 a=q.copy();v=a[ids];t=np.clip(1.-abs(v[:,2]-hb)/8.,0.,1.);t=t*t*(3.-2.*t)
 # No lateral narrowing. Preserve all measured upper/lower unrelated
 # limb radii; local posterior/anterior contour expands in AP only.
 a[ids,0]*=1.+k*t
 return a
k=brentq(lambda k:metric(sculpt(hip0,k))[1]-st['buttockdepth']['mean'],0.,.8)
N=sculpt(N,k);D=sculpt(D,k);hip_after=metric(N)
# Torso source contour measurements at explicit unchanged homologous rows.
ts=np.array([-.155,-.133,-.103,-.07,0,.12,.25,.34,.44,.56,.68,.80,.89,.96,1.015,1.065,1.105,1.14])
def ring_at(q,key):
 h=st[key]['mean']-H;stations=48.5*ts+d;i=int(np.clip(np.searchsorted(stations,h)-1,0,16));u=(h-stations[i])/(stations[i+1]-stations[i]);v=(1-u)*q[i*48:(i+1)*48]+u*q[(i+1)*48:(i+2)*48];xy=v[:,:2];return dict(breadth=float(np.ptp(xy[:,1])),depth=float(np.ptp(xy[:,0])),girth=float(ConvexHull(xy).area),height_cm=h+H)
torso={k:ring_at(D,k)for k in ['chestheight','waistheightomphalion']}
# Geometry proof, explicit neutral marker versus equipment outer.
bootids=np.unique(T[np.isin(materials,[4,5])]);gids=np.unique(F)
edge=Counter(tuple(sorted((int(a),int(b))))for t in F for a,b in zip(t,np.roll(t,-1)))
def areas(q):
 t=q[F];return np.linalg.norm(np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]),axis=1)/2.
proof=dict(stature_marker_cm=H+head_center_target+11.5,hip_center_height=H,acromial_height=Ac,acromion_breadth_cm=42.17,cervicale_surface_height=st['cervicaleheight']['mean'],suprasternale_surface_height=st['suprasternaleheight']['mean'],crotch_height=H+float((D[arc]@up).min()),crotch_expected=H+tarC,head_center_marker_height=H+head_center_target,helmet_outer_top_height=H+float(D[shellids,2].max()),boot_outer_floor_height=H+float(D[bootids,2].min()),boot_construction=boot_data,naked_ankle_surface_height_proxy=An,neutral_knee_center_height=K,internal_arm_length_cm=[28.895,28.95],internal_leg_length_cm=[L1,L2],source_leg_length_cm=[float(np.linalg.norm(src[n('shin_R')]-src[n('thigh_R')])),float(np.linalg.norm(src[n('foot_R')]-src[n('shin_R')]))],torso=torso,buttock_section_before=before.tolist(),buttock_section_after=hip_after.tolist(),buttock_measurement_targets=[st['hipbreadth']['mean'],st['buttockdepth']['mean'],st['buttockcircumference']['mean']],buttock_local_AP_coefficient=k,garment_closed_manifold=bool(all(x==2 for x in edge.values())),garment_minimum_triangle_area_cm2=[float(areas(q).min()) for q in (V,D,N)],triangles=len(T),bones=len(nms),joint_names=list(nms),source_seated_diagnostic_centers=src.tolist(),canonical_A_rest_positions=stdA.tolist(),standing_centers=standing.tolist(),A_pose_centers=stdA.tolist(),limitations=['Stand height nude scalp landmark inferred from original head-top estimate 11.5; actual helmet is equipment and taller. No naked head scan.','Hip width18 and knee/ankle stance estimates not measured internal centers; Reed lateral landmarks differ from neutral center definition.','Ankle center uses lateral malleolus vertical proxy; no medial sphyrion. Corrected wearing outsole thickness is an explicit design estimate; physical contact/fit requires new proof.','No individual 3D scan. No source geometry fit, skin self/penetration or rig acceptance.'])
# Canonical rest axes and old-glove-index rigid rebind map. Matrices are
# component-space anatomical frames (first axis long bone), not imported
# UE local transforms. Asset author derives local matrices with coherent
# parent inverse; eventual import must verify actual component rest.
rest_axes={};glove={}
for idx,k in enumerate(nms):
 children=[j for j,q in enumerate(Z['parent_names'])if q==k]
 if k.startswith('hand_'):
  ch=n('finger_2_1_'+k[-1]);long=unit(stdA[ch]-stdA[idx])
 elif k.startswith('clavicle_'):long=unit(stdA[n('upperarm_'+k[-1])]-stdA[idx])
 elif k.startswith('pelvis'):long=unit(stdA[n('spine_lower')]-stdA[idx])
 elif k.startswith('foot_'):long=np.array([1.,0.,0.])
 elif k=='head':long=np.array([0.,0.,1.])
 elif children:long=unit(stdA[children[0]]-stdA[idx])
 else:
  pa=str(Z['parent_names'][idx]);long=unit(stdA[idx]-stdA[n(pa)])if pa in nms else up
 # Preserve side-oriented joint plane, use robust non-collinear axis.
 hint=Y if abs(long@Y)<.95 else up
 cross=unit(hint-long*(hint@long));perp=unit(np.cross(long,cross));rest_axes[k]=np.column_stack([long,cross,perp]).tolist()
for s in 'RL':
 o=m.rest_positions[n('hand_'+s)]
 oldPalm=unit(old[n('finger_2_1_'+s)]-old[n('hand_'+s)])
 Ahand=stdA[n('hand_'+s)];Rgl=align(oldPalm,unit(Ahand-stdA[n('forearm_'+s)]))
 correction=.195*oldPalm
 glove[s]=dict(V17_old_wrist_center=o.tolist(),new_A_wrist_center=Ahand.tolist(),V17_old_to_A_rotation=Rgl.tolist(),old_wrist_to_true_cm=correction.tolist(),position_mapping='Ahand + Rgl @ (oldV17vertex - oldV17wrist - correction); actual target new wrist=oldTarget+oldPoseR@correction; newPoseDelta=oldPoseR@Rgl.T. Digit absolute target positions unchanged.')
proof['canonical_component_axes']=rest_axes;proof['V17_exact_glove_rebind']=glove
dst=p/'v22-single-adult-whole-neutral-diagnostic.npz'
np.savez_compressed(dst,vertices=N,triangles=T,joints=J,weights=WT,materials=materials,names=np.asarray(nms),rest_positions=stdA,source_seated_diagnostic_vertices=V,source_seated_diagnostic_centers=src,parent_names=Z['parent_names'],standard_standing_vertices=D,neutral_A_vertices=N,standing_centers=standing,neutral_A_centers=stdA,garment_triangles=F,garment_tags=tags,canonical_component_axes=np.asarray([rest_axes[k] for k in nms]),retained_original_source_face_ids=np.flatnonzero(np.isin(m.materials,[3,4,5,6,7])|((m.materials==2)&np.all(np.isin(np.asarray(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]][m.triangles],['head','neck']),axis=1))))
(p/'v22-single-adult-whole-neutral-proof.json').write_text(json.dumps(proof,indent=2))
print({k:v for k,v in proof.items()if k not in ['source_seated_diagnostic_centers','canonical_A_rest_positions','standing_centers','A_pose_centers','joint_names']},flush=True)






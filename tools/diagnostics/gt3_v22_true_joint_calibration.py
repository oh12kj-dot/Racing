"""V22 single 178cm adult: correct source external arm lengths vs internal
joint centers, re-loft existing structured V21 sleeves around actual hinge
chain, retain adult torso/limb outer measurements and separate gloves.
Diagnostic NPZ only. No runtime assets, no global scale.
"""
from gt3_v20_simultaneous_solver import *
from collections import defaultdict
Z=np.load(p/'v21-nonslimming-landmark-diagnostic.npz');V0=Z['vertices'];VN0=Z['neutral_vertices'];I22=Z['triangles'];tags22=Z['tags'];J0=Z['joints'];WT0=Z['weights'];names=m.names;rest=m.rest_positions.copy();ax=unit(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);L1=33.9-3.45-1.555;L2=27.2+1.555+.195;Ltot=L1+L2
assert abs(L1-28.895)<1.e-9 and abs(L2-28.95)<1.e-9
U=[.08,.17,.30,.46,.62,.76,.88,.96,.99];F=[.025,.10,.19,.30,.45,.60,.75,.90,1.05]
stations=np.r_[[33.9*x-3.45 for x in U],[L1+1.555+27.2*x for x in F]]
def smooth(a):a=np.clip(a,0.,1.);return a*a*(3.-2*a)
def dense(j,w):
 x=np.zeros((len(j),len(names)))
 np.add.at(x,(np.arange(len(j))[:,None],j),w);return x
WW=dense(J0,WT0);V=V0.copy();VN=VN0.copy();VD=VN0.copy();markers={};shifts={};axes={}
def old_centers(A,E,W):
 start=A+(r['neck']-A)*.035
 return np.array([start+(E-start)*t for t in U]+[E+(W-E)*t for t in F])
def new_centers(A,G,E,W,u,v):
 out=[]
 for i,s in enumerate(stations):
  c=(G+s*u)if s<=L1 else(E+(s-L1)*v)
  # Preserve old deltoid shell center fade, only proximal shoulder to torso.
  if i<len(U):c+=(1-U[i])*.035*(r['neck']-A)
  out.append(c)
 return np.asarray(out)
def tangent(c,i):return unit(c[min(i+1,len(c)-1)]-c[max(i-1,0)])
def length_ring(x):
 return float(np.linalg.norm(np.roll(x,-1,axis=0)-x,axis=1).sum())
def make_ring_weights(s,station):
 cl='clavicle_'+s;u='upperarm_'+s;l='forearm_'+s;w='hand_'+s;x=np.zeros(len(names));clw=.5*(1-smooth((station+.75)/4.75));fore=smooth((station-(L1-4.))/(8.));hand=.35*smooth((station-(Ltot-1.5))/3.)
 for n,f in ((cl,clw),(u,(1-clw)*(1-fore)),(l,(1-clw)*fore*(1-hand)),(w,(1-clw)*fore*hand)):x[names.index(n)]+=f
 return x
def pose_centers(A,u,v):
 # Standard neutral acromion-to-GH axial offset is attached to thorax
 # (down along body axis), NOT rotated outwards with raised humerus.
 # Lateral offset0; measured alternative uncertainty recorded separately.
 G=A-3.45*ax;E=G+L1*u;W=E+L2*v
 return G,E,W
ring_errors=[]
base=18*48
for side,c0 in [('R',0),('L',24)]:
 sg=-1 if side=='R'else 1;A=r['upperarm_'+side];oldE=r['forearm_'+side];oldW=r['hand_'+side];uS=unit(oldE-A);vS=unit(oldW-oldE);uN=np.array([0.,sg*.707106781,-.707106781]);vN=unit(np.array([.25,sg*.63,-.735]));oldEN=A+33.9*uN;oldWN=oldEN+27.2*vN
 G,E,W=pose_centers(A,uS,vS);GN,EN,WN=pose_centers(A,uN,vN);GD,ED,WD=pose_centers(A,-ax,-ax)
 # New true rest centers at original semantic names; all other bones
 # unchanged except same-side rigid translated fingers.
 for n,q in zip(('upperarm_','forearm_','hand_'),(G,E,W)):rest[names.index(n+side)]=q
 palm=unit(r['finger_2_1_'+side]-oldW);delta=W-.195*palm-oldW;shifts[side]=delta
 for i,n in enumerate(names):
  if n.endswith('_'+side)and n.startswith(('finger','thumb')):rest[i]+=delta
 # Real segment axes in source reference and neutral standardized pose.
 hinge=unit(np.cross(uS,vS));axes[side]=dict(upper_long=uS.tolist(),forearm_long=vS.tolist(),elbow_hinge_normal=hinge.tolist(),pronation_axis=vS.tolist(),wrist_palm_long=palm.tolist(),wrist_across=unit(r['finger_3_1_'+side]-r['finger_0_1_'+side]).tolist(),standard_upper_long=(-ax).tolist(),standard_hinge_axis=Y.tolist(),A_pose_hinge=unit(np.cross(uN,vN)).tolist())
 # External arm landmarks are defined in standard anatomical projected
 # posture, not falsely identified with old posed bone pivots. Radiale and
 # stylion longitudinal planes; lateral surface points are not measured.
 Rad=ED-1.555*(-ax) # E center proximal radiale => radiale distal
 Rad=ED+1.555*(-ax)
 Sty=WD-.195*(-ax);Tip=Sty+19.5*(-ax)
 markers[side]=dict(acromion=A.tolist(),GH_standard=GD.tolist(),elbow_center_standard=ED.tolist(),radiale_projection=Rad.tolist(),wrist_center_standard=WD.tolist(),stylion_projection=Sty.tolist(),middle_tip_extended_projection=Tip.tolist(),acromion_radiale_cm=float(np.dot(Rad-A,-ax)),radiale_stylion_cm=float(np.dot(Sty-Rad,-ax)),stylion_tip_cm=float(np.dot(Tip-Sty,-ax)),true_wrist_tip_cm=float(np.dot(Tip-WD,-ax)),source_rest_true_centers=dict(GH=G.tolist(),elbow=E.tolist(),wrist=W.tolist()),neutral_A_true_centers=dict(GH=GN.tolist(),elbow=EN.tolist(),wrist=WN.tolist()),source_rest_external_acromion=A.tolist(),source_arm_outer_radii_preserved=True,uncertainty='Radiale/stylion axial projection planes, not a measured individual lateral skin point. GH axial 3.45cm inferior. Independent 3D motion model reports medial2.2/inferior3.7; Reed seated coronal same acromion. No additive use.')
 oldS=old_centers(A,oldE,oldW);oldN=old_centers(A,oldEN,oldWN);newS=new_centers(A,G,E,W,uS,vS);newN=new_centers(A,GN,EN,WN,uN,vN);newD=new_centers(A,GD,ED,WD,-ax,-ax)
 start=base+64
 for i,ss in enumerate(stations):
  ii=slice(start+i*32,start+(i+1)*32);old=V0[ii];oldn=VN0[ii]
  V[ii]=newS[i]+(old-oldS[i])@align(tangent(oldS,i),tangent(newS,i)).T
  VN[ii]=newN[i]+(oldn-oldN[i])@align(tangent(oldN,i),tangent(newN,i)).T
  VD[ii]=newD[i]+(oldn-oldN[i])@align(tangent(oldN,i),tangent(newD,i)).T
  # Source ring perimeter exactly invariant under rigid transformation.
  ring_errors.extend([abs(length_ring(old)-length_ring(V[ii])),abs(length_ring(oldn)-length_ring(VN[ii])),abs(length_ring(oldn)-length_ring(VD[ii]))])
  WW[ii]=make_ring_weights(side,ss)
 # Existing torso ring topology unchanged. Reconnect shoulder bridge rows to
 # new proximal sleeve positions, weights following the same material points.
 seq=[11*48+k%48 for k in range(c0-6,c0+7)]+[i*48+(c0+6)%48 for i in range(12,16)]+[15*48+k%48 for k in range(c0+5,c0-7,-1)]+[i*48+(c0-6)%48 for i in range(14,11,-1)]
 for j,t in enumerate((1./3,2./3)):
  ii=slice(base+j*32,base+(j+1)*32)
  V[ii]=(1-t)*V[seq]+t*V[start:start+32];VN[ii]=(1-t)*VN[seq]+t*VN[start:start+32];VD[ii]=(1-t)*VD[seq]+t*VD[start:start+32];WW[ii]=(1-t)*WW[seq]+t*WW[start:start+32]
 base+=(2+18)*32
assert base==2144
J=np.argsort(WW,axis=1)[:,-4:][:,::-1];WT=np.take_along_axis(WW,J,axis=1);WT/=WT.sum(1)[:,None]
# Retained rigid pieces; no old fused/cross-palette torso seam. Same exact
# source glove outer geometry translates as a whole; all phalange spacing,
# materials, indices, weights unchanged, true pivot separately located.
dom=np.array(names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
retain=np.isin(m.materials,[3,4,5,6,7])|((m.materials==2)&np.all(np.isin(dom[m.triangles],['head','neck']),axis=1));ri=m.triangles[retain];ids,ix=np.unique(ri,return_inverse=True);RV=m.vertices[ids].copy();rj=m.joints[ids];rw=m.weights[ids];rn=np.array(names)[rj]
for s,delta in shifts.items():
 is_hand=np.all((rw<1.e-8)|((np.char.endswith(rn,'_'+s))&(np.char.startswith(rn,'hand')|np.char.startswith(rn,'finger')|np.char.startswith(rn,'thumb'))),axis=1)
 RV[is_hand]+=delta
# Source garment and retained pieces combined; actual material indices retained.
tris=np.concatenate([I22,ix.reshape(-1,3)+len(V)]);materials=np.r_[np.zeros(len(I22),int),m.materials[retain]]
np.savez_compressed(p/'v22-true-joint-single-adult-diagnostic.npz',vertices=np.concatenate([V,RV]),triangles=tris,joints=np.concatenate([J,rj]),weights=np.concatenate([WT,rw]),materials=materials,names=np.array(names),rest_positions=rest,parent_names=np.asarray(m.parent_names,dtype=str),garment_vertices=V,garment_triangles=I22,garment_tags=tags22,neutral_A_garment=VN,standard_hanging_garment=VD,old_to_new_hand_translation=np.asarray([shifts['R'],shifts['L']]))
def vol(q):return float(np.einsum('ij,ij->i',q[I22[:,0]],np.cross(q[I22[:,1]],q[I22[:,2]])).sum()/6.)
proof=dict(single_adult_stature_cm=178.,external_acromion_breadth_cm=float(np.linalg.norm(r['upperarm_R']-r['upperarm_L'])),true_upperarm_cm=L1,true_forearm_cm=L2,true_wrist_tip_cm=19.305,marker_definitions=markers,axes=axes,source_garment_faces=len(I22),retained_faces=int(retain.sum()),total_faces=len(tris),skeleton_count=len(names),ring_perimeter_max_delta_cm=max(ring_errors),unchanged_source_torso_and_lower=bool(np.array_equal(V[2144:],V0[2144:])),source_joint_length_checks={s:[float(np.linalg.norm(rest[names.index('forearm_'+s)]-rest[names.index('upperarm_'+s)])),float(np.linalg.norm(rest[names.index('hand_'+s)]-rest[names.index('forearm_'+s)]))]for s in 'RL'},volumes=[vol(V),vol(VN),vol(VD)],source='de Leva 1996 male Table2 axial offsets (3.45/1.555/.195cm); exact original ANSUR 913 surface medians; neutral external projection calibration separate from seated GH relation, 3D lateral uncertainty not double counted',limitation='No native bind/asset, no claim individual MRI. Standard hanging garment core contact and seated physical fit require separate exact checks; skin outer ring circumferences unchanged; arm landmark positions are external projection planes, not source-scanned landmarks.')
(p/'v22-true-joint-single-adult-calibration.json').write_text(json.dumps(proof,indent=2));print({k:v for k,v in proof.items()if k not in ('marker_definitions','axes')},flush=True)


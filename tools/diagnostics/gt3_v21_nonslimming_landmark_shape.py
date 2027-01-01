"""One non-slimming V21 landmark correction diagnostic:
crotch seam to measured axial target, chest/waist tape girth increase with
source chest lateral/AP extrema unchanged and waist dimensions increased to
same-location ANSUR means. No clothing thickness estimate; not a scan.
"""
from gt3_v20_simultaneous_solver import *
from scipy.spatial import ConvexHull
from scipy.optimize import brentq
from collections import defaultdict
from scipy.interpolate import PchipInterpolator
audit=json.loads((p/'v21-anatomical-landmark-source-audit.json').read_text());Z=np.load(p/'v20-whole-garment-diagnostic.npz');V=Z['vertices'].copy();VN=Z['neutral_vertices'].copy();I=Z['triangles'];tags=Z['tags'];N=48
ax=unit(r['neck']-r['pelvis']);Y=np.array([0.,1.,0.]);X=np.cross(ax,Y);length=np.linalg.norm(r['neck']-r['pelvis']);ts=np.asarray([-.155,-.133,-.103,-.07,0,.12,.25,.34,.44,.56,.68,.80,.89,.96,1.015,1.065,1.105,1.14])
def points_at(v,t):
 i=min(len(ts)-2,max(0,np.searchsorted(ts,t)-1));u=(t-ts[i])/(ts[i+1]-ts[i]);return (1-u)*v[i*N:(i+1)*N]+u*v[(i+1)*N:(i+2)*N]
def met(P):
 coords=P@np.column_stack([Y,X]);h=ConvexHull(coords);return dict(width=float(np.ptp(coords[:,0])),depth=float(np.ptp(coords[:,1])),girth=float(h.area),area=float(h.volume))
tc=audit['landmark_levels']['chestheight']['source_t'];tw=audit['landmark_levels']['waistheightomphalion']['source_t'];ch=met(points_at(V,tc));wa=met(points_at(V,tw))
wtarget=audit['stats_cm']['waistbreadth']['mean'];dtarget=audit['stats_cm']['waistdepth']['mean'];wc=wtarget/wa['width'];dc=dtarget/wa['depth']
# Smooth axial profile, flat at the two measured ring brackets, zero outside
# immediate neighboring regions. No width reduction anywhere.
def influence(t,lo,hi,fade):
 d=max(lo-t,t-hi,0.);u=np.clip(1.-d/fade,0.,1.);return float(u*u*(3.-2*u))
def deform_torso(vc,eW,eC):
 out=vc.copy()
 for i in range(5,18):
  t=ts[i];P=vc[i*N:(i+1)*N];c=ax*(t*length);uv=(P-c)@np.column_stack([Y,X]);a=max(np.max(abs(uv[:,0])),1.e-8);b=max(np.max(abs(uv[:,1])),1.e-8)
  fW=influence(t,.12,.25,.18);fC=influence(t,.68,.80,.20);qq=2.+fW*(eW-2.)+fC*(eC-2.)
  z=uv/np.array([a,b]);z/=np.maximum(np.linalg.norm(z,axis=1)[:,None],1.e-8);factor=np.maximum((abs(z[:,0])**qq+abs(z[:,1])**qq)**(-1./qq),1.)
  yz=uv*factor[:,None]*np.array([1.+fW*(wc-1.),1.+fW*(dc-1.)]);out[i*N:(i+1)*N]=c+yz[:,0,None]*Y+yz[:,1,None]*X
 return out
tW=audit['stats_cm']['waistcircumference']['mean'];tC=audit['stats_cm']['chestcircumference']['mean']
eW=brentq(lambda e:met(points_at(deform_torso(V,e,2.),tw))['girth']-tW,2.,10.);eC=brentq(lambda e:met(points_at(deform_torso(V,eW,e),tc))['girth']-tC,2.,10.)
W=deform_torso(V,eW,eC);WN=deform_torso(VN,eW,eC)
# Shared shoulder bridge rings follow changed torso boundary without
# translating the original distal sleeve. Source exact sequence from V19.
holes={'R':0,'L':24};oldbase=18*N
for s,c0 in holes.items():
 seq=[11*N+k%N for k in range(c0-6,c0+7)]+[i*N+(c0+6)%N for i in range(12,16)]+[15*N+k%N for k in range(c0+5,c0-7,-1)]+[i*N+(c0-6)%N for i in range(14,11,-1)]
 # V19 order two shoulder bridge rings then 18 sleeve rings, M=32.
 for j,t in enumerate((1./3,2./3)):
  k=oldbase+j*32;W[k:k+32]+=(1-t)*(W[seq]-V[seq]);WN[k:k+32]+=(1-t)*(WN[seq]-VN[seq])
 oldbase+=(2+18)*32
assert oldbase==2144
# Exact shared crotch seam lower bound from topology, not arbitrary offset.
ed=defaultdict(set)
for t,k in zip(I,tags):
 for a,b in zip(t,np.roll(t,-1)):ed[tuple(sorted((int(a),int(b))))].add(str(k))
ids=np.unique([a for a,g in ed.items()if 'Rhip'in g and 'Lhip'in g]);oldmin=float(min(VN[ids]@ax));target=float(audit['landmark_levels']['crotchheight']['source_t']*length)
assert len(ids)==13 and target<oldmin
waist=np.array(V[5*N:6*N]);ends=sorted(np.argsort(abs(waist[:,1]))[:2].tolist());arc=list(range(2144,2155));seqs=[list(range(5*N+ends[0],5*N+ends[1]+1))+arc[::-1],list(range(5*N+ends[1],6*N))+list(range(5*N,5*N+ends[0]+1))+arc]
crotch=VN[arc]@ax;curve=np.sin(np.pi*np.arange(1,12)/12.)
delta=brentq(lambda d:float(min(crotch-d*curve))-target,0.,15.)
# Shared center seam remains same fore/aft/lateral, moves only along trunk
# axis to physically lower crotch. Bridge follows its barycentric construction.
for a,f in zip(arc,curve):W[a]-=delta*f*ax;WN[a]-=delta*f*ax
for j,seq in enumerate(seqs):
 assert len(seq)==36
 start=2155+j*(2+6+7)*36
 for i,t in enumerate((1./3,2./3)):
  a=start+i*36;W[a:a+36]+=(1-t)*(W[seq]-V[seq]);WN[a:a+36]+=(1-t)*(WN[seq]-VN[seq])
# Important: no smaller torso/limb bounds are introduced. Full connected mesh
# is unchanged by topology; only source torso/shoulder bridge/groin geometry.
candidate=p/'v21-nonslimming-landmark-diagnostic.npz';np.savez_compressed(candidate,vertices=W,neutral_vertices=WN,triangles=I,joints=Z['joints'],weights=Z['weights'],tags=tags)
proof=dict(chest_before=ch,chest_after=met(points_at(W,tc)),waist_before=wa,waist_after=met(points_at(W,tw)),waist_scale=[wc,dc],chest_exponent=eC,waist_exponent=eW,crotch_axis_before_cm=oldmin,crotch_axis_after_cm=float(min(WN[ids]@ax)),crotch_target_cm=target,used_girth_core_as_minimum=True,cloth_thickness_unmeasured=True,unchanged_skeleton=True,unchanged_faces=True,source_hand_foot_head_unchanged=True,limitation='Non-slimming source contour minimum; source width/depth chest retained, waist target measured. Still a synthetic shape and not accepted anatomical scan. Hip target standing/seated breadth not equivalent to mixed neutral pose.')
(p/'v21-nonslimming-landmark-shape-proof.json').write_text(json.dumps(proof,indent=2));print(proof,flush=True)

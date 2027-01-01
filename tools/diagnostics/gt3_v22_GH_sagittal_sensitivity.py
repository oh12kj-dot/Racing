"""One independent GH-sagittal anatomical sensitivity, no production asset.
Snyder 52mm norm / de Leva 34.5mm neutral axial are different cohorts:
orthogonal anterior3.891cm explicit plausible hypothesis, not individual scan.
Actual posed GH from conventional external acromion + Snyder vector.
Preserve longitudinal segment lengths, sleeve section shape and all contacts.
"""
from road_v22_cayman_true_neutral import *
from collections import defaultdict
from road_exact_glove_fit import point_surface_dist
src=V.copy();cent=M22.rest_positions.copy();nm=np.asarray(M22.names);ww=M22.weights;jn=nm[M22.joints];base=V.copy()
d=np.sqrt(5.2**2-3.45**2);offset=np.array([d,0.,0.]);report={}
for s,b0 in [('R',864),('L',1504)]:
 ids=np.arange(b0+64,b0+640);src[ids]+=offset
 # Existing real shoulder boundary, preserve external torso/acromion marker;
 # two shoulder bridge rows reconstituted (not stretched unrelated vertices).
 c0=0 if s=='R'else 24;seq=[11*48+k%48 for k in range(c0-6,c0+7)]+[i*48+(c0+6)%48 for i in range(12,16)]+[15*48+k%48 for k in range(c0+5,c0-7,-1)]+[i*48+(c0-6)%48 for i in range(14,11,-1)]
 for j,t in enumerate((1./3,2./3)):src[b0+j*32:b0+(j+1)*32]=(1-t)*src[seq]+t*src[b0+64:b0+96]
 equipment=np.flatnonzero((np.arange(len(src))>=3235)&np.all((ww<1e-9)|((np.char.endswith(jn,'_'+s))&(np.char.startswith(jn,'hand')|np.char.startswith(jn,'finger')|np.char.startswith(jn,'thumb'))),axis=1))
 src[equipment]+=offset
 for j,k in enumerate(nm):
  if k.endswith('_'+s)and k.startswith(('upperarm','forearm','hand','finger','thumb')):cent[j]+=offset
 Ac=np.array([0.,-21.085 if s=='R'else 21.085,54.308915662650605])
 report[s]=dict(external_Ac_fixed=Ac.tolist(),old_nearest_surface_cm=float(point_surface_dist(Ac[None],base[G]).min()),new_nearest_surface_cm=float(point_surface_dist(Ac[None],src[G]).min()),neutral_arm_lengths=[float(np.linalg.norm(cent[list(nm).index('forearm_'+s)]-cent[list(nm).index('upperarm_'+s)])),float(np.linalg.norm(cent[list(nm).index('hand_'+s)]-cent[list(nm).index('forearm_'+s)]))])
Alt=SkinModel(src,I22,M22.joints,M22.weights,M22.names,cent,M22.parent_names,M22.materials)
# Full garment nonadjacent neutral self (same topology and unrelated body).
tt=src[G];pairs=TriangleHash(tt,4.).intersection_pairs(tt);pairs=[(i,j)for i,j in pairs if i<j and not np.intersect1d(G[i],G[j]).size]
print('REST_ALT',report,'neutral_nonadjacent_pairs',len(pairs),flush=True)
# All posed evidence from already selected actual Crest neutral.
raw=json.loads((p/'crest-v22-low-fixed-seat-neutral-proof.json').read_text());P=dec(raw['pose']);oldP={k:(q.copy(),v.copy())for k,(q,v) in P.items()}
oldv=deform_skin(M22,oldP);exact=np.load(p/'crest-v22-low-fixed-seat-neutral-candidate.npz')['vertices'];old_err=float(abs(oldv-exact).max())
# Asset differs only toe extension vs earlier source if source was old F960;
# exact upper garment correspondence still must hold.
print('OLD_UPPER_SOURCE_ERROR',float(abs(oldv[:2144]-exact[:2144]).max()),old_err,flush=True)
if abs(oldv[:2144]-exact[:2144]).max()>1.e-4:raise ValueError('Cannot reproduce actual saved upper geometry')
vector=np.array([5.2*np.sin(np.radians(42.)),0.,-5.2*np.cos(np.radians(42.))])
for s in 'RL':
 cl,u,l,n=[k+'_'+s for k in ('clavicle','upperarm','forearm','hand')];B,C=P[cl];Ac=C+B@np.array([0.,-21.085 if s=='R'else 21.085,0.]);Gnew=Ac+vector;G0=oldP[u][1];E0=oldP[l][1];W=oldP[n][1];d0=unit(W-G0);d1=unit(W-Gnew);pole=align(d0,d1)@unit(E0-G0-d0*np.dot(E0-G0,d0));E,el=chain(Gnew,W,pole,*armL)
 P[u]=(align(E0-G0,E-Gnew)@oldP[u][0],Gnew);P[l]=(align(W-E0,W-E)@oldP[l][0],E)
 palm=P[n][0]@unit(Alt.rest['finger_2_1_'+s]-Alt.rest[n]);wrist=angle(W-E,palm)
 report[s].update(actual_Ac=Ac.tolist(),GH_old=G0.tolist(),GH_new=Gnew.tolist(),GH_delta=(Gnew-G0).tolist(),elbow_old=E0.tolist(),elbow_new=E.tolist(),elbow=el,wrist=wrist,fixed_hand_shift_cm=float(np.linalg.norm(P[n][1]-oldP[n][1])))
newv=deform_skin(Alt,P);newt=newv[G]
def classify(v):
 tt=v[G];out={}
 for s in 'RL':
  i=np.flatnonzero(tag22==s);j=np.flatnonzero(np.isin(tag22,['T','Rhip','Lhip','Rleg','Lleg']));pair=TriangleHash(tt[j],4.).intersection_pairs(tt[i]);z=[]
  for a,b in pair:
   if np.intersect1d(G[i[a]],G[j[b]]).size:continue
   d1,a1=measure(tt[i[a]],tt[j[b]],1.);d2,a2=measure(tt[j[b]],tt[i[a]],1.);z.append((max(d1,d2),a1+a2))
  out[s]=dict(pairs=len(z),max_depth=max((x[0]for x in z),default=0.),over03=sum(x[0]>.3 for x in z),area=sum(x[1]for x in z))
 return out
before,after=classify(oldv),classify(newv)
# Exact old source nearby controls and new seat fragments; outer hard separately.
groups=np.load(p/'crest-v22-low-fixed-seat-neutral-candidate.npz');seat=np.load(p/'crest-v22-low-fixed-bucket-projected-envelope-candidate.npz')
hard={k:len(TriangleHash(groups[k],4.).intersection_pairs(newv[I22]))for k in groups.files if k.startswith(('wheel','pedal_','mount_'))}
hard.update({k:len(TriangleHash(seat[k],4.).intersection_pairs(newv[I22]))for k in seat.files})
geo0=read_gt3(p/'runtime-gt3-allfit-export/cockpit.allfit.0.bin')
print('GT3 keys',geo0.keys() if isinstance(geo0,dict)else type(geo0),flush=True)
# Saved actual source path loader may return tuple, inspect without changing source.
gd=geo0 if isinstance(geo0,dict) else geo0[-1]
for k,t0 in gd.items():
 if k in ('body','glass','roll_cage','cockpit_floor','cabin_sill_join'):hard[k]=len(TriangleHash(t0,4.).intersection_pairs(newv[I22]))
print('POSE',report,'BEFORE',before,'AFTER',after,'HARD',hard,flush=True)
out=dict(status='REJECT'if len(pairs)or any(x['max_depth']>.3 for x in after.values())or any(hard.values())else 'DIAGNOSTIC candidate only',assumption='Orthogonal decomposition Snyder 5.2 norm & de Leva3.45 axial, independent cohorts; no mandatory claim.',neutral_offset_cm=d,neutral_nonadjacent_pairs=len(pairs),arms=report,old_actual_upper_error=float(abs(oldv[:2144]-exact[:2144]).max()),old_actual_total_error=old_err,before=before,after=after,hard=hard,pose=enc(P))
(p/'v22-crest-GH-sagittal-independent-sensitivity.json').write_text(json.dumps(out,indent=2))
np.savez_compressed(p/'v22-crest-GH-sagittal-rejected-diagnostic.npz',neutral=src,pose=newv,centers=cent,triangles=I22)


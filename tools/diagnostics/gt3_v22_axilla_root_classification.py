"""Classify corrected V22 arm/torso residual at actual saved neutral poses.
Distinguish proximal sewn axilla bridge from real medial arm against torso.
No new fit or mesh edits.
"""
from road_v22_cayman_true_neutral import *
from collections import defaultdict,Counter
Z=Z22;gg=G;rest=M22.rest;ww=M22.weights;jn=np.asarray(M22.names)[M22.joints];src=V
def analyze(file):
 q=json.loads((p/file).read_text());P={}
 for n,a in q['pose'].items():
  P[n]=(np.asarray(a.get('rotation_from_reference',a.get('rotation'))),np.asarray(a['position_cm']))
 t=deform_skin(M22,P)[gg];vol=np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.;sg=1. if vol>0 else -1.;out={}
 for s,b0 in [('R',864),('L',1504)]:
  i=np.flatnonzero(tag22==s);j=np.flatnonzero(tag22=='T');a=t[i];b=t[j];pairs=TriangleHash(b,4.).intersection_pairs(a);zones=defaultdict(list);GH=P['upperarm_'+s][1];E=P['forearm_'+s][1];u=unit(E-GH)
  for x,y in pairs:
   ix,iy=i[x],j[y];ids=gg[ix];js=gg[iy]
   if np.intersect1d(ids,js).size:continue
   # Source bridge vertex rows are first 64; sleeve proper follows. Note
   # shared torso boundary vertices in bridge. True sleeve from row>=2.
   own=ids[(ids>=b0)&(ids<b0+640)];ring=np.floor_divide(own-b0,32);zone='sewn_bridge'if len(ring)==0 or ring.min()<2 else 'proximal_humeral_0_2'if ring.min()<5 else 'separate_mid_upperarm'if ring.min()<11 else 'forearm_or_distal'
   d1,a1=measure(t[ix],t[iy],sg);d2,a2=measure(t[iy],t[ix],sg);z0=(t[ix]-GH)@u
   rr=t[ix];ee=lambda x:np.linalg.norm(x-np.roll(x,1,axis=0),axis=1);e0=ee(src[ids]);er=np.divide(ee(rr),e0,out=np.ones(3),where=e0>.01)
   zones[zone].append(dict(pair=[int(ix),int(iy)],depth=max(d1,d2),area=a1+a2,upper_progress=[float(z0.min()),float(z0.max())],ring=ring.tolist(),source_ids=ids.tolist(),torso_ids=js.tolist(),source_bones=jn[ids].tolist(),source_weights=ww[ids].tolist(),edge_strain=float(er.max())))
  out[s]={}
  for z,rr in zones.items():
   out[s][z]=dict(pairs=len(rr),over03=sum(x['depth']>.3 for x in rr),max_depth=max(x['depth']for x in rr),area=sum(x['area']for x in rr),upper_progress=[min(x['upper_progress'][0]for x in rr),max(x['upper_progress'][1]for x in rr)],max_edge_strain=max(x['edge_strain']for x in rr),worst=max(rr,key=lambda x:x['depth']))
 print(file,{s:{z:{k:v for k,v in r.items()if k!='worst'}for z,r in x.items()}for s,x in out.items()},flush=True);return out
out={k:analyze(k)for k in ['formula-ax26-v22-arched-neutral-proof.json','crest-v22-low-fixed-seat-neutral-proof.json']};(p/'v22-axilla-proximal-vs-medial-real-classification.json').write_text(json.dumps(out,indent=2))

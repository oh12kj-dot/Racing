"""V21 non-slimming landmark correction: evaluate four existing physical
witnesses with unchanged actual control/seat/bones. No new optimization.
Reject if new exact skin remains in contact beyond .3cm or worsens hard fit.
"""
from gt3_v20_simultaneous_solver import *
Z=np.load(p/'v21-nonslimming-landmark-diagnostic.npz');I=Z['triangles'];tag=Z['tags'];M21=SkinModel(Z['vertices'],I,Z['joints'],Z['weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(I),int))
def assess(P,geo):
 v=deform_skin(M21,P);t=v[I];tor=t[np.isin(tag,['T','Rhip','Lhip','Rleg','Lleg'])];h=TriangleHash(tor,3.);self0={}
 for s in 'RL':
  arm=t[tag==s];pairs=h.intersection_pairs(arm);d=[]
  for i,j in pairs:
   d1,_=measure(arm[i],tor[j],1.);d2,_=measure(tor[j],arm[i],1.);d.append(max(d1,d2))
  self0[s]=dict(pairs=len(pairs),depth=max(d,default=0.),over_point3=sum(x>.3 for x in d))
 legleg=len(TriangleHash(t[np.isin(tag,['Rhip','Rleg'])],3.).intersection_pairs(t[np.isin(tag,['Lhip','Lleg'])]));aa=Z['vertices'][I];e=lambda x:np.linalg.norm(x-np.roll(x,1,axis=1),axis=2);ratio=np.divide(e(t),e(aa),out=np.zeros_like(e(aa)),where=e(aa)>.3)
 return dict(self_depth=self0,leg_leg=legleg,hard={k:len(TriangleHash(g,5.).intersection_pairs(t))for k,g in geo.items()},max_edge_ratio=float(ratio.max()),edges_over4=int(np.sum(ratio>4)))
rows=[]
for name in ('revuelto','cayman','ion','crest'):
 P,geo,meta=pose_source(name);q=assess(P,geo);rows.append(dict(name=name,meta=meta,**q));print(name,q,flush=True)
(p/'v21-nonslimming-landmark-four-witness-proof.json').write_text(json.dumps(rows,indent=2))

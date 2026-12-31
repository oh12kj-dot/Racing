from gt3_v20_simultaneous_solver import *
from collections import Counter
Z=np.load(p/'v22-single-adult-whole-neutral-diagnostic.npz')
F=Z['garment_triangles'];tags=Z['garment_tags'];T=Z['triangles'];mt=Z['materials'];J=Z['joints'];W=Z['weights'];nn=Z['names'];V=Z['vertices']
def check(q,name):
 print('start',name,flush=True);tt=q[F];h=TriangleHash(tt,4.);out={}
 for a,b in [('R','T'),('L','T'),('R','L'),('Rleg','Lleg'),('Rhip','Lhip'),('Rleg','Lhip'),('Lleg','Rhip')]:
  i=np.flatnonzero(tags==a);j=np.flatnonzero(tags==b);pairs=TriangleHash(tt[j],4.).intersection_pairs(tt[i]);pairs=np.asarray([(x,y)for x,y in pairs if not np.intersect1d(F[i[x]],F[j[y]]).size]);dd=[]
  for x,y in pairs:
   d1,_=measure(tt[i[x]],tt[j[y]],1.);d2,_=measure(tt[j[y]],tt[i[x]],1.);dd.append(max(d1,d2))
  out[a+'_'+b]=dict(pairs=len(dd),span=max(dd,default=0.),over03=sum(x>.3 for x in dd))
 print(name,out,flush=True)
 return out
def proof(q):
 return dict(zero_referenced=int(np.sum(np.linalg.norm(q[np.unique(T)],axis=1)<1.e-8)),nan=int((~np.isfinite(q)).sum()),weights_err=float(abs(W.sum(1)-1.).max()),weight_negative=int((W<0).sum()))
out={}
for k,q in [('stand',Z['standard_standing_vertices']),('A',Z['neutral_A_vertices']),('source_old',Z['source_seated_diagnostic_vertices'])]:out[k]=dict(summary=proof(q),contacts=check(q,k))
(p/'v22-neutral-skin-contact-proof.json').write_text(json.dumps(out,indent=2));print(out,flush=True)


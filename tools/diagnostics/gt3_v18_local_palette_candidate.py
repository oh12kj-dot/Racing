"""Local high-confidence branch palette repair: exact source loft lineage and
geodesic anchors, preserve all V17 topology/positions and unrelated weights."""
from gt3_style1_4_grounded_package import *
from collections import defaultdict
import heapq
N=14941;F=25000;v=m.vertices[:N];t=m.triangles[:F];d=np.load(p/'gt3-v18-loft-branch-scores.npz');ids=d['ids'];dist={k:np.full(N,np.inf)for k in 'TRL'}
for k in 'TRL':dist[k][ids]=d['dist'+k]
vv,first,iv=np.unique(np.round(v,5),axis=0,return_index=True,return_inverse=True);W=np.zeros((len(vv),len(m.names)))
for i,k in enumerate(first):np.add.at(W[i],m.joints[k],m.weights[k])
bonegroups={s:np.array([n.endswith('_'+s)and n.startswith(('upperarm','forearm'))for n in m.names])for s in 'RL'}
bonegroups['T']=np.array([n in ('pelvis','spine_lower','spine_upper','chest')for n in m.names])
clav=np.array([n.startswith('clavicle')for n in m.names]);D=np.stack([dist[k][first]for k in 'TRL'],1);order=np.argsort(D,axis=1);lab=np.array(list('TRL'))[order[:,0]];margin=np.take_along_axis(D,order[:,1:2],1)[:,0]-np.take_along_axis(D,order[:,0:1],1)[:,0]
# Strong source lineage only: 0.6cm surface residual, 2cm gap to next
# primitive. Restrict to actual lower torso/sleeve zone already measured.
mind=D.min(1);good=np.isfinite(mind)&(mind<.6)&(margin>2.)&(vv[:,2]<42.)
conf=np.array([np.sum(W[i,bonegroups[lab[i]]]) if good[i] else 0. for i in range(len(vv))]);wrong=good&(conf<.85)
# Source-anchored geodesic adjacency; never transfer across anatomical labels.
edges=np.unique(np.sort(np.concatenate([iv[t[:,[0,1]]],iv[t[:,[1,2]]],iv[t[:,[2,0]]]]),axis=1),axis=0);adj=defaultdict(list)
for i,j in edges:
 l=float(np.linalg.norm(vv[i]-vv[j]));adj[i].append((j,l));adj[j].append((i,l))
# Anchor within each exact source branch. Allow moderate margin (>=0.35)
# for neighbors, but retain only near source primitive and correct palette.
eligible={s:(D[:,k]<.9)&(np.min(np.delete(D,k,axis=1),axis=1)>D[:,k]+.35)for k,s in enumerate('TRL')}
A={s:eligible[s]&(W[:,bonegroups[s]].sum(1)>.95)for s in 'TRL'}
def anchors(i,s):
 queue=[(0.,int(i))];seen={};out=[]
 while queue and len(out)<4:
  dd,j=heapq.heappop(queue)
  if j in seen or dd>5.:continue
  seen[j]=dd
  if j!=i and A[s][j]:out.append((dd,j))
  for n,l in adj[j]:
   if n not in seen and (eligible[s][n] or n==i):heapq.heappush(queue,(dd+l,n))
 return out
newW=W.copy();changed=[];blocked=[]
for i in np.flatnonzero(wrong):
 s=lab[i];aa=anchors(i,s)
 if not aa:blocked.append(int(i));continue
 w=np.zeros(len(m.names));den=0.
 for dd,j in aa:
  x=1./max(.1,dd)**2;ww=W[j]*bonegroups[s];w+=x*ww/ww.sum();den+=x
 w/=den;newW[i]=w;changed.append(int(i))
J=m.joints.copy();WT=m.weights.copy();ids_changed=np.flatnonzero(np.isin(iv,changed))
for i in ids_changed:
 w=newW[iv[i]];ix=np.argsort(w)[-4:][::-1];ww=w[ix];ww/=ww.sum();J[i]=ix;WT[i]=ww
out=dict(changed_welded=len(changed),changed_original_rows=len(ids_changed),blocked=len(blocked),changed_ids=ids_changed.tolist(),blocked_ids=[int(first[x])for x in blocked],source_branch_counts={s:int(sum(lab[j]==s for j in changed))for s in 'TRL'},geometry_unchanged=True,limitations='Private candidate high confidence wrong palette only; not full GT3 body/self-fit repair. No V17 file modified.')
(p/'gt3-v18-local-palette-proof.json').write_text(json.dumps(out,indent=2));np.savez_compressed(p/'gt3-v18-local-palette-weights.npz',joints=J,weights=WT,changed_ids=ids_changed);print({k:v for k,v in out.items()if k not in ('changed_ids','blocked_ids')},flush=True)

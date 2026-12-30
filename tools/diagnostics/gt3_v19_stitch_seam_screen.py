"""Find anatomical upper/lower stitch seam above V17 pelvis without cutting thighs."""
from gt3_style1_4_grounded_package import *
from collections import defaultdict,Counter
v=m.vertices[:14941];t=m.triangles[:25000];ax=unit(r['neck']-r['pelvis']);proj=v@ax;dom=np.array(m.names)[m.joints[:14941,np.argmax(m.weights[:14941],axis=1)]] if False else np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
for q in (10.,12.,14.,16.,18.):
 seg=[];which=[]
 for i,ids in enumerate(t):
  s=proj[ids]-q
  if s.min()>=0 or s.max()<=0:continue
  arr=[]
  for a,b in zip(ids,np.roll(ids,-1)):
   x=proj[a]-q;y=proj[b]-q
   if x*y<0:arr.append(v[a]+(v[b]-v[a])*x/(x-y))
  if len(arr)==2:seg.append(arr);which.append(i)
 adj=defaultdict(list)
 for A,B in seg:
  a=tuple(np.round(A,5));b=tuple(np.round(B,5));adj[a].append(b);adj[b].append(a)
 seen=set();loops=[]
 for st in adj:
  if st in seen:continue
  stack=[st];seen.add(st);x=[]
  while stack:
   a=stack.pop();x.append(a)
   for b in adj[a]:
    if b not in seen:seen.add(b);stack.append(b)
  xx=np.array(x);loops.append((len(xx),xx.min(0).tolist(),xx.max(0).tolist()))
 print(q,len(seg),'degree',dict(Counter(len(x)for x in adj.values())),'loops',loops,'dominant',np.unique(dom[t[which]],return_counts=True))

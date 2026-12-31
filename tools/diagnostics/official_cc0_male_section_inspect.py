from pathlib import Path
import numpy as np
from collections import defaultdict
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
p=Path('target/driver-redesign-20261229/official-base-human-cc0');z=np.load(p/'official-male-source-raw.npz');raw=z['vertices']*100;v=raw[:,[1,0,2]]*[-1,1,1];e=z['edges'];T=z['triangles'];ns,cc=connected_components(coo_matrix((np.ones(len(e)*2),(np.r_[e[:,0],e[:,1]],np.r_[e[:,1],e[:,0]])),shape=(len(v),len(v))).tocsr());body=np.argmax(np.bincount(cc));F=T[np.all(cc[T]==body,axis=1)]
def slice_loops(q,F,z0):
 s=q[:,2]-z0;ad=defaultdict(set);pos={}
 for t in F:
  w=s[t]
  if w.min()>=0. or w.max()<=0.:continue
  edge=[]
  for a,b in zip(t,np.roll(t,-1)):
   x,y=s[a],s[b]
   if x*y<0.:
    k=tuple(sorted((int(a),int(b))));pos[k]=q[a]+x/(x-y)*(q[b]-q[a]);edge.append(k)
  if len(edge)==2:ad[edge[0]].add(edge[1]);ad[edge[1]].add(edge[0])
 out=[];seen=set()
 for a in ad:
  if a in seen:continue
  g={a};pending=[a]
  while pending:
   n=pending.pop()
   for k in ad[n]:
    if k not in g:g.add(k);pending.append(k)
  seen|=g
  if not all(len(ad[k])==2 for k in g):continue
  prev=None;n=a;ls=[n]
  while True:
   b=next(k for k in ad[n]if k!=prev)
   if b==a:break
   ls.append(b);prev,n=n,b
  if len(ls)==len(g):out.append(np.asarray([pos[k]for k in ls]))
 return out
def met(x):
 return dict(N=len(x),C=np.mean(x,axis=0).round(2).tolist(),BB=np.ptp(x,axis=0).round(2).tolist(),lo=x.min(0).round(2).tolist(),hi=x.max(0).round(2).tolist(),g=round(float(np.linalg.norm(x-np.roll(x,1,axis=0),axis=1).sum()),2))
if __name__=='__main__':
 for h in np.arange(5.,165.,2.5):
  a=slice_loops(v,F,h+.017)
  a=sorted([met(x)for x in a],key=lambda x:x['g'],reverse=True)
  print(h,[(q['C'][:2],q['BB'][:2],q['g'])for q in a[:7]])

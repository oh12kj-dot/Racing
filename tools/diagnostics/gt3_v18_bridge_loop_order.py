from gt3_style1_4_grounded_package import *
from collections import defaultdict
tc=np.load(p/'gt3-v17-skin-connected-components.npy');t=m.triangles;v=m.vertices;_,first,iv=np.unique(np.round(v,5),axis=0,return_index=True,return_inverse=True);tt=iv[t];nm=np.array(m.names)[m.joints];arm=np.sum(np.isin(nm,[x for x in m.names if x.startswith(('upperarm','forearm'))])*m.weights,axis=1);tor=np.sum(np.isin(nm,['pelvis','spine_lower','spine_upper','chest'])*m.weights,axis=1);mask=(tc==1)&(arm[t].max(1)>.6)&(tor[t].max(1)>.6)&(v[t][:,:,2].max(1)<42)
sel=tt[mask];ed=np.sort(np.concatenate([sel[:,[0,1]],sel[:,[1,2]],sel[:,[2,0]]]),axis=1);u,c=np.unique(ed,axis=0,return_counts=True);bb=u[c==1];adj=defaultdict(list)
for a,b in bb:adj[a].append(b);adj[b].append(a)
seen=set()
for st in adj:
 if st in seen:continue
 seq=[st];pr=-1;cur=st
 while True:
  n=next(x for x in adj[cur]if x!=pr)
  if n==st:break
  seq.append(n);pr,cur=cur,n
 seen.update(seq);ids=first[seq];a=arm[ids]>.5
 print('loop length',len(ids),'transitions',np.where(a!=np.roll(a,1))[0].tolist(),'transition positions',v[ids[np.where(a!=np.roll(a,1))[0]]].tolist());print('ordered arm labels',''.join('A'if x else 'T'for x in a))
 np.save(p/('gt3-v18-arm-bridge-loop-'+('L'if v[ids,1].mean()>0 else'R')+'.npy'),ids)

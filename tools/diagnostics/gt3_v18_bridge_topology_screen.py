"""Inspect true V17 remesh bridge patches below anatomical axilla."""
from gt3_style1_4_grounded_package import *
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from collections import Counter,defaultdict
tc=np.load(p/'gt3-v17-skin-connected-components.npy');t=m.triangles;v=m.vertices
_,first,iv=np.unique(np.round(v,5),axis=0,return_index=True,return_inverse=True);tt=iv[t]
nm=np.array(m.names)[m.joints];arm=np.sum(np.isin(nm,[x for x in m.names if x.startswith(('upperarm','forearm'))])*m.weights,axis=1);tor=np.sum(np.isin(nm,['pelvis','spine_lower','spine_upper','chest'])*m.weights,axis=1)
for z in (36.,40.,42.):
 # Cut only genuinely unrelated arm/torso palette edge, below true shoulder.
 mask=(tc==1)&(arm[t].max(1)>.6)&(tor[t].max(1)>.6)&(v[t,:,] if False else v[t][:,:,2].max(1)<z)
 sel=tt[mask];ed=np.sort(np.concatenate([sel[:,[0,1]],sel[:,[1,2]],sel[:,[2,0]]]),axis=1);u,cnt=np.unique(ed,axis=0,return_counts=True);bb=u[cnt==1];verts=np.unique(bb);e=coo_matrix((np.ones(len(bb)),(bb[:,0],bb[:,1])),shape=(len(first),len(first))).tocsr();n,l=connected_components(e,directed=False)
 print('z',z,'faces',mask.sum(),'boundary edges',len(bb),'bound degree',Counter(bb.ravel()).values() if False else Counter(Counter(bb.ravel()).values()),flush=True)
 for g in np.unique(l[verts]):
  ids=verts[l[verts]==g];pos=v[first[ids]];print('loop/component',len(ids),'arm>0.6',sum(arm[first[ids]]>.6),'tor>0.6',sum(tor[first[ids]]>.6),'bounds',pos.min(0).round(2).tolist(),pos.max(0).round(2).tolist(),flush=True)

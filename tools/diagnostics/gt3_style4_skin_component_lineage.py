from gt3_style1_4_grounded_package import *
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
v=m.vertices;t=m.triangles;_,iv=np.unique(np.round(v,5),axis=0,return_inverse=True);tt=iv[t]
edge=np.concatenate([tt[:,[0,1]],tt[:,[1,2]],tt[:,[2,0]]]);adj=coo_matrix((np.ones(len(edge)),(edge[:,0],edge[:,1])),shape=(iv.max()+1,iv.max()+1)).tocsr();n,c=connected_components(adj,directed=False);tc=c[tt[:,0]]
names=np.array(m.names)[m.joints[np.arange(len(v)),np.argmax(m.weights,axis=1)]]
for i in np.unique(tc):
 sel=tc==i
 if sel.sum()<10:continue
 ed=np.sort(np.concatenate([tt[sel][:,[0,1]],tt[sel][:,[1,2]],tt[sel][:,[2,0]]]),axis=1);u,cnt=np.unique(ed,axis=0,return_counts=True)
 print(i,sel.sum(),np.unique(names[t[sel]],return_counts=True),np.unique(cnt,return_counts=True),'bounds',v[t[sel]].min((0,1)).round(2),v[t[sel]].max((0,1)).round(2))
np.save(p/'gt3-v17-skin-connected-components.npy',tc)

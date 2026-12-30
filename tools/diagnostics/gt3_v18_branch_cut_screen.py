from gt3_style1_4_grounded_package import *
from collections import Counter
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
tc=np.load(p/'gt3-v17-skin-connected-components.npy');t=m.triangles;v=m.vertices;_,first,iv=np.unique(np.round(v,5),axis=0,return_index=True,return_inverse=True);tt=iv[t][tc==1];nm=np.array(m.names)[m.joints]
for side in 'RL':
 arm=np.sum(np.isin(nm,[x for x in m.names if x.endswith('_'+side) and x.startswith(('clavicle','upperarm','forearm'))])*m.weights,axis=1)[first]
 sel=arm>.5;ee=np.unique(np.sort(np.concatenate([tt[:,[0,1]],tt[:,[1,2]],tt[:,[2,0]]]),axis=1),axis=0);edges=ee[sel[ee[:,0]]!=sel[ee[:,1]]];mid=v[first[edges]].mean(1); print(side,len(edges),mid.min(0),mid.max(0), 'z distribution',np.histogram(mid[:,2],bins=[0,10,20,30,40,45,50,55,60])[0])

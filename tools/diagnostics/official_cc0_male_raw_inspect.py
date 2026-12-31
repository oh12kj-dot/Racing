from pathlib import Path
import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import ConvexHull
p=Path('target/driver-redesign-20261229/official-base-human-cc0');z=np.load(p/'official-male-source-raw.npz');v=z['vertices']*100;t=z['triangles'];e=z['edges'];ns,l=connected_components(coo_matrix((np.ones(len(e)*2),(np.r_[e[:,0],e[:,1]],np.r_[e[:,1],e[:,0]])),shape=(len(v),len(v))).tocsr());print('components',[(i,int((l==i).sum()),v[l==i].min(0),v[l==i].max(0))for i in range(ns)])
print('head front/back endpoints by height')
for lo,hi in [(0,5),(5,10),(10,15),(15,25),(25,35),(35,45),(45,55),(55,65),(65,75),(75,85),(85,95),(95,105),(105,115),(115,125),(125,135),(135,145),(145,155),(155,165),(165,170)]:
 q=v[(l==np.argmax(np.bincount(l)))&(v[:,2]>=lo)&(v[:,2]<hi)]
 if not len(q):continue
 print(lo,hi,'x',q[:,0].min(),q[:,0].max(),'y',q[:,1].min(),q[:,1].max(), 'Y extrema coords',q[q[:,1].argmin()].round(2),q[q[:,1].argmax()].round(2))

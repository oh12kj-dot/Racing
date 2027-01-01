"""Actual topological arm-to-torso connection height, raw and calibrated."""
from official_cc0_male_section_inspect import *
import heapq,json
Z=np.load(p/'official-male-178-calibrated.npz');cal=Z['vertices']+np.array([0.,0.,91.75296823658269]);adj=defaultdict(list)
for a,b in e:adj[int(a)].append(int(b));adj[int(b)].append(int(a))
def path(s,q,anterior=False):
 sg=-1 if s=='R'else 1;seed=np.flatnonzero(Z['arm_'+s+'_source_mask']&(v[:,2]<115.)&(v[:,2]>110.));target=(cc==body)&(sg*v[:,1]>=3.)&(sg*v[:,1]<11.)&(v[:,2]>115.)&(v[:,2]<132.)
 # Restrict to source shoulder/upper chest patch and same lateral half.
 valid=(cc==body)&(sg*v[:,1]>=0)&(v[:,2]>104.)&(v[:,2]<145.);valid &= (v[:,0]>=-1.) if anterior else True;seed=seed[valid[seed]];target &= valid
 dist=np.full(len(v),np.inf);prev=np.full(len(v),-1,int);heap=[]
 for a in seed:dist[a]=q[a,2];heapq.heappush(heap,(dist[a],int(a)))
 while heap:
  z,a=heapq.heappop(heap)
  if z>dist[a]+1.e-10:continue
  if target[a]:
   route=[a]
   while prev[route[-1]]>=0:route.append(prev[route[-1]])
   b=max(route,key=lambda k:q[k,2]);return dict(saddle=float(z),saddle_id=int(b),coord=q[b].tolist(),raw_coord=v[b].tolist(),route=[int(i)for i in route])
  for b in adj[a]:
   if not valid[b]:continue
   d=max(z,q[b,2])
   if d<dist[b]-1.e-10:dist[b]=d;prev[b]=a;heapq.heappush(heap,(d,b))
result={}
for s in 'RL':result[s]={'raw':path(s,v),'calibrated':path(s,cal),'raw_anterior':path(s,v,True),'calibrated_anterior':path(s,cal,True)}
print(result,flush=True)
(D:=p/'official-male-source-topological-axilla.json').write_text(json.dumps(result,indent=2))


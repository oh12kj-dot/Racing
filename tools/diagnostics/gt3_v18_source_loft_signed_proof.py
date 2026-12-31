from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from road_molded_seat import clip_polygon
s=Path('tools/diagnostics/gt3_style4_self_depth_area.py').read_text()
exec(s[s.index('def clip_negative'):s.index('def report')])
data=np.load(p/'gt3-v18-source-loft-geometry.npz')
M={}
for k in 'TRL':
 M[k]=SkinModel(data[k+'_vertices'],data[k+'_triangles'],data[k+'_joints'],data[k+'_weights'],m.names,m.rest_positions,m.parent_names,np.zeros(len(data[k+'_triangles']),int))
def sign(t):
 v=float(np.einsum('ij,ij->i',t[:,0],np.cross(t[:,1],t[:,2])).sum()/6.)
 return 1. if v>0 else -1.
def decode(P):return {n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in P.items()}
ion=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());lo=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());L={}
for k in (0,1):L.update(decode(lo['records'][str(k)]['rows'][0]['pose']))
cases=[(4,x['angles'],{**decode(x['upper_poses']),**L})for x in ion]
crest=json.loads((p/'crest-v17-native-fullbody-turn-proposal.json').read_text());cases.extend((0,x['label'],decode(x['pose']))for x in crest if 'pose'in x)
rows=[]
for st,label,ps in cases:
 _,_,W,A,Sc,g=read_gt3(p/f'runtime-gt3-allfit-export/cockpit.allfit.{st}.bin');hard={k:TriangleHash(g[k],5.)for k in ('body','glass','roll_cage','cabin_sill_join')};ts={k:deform_skin(mm,ps)[mm.triangles]for k,mm in M.items()};ht=TriangleHash(ts['T'],3.);out={}
 for side in 'RL':
  mm=M[side];x=mm.vertices[mm.triangles];a0=r['upperarm_'+side];b0=r['forearm_'+side];ax=unit(b0-a0);dist=(x-a0)@ax;mask=np.any(dist>8.,axis=1);arm=ts[side][mask];pairs=ht.intersection_pairs(arm);records=[]
  sgT=sign(ts['T']);sgA=sign(ts[side])
  for i,j in pairs:
   d1,a1=measure(arm[i],ts['T'][j],sgT);d2,a2=measure(ts['T'][j],arm[i],sgA);records.append((max(d1,d2),a1+a2,int(i),int(j)))
  arr=np.array(records);out[side]=dict(pairs=len(records),over_0_3=int(np.sum(arr[:,0]>.3))if len(arr)else 0,max_local_depth=float(max(arr[:,0]))if len(arr)else 0,area_sum=float(sum(arr[:,1]))if len(arr)else 0,hard={k:len(h.intersection_pairs(arm))for k,h in hard.items()})
 rows.append(dict(style=st,label=label,sides=out));print(rows[-1],flush=True)
(p/'gt3-v18-source-loft-signed-proof.json').write_text(json.dumps(rows,indent=2))

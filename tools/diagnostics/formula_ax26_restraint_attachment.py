"""Offline physical attachment check for measured low lap restraint.
The hub and brackets are visual candidates only, not restraint homologation.
"""
from formula_ax26_adult_candidate import *

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229'
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None)
 lap=json.loads((p/'formula-ax26-lap-geodesic-refined.json').read_text())
 low=json.loads((p/'formula-ax26-shoulder-buckle-extension.json').read_text())
 samples=json.loads((p/'formula-ax26-turn33-pose-samples.json').read_text())
 hard=TriangleHash(np.load(p/'formula-ax26-parametric-turn33-final-shell.npz')['hard'])
 ctr=np.mean([a['centreline'][0] for a in lap.values()],axis=0)
 n=rot_y(-50)@np.array([1.,0,0]);ctr+=.65*n
 hub=rod(ctr,ctr+.45*n,2.,24,1.)
 mount=[]
 for a in lap.values():
  mount.append(rod(a['anchor'],a['mount_world_cm'],.24,12,1.))
 parts={'hub':hub,'mount_R':mount[0],'mount_L':mount[1],
  'lap_R':np.asarray(lap['-1']['triangles']),'lap_L':np.asarray(lap['1']['triangles']),
  'shoulder_end_R':np.asarray(low['-1']['triangles']),'shoulder_end_L':np.asarray(low['1']['triangles'])}
 mirror=np.diag([1,-1,1])
 report={}
 for st in (0,5,-5,10,-10,15,-15,20,-20,25,-25,30,-30,33,-33):
  raw=samples[str(abs(st))]['pose']
  pose={n:(np.asarray(v['rotation']),np.asarray(v['position_cm'])) for n,v in raw.items()}
  if st<0:
   pose={(n[:-2]+('_L' if n.endswith('_R') else '_R') if n.endswith(('_R','_L')) else n):(mirror@R@mirror,mirror@x) for n,(R,x) in pose.items()}
  g=TriangleHash(deform_skin(m,pose)[m.triangles])
  report[str(st)]={name:len(g.intersection_pairs(t)) for name,t in parts.items()}
  print(st,report[str(st)],flush=True)
 print('hard',{name:len(hard.intersection_pairs(t)) for name,t in parts.items()})
 (p/'formula-ax26-restraint-attachment-proof.json').write_text(json.dumps({'body':report,'hard':{name:len(hard.intersection_pairs(t)) for name,t in parts.items()},'hub_center_cm':ctr.tolist(),'triangles':{k:v.tolist() for k,v in parts.items()},'limits':'visual sampled attachment only; no lower crotch strap or dynamic stress certification'},indent=2))
if __name__=='__main__':main()

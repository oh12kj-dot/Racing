"""Fail-closed comparison for the explicit AX26 native turn fit export.
Run only after a real export. Starts with five discriminating angles and
stops further midpoint sampling on hard or wheel/body failure.
"""
from formula_ax26_turn33_interpolation import *
import argparse,collections

def main():
 ap=argparse.ArgumentParser();ap.add_argument('directory');ns=ap.parse_args()
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';out=Path(ns.directory)
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None);samples=samples_from(p/'formula-ax26-turn33-pose-samples.json')
 z=np.load(p/'formula-ax26-segmented-control-open.npz');column=z['column'];cg=TriangleHash(column)
 W=np.array([44,0,56.8]);Q=rot_y(-9);report={}
 data=[]
 for slot in (22,23):
  _,parts=load_export(out/f'formula-turn-candidate-fit-export.{slot:02d}.bin')
  data.append((slot,parts))
 # Both are the same authored AX26 geometry except grid ID; compare actual
 # hard and wheel exact positional arrays before assuming equal.
 parity={str(k):bool(np.array_equal(data[0][1][k],data[1][1][k]))for k in data[0][1]}
 print('slot equality',parity,flush=True)
 dom=np.asarray(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
 for slot,parts in data:
  if slot==23 and parity.get('1') and parity.get('7'):continue
  hard=parts[1];wheel=(parts[7]-W)@Q;g=TriangleHash(hard)
  # Identify intended column attachment by exact measured source surfaces.
  lo=column.min((0,1))-.005;hi=column.max((0,1))+.005;ids=[]
  for i in np.flatnonzero(np.all(hard.min(1)>=lo,axis=1)&np.all(hard.max(1)<=hi,axis=1)):
   t=hard[i];ix=cg.query(t.min(0)-.005,t.max(0)+.005)
   if len(ix) and max(point_surface_dist(t,column[ix]))<=.003:ids.append(int(i))
  print('slot',slot,'hard',len(hard),'wheel',len(wheel),'column_source_matches',len(ids),flush=True)
  result={}
  angles=[0,15,-15,33,-33]
  signs=sorted(samples)
  for angle in angles:
   ps=samples[angle];t=deform_skin(m,ps)[m.triangles];w=wheel@(Q@axis_rot([1,0,0],angle)).T+W;gg=TriangleHash(w)
   pp=g.intersection_pairs(t);ww=g.intersection_pairs(w);nw=ww[~np.isin(ww[:,1],ids)] if len(ww) else ww
   result[str(angle)]={'body_hard':len(pp),'body_wheel':len(gg.intersection_pairs(t)),'wheel_hard_noncolumn':len(nw),
    'column_attachment':len(ww)-len(nw),'skin_groups':dict(collections.Counter(dom[m.triangles[pp[:,0],0]])),
    'hard_hit_bounds_cm':[hard[pp[:,1]].min((0,1)).tolist(),hard[pp[:,1]].max((0,1)).tolist()] if len(pp) else [],
    'wheel_hit_bounds_cm':[hard[nw[:,1]].min((0,1)).tolist(),hard[nw[:,1]].max((0,1)).tolist()] if len(nw) else []}
   print(angle,result[str(angle)],flush=True)
  if all(not(x['body_hard'] or x['body_wheel']or x['wheel_hard_noncolumn'])for x in result.values()):
   for sa,sb in zip(signs,signs[1:]):
    for angle in (sa,(sa+sb)*.5):
     if str(angle) in result:continue
     ps=samples[angle] if angle in samples else interpolate_grip(samples[sa],samples[sb],.5,sa,sb)
     t=deform_skin(m,ps)[m.triangles];w=wheel@(Q@axis_rot([1,0,0],angle)).T+W
     pp=g.intersection_pairs(t);ww=g.intersection_pairs(w);nw=ww[~np.isin(ww[:,1],ids)] if len(ww) else ww
     result[str(angle)]={'body_hard':len(pp),'body_wheel':len(TriangleHash(w).intersection_pairs(t)),'wheel_hard_noncolumn':len(nw)}
     print(angle,result[str(angle)],flush=True)
     if any(result[str(angle)].values()):break
    else:continue
    break
  report[str(slot)]={'hard_faces':len(hard),'wheel_faces':len(wheel),'column_faces':len(ids),'checks':result}
 (out/'native-turn-proof.json').write_text(json.dumps({'slot_parity':parity,'slots':report,'limits':'native RFIT exact geometry, offline skeletal samples; not actual runtime driver or six-point harness'},indent=2))
if __name__=='__main__':main()

from collections import Counter
from pathlib import Path
import json,sys
import numpy as np
d=Path(sys.argv[1]).resolve()
from check_gt3_openings import load_glb as loader, facing_depth as depth
result={}
def edges(surface):
 out=Counter()
 for tri in np.rint(surface*100000).astype(int):
  v=list(map(tuple,tri))
  out.update(tuple(sorted((a,b))) for a,b in zip(v,v[1:]+v[:1]) if a!=b)
 return out
for name in ('crest','flare','ridge','mesa','ion'):
 mesh=loader(d/f'gt_grid_{name}.glb')
 seal=mesh('body',{'M_GT3ApertureSeal'})
 paint=mesh('body',{'M_Body','M_GridAccent','M_RearSatinInsert'})
 assert len(seal)>1000 and np.isfinite(seal).all()
 se,pe=edges(seal),edges(paint)
 welded=sum(a in pe for a,count in se.items() if count==1)
 assert welded>=200,(name,welded)
 oldparts=('main_grille_lip','front_brake_duct_lip','bonnet_extractors_lip','fender_vents_lip','rear_valence_bezels')
 for n in oldparts:
  try:mesh(n)
  except StopIteration:continue
  raise AssertionError((name,n))
 c=mesh('side_duct_core')
 body=mesh('body')
 n=good=0
 for sign in (-1,1):
  rows=c[(c[:,:,2]*sign).mean(axis=1)>0].mean(axis=1)
  for x in rows[::max(1,len(rows)//35)]:
   origin=x.copy();origin[2]=sign*4
   n+=1
   good+=depth(body,origin,2,sign)>=(origin[2]-x[2])*sign-.012
 assert n>=60 and good/n>.94,(name,n,good)
 result[name]={'seal_triangles':len(seal),'shared_paint_to_seal_edges':welded,'side_vent_clear_rays':int(good),'side_vent_rays':n}
 print(name,result[name],flush=True)
(d/'seal-check.json').write_text(json.dumps(result,indent=2),encoding='utf8')

from gt3_style1_4_grounded_package import *
from road_molded_seat import clip_polygon
s=Path('tools/diagnostics/gt3_style4_self_depth_area.py').read_text();exec(s[s.index('def clip_negative'):s.index('def report')])
rows=[]
for frame in (1266,805,806):
 z=np.load(p/f'revuelto-v18-local-palette-{frame}-actual-candidate.npz');old=z['old'];new=z['new'];mi=z['matched_ids'];mask=np.ones(len(old),bool);mask[mi]=False;h=TriangleHash(old[mask],3.);a=h.intersection_pairs(old[mi]);b=h.intersection_pairs(new[mi]);A={tuple(x)for x in a};B={tuple(x)for x in b};rec=[]
 for i,j in B-A:
  d1,p1=measure(new[mi[i]],old[mask][j],1.);d2,p2=measure(old[mask][j],new[mi[i]],1.);rec.append((max(d1,d2),p1+p2,int(mi[i]),int(np.flatnonzero(mask)[j])))
 arr=np.array(rec);row=dict(frame=frame,new_pairs=len(rec),max_new_depth=float(max(arr[:,0]))if len(arr)else 0,pairs_over_point3=int(np.sum(arr[:,0]>.3))if len(arr)else 0,area_sum=float(sum(arr[:,1]))if len(arr)else 0,worst_pair=rec[int(arr[:,0].argmax())]if len(arr)else [])
 rows.append(row);print(row,flush=True)
(p/'revuelto-v18-local-palette-new-contact-depth.json').write_text(json.dumps(rows,indent=2))

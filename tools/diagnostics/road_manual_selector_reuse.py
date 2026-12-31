"""Read-only exact local selector grip reuse across all eight manual cars.
RFIT authored neutral operator mesh part8. The live lever is rigidly articulated
about its authored pivot, so local hand/control relations are invariant under
that rigid transform. LHD uses mirrored anatomical hand, independently tested
against its actual mesh. No arm reach, cabin or motion claims.
"""
from road_cross_section_transfer import *
from road_rim_reuse_check import canon
import hashlib

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');src=wp/'exact-glove-v17-civic-knob-far-cupped.json';proof=json.loads(src.read_text());rp={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in proof['knob_local_joints'].items()};_,parts=load_export(wp/'cockpit.txt.fit-export.07.bin');base=parts[8]-fits[7]['selector'];rows=[];intended=['palm','thumb','index','middle']
 for f in fits:
  if not f['manual']:continue
  id=f['family'];side='R' if f['wheel'][1]>0 else 'L';_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');geo=parts.get(8,np.empty((0,3,3)))-f['selector'];row=dict(family=NAMES[id],family_id=id,side=side,selector_triangles=len(geo),selector_centre_cm=f['selector'].tolist());
  if not len(geo):row.update(geometric_pass=False,reason='no selector geometry');rows.append(row);continue
  pose=rp if side=='R' else reflect(rp);reference=base if side=='R' else base@M;identity=canon(geo)==canon(reference);S=Solver(m,geo);rec=S.stats(pose,side);palm=S.mesh(pose,side,'palm');cent=palm.mean(1);near=S.hash.query(cent.min(0)-2,cent.max(0)+2);dd=point_surface_dist(cent,geo[near]);area=np.linalg.norm(np.cross(palm[:,1]-palm[:,0],palm[:,2]-palm[:,0]),axis=1)*.5;ok=rec['wheel_crossings']==0 and not rec['self'] and all(rec['contacts'][g]['near_le_0_3']>0 for g in intended) and float(area[dd<=.3].sum())>0;row.update(geometric_pass=bool(ok),exact_quantized_direct_identity=identity,reference_triangles=len(reference),local_aabb_min=geo.min((0,1)).tolist(),local_aabb_max=geo.max((0,1)).tolist(),palm_triangle_centroid_near_area_cm2=float(area[dd<=.3].sum()),palm_triangle_centroid_near_count=int((dd<=.3).sum()),whole_glove_crossings=rec['wheel_crossings'],digit_self_crossings=sum(v['triangle_pairs'] for v in rec['self'].values()),self_detail=rec['self'],contacts=rec['contacts'],knob_local_joints=rec['wheel_local_joints'],limits='Operator-local static whole hand against actual selector geometry; no body reach/cabin/dynamic verification; ring/little relaxed cupping not required to touch.');rows.append(row)
  print(NAMES[id],side,'identity',identity,'PASS',ok,'whole',row['whole_glove_crossings'],'self',row['digit_self_crossings'],'palm area',row['palm_triangle_centroid_near_area_cm2'],'contacts',{g:round(rec['contacts'][g]['min_gap_cm'],3) for g in intended},flush=True)
  if ok:
   with (a.out.parent/f'exact-glove-v17-{NAMES[id].lower()}-knob-reuse.json').open('x',encoding='utf8') as f:json.dump(row,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(source_name=src.name,source_sha256=hashlib.sha256(src.read_bytes()).hexdigest(),results=rows,limitations='Actual neutral operator geometry, static exact hand skin. Lever rigid transform inherits static relative contact; hand-to-wheel release, clutch timing, elbow/shoulder reach and body/cabin/dynamic motion unverified.'),f,indent=2)
if __name__=='__main__':main()
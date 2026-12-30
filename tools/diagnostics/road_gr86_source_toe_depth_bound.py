"""Analytic GR86 footwell depth bound only; no new proposed pedal pose."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import boot_geom
from road_exact_pedal_face_fit import ray_first_x
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;_,parts=load_export(p/'runtime-road-camaro-gr86-partition/cockpit.txt.fit-export.08.bin');proof=json.loads((p/'road-gr86-oem-low-seat-package-screen-measured.json').read_text(encoding='utf-8-sig'));H=np.array(proof['pelvis']);log=(p/'runtime-road-bounded-reach-actual/cockpit.txt.skin-export-first-bad-1').read_text();Q,old,_=parse_pose(log,r);f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[8];wheel=(parts[7]-f['wheel'])@rot_y(14.)@Q.T+f['wheel'];wh=TriangleHash(wheel,3.)
 # Real forward closure of source loft X62–64; do not alter source to
 # fit a longer operator. Analytic upper bound on available toe depth.
 wall=parts[2][np.all(np.isin(parts[2][:,:,0],[62.,64.]),axis=1)];print('actual forward wall triangles',len(wall),flush=True);results=[]
 for z in proof['records'][0]['legs']:
  s=z['side'];a,b,c=[q+'_'+s for q in ('thigh','shin','foot')];hip=H+r[a];pole=old[b][1]-old[a][1];A=np.array(z['ankle']);rel,_,_=boot_geom(m,s);q=rel@old[c][0].T+np.array([0.,A[1],A[2]]);hits=ray_first_x(q,wall);hit=np.isfinite(hits)
  limit=float(np.min(hits[hit]-q[hit,0]))-.06 if hit.any() else 62.-float(q[:,0].max())-.06;Amax=A.copy();Amax[0]=limit;k0,ka=chain(hip,Amax,pole,43.5,43.);limit_case=dict(side=s,actual_ankle=A.tolist(),maximum_source_ankle=Amax.tolist(),toe_wall_ray_count=int(hit.sum()),maximum_ankle_depth_change_cm=float(limit-A[0]),max_depth_knee=k0.tolist(),max_depth_knee_angle=ka)
  results.append(limit_case);print(limit_case,flush=True)
 (p/'road-gr86-source-toe-depth-bound.json').write_text(json.dumps(dict(wall_faces=len(wall),results=results,limitations='Geometric bound only, not a pedal relocation or dynamic proof; maximum toe depth inside exact modeled forward toe wall.'),indent=2))
if __name__=='__main__':main()



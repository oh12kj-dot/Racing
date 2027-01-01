"""FL5 OEM side packaging diagram, actual full-leg screening, no proposed source mutation."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import boot_geom
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[7]
 _,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin')
 path=p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755'
 Q,old,_=parse_pose(path.read_text(),r)
 wc=np.array([41.5,37.,86.6]);wheel=(parts[7]-f['wheel'])@rot_y(14.)@(rot_y(7.)@Q).T+wc;wh=TriangleHash(wheel,3.)
 sh=TriangleHash(merged(parts,(1,3)),5.);tr=TriangleHash(parts[2],5.)
 dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];td=dom[m.triangles];legs=np.all(np.char.startswith(td,'thigh')|np.char.startswith(td,'shin')|np.char.startswith(td,'foot')|np.isin(td,['pelvis']),axis=1)
 rec=[]
 # Illustration heel/back sole anchor; actual V17 shoe pivot based on measured
 # extremal geometry. Slide H forward if diagram figure longer-legged.
 for hx in (-1.,5.,10.):
  for pitch in (40.,55.):
   H=np.array([hx,37.,48.6]);ps={'pelvis':(np.eye(3),H+r['pelvis'])};data=[]
   for s,yy in [('R',25.7),('L',47.7)]:
    rel,tv,ix=boot_geom(m,s);R=rot_y(-pitch);rv=rel@R.T
    # Heel anchor actual lowest cluster of rotated shoe.
    heel=rv[np.argmin(rv[:,2])];A=np.array([84.5,yy,24.7])-heel;A[1]=yy
    hip,knee,foot=[k+'_'+s for k in ('thigh','shin','foot')];hp=H+r[hip];sol=chain(hp,A,old[knee][1]-old[hip][1],43.5,43.)
    if sol is None: data.append(dict(side=s,ankle=A.tolist(),reach=float(np.linalg.norm(A-hp)),unreachable=True));continue
    k,a=sol;ps[hip]=(align(r[knee]-r[hip],k-hp),hp);ps[knee]=(align(r[foot]-r[knee],A-k),k);ps[foot]=(R,A)
    data.append(dict(side=s,ankle=A.tolist(),reach=float(np.linalg.norm(A-hp)),knee=k.tolist(),knee_angle=a,shoe_bounds=[(rv+A).min(0).tolist(),(rv+A).max(0).tolist()]))
   rr=dict(H=H.tolist(),pitch=pitch,legs=data)
   if len(ps)==7:
    v=deform_skin(m,ps)[m.triangles][legs]
    rr['crossings']={name:len(h.intersection_pairs(v)) for name,h in [('wheel',wh),('outer_glass',sh),('existing_trim',tr)]}
    ids=tr.intersection_pairs(v)
    if len(ids):rr['trim_region']= [v[np.unique(ids[:,0])].reshape(-1,3).min(0).tolist(),v[np.unique(ids[:,0])].reshape(-1,3).max(0).tolist()]
   rec.append(rr);print(rr,flush=True)
 (p/'civic-oem-side-lower-wheel-screen.json').write_text(json.dumps(dict(wheel=wc.tolist(),records=rec,limits='Diagram is 2D schematic; actual floor, pedals, dash, seat not rebuilt. Both feet at diagram heel as a geometric counterexample, not observed simultaneous actual pedal state. Old wheel roll retained; exact CAD not established.'),indent=2))
if __name__=='__main__':main()

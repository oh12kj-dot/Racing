"""One upper static check against Honda illustrated H/wheel and legacy selector topology."""
from road_gr86_lower_package_root import *
from road_supra_mounted_pedals import boot_geom
def main():
 p=Path('target/driver-redesign-20261229');m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[7];rf=p/'runtime-road-v2-fit-export-null'
 _,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin')
 Q,old,_=parse_pose((p/'runtime-road-representative-final-gaps/cockpit.txt.skin-export-car-3-755').read_text(),r)
 wheel0=(parts[7]-f['wheel'])@rot_y(14.);W=np.array([41.5,37.,86.6]);R=rot_y(7.)@Q;wh=TriangleHash(wheel0@R.T+W,3.);shell=TriangleHash(merged(parts,(1,3)),5.);trim=TriangleHash(parts[2],5.)
 wp=json.loads((rf/'exact-glove-v17-civic-refined.json').read_text())['hands'];kp=json.loads((rf/'exact-glove-v17-civic-knob-far-cupped.json').read_text())
 print('knob keys',kp.keys(),flush=True)
 rec=[]
 for hx in (5.,10.):
  H=np.array([hx,37.,48.6]);ps={'pelvis':(np.eye(3),H+r['pelvis'])}
  for n in ('spine_lower','spine_upper','chest','neck','head'):ps[n]=(np.eye(3),H+r[n])
  for s,yy in [('R',25.7),('L',47.7)]:
   rel,_,_=boot_geom(m,s);B=rot_y(-55.);rv=rel@B.T;A=np.array([84.5,yy,24.7])-rv[np.argmin(rv[:,2])];A[1]=yy
   hip,knee,foot=[k+'_'+s for k in ('thigh','shin','foot')];hp=H+r[hip];k,a=chain(hp,A,old[knee][1]-old[hip][1],43.5,43.);ps[hip]=(align(r[knee]-r[hip],k-hp),hp);ps[knee]=(align(r[foot]-r[knee],A-k),k);ps[foot]=(B,A)
  for s in ('R','L'):
   grip={n:(R@np.asarray(q['rotation_from_reference']),W+R@np.asarray(q['position_cm']))for n,q in wp[s]['wheel_local_joints'].items()};wr,w=grip['hand_'+s];options=[]
   for pro in (0.,5.):
    for po in (-.45,-.20,.12):
     a=arm_pose(r,s,H,np.eye(3),w,wr,pro,po,-.42)
     if a is not None:options.append((a[1],a,grip,pro,po))
   if not options:break
   _,a,g,pr,po=min(options,key=lambda v:v[0]);ps.update(a[0]);ps.update(g);print(hx,s,'elbow/wrist',a[2:4], 'pole',po,flush=True)
  if not all(n in ps for n in ('hand_R','hand_L')):rec.append(dict(H=hx,reason='arm reject'));continue
  t=deform_skin(m,ps)[m.triangles];row=dict(H=hx,whole_wheel=len(wh.intersection_pairs(t)),outer=len(shell.intersection_pairs(t)),existing_trim=len(trim.intersection_pairs(t)))
  # Chest–hub fore-aft separation reference only, surface distances not
  # implied. OEM guidance measures breastbone to wheel.
  row['chest_bone_x_gap']=float(W[0]-ps['chest'][1][0]);row['body_bounds']=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()]
  rec.append(row);print(row,flush=True)
 (p/'civic-oem-side-upper-wheel-screen.json').write_text(json.dumps(rec,indent=2))
if __name__=='__main__':main()

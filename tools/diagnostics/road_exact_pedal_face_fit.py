"""Actual RFIT pedal face / V17 boot contact. No geometry or limb changes.
Reproduce AABB target and source FootPose, then solve pedal-face first-contact
along actual forward axis with heel support and fixed floor. Rigid source
hinge travel is preserved; exact whole boot/active/adjacent pedal triangles.
"""
from road_cross_section_transfer import *

HULL=np.array([[-5.37842,3.19133],[-5.24605,-2.27960],[-5.16581,-3.77746],[-5.15473,-3.98427],[-5.13906,-4.27674],[-2.23090,-5.09017],[4.83874,-6.20264],[21.82228,-2.83238],[21.85906,-.51900],[21.85382,-.42107],[21.72653,1.95508],[21.67851,2.85137],[18.82410,3.79200],[4.14838,6.68410],[-2.76194,4.82270]])

def nominal(f,k):
 i=f['family'];pads=f['pads'];centre,half=None,None
 if i<3:
  centre=np.array([52.,-48.+k*11,26. if k==2 else 31.]);half=np.array([.82,2.55 if k==2 else 3.05,5.4 if k==2 else 3.1]);pivot=np.array([54.,centre[1],centre[2]+9.])
 elif i in (5,6,9,11,12,13,14,15):
  # In table, AT clutch slot absent; actual pad list is brake, gas (deadpad follows Hero).
  centre=pads[k-1][:3].copy();half=pads[k-1][3:].copy();pivot=None
 else:
  centre=pads[k][:3].copy();half=pads[k][3:].copy();pivot=None
 if i in (7,8):centre[2]=25.1 if k==2 else 29.36;half[2]=5.76 if k==2 else 3.38
 if pivot is None:
  if i in (3,4):pivot=np.array([55.,centre[1],centre[2]-9.]) if k==2 else np.array([52.4,centre[1],centre[2]+2.1])
  elif i in (7,8):pivot=np.array([59.,centre[1],centre[2]-3.]) if k==2 else np.array([56.2,centre[1],centre[2]+5.])
  elif i in (9,10):pivot=np.array([62. if i==9 else 53.,centre[1],47.])
  elif i in (5,6):pivot=centre-np.array([0.,0.,8.26]) if k==2 else np.array([72.9+.31*((4.15 if i==5 else 3.86)+7.76)+6.1,centre[1],32.97+(4.15 if i==5 else 3.86)+7.76])
  elif i==16:pivot=np.array([72.,centre[1],52.])
  else:pivot=centre+np.array([2.,0.,-half[2] if k==2 else half[2]+6.])
 return centre,half,pivot

def baseline(target,floor,half):
 h=np.column_stack((HULL[:,0],np.zeros(len(HULL)),HULL[:,1]));best=None
 for pitch in np.arange(-22.5,22.51,2.5):
  Q=rot_y(-pitch);v=h@Q.T;z=floor+.15-v[:,2].min();heel=z+v[h[:,0]<=10.,2].min()-floor
  if heel>.8:continue
  front=v[:,0].max();toe=v[v[:,0]>=front-.25,2]+z;gap=max(0,toe.min()-target[2],target[2]-toe.max());score=gap+abs(pitch)*.025+heel*.25
  if gap>max(half,5.4)+.3:continue
  if best is None or score<best[0]:best=(score,pitch,Q,np.array([target[0]-front,target[1],z]))
 return best

def ray_first_x(points,tri):
 # Find exact nearest intersection of +X ray with projected face triangles.
 a,b,c=[tri[:,k,:] for k in range(3)];e=b-a;f=c-a;den=e[:,1]*f[:,2]-e[:,2]*f[:,1];ok=abs(den)>1e-10;inv=np.divide(1.,den,out=np.zeros_like(den),where=ok);d=points[:,None,1:]-a[None,:,1:];u=(d[...,0]*f[None,:,2]-d[...,1]*f[None,:,1])*inv;v=(e[None,:,1]*d[...,1]-e[None,:,2]*d[...,0])*inv;hit=ok&(u>=-1e-8)&(v>=-1e-8)&(u+v<=1+1e-8);xx=a[None,:,0]+u*e[None,:,0]+v*f[None,:,0];return np.min(np.where(hit,xx,np.inf),axis=1)

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--families',nargs='+',type=int,default=[5,6,10,0,1,7,8,3,4,9,11,12,13,14,15,16,2]);ap.add_argument('--fast',action='store_true');a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];out=[];start=time.monotonic()
 for i in a.families:
  f=fits[i];_,parts=load_export(wp/f'cockpit.txt.fit-export.{i:02}.bin');floor=20.4 if i==7 else f['floor'];rows=[]
  for k in (0,1,2):
   if 9+k not in parts:continue
   side='R' if k==0 else 'L';boot='foot_'+side;rel=m.vertices[dom==boot]-m.rest[boot];tri=m.triangles[np.all(dom[m.triangles]==boot,axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);tv=m.vertices[ids]-m.rest[boot];centre,half,pivot=nominal(f,k);source=parts[9+k]
   # Face-only search region, around actual nominal plate centre; supports
   # and pivot shafts outside this local Y/Z span cannot become toe targets.
   c0=source.mean(1);mask=(abs(c0[:,1]-centre[1])<=half[1]+.7)&(abs(c0[:,2]-centre[2])<=half[2]+.7);face0=source[mask]
   if not len(face0):continue
   others=[parts[j] for j in (9,10,11) if j in parts and j!=9+k];other=TriangleHash(np.concatenate(others),cell=3.) if others else None
   for travel in (0.,1.):
    angle0=(8. if centre[2]>pivot[2] else -12.)*travel;rot=rot_y(angle0);operator=pivot+(source-pivot)@rot.T;face=pivot+(face0-pivot)@rot.T;op=TriangleHash(operator,cell=2.);fh=TriangleHash(face,cell=2.);target=pivot+rot@(centre-pivot-np.array([half[0]+.1,0.,0.]));center_now=pivot+rot@(centre-pivot)
    def assess(Q,A):
     v=rel@Q.T+A;mesh=(tv@Q.T+A)[ix];near=fh.query(v.min(0)-3,v.max(0)+3);gap=point_surface_dist(v,face[near]) if len(near) else np.full(len(v),1e3);near_count=int((gap<=.30).sum());active=len(op.intersection_pairs(mesh));adj=len(other.intersection_pairs(mesh)) if other is not None else 0;return dict(gap_cm=float(gap.min()),near_vertices=near_count,active_cross=active,adjacent_cross=adj,heel_gap_cm=float(v[rel[:,0]<=10,2].min()-floor),sole_gap_cm=float(v[:,2].min()-floor),ankle_cm=A.tolist())
    base=baseline(target,floor,half[2]);brec=None if base is None else dict(pitch_deg=base[1],**assess(base[2],base[3]));opts=[];found=False
    for pitch in ([0.,-2.5,2.5,-5.,5.,-7.5,7.5,-10.,10.] if a.fast else np.arange(-22.5,22.51,2.5)):
     Q=rot_y(-pitch);v=rel@Q.T;z=floor+.15-v[:,2].min();heel=z+v[rel[:,0]<=10.,2].min()-floor
     if heel>.8:continue
     front=v[:,0].max();front_mask=v[:,0]>front-6.
     for dy in (0.,-.75,.75,-1.5,1.5):
      yy=center_now[1]+dy;vv=v+np.array([0.,yy,z]);first=ray_first_x(vv[front_mask],face);valid=np.isfinite(first)
      if not np.any(valid):continue
      xx=float(np.min(first[valid]-vv[front_mask,0][valid]));
      # Exact actual front face defines longitudinal placement, not nominal AABB.
      # Small contact margin, retry only bounded away from surface if needed.
      for clearance in (.04,.10,.20,.30):
       A=np.array([xx-clearance,yy,z]);rec=assess(Q,A);rec.update(pitch_deg=float(pitch),delta_from_nominal_target_cm=(A+np.array([front,0.,0.])-target).tolist(),face_contact_x_cm=xx+front,clearance_cm=clearance,operator_hinge_angle_deg=angle0);opts.append(rec)
       if rec['active_cross']==0 and rec['adjacent_cross']==0 and rec['near_vertices']>0:found=True;break
      if a.fast and found:break
     if a.fast and found:break
    opts.sort(key=lambda x:(x['active_cross']+x['adjacent_cross'],x['near_vertices']==0,x['gap_cm']+abs(x['pitch_deg'])*.012+abs(x['ankle_cm'][1]-center_now[1])*.04))
    best=opts[0] if opts else None;passed=bool(best and best['active_cross']==0 and best['adjacent_cross']==0 and best['near_vertices'] and best['heel_gap_cm']<=.8 and best['sole_gap_cm']>=-.001);r=dict(pedal=k,travel=travel,operator_triangles=len(operator),face_triangles=len(face),nominal_target_cm=target.tolist(),nominal_centre_cm=centre.tolist(),pivot_cm=pivot.tolist(),floor_cm=floor,baseline=brec,calibrated=best,pass_active_contact=passed);rows.append(r);print(NAMES[i],k,travel,'old',None if brec is None else (round(brec['gap_cm'],3),brec['active_cross'],brec['adjacent_cross']),'new',None if best is None else (round(best['gap_cm'],3),best['active_cross'],best['adjacent_cross'],best['pitch_deg'],best['ankle_cm']),passed,flush=True)
  out.append(dict(family=NAMES[i],family_id=i,results=rows))
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Source floor and active pedal rigid geometry only; no actual heel floor/ray/cabin, leg length/reach, dynamic foot transition or UE pass. Full active and adjacent pedal intersections tested. No chassis, pedal, or anatomy change.'),f,indent=2)
if __name__=='__main__':main()
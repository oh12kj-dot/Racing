"""296 GTB: actual neutral pose and one transfer candidate (identical Euro RFIT pedal faces)."""
from road_roof_seat_pose import *
from road_knee_clearance import parse_pose,skin_subset
from road_camaro_lowseat import closed_grid
from road_molded_seat_mounts import read_grid
from road_exact_pedal_face_fit import nominal

def main():
 p=Path.cwd()/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[13];_,parts=load_export(fresh/'cockpit.txt.fit-export.13.bin');_,db=load_export(fresh/'cockpit.txt.fit-export.11.bin');assert all(np.array_equal(parts[k],db[k])for k in (10,11));m=load_v15(p/'driver-crest-v17-anatomical.glb');r=m.rest;H=np.array([-9.,-37.,40.35]);p0=test_candidate(f,parts,m,load_profile(base,13),{'pelvis_cm':H.tolist(),'recline_deg':25.},geometry_only=True)[3];log=(p/'runtime-road-r8-296-pedal-mt8/cockpit.txt.296-neutral').read_text();Q,act,err=parse_pose(log,r);act.update({'pelvis':p0['pelvis']})
 ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];lower=['pelvis']+[x+'_'+s for s in ('L','R')for x in ('thigh','shin','foot')];ok=np.sum(np.isin(ns[m.joints],lower)*m.weights,axis=1)>.99999;tr=m.triangles[np.all(ok[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);ix=ix.reshape(-1,3);print('lower including pelvis blends',len(tr),'actual reference error',err,flush=True)
 hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);wheelLocal=(parts[7]-f['wheel'])@rot_y(14.);wheels=[TriangleHash(wheelLocal@(rot_y(14)@axis_rot([1,0,0],a)).T+f['wheel'],2.5)for a in (-30.,0.,30.)];seat_src=Path('ue/Source/RaceSpectator/Road296LowSeat.inl').read_text();seats=[]
 for name,d,th in [('Cushion',[0,0,-1],2.),('Back',[-1,0,0],2.2)]:
  grid=read_grid(seat_src,'F296'+name);v,i=closed_grid(grid,d,th);seats.append(v[i])
 seat=TriangleHash(np.concatenate(seats),3.);boots={};heels={}
 for side in ('L','R'):
  mask=dom=='foot_'+side;rel=m.vertices[mask]-r['foot_'+side];tt=m.triangles[np.all(mask[m.triangles],axis=1)];bi,bix=np.unique(tt,return_inverse=True);boots[side]=(rel,(m.vertices[bi]-r['foot_'+side])[bix.reshape(-1,3)]);heels[side]=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
 def floor_gap(side,A,B):
  gaps=[]
  for x in heels[side]@B.T+A:
   z=floor.vertical_hits(x[0],x[1]);z=z[(z>=19)&(z<=37)]
   if len(z):gaps.append(float(x[2]-max(z)))
  return dict(min=min(gaps,default=-999),max=max(gaps,default=999),near=sum(0<=x<=.3 for x in gaps),count=len(gaps))
 def pedals(brake,gas):
  out=[]
  for k,t in [(1,brake),(2,gas)]:
   c,h,piv=nominal(f,k);src=parts[9+k];face=(abs(src.mean(1)[:,1]-c[1])<=h[1]+.7)&(abs(src.mean(1)[:,2]-c[2])<=h[2]+.7);rr=rot_y((8. if c[2]>piv[2] else -12.)*t);o=piv+(src-piv)@rr.T;out.append((o,face,TriangleHash(o,2.)))
  return out
 def assess(ps,brake,gas):
  t=skin_subset(m,ids,ps)[ix];pd=pedals(brake,gas);contacts={}
  for side in ('R','L'):
   B,A=ps['foot_'+side];v,bt=boots[side];v=v@B.T+A;bt=bt@B.T+A;contacts[side]=dict(heel=floor_gap(side,A,B),pedals=[dict(cross=len(g.intersection_pairs(bt)),gap=float(point_surface_dist(v,o[face]).min()))for o,face,g in pd])
  return dict(hard=len(hard.intersection_pairs(t)),seat=len(seat.intersection_pairs(t)),wheel=[len(g.intersection_pairs(t))for g in wheels],contacts=contacts)
 baseline=assess(act,0.,0.);print('actual neutral',baseline,flush=True)
 # Same fixed-depth heel-supported path as the byte-equivalent pedal cars;
 # retain actual parked leg unless its floor contact itself is unproven.
 smooth=lambda t: min(1,max(0,t))**2*(3-2*min(1,max(0,t)));rows=[]
 for pressure in (0.,1.):
  G=48.631900404+(49.693836790-48.631900404)*pressure;B=48.295103707+(50.376579512-48.295103707)*pressure;safe=47.545103707
  for t in (0.,.125,.25,.375,.5,.625,.75,.875,1.):
   u=smooth((t-.25)/.5);x=G+(safe-G)*smooth(t/.25)if t<.25 else safe+(B-safe)*smooth((t-.75)/.25)if t>.75 else safe;ank=np.array([x,-31.-13.3*u,32.352634218]);h=act['thigh_L'][1];kn,_=chain(h,ank,np.array([0,.12,1.]),43.5,43.);kn=h+axis_rot(unit(ank-h),-20.)@(kn-h);ps=dict(act);ps.update({'thigh_L':(align(r['shin_L']-r['thigh_L'],kn-h),h),'shin_L':(align(r['foot_L']-r['shin_L'],ank-kn),kn),'foot_L':(np.eye(3),ank)});rec=dict(pressure=pressure,transfer=t,ankle=ank.tolist(),knee=angle(h-kn,ank-kn),**assess(ps,pressure if t>.5 else 0.,pressure if t<=.5 else 0.));rows.append(rec);print(pressure,t,rec['hard'],rec['seat'],rec['wheel'],rec['contacts']['L'],flush=True)
 proof=dict(actual_neutral=baseline,transfer=rows,limits='Only recorded neutral available, actual turn fallback elbow_positive. Static signed envelope, immutable pelvis and actual parked leg; same 296 operator meshes as DB11. Pedal independent positions during transfer not exhaustive. No runtime or appearance pass.');(p/'road-296-exact-pedal-transfer-envelope.json').write_text(json.dumps(proof,indent=2))
if __name__=='__main__':main()

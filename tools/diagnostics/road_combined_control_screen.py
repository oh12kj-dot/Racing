"""Final bounded combined Road fit screen; diagnostic only, not runtime approval."""
from road_knee_clearance import *
from itertools import product

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';r=p/'runtime-road-v17-leg-offscreen';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');results=[]
 for i,name in ((0,'supra'),(1,'z')):
  f=fits[i];_,parts=load_export(p/'runtime-road-v2-fit-export-null'/f'cockpit.txt.fit-export.{i:02}.bin');log=(r/f'cockpit.txt.{name}-turn').read_text();Q,ps,err=parse_pose(log,rest)
  # x52 was estimated pad; x56 is already inside previous authored firewall,
  # so even this conditional candidate cannot be accepted without a real mount.
  # At most +4cm; do not invent deeper engine-bay footwell.
  pp=[];basewheel=(parts[7]-f['wheel'])@rot_y(14);wn=basewheel@rot_y(14).T+f['wheel'];wt=basewheel@Q.T+f['wheel']; hard=TriangleHash(merged(parts,(1,2,3)),cell=5.)
  armadmissible=0;rows=[]
  for dx,wx,wz,px,kl in product((-4.,-8.),(-2.,-4.),(2.,4.),(0.,4.),(-5.,-10.,-15.)):
   sd=np.array([dx,0,0]);wd=np.array([wx,0,wz]);pd=np.array([px,0,0]);pose=dict(ps);angles=[];valid=True;score=0.;ks=[]
   for side,ka in (('R',0.),('L',kl)):
    a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip,knee,ankle=[ps[n][1] for n in (a,b,c)];u=unit(ankle-hip);pole=axis_rot(u,ka)@(knee-hip);h=hip+sd;t=ankle+pd;leg=chain(h,t,pole,43.5,43.)
    if leg is None:valid=False;break
    k,angg=leg
    if not 20<=angg<=160:valid=False;break
    pose[a]=(align(rest[b]-rest[a],k-h),h);pose[b]=(align(rest[c]-rest[b],t-k),k);pose[c]=(ps[c][0],t)
    ks.append(k.tolist());angles.append(angg)
    # Distance of both knees to a sparse sample of actual neutral/turned wheel.
    for vv in (wn,wt):
     d=np.linalg.norm(vv[::8].reshape(-1,3)+wd-k,axis=1).min()
     score+=max(0.,9.-d)*10.
    # Actual recorded shoulder and wrist preserve hand relative rim. Permit
    # 0..2cm forward protraction as already approved (optimistic).
    upper,fore,hand=[n+'_'+side for n in ('upperarm','forearm','hand')]
    s=ps[upper][1]+sd;w=ps[hand][1]+wd; arm=None
    for pro in (0.,1.,2.):
     ss=s+np.array([pro,0,0]);a0=chain(ss,w,ps[fore][1]-ps[upper][1],33.9,27.2)
     if a0 and 15<=a0[1]<=150:
      e,ang=a0;U=ps[hand][0]@unit(rest['finger_2_1_'+side]-rest[hand]);wa=angle(w-e,U)
      if wa<=45 and (arm is None or wa<arm[0]):arm=(wa,ang,pro)
    if arm is None:valid=False;break
    angles.append(arm)
   if not valid:continue
   armadmissible+=1
   rows.append((score+.08*(abs(dx)+abs(wx)+wz+px+abs(kl)),dx,wx,wz,px,kl,pose,angles,ks))
  rows.sort(key=lambda x:x[0]); print(name,'arm/leg candidates',len(rows),flush=True)
  checks=[]
  # Exact skin only for top 5 physically smallest ranked candidates.
  for sc,dx,wx,wz,px,kl,pose,angles,ks in rows[:5]:
   wd=np.array([wx,0,wz]);pd=np.array([px,0,0]); names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];leg=[n+'_'+side for side in ('R','L') for n in ('thigh','shin','foot')];fully=np.sum(np.isin(names[m.joints],leg)*m.weights,axis=1)>.9999;mask=np.all(fully[m.triangles],axis=1);tri=m.triangles[mask];ids,ii=np.unique(tri,return_inverse=True);t=skin_subset(m,ids,pose)[ii.reshape(-1,3)]
   rec=dict(seat_dx=dx,wheel_dx=wx,wheel_dz=wz,pad_dx=px,knee_plane_L=kl,score=sc,angles=angles,knees=ks,hard_cross=int(len(hard.intersection_pairs(t))),wheel_turn_cross=int(len(TriangleHash(wt+wd,cell=2.5).intersection_pairs(t))),wheel_neutral_cross=int(len(TriangleHash(wn+wd,cell=2.5).intersection_pairs(t))),pedal_neutral_cross=int(len(TriangleHash(merged(parts,(9,10,11))+pd,cell=2.5).intersection_pairs(t))))
   checks.append(rec); print(rec,flush=True)
  results.append(dict(family=name,analytic_count=armadmissible,checks=checks,ref_error=err))
 with (r/'exact-v17-combined-control-screen.json').open('x') as o:json.dump(dict(results=results,limitations='arm analytically estimated from loaded peak shoulder/hand, no full arm skin or neutral pose prove; exact both leg skin/wheel peak & neutral/hard; pedal neutral crossings are not signed contact; pad +4 conditional/unsupported until mount geometry proved'),o,indent=2)
if __name__=='__main__': main()

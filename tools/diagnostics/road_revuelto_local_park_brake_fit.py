"""Revuelto exact two local near misses: parked heel/trim and brake wheel.
Existing OEM-style fixed posture/column. No vehicle or anatomy changes.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[15];_,parts=load_export(fresh/'cockpit.txt.fit-export.15.bin');wp=load_profile(rf,15);H=np.array([-9.,-37.,38.35]);B=rot_y(-25.);C=f['wheel']+[-4.,0.,3.];ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard={k:TriangleHash(parts[k],4.)for k in (1,2,3)};floor=TriangleHash(parts[2],3.);wl=(parts[7]-f['wheel'])@rot_y(14.);wheel=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+C,2.5)for a in (-30.,0.,30.)]
 def leg(side,ank,theta,boot=np.eye(3)):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=H+rest[a];k,angle0=chain(hip,ank,np.array([0.,-.12 if side=='R'else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),theta)@(k-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};w=np.sum(np.isin(ns[m.joints],[a,b,c])*m.weights,axis=1)>.9999;t=m.triangles[np.all(w[m.triangles],axis=1)];ids,ix=np.unique(t,return_inverse=True);tt=skin_subset(m,ids,ps)[ix.reshape(-1,3)];return tt,k,angle0,ps,t
 def classify(T,t,geom):
  res={}
  for key,g in geom.items():
   pp=g.intersection_pairs(T)
   if len(pp):
    i,j=np.unique(pp[:,0]),np.unique(pp[:,1]);a=T[i];b=g.triangles[j];u,n=np.unique(dom[t[i]],return_counts=True)
    res[key]=dict(pairs=len(pp),bones=dict(zip(u,n.astype(int).tolist())),skin_bounds=[a.reshape(-1,3).min(0).tolist(),a.reshape(-1,3).max(0).tolist()],part_bounds=[b.reshape(-1,3).min(0).tolist(),b.reshape(-1,3).max(0).tolist()],tri_ids=j.tolist())
  return res
 P=np.array([43.,-56.,30.419998019605714]);T,k,a,ps,t=leg('R',P,10.);parkbase=classify(T,t,hard);print('park exact',parkbase,flush=True)
 brake=np.array([48.295103706853446,-44.3,32.3526342182808]);T,k,a,ps,t=leg('L',brake,-25.);brakebase=classify(T,t,{'wheel-30':wheel[0]});print('brake exact',brakebase,flush=True)
 # All actual sole points below source floor, not just heel. Neutral ankle
 # may need a minute toe-up correction; keep ankle grounded and leg length.
 oldrel=m.vertices[dom=='foot_R']-rest['foot_R'];opts=[]
 for pitch in (0.,2.5,5.):
  Q=rot_y(-pitch);rel=oldrel@Q.T;heel=rel[(oldrel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];support=[];allreq=[]
  for q in rel:
   if q[2]>3:continue
   z=floor.vertical_hits(P[0]+q[0],P[1]+q[1]);z=z[(z>=21)&(z<=31)]
   if len(z):allreq.append(float(z.max()-q[2]))
  for q in heel:
   z=floor.vertical_hits(P[0]+q[0],P[1]+q[1]);z=z[(z>=21)&(z<=31)]
   if len(z):support.append(float(z.max()-q[2]))
  if not support or not allreq:continue
  Z=max(allreq)+.10;heelgap=Z-max(support)
  if heelgap>.30 or abs(Z-P[2])>1.2:continue
  ank=np.array([P[0],P[1],Z]);tt,k,a,ps,t=leg('R',ank,10.,Q);c={j:len(g.intersection_pairs(tt))for j,g in hard.items()};ww=[len(g.intersection_pairs(tt))for g in wheel];rec=dict(ankle=ank.tolist(),pitch=pitch,pole=10.,heel_gap=heelgap,heel_near=int(np.sum(Z-np.array(support)<=.3)),hard=c,wheel=ww,knee=k.tolist(),knee_angle=a);opts.append(rec);print('park candidate',rec,flush=True)
 # If collision comes from shin/door rather than floor, choose only one
 # small measured inward knee pole correction (same ankle and support).
 if not any(not sum(r['hard'].values())+sum(r['wheel']) for r in opts):
  for theta in (7.5,5.):
   tt,k,a,ps,t=leg('R',P,theta);c={j:len(g.intersection_pairs(tt))for j,g in hard.items()};ww=[len(g.intersection_pairs(tt))for g in wheel];rec=dict(ankle=P.tolist(),pitch=0.,pole=theta,heel_gap=.10,heel_near=2,hard=c,wheel=ww,knee=k.tolist(),knee_angle=a);opts.append(rec);print('park inward',rec,flush=True)
 # Single small brake pole adjustment toward console only if exact proof.
 bopts=[]
 for theta in (-27.5,-30.):
  tt,k,a,ps,t=leg('L',brake,theta);rec=dict(pole=theta,ankle=brake.tolist(),knee=k.tolist(),angle=a,hard={j:len(g.intersection_pairs(tt))for j,g in hard.items()},wheel=[len(g.intersection_pairs(tt))for g in wheel]);bopts.append(rec);print('brake candidate',rec,flush=True)
 result=dict(park_original=parkbase,brake_original=brakebase,park_options=opts,brake_options=bopts,reference='OEM Lamborghini Revuelto emergency response guide p30 seat/column adjustable (parent verified), own RFIT floor support geometry. No physical size modifications.')
 (p/'revuelto-local-park-brake-fit.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()
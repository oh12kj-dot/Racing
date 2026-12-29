"""Actual DB11 package from current native RFIT, real OEM electric tilt/reach.
One coherent seat-farther-back / modest steering rear solution, fixed true pedal
endpoints. Offline static samples only; no production edits.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';old=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';m=load_v15(p/'driver-crest-v17-anatomical.glb');f0=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[11];rest=m.rest;_,parts=load_export(fresh/'cockpit.txt.fit-export.11.bin');prof=load_profile(old,11);rows=json.loads((old/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];names=np.array(m.names);hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);localwheel=(parts[7]-f0['wheel'])@rot_y(14);out=[]
 for dx,dz in [(-4.,0.),(-2.,0.),(-4.,3.)]:
  f=dict(f0);f['wheel']=f0['wheel']+np.array([dx,0.,dz]);H=np.array([-21.,-37.,40.35]);q=test_candidate(f,parts,m,prof,{'pelvis_cm':H.tolist(),'recline_deg':0.},geometry_only=True)
  if isinstance(q,dict):out.append(dict(dx=dx,dz=dz,why=q));continue
  _,_,_,pose=q;wheels=[TriangleHash(localwheel@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],2.5) for a in (-30.,0.,30.)]
  def leg(side,ank,theta,boot=np.eye(3)):
   a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=pose[a][1];sol=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.)
   if sol is None:return None
   knee,ang=sol;k=hip+axis_rot(unit(ank-hip),theta)@(knee-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);tt=skin_subset(m,ii,ps)[ix.reshape(-1,3)];counts=[len(g.intersection_pairs(tt)) for g in wheels];hc=len(hard.intersection_pairs(tt));return dict(theta=theta,knee=k.tolist(),ankle=ank.tolist(),knee_angle=ang,wheel=counts,hard=hc),tt,ps
  active=[];best=[]
  for pedal in [1,2]:
   cal=next(x for x in rows if x['family_id']==11 and x['pedal']==pedal)
   for st in ['neutral','full']:
    ank=np.array(cal[st+'_ankle_cm']);boot=rot_y(-cal[st+'_pitch_deg']);cand=[leg('L',ank,a,boot) for a in (-5.,-10.,-15.,-20.,-25.)];cand=[x for x in cand if x is not None];cand.sort(key=lambda x:(x[0]['hard']+sum(x[0]['wheel']),abs(x[0]['theta'])));best.append((pedal,st,cand[0]));active.append(dict(pedal=pedal,state=st,all=[x[0] for x in cand]));print(dx,dz,pedal,st,cand[0][0],flush=True)
  heelmodel=m.vertices[(names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]=='foot_R')]-rest['foot_R'];heel=heelmodel[(heelmodel[:,0]<8)&(heelmodel[:,2]<heelmodel[:,2].min()+1.2)];opts=[]
  for xx in [43.,47.,51.]:
   for yy in [-52.,-54.,-56.]:
    hh=[]
    for v in heel:
     h=floor.vertical_hits(xx+v[0],yy+v[1]);h=h[(h>=21)&(h<=31)];
     if len(h):hh.append(float(h.max()-v[2]))
    if len(hh)<len(heel)*.8:continue
    zz=max(hh)+.1;gaps=zz-np.array(hh)
    for theta in (5.,10.,15.,20.):
     g=leg('R',np.array([xx,yy,zz]),theta); 
     if g is None:continue
     rec,t,ps=g;rec.update(heel_gap_min=float(gaps.min()),heel_gap_max=float(gaps.max()),heel_near=int(sum(gaps<=.3)),interleg=[len(TriangleHash(q[1],2.5).intersection_pairs(t)) for _,_,q in best]);opts.append((rec,t,ps))
  opts.sort(key=lambda x:(x[0]['hard']+sum(x[0]['wheel'])+sum(x[0]['interleg']),-x[0]['heel_near'],abs(x[0]['theta'])));park=opts[0] if opts else None;whole=[]
  if park:
   print('park',park[0],flush=True)
   for pedal,st,q in best:
    pose2=dict(pose);pose2.update(q[2]);pose2.update(park[2]);v=deform_skin(m,pose2);tt=v[m.triangles];hh=int(len(hard.intersection_pairs(tt)));ww=int(len(wheels[1].intersection_pairs(tt)));whole.append(dict(pedal=pedal,state=st,hard=hh,wheel=ww));print('whole',pedal,st,hh,ww,flush=True)
  out.append(dict(dx=dx,dz=dz,H=H.tolist(),active=active,park=[x[0] for x in opts[:5]],whole=whole))
 with (p/'road-db11-current-coupled-pedal-proof.json').open('x') as o:json.dump(dict(results=out,limitations='Offline current exact shell+trim+glass, static neutral arms plus alternate current wheel rotations against exact leg skins. Actual wheel mount, seat, moving arm, footrest and running pose unverified.'),o,indent=2)
if __name__=='__main__':main()
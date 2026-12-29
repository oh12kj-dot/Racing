"""MC20 absent driver dead-pedal: exact neutral static candidate only."""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');rest=m.rest;prof=load_profile(base,12);rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];h=np.array([-9.,-37.,40.35]);q=test_candidate(f,parts,m,prof,{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True);baseps=q[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard0=merged(parts,(1,2,3));hard=TriangleHash(hard0,5.);floor=TriangleHash(parts[2],3.);wc=(parts[7]-f['wheel'])@rot_y(14);wh=[TriangleHash(wc@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel']+np.array([-2.,0.,3.]),2.5) for a in (-30.,0.,30.)]
 def leg(side,ank,theta,boot):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=baseps[a][1];sol=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.)
  if sol is None:return None
  knee,ang=sol;k=hip+axis_rot(unit(ank-hip),theta)@(knee-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);tt=skin_subset(m,ii,ps)[ix.reshape(-1,3)];return tt,k,ang,ps
 left=[]
 for pedal,theta in [(1,-25.),(2,-16.)]:
  cal=next(x for x in rows if x['family_id']==12 and x['pedal']==pedal);tt,*_=leg('L',np.array(cal['neutral_ankle_cm']),theta,rot_y(-cal['neutral_pitch_deg']));left.append(TriangleHash(tt,2.5))
 a0=baseps['foot_R'][1];boot=baseps['foot_R'][0];rel=(m.vertices[dom=='foot_R']-rest['foot_R'])@boot.T
 # Calculate true floor below the heel/sole, not nominal f.floor. A valid
 # heel region must have support across multiple points. No source pad.
 heel=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];res=[]
 for yy in (-54.,-56.,-58.):
  heights=[];xs=[]
  for q in heel:
   vv=floor.vertical_hits(a0[0]+q[0],yy+q[1]);vv=vv[(vv>=18)&(vv<=29)]
   if len(vv):heights.append(float(vv.max()-q[2]));xs.append(float(vv.max()))
  if len(heights)<len(heel)*.8:print('missing floor',yy,len(heights),len(heel));continue
  z=max(heights)+.10;gaps=z-np.array(heights);ank=np.array([a0[0],yy,z])
  for theta in (10.,15.):
   q=leg('R',ank,theta,boot)
   if q is None:continue
   t,k,ang,ps=q;out=dict(Y=yy,theta=theta,ankle=ank.tolist(),knee=k.tolist(),knee_angle=ang,heel_samples=len(heights),floor_top_minmax=[min(xs),max(xs)],heel_gap_min=float(gaps.min()),heel_gap_max=float(gaps.max()),heel_near=int(np.sum(gaps<=.3)),interleg_brake=int(len(left[0].intersection_pairs(t))),interleg_gas=int(len(left[1].intersection_pairs(t))),hard=int(len(hard.intersection_pairs(t))),wheel=[int(len(g.intersection_pairs(t))) for g in wh]);res.append(out);print(out,flush=True)
 with (p/'road-mc20-deadpedal-fit-candidates.json').open('x') as o:json.dump(dict(results=res,source='MC20 manufacturer accessories p11, genuine LHD footrest part 670189289; exact source placement unknown, no new geometry'),o,indent=2)
if __name__=='__main__':main()

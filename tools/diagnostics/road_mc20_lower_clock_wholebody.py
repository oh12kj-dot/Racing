"""MC20 new lower-clock profile exact static whole-body candidate."""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');rest=m.rest;prof=json.loads((base/'exact-glove-v17-mc20-lower-clock-reach.json').read_text())['hands'];rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];h=np.array([-9.,-37.,40.35]);B=rot_y(-25.);C=f['wheel']+np.array([-2.,0.,3.]);p0=test_candidate(f,parts,m,load_profile(base,12),{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f['wheel'])@rot_y(14.)
 src=(root/'ue/Source/RaceSpectator/RoadMC20LowSeat.inl').read_text()
 def seat(key):
  nr,nc=map(int,re.search(r'MC20'+key+r'Rows=(\d+), MC20'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'MC20'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return TriangleHash(v[i],3.)
 sr=(root/'ue/Source/RaceSpectator/RoadMC20Footrest.inl').read_text();v=np.array([list(map(float,x)) for x in re.findall(r'M.Vertex\(FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',sr)]);footrest=TriangleHash(v.reshape(-1,3,3),2.5);geom={'hard':hard,'seat_cushion':seat('Cushion'),'seat_back':seat('Back'),'footrest':footrest}
 results=[]
 for roll in (0.,-37.4493,37.4493):
  Q=rot_y(14.)@axis_rot([1.,0.,0.],roll);ps=dict(p0);arm=[]
  for side in ('R','L'):
   grip={n:(Q@np.asarray(z['rotation_from_reference']),C+Q@np.asarray(z['position_cm'])) for n,z in prof[side]['wheel_local_joints'].items()};wr,w=grip['hand_'+side];options=[]
   for pro in (0.,5.,8.):
    for pole in (-.45,-.20,.12):
     q=arm_pose(rest,side,h,B,w,wr,pro,pole,-.42)
     if q is not None:options.append(q)
   if not options:raise ValueError('arm')
   q=min(options,key=lambda x:x[1]);ps.update(q[0]);ps.update(grip);arm.append([q[2],q[3],q[4]])
  wh=TriangleHash(wl@Q.T+C,2.5)
  for pedal,theta in [(1,-25.),(2,-16.)]:
   pp=dict(ps)
   for side,angle0,k0 in [('R',5.,None),('L',theta,pedal)]:
    cal=next((x for x in rows if x['family_id']==12 and x['pedal']==k0),None);a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];ank=np.array([40.64094,-56.,30.360564649550554]) if cal is None else np.array(cal['neutral_ankle_cm']);boot=p0[c][0] if cal is None else rot_y(-cal['neutral_pitch_deg']);knee,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),angle0)@(knee-hip);pp[a]=(align(rest[b]-rest[a],k-hip),hip);pp[b]=(align(rest[c]-rest[b],ank-k),k);pp[c]=(boot,ank)
   v=deform_skin(m,pp);t=v[m.triangles];res={};details={}
   for key,g in dict(geom,wheel=wh).items():
    hit=g.intersection_pairs(t);res[key]=int(len(hit))
    if len(hit):
     i=np.unique(hit[:,0]);u,n=np.unique(dom[m.triangles[i]],return_counts=True);details[key]={'bones':{str(a):int(b) for a,b in zip(u,n)},'bounds':[t[i].reshape(-1,3).min(0).tolist(),t[i].reshape(-1,3).max(0).tolist()]}
   rec=dict(roll=roll,pedal=pedal,arm=arm,counts=res,details=details);results.append(rec);print(rec,flush=True)
 with (p/'road-mc20-lower-clock-wholebody-proof.json').open('x') as o:json.dump(results,o,indent=2)
if __name__=='__main__':main()

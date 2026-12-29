"""ZR1 measured deadpedal contact and existing corrected footwell, static candidate only."""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;H=np.array([-22.,-35.,42.85]);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard=TriangleHash(np.concatenate([parts[1],np.load(p/'zr1-trim-profile-fit-part2.npy'),parts[3]]),4.);floor=TriangleHash(parts[2],3.);rows=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0]['pedals']
 def leg(side,ank,k,boot):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=H+rest[a];ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};w=np.sum(np.isin(ns[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tr=m.triangles[np.all(w[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);return skin_subset(m,ids,ps)[ix.reshape(-1,3)]
 active=[]
 for a in rows:
  opt=next(v for v in a['options'] if v['theta']==(-25. if a['pedal']==1 else -20.));active.append(TriangleHash(leg('L',np.array(a['ankle']),np.array(opt['knee']),np.eye(3)),2.5))
 def floor_z(x,y):
  z=floor.vertical_hits(x,y);z=z[(z>=24)&(z<=30)];return float(z.max()) if len(z) else float('nan')
 # genuine OEM dead pedal image shows a broad inclined plate, not a clutch.
 # Use a 15 degree incline and same measured parked ankle XY, heel supports true floor.
 pitch=15.;rot=rot_y(-pitch);rel=(m.vertices[dom=='foot_R']-rest['foot_R'])@rot.T;heel=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)];x,y=47.,-52.
 zs=np.array([floor_z(x+q[0],y+q[1])-q[2] for q in heel]);ank=np.array([x,y,float(np.nanmax(zs)+.25)]);bv=rel+ank;hp=H+rest['thigh_R'];k,_=chain(hp,ank,np.array([0,-.12,1.]),43.5,43.);k=hp+axis_rot(unit(ank-hp),10.)@(k-hp);park=leg('R',ank,k,rot);wheel=[TriangleHash((parts[7]-f['wheel'])@rot_y(14.)@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],2.5)for a in (-30.,0.,30.)]
 # Use the sole measured lower support plane, then extend only within the
 # actual foot and OEM wide rectangular visual plate proportions.
 slope=np.tan(np.radians(pitch));x0,x1=x+4.,x+18.;y0,y1=y-4.5,y+4.5;sel=(bv[:,0]>=x0)&(bv[:,0]<=x1)&(bv[:,1]>=y0)&(bv[:,1]<=y1);v=bv[sel];z0=float(np.min(v[:,2]-slope*(v[:,0]-x0))-.10);z1=z0+slope*(x1-x0)
 top=np.array([[x0,y0,z0],[x0,y1,z0],[x1,y0,z1],[x1,y1,z1]])
 # Base rests above highest existing floor. A short plate undercut is
 # allowed only if distinct from parked foot and all active pedal legs.
 fs=[floor_z(xx,yy)for xx in np.linspace(x0,x1,5)for yy in np.linspace(y0,y1,5)];base=max(fs)+.03
 if z0<base:print('plate low edge below supported floor',z0,base,flush=True);return
 bot=top.copy();bot[:,2]=base
 tri=np.concatenate([top,bot])[[[0,2,1],[1,2,3],[4,5,6],[5,7,6],[0,1,4],[4,1,5],[1,3,5],[5,3,7],[3,2,7],[7,2,6],[2,0,6],[6,0,4]]]
 g=TriangleHash(tri,2.5);gap=point_surface_dist(v,tri);rec=dict(ankle=ank.tolist(),pitch=pitch,theta=10.,plate_top=top.tolist(),base=base,source_floor_range=[min(fs),max(fs)],floor_gap=base-min(fs),boot_gap=float(gap.min()),boot_near=int((gap<=.3).sum()),plate_hard=int(len(hard.intersection_pairs(tri))),plate_park=int(len(TriangleHash(park,2.5).intersection_pairs(tri))),plate_active=[int(len(a.intersection_pairs(tri)))for a in active],park_hard=int(len(hard.intersection_pairs(park))),park_wheel=[int(len(a.intersection_pairs(park)))for a in wheel],park_interleg=[int(len(a.intersection_pairs(park)))for a in active],heel_min_gap=float(ank[2]-max(zs)),heel_near=int(np.sum(ank[2]-zs<=.3)))
 print(rec,flush=True);(p/'zr1-deadpedal-static-screen.json').write_text(json.dumps(rec,indent=2))
if __name__=='__main__':main()
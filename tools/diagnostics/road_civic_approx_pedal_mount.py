"""FL5 visual mounted actuator brackets, exact current mapped cabin."""
from road_civic_approx_supported_mounted_endpoints import *
from road_gr86_upright_pedal_mount import prism

def main():
 p=Path('target/driver-redesign-20261229');pr=json.loads((p/'civic-approx-supported-mounted-endpoints.json').read_text());_,parts=load_export(p/'runtime-road-seat-supercar-rfit-current/cockpit.txt.fit-export.07.bin');trim=dict(np.load(p/'civic-oem-front-cabin-fixed-edge-mesh.npz'));trim['console_boot_cups']=np.load(p/'civic-oem-console-flank-candidate.npy');hard={k:TriangleHash(t,5.)for k,t in [('shell',parts[1]),('trim',np.concatenate(list(trim.values()))),('glass',parts[3])]};board=trim['toe_board'];results=[];groups={}
 for sk,layout in pr['layout'].items():
  k=int(sk);c,pv,ang,half,tilt=layout;c,pv=np.asarray(c),np.asarray(pv);y=pv[1];t,face,N=plate(c,half,tilt);stem=rod(pv,c+N*half[2],.48)
  if k==2:
   path=[pv,np.array([102.,47.7,47.]),np.array([100.5,47.7,41.5]),c+N*half[2]];stem=np.concatenate([rod(a,b,.42)for a,b in zip(path,path[1:])])
  moving=np.concatenate([t,stem])
  # Original toe board is X104 in this driver region; mounting base at
  # upper flat bulkhead with 0.06cm seam, gusset rises to documented
  # suspended upper hinge. These are approximate visual dimensions only.
  # Separate hinge cheeks allow the actual molded arm to move freely.
  z0,z1=43.,47.;base=box([103.45,y-1.65,z0],[103.94,y+1.65,z1])
  poly=[(pv[0]-.15,pv[2]-.45),(pv[0]+.60,pv[2]-.45),(103.45,z0+.15),(103.45,z1-.10),(pv[0]+.75,pv[2]+.75),(pv[0]-.15,pv[2]+.75)]
  # Gas pivot near wall: use compact gusset not long upper steel stay.
  if k==2:poly=[(pv[0]-.15,51.55),(pv[0]+.50,51.55),(103.45,43.15),(103.45,46.90),(pv[0]+.60,52.75),(pv[0]-.15,52.75)]
  cheeks=np.concatenate([prism(poly,y-1.35,y-.95),prism(poly,y+.95,y+1.35)]);mount=np.concatenate([base,cheeks]);spindle=rod(pv+np.array([0.,-1.37,0.]),pv+np.array([0.,1.37,0.]),.38);mh=TriangleHash(mount,3.)
  travel=[]
  for u in np.linspace(0.,1.,21):
   Q=rot_y(ang*u);op=(moving-pv)@Q.T+pv;travel.append(len(mh.intersection_pairs(op)))
  rec=dict(pedal=k,mount_hard={n:len(v.intersection_pairs(mount))for n,v in hard.items()},spindle_hard={n:len(v.intersection_pairs(spindle))for n,v in hard.items()},mount_wall_gap=float(point_surface_dist(base.reshape(-1,3),board).min()),moving_vs_mount=travel)
  print(rec,flush=True);results.append(rec);groups['Pedal'+str(k)]=moving;groups['Mount'+str(k)]=np.concatenate([mount,spindle])
 (p/'civic-approx-mounted-pedal-support-proof.json').write_text(json.dumps(results,indent=2));np.savez(p/'civic-approx-mounted-pedal-geometry.npz',**groups)
if __name__=='__main__':main()

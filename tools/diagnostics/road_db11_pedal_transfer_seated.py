"""DB11 exact active foot transfer in current source hard geometry, both sides.
Shared calibrated Euro pedal faces verified byte-equivalent/current RFIT;
right foot withdraws at fixed measured heel height before crossover; actual\nwheel collisions require additional inward knee clearance through the transfer.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_camaro_lowseat import closed_grid

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';fresh=p/'runtime-road-seat-supercar-rfit-current';f0=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[11];_,parts=load_export(fresh/'cockpit.txt.fit-export.11.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;f=dict(f0);f['wheel']=f0['wheel']+[-2,0,0];h=np.array([-21.,-37.,40.35]);q=test_candidate(f,parts,m,load_profile(base,11),{'pelvis_cm':h.tolist(),'recline_deg':0.},geometry_only=True);p0=q[3];names=np.array(m.names);hard=TriangleHash(merged(parts,(1,2,3)),5.);wl=(parts[7]-f0['wheel'])@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14)@axis_rot([1,0,0],a)).T+f['wheel'],2.5) for a in [-30.,0.,30.]]
 def leg(side,ank,theta):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];k,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),theta)@(k-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(np.eye(3),ank)};weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ids,ix=np.unique(tri,return_inverse=True);return skin_subset(m,ids,ps)[ix.reshape(-1,3)]
 park=TriangleHash(leg('R',np.array([43.,-56.,30.4199980196]),5.),2.);src=(p/'RoadDB11FootrestCandidate.inl').read_text();v=np.array([list(map(float,x)) for x in re.findall(r'M.Vertex\(FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',src)]);footrest=TriangleHash(v.reshape(-1,3,3),2.5)
 # Actual molded and mounted seat, same static model coordinates.
 seat_src=(p/'RoadDb11MoldedSeatSmoothedCandidate.inl').read_text();seat_parts=[]
 for k in ('Base','Cushion','Back','Head'):
  pre='Db11Molded'+k;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',seat_src).groups());th=float(re.search(pre+r'Thickness=([^;]+)',seat_src)[1]);direction=np.array(list(map(float,re.search(pre+r'Direction=FVector\(([^,]+),([^,]+),([^\)]+)\)',seat_src).groups())));g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',seat_src,re.S)[1])]).reshape(nr,nc,3);r0,ix=closed_grid(g,direction,th);seat_parts.append(r0[ix])
 mounts=(p/'RoadDb11MoldedSeatSmoothedMounts.inl').read_text();vv=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mounts)]);seat_parts.append(vv.reshape(-1,3,3));seats=TriangleHash(np.concatenate(seat_parts),3.)
 skins=np.load(p/'road-db11-operator-static-skins.npy');uw=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_','thumb_'))])*m.weights,axis=1);um=np.all(uw[m.triangles]>.9999,axis=1);upper=[TriangleHash(skins[idx][um],2.5) for idx in (4,0,8)]
 smooth=lambda t: min(1,max(0,t))**2*(3-2*min(1,max(0,t)));res=[]
 for pressure in (0.,1.):
  G=48.631900404+(49.693836790-48.631900404)*pressure;B=48.295103707+(50.376579512-48.295103707)*pressure;safe=47.545103707
  for t in [0.,.125,.25,.375,.5,.625,.75,.875,1.]:
   u=smooth((t-.25)/.5);x=G+(safe-G)*smooth(t/.25) if t<.25 else safe+(B-safe)*smooth((t-.75)/.25) if t>.75 else safe;ank=np.array([x,-31.-13.3*u,32.352634218]);theta=-5.-15.*u-5.*np.sin(np.pi*u) if t<=.75 else -20.+(5.+5.*pressure)*smooth((t-.75)/.25);v=leg('L',ank,theta);r=dict(pressure=pressure,transfer=t,lateral=u,pole=theta,ankle=ank.tolist(),hard=len(hard.intersection_pairs(v)),wheel=[len(g.intersection_pairs(v)) for g in wheels],interleg=len(park.intersection_pairs(v)),footrest=len(footrest.intersection_pairs(v)),seat=len(seats.intersection_pairs(v)),upper=[len(g.intersection_pairs(v)) for g in upper]);res.append(r);print(r,flush=True)
 with (p/'road-db11-pedal-transfer-seated-self-proof.json').open('x') as o:json.dump(dict(results=res,pass_static=all(not (r['hard']+sum(r['wheel'])+r['interleg']+r['footrest']+r['seat']+sum(r['upper'])) for r in res),limitation='Exact current hard, static both legs and rotated wheel and fixed footrest; pedal face travel separate, seat/human upper body independent.'),o,indent=2)
if __name__=='__main__':main()
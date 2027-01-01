"""M2/Cayman exact shared gas-face correction and actual pose replay; no production edit."""
from road_exact_pedal_face_fit import *
from road_knee_clearance import parse_pose,setup,skin_subset
from road_molded_seat_mounts import read_grid
from road_camaro_lowseat import closed_grid
import sys

def main():
 p=Path.cwd()/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb');fits=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));dir=p/'runtime-road-m2-cayman-seat-export';run=p/'runtime-road-molded-seat-group';_,a=load_export(dir/'cockpit.txt.fit-export.03.bin');_,b=load_export(dir/'cockpit.txt.fit-export.04.bin');assert all(np.array_equal(a[k],b[k])for k in [9,10,11]);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];tri=m.triangles[np.all(dom[m.triangles]=='foot_L',axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3);tv=m.vertices[ids]-m.rest['foot_L'];src=a[11];c,half,piv=nominal(fits[3],2);mask=(abs(src.mean(1)[:,1]-c[1])<=half[1]+.7)&(abs(src.mean(1)[:,2]-c[2])<=half[2]+.7);adj=TriangleHash(merged(a,(9,10)),3.)
 def target(t):
  A=piv+rot_y(8*t)@(c-piv-np.array([half[0]+.1,0,0]))-np.array([HULL[:,0].max(),0,0]);A[2]=24.352634218;return A
 def op(t):return piv+(src-piv)@rot_y(8*t).T
 def retreat(t):return .12+.16*t if '--m2-minimum' in sys.argv else .15+.15*t
 def fit(t,A):
  o=op(t);tt=tv[ix]+A;return dict(active=len(TriangleHash(o,2.).intersection_pairs(tt)),adjacent=len(adj.intersection_pairs(tt)),gap=float(point_surface_dist(tv+A,o[mask]).min()))
 rows=[]
 for t in np.linspace(0,1,21):
  A=target(t);rows.append(dict(pressure=float(t),ankle=(A-[retreat(t),0,0]).tolist(),**fit(t,A-[retreat(t),0,0])))
 print('travel',max(r['active'] for r in rows),max(r['adjacent'] for r in rows),max(r['gap'] for r in rows),flush=True)
 results=[]
 for fam,name,parts in ([(3,'M2',a)] if '--m2-minimum' in sys.argv else [(3,'M2',a),(4,'Cayman',b)]):
  s=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeat.inl').read_text();mount=(Path('ue/Source/RaceSpectator')/f'Road{name}MoldedSeatMounts.inl').read_text();st=[]
  for n in ('Base','Cushion','Back','Head'):
   pref=name+'Molded'+n;dim=read_grid(s,pref);t=float(re.search(pref+r'Thickness=('+NUM+')',s)[1]);D=[0,0,-1]if n in ('Base','Cushion')else[-1,0,0]if fam==3 else[-.866025404,0,-.5];v,i=closed_grid(dim,D,t);st.append(v[i])
  for n in ('BaseRails','UpperBridge','HeadPosts'):
   mo=re.search(name+'Molded'+n+r'Triangles\[\]=\{(.*?)\};',mount,re.S)
   if mo:st.append(np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',mo[1])]).reshape(-1,3,3))
  seat=TriangleHash(np.concatenate(st),3.);f=fits[fam];wheelLocal=(parts[7]-f['wheel'])@rot_y(14.);hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);heel=tv[(tv[:,0]<8)&(tv[:,2]<tv[:,2].min()+1.2)]
  for ev in ('neutral','hold','return'):
   log=(run/f'cockpit.txt.{name.lower()}-{ev}').read_text();Q,act,e=parse_pose(log,m.rest);A=act['foot_L'][1];B=act['foot_L'][0];bw=(-26.-A[1])/11.;rec=dict(family=name,event=ev,brake_weight=bw,old_ankle=A.tolist());
   if abs(bw)>.0002:rec['status']='transfer unaffected by pure gas fade';results.append(rec);print(rec,flush=True);continue
   lo,hi=0.,1.
   for _ in range(30):
    t=(lo+hi)/2
    if target(t)[0]<A[0]:lo=t
    else:hi=t
   t=(lo+hi)/2;old=fit(t,A);expected=int(re.search(r'pedal2_boot_tri=\d+ control_tri=\d+ gap='+NUM+r' crossings=(\d+)',log)[1]);assert abs(target(t)[0]-A[0])<.001 and old['active']==expected,(name,ev,old,expected)
   h,k,foot=[act[n+'_L'][1]for n in ('thigh','shin','foot')];oldkn,_=chain(h,A,np.array([0,.12,1.]),43.5,43.);ank=A-[retreat(t),0,0];kn,ang=chain(h,ank,np.array([0,.12,1.]),43.5,43.);ps=dict(act);ps.update({'thigh_L':(align(m.rest['shin_L']-m.rest['thigh_L'],kn-h),h),'shin_L':(align(m.rest['foot_L']-m.rest['shin_L'],ank-kn),kn),'foot_L':(B,ank)});_,leg,ii,jj,geo,hs,er,ntri=setup(m,m.rest,parts,f,log,'L');tt=skin_subset(m,ii,ps)[jj];orig=skin_subset(m,ii,act)[jj];wheel=TriangleHash(wheelLocal@Q.T+f['wheel'],2.5);gaps=[]
   for point in heel+ank:
    z=floor.vertical_hits(point[0],point[1]);z=z[(z>=15)&(z<=29)]
    if len(z):gaps.append(float(point[2]-max(z)))
   rec.update(pressure=t,old=old,new=fit(t,ank),new_ankle=ank.tolist(),baseline_reconstruction_knee_delta_cm=float(np.linalg.norm(oldkn-k)),knee_angle=ang,heel_min=min(gaps,default=-999),heel_near=sum(x<=.3 for x in gaps),heel_count=len(gaps),body_before={n:len(g.intersection_pairs(orig))for n,g in [('hard',hard),('seat',seat),('wheel',wheel),('other_leg',hs['other_leg'])]},body_after={n:len(g.intersection_pairs(tt))for n,g in [('hard',hard),('seat',seat),('wheel',wheel),('other_leg',hs['other_leg'])]});results.append(rec);print(rec,flush=True)
 proof=dict(travel=rows,actual=results,source=('Pure gas ankle retreat .12+.16*Gas if --m2-minimum else .15+.15*Gas, fade to zero at BrakeWeight=.10 (intermediate off-pedal path not independently proven); no physics/seat/floor/pedal changes.'));(p/('road-m2-gas-contact-minimum-proof.json' if '--m2-minimum' in sys.argv else 'road-m2-cayman-gas-contact-proof.json')).write_text(json.dumps(proof,indent=2))
if __name__=='__main__':main()


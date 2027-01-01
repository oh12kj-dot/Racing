"""MC20 exact whole leg endpoint/transfer proof, sparse before actual QA."""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
from road_camaro_lowseat import closed_grid
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');rest=m.rest;prof=load_profile(base,12);rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];h=np.array([-9.,-37.,40.35]);p0=test_candidate(f,parts,m,prof,{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True)[3];names=np.array(m.names);hard=TriangleHash(merged(parts,(1,2,3)),5.);ww=(parts[7]-f['wheel'])@rot_y(14);wh=[TriangleHash(ww@(rot_y(14.)@axis_rot([1,0,0],ang)).T+f['wheel']+np.array([-2.,0.,3.]),2.5) for ang in (-30.,0.,30.)]
 src=(root/'ue/Source/RaceSpectator/RoadMC20LowSeat.inl').read_text()
 def seat(key):
  nr,nc=map(int,re.search(r'MC20'+key+r'Rows=(\d+), MC20'+key+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x)) for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'MC20'+key+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);v,i=closed_grid(g,[-1,0,0] if key=='Back' else [0,0,-1],2.2 if key=='Back' else 2.);return TriangleHash(v[i],3.)
 sr=(root/'ue/Source/RaceSpectator/RoadMC20Footrest.inl').read_text();v=np.array([list(map(float,x)) for x in re.findall(r'M.Vertex\(FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',sr)]);footrest=TriangleHash(v.reshape(-1,3,3),2.5);geom={'hard':hard,'seat_cushion':seat('Cushion'),'seat_back':seat('Back'),'footrest':footrest}
 def leg(side,ank,theta,Q):
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];sol=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.)
  if sol is None:return None
  knee,ang=sol;k=hip+axis_rot(unit(ank-hip),theta)@(knee-hip);pose={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(Q,ank)};weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ids,ix=np.unique(tri,return_inverse=True);t=skin_subset(m,ids,pose)[ix.reshape(-1,3)];return t,k,ang
 parked=leg('R',np.array([40.64094,-56.,30.360564649550554]),5.,p0['foot_R'][0])[0];other=TriangleHash(parked,2.5);checks=[]
 for key,pedal,travel in [('gas-neutral',2,0),('gas-full',2,1),('brake-neutral',1,0),('brake-full',1,1),('withdraw-gas',2,-1),('transfer-mid',2,-2),('withdraw-brake',1,-1)]:
  row=next(x for x in rows if x['family_id']==12 and x['pedal']==pedal);ank=np.array(row['full_ankle_cm' if travel==1 else 'neutral_ankle_cm']);pitch=row['full_pitch_deg' if travel==1 else 'neutral_pitch_deg']
  if travel<0:ank[0]=47.5451
  if travel==-2:ank[1]=(-44.3-31.)/2.
  w=np.clip((-31.-ank[1])/13.3,0.,1.);w=w*w*(3.-2.*w);theta=-16.-9.*w
  q=leg('L',ank,theta,rot_y(-pitch))
  if q is None:checks.append(dict(case=key,status='unreachable'));continue
  t,k,ang=q;tt=np.concatenate([parked,t]);rec=dict(case=key,ankle=ank.tolist(),theta=theta,knee=k.tolist(),knee_angle=ang,counts={name:int(len(g.intersection_pairs(tt))) for name,g in geom.items()},wheel=[int(len(g.intersection_pairs(tt))) for g in wh],interleg=int(len(other.intersection_pairs(t))));checks.append(rec);print(rec,flush=True)
 with (p/'road-mc20-whole-leg-travel-sparse.json').open('x') as o:json.dump(dict(results=checks,limitations='Exact static both leg skin at 7 source calibrated pedal/withdraw positions. Wheel ±30/0, seat and footrest exact generated geometry. No actual dynamic body/arm/transfer or runtime proof.'),o,indent=2)
if __name__=='__main__':main()

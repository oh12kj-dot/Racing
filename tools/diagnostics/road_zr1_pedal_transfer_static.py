"""ZR1 exact static active pedal travel and causal brake/throttle transfer.
Physical source visual pivot rotation unchanged; endpoint anchors, actual floor,
full affected limb skin incl. mixed pelvis, fixed opposite foot, seats/mounts.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid
from road_exact_pedal_face_fit import nominal
from road_exact_glove_fit import skin_subset
def smooth(u):u=np.clip(u,0,1);return u*u*(3-2*u)
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');H=np.array([-22.,-35.,42.85]);wp=json.loads((rf/'exact-glove-v17-zr1-lower-clock-reach.json').read_text())['hands'];base=test_candidate(f,parts,m,wp,dict(pelvis_cm=H.tolist(),recline_deg=15.),geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];V=np.load(p/'zr1-fullbody-lower-clock-skins.npy');data=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0];park=json.loads((p/'zr1-deadpedal-static-screen.json').read_text());tri=np.concatenate([parts[1],np.load(p/'zr1-trim-profile-fit-part2.npy'),parts[3]]);hard=TriangleHash(tri,4.);floor=TriangleHash(parts[2],3.);wl=(parts[7]-f['wheel'])@rot_y(14.);wheels=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel'],2.5)for a in(-30.,0.,30.)]
 src=(p/'RoadZR1MoldedSeatCandidate.inl').read_text();seats=[]
 for k,d,t in [('Cushion',[0,0,-1],3.),('Back',[-1,0,0],3.5),('Head',[-1,0,0],4.)]:
  pre='ZR1Molded'+k;nr,nc=map(int,re.search(pre+r'Rows=(\d+), '+pre+r'Cols=(\d+)',src).groups());g=np.array([list(map(float,x))for x in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(pre+r'Surface\[\]=\{(.*?)\};',src,re.S)[1])]).reshape(nr,nc,3);vv,ii=closed_grid(g,d,t);seats.append(vv[ii])
 seats.append(np.load(p/'zr1-seat-support-triangles.npy'));seat=TriangleHash(np.concatenate(seats),3.)
 top=np.array(park['plate_top']);bot=top.copy();bot[:,2]=park['base'];plate=np.concatenate([top,bot])[[[0,2,1],[1,2,3],[4,5,6],[5,7,6],[0,1,4],[4,1,5],[1,3,5],[5,3,7],[3,2,7],[7,2,6],[2,0,6],[6,0,4]]];fixed=TriangleHash(np.concatenate([plate,np.load(p/'zr1-pedal-mount-and-floor-support-triangles.npy')]),2.5)
 # Include all mixed thigh/hip vertices affected by the moving L leg.
 left=['thigh_L','shin_L','foot_L'];right=['thigh_R','shin_R','foot_R'];w=np.sum(np.isin(names[m.joints],left)*m.weights,axis=1);lt=m.triangles[np.any(w[m.triangles]>1e-6,axis=1)];ids,ix=np.unique(lt,return_inverse=True);ix=ix.reshape(-1,3);wr=np.sum(np.isin(names[m.joints],right)*m.weights,axis=1);rt=m.triangles[np.all(wr[m.triangles]>.9999,axis=1)];rpark=TriangleHash(V[0][rt],2.5)
 # Separate complete upper-limb mesh from pelvis and adjacent joints.
 uw=np.sum(np.isin(names[m.joints],[n for n in m.names if n.startswith(('clavicle_','upperarm_','forearm_','hand_','finger_'))])*m.weights,axis=1);ut=m.triangles[np.all(uw[m.triangles]>.9999,axis=1)];upper=[TriangleHash(V[i*4][ut],2.5)for i in range(3)]
 rel=m.vertices[dom=='foot_L']-rest['foot_L'];bt=m.triangles[np.all(dom[m.triangles]=='foot_L',axis=1)];bi,bix=np.unique(bt,return_inverse=True);bix=bix.reshape(-1,3);rmesh=m.vertices[bi]-rest['foot_L'];heel_rel=rel[(rel[:,0]<8)&(rel[:,2]<rel[:,2].min()+1.2)]
 P={k:[np.asarray(r['ankle']) for r in data['pedals'] if r['pedal']==k]for k in(1,2)}
 # Actual parked foot pose must also be in mixed pelvis skin transform.
 a,b,c=right;A=np.array(park['ankle']);hp=H+rest[a];kn,_=chain(hp,A,np.array([0,-.12,1.]),43.5,43.);kn=hp+axis_rot(unit(A-hp),park['theta'])@(kn-hp);base.update({a:(align(rest[b]-rest[a],kn-hp),hp),b:(align(rest[c]-rest[b],A-kn),kn),c:(rot_y(-park['pitch']),A)})
 def operator(k,t):
  centre,half,piv=nominal(f,k);d=np.array([16.,0.,1.3 if k==1 else 2.7]);piv+=d;centre+=d;mesh=parts[9+k]+d;mask=(abs(mesh.mean(1)[:,1]-centre[1])<=half[1]+.7)&(abs(mesh.mean(1)[:,2]-centre[2])<=half[2]+.7);Q=rot_y(-12.*t);op=piv+(mesh-piv)@Q.T;return TriangleHash(op,2.),op[mask]
 def ankle(k,t):return (1-t)*P[k][0]+t*P[k][1]
 def floorcheck(A):
  g=[]
  for q in heel_rel:
   z=floor.vertical_hits(A[0]+q[0],A[1]+q[1]);z=z[(z>=24)&(z<=30)]
   if len(z):g.append(float(A[2]+q[2]-max(z)))
  return [min(g),max(g),len(g)] if g else [-99.,99.,0]
 def leg(A,pole):
  a,b,c=left;hip=H+rest[a];k,angle0=chain(hip,A,np.array([0,.12,1.]),43.5,43.);k=hip+axis_rot(unit(A-hip),pole)@(k-hip);ps=dict(base);ps[a]=(align(rest[b]-rest[a],k-hip),hip);ps[b]=(align(rest[c]-rest[b],A-k),k);ps[c]=(np.eye(3),A)
  return skin_subset(m,ids,ps)[ix],float(angle0)
 # Calibrated actual pressure interpolation; 21 distinct positions per pad.
 travel=[]
 for k in(1,2):
  adj,_=operator(3-k,0.)
  for t in np.linspace(0,1,21):
   A=ankle(k,t);op,face=operator(k,t);v=rel+A;bmesh=rmesh[bix]+A;g=float(point_surface_dist(v,face).min());travel.append(dict(k=k,t=float(t),gap=g,active=len(op.intersection_pairs(bmesh)),adjacent=len(adj.intersection_pairs(bmesh)),heel=floorcheck(A)))
 (p/'zr1-dynamic-pedal-travel-only-proof.json').write_text(json.dumps(travel,indent=2))
 print('travel max gap/cross/heel',max(r['gap']for r in travel),max(r['active']+r['adjacent']for r in travel),min(r['heel'][0]for r in travel),flush=True)
 # 0-.25 release rearwards, .25-.75 lateral, .75-1 arrival. Lateral z/pole
 # smoothly blends source-correct heel heights/poles (gas -20, brake -25).
 safe=min(P[1][0][0],P[2][0][0])-.75;rows=[]
 for pressureB in(0.,1.):
  for pressureG in(0.,1.):
   B=ankle(1,pressureB);G=ankle(2,pressureG);opB,faceB=operator(1,pressureB);opG,faceG=operator(2,pressureG)
   for u in np.linspace(0,1,9):
    s=smooth((u-.25)/.50);x=G[0]+(safe-G[0])*smooth(u/.25) if u<.25 else safe+(B[0]-safe)*smooth((u-.75)/.25) if u>.75 else safe;A=np.array([x,G[1]+(B[1]-G[1])*s,G[2]+(B[2]-G[2])*s]);pole=-20.-5.*s;tt,kang=leg(A,pole);bmesh=rmesh[bix]+A;v=rel+A;counts=dict(hard=len(hard.intersection_pairs(tt)),seat=len(seat.intersection_pairs(tt)),fixed=len(fixed.intersection_pairs(tt)),right_leg=len(rpark.intersection_pairs(tt)),wheel=[len(w.intersection_pairs(tt))for w in wheels],upper=[len(w.intersection_pairs(tt))for w in upper],pedal_brake=len(opB.intersection_pairs(tt)),pedal_gas=len(opG.intersection_pairs(tt)));r=dict(brake=pressureB,gas=pressureG,u=float(u),pole=float(pole),ankle=A.tolist(),knee_deg=kang,heel=floorcheck(A),gap_brake=float(point_surface_dist(v,faceB).min()),gap_gas=float(point_surface_dist(v,faceG).min()),counts=counts);rows.append(r);print(pressureB,pressureG,float(u),counts,flush=True)
 def count(r):c=r['counts'];return sum(sum(x)if isinstance(x,list) else x for x in c.values())
 result=dict(safe_x_cm=safe,phase_boundaries=[0,.25,.75,1],rows=rows,travel=travel,pass_static=all(count(r)==0 for r in rows) and all(not(r['active']+r['adjacent']) and r['gap']<=.3 and r['heel'][0]>=0 for r in travel),note='Exact 36 transfer geometry cases (3 wheel/upper rotations each), all affected leg triangles including pelvis blends; both active pedal travel21 each; no runtime temporal claims.')
 (p/'zr1-dynamic-foot-transfer-static-proof.json').write_text(json.dumps(result,indent=2));print('PASS',result['pass_static'],'max count',max(count(r)for r in rows),flush=True)
if __name__=='__main__':main()
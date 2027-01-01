"""Small MC20 visual left footrest on the actual source floor, static contact.
OEM photo/part confirms plate, but exact real XYZ range unavailable. Candidate
uses measured sole lower envelope, rigid two-plane ramp and floor-supported base.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[12];_,parts=load_export(base/'cockpit.txt.fit-export.12.bin');m=load_v15(p/'driver-crest-v17-mc20-pad.glb');rest=m.rest;prof=load_profile(base,12);rows=json.loads((base/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];h=np.array([-9.,-37.,40.35]);p0=test_candidate(f,parts,m,prof,{'pelvis_cm':h.tolist(),'recline_deg':25.},geometry_only=True)[3];names=np.array(m.names);dom=names[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);feet=[];bootverts=None
 for side,ped,theta in [('R',None,5.),('L',1,-25.),('L',2,-16.)]:
  a,b,c=[n+'_'+side for n in ('thigh','shin','foot')];hip=p0[a][1];cal=next((x for x in rows if x['family_id']==12 and x['pedal']==ped),None);ank=np.array([40.64094,-56.,30.360564649550554]) if cal is None else np.array(cal['neutral_ankle_cm']);boot=p0[c][0] if cal is None else rot_y(-cal['neutral_pitch_deg']);knee,_=chain(hip,ank,np.array([0,-.12 if side=='R' else .12,1.]),43.5,43.);k=hip+axis_rot(unit(ank-hip),theta)@(knee-hip);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(boot,ank)};weight=np.sum(np.isin(names[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tri=m.triangles[np.all(weight[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);feet.append(TriangleHash(skin_subset(m,ii,ps)[ix.reshape(-1,3)],2.5))
  if side=='R':bootverts=(m.vertices[dom=='foot_R']-rest[c])@boot.T+ank
 # Plate within floor and outside brake shoe envelope, x49–62, width8.
 # Sloped entry then shallow toe-support plane; no exact OEM scale claim.
 xs=np.array([49.,53.,62.]);ys=np.array([-60.,-52.]);zf=np.array([25.12,26.50,27.38]);top=np.array([[[x,y,z] for y in ys] for x,z in zip(xs,zf)]);baseZ=24.80;bot=top.copy();bot[:,:,2]=baseZ
 from road_camaro_lowseat import closed_grid
 # explicit rigid wedge, varying thickness, closed underside
 v=np.concatenate([top.reshape(-1,3),bot.reshape(-1,3)]);n=6;ix=[]
 for j in range(2):
  a=j*2;b=a+1;c=a+2;d=c+1;ix.extend([[a,c,b],[b,c,d],[a+n,b+n,c+n],[b+n,d+n,c+n]])
 edge=[0,1,3,5,4,2]
 for a,b in zip(edge,edge[1:]+edge[:1]):ix.extend([[a,a+n,b],[b,a+n,b+n]])
 # Four small mounting feet bridge only the measured carpet gap.
 # Their undersides sit .03cm above the highest actual floor under each
 # 1.5x1.5cm footprint; no floor/boot penetration and no floating plate.
 mounts=[];mesh=[v[ix]]
 for mx in (51.,60.):
  for my in (-58.8,-53.2):
   q=[]
   for x in np.linspace(mx-.75,mx+.75,5):
    for y in np.linspace(my-.75,my+.75,5):
     rr=floor.vertical_hits(x,y);rr=rr[(rr>=18)&(rr<29)]
     if len(rr):q.append(float(rr.max()))
   z=max(q)+.03
   if not z<baseZ:raise ValueError('mount does not fit below plate')
   cub=np.array([[x,y,z0] for z0 in (z,baseZ) for y in (my-.75,my+.75) for x in (mx-.75,mx+.75)])
   ci=[[0,1,2],[1,3,2],[4,6,5],[5,6,7],[0,4,1],[1,4,5],[2,3,6],[3,7,6],[0,2,4],[2,6,4],[1,5,3],[3,5,7]]
   mesh.append(cub[ci]);mounts.append(dict(x=mx,y=my,bottom=z,top=baseZ,source_floor_top=[min(q),max(q)]))
 t=np.concatenate(mesh);g=TriangleHash(t,2.5);hit=[int(len(q.intersection_pairs(t))) for q in feet];hc=int(len(hard.intersection_pairs(t)));near=bootverts[(bootverts[:,0]>=49)&(bootverts[:,0]<=62)&(abs(bootverts[:,1]+56)<=4.)];dist=point_surface_dist(near,t[:0]) if False else point_surface_dist(near,t);floor_samples=[]
 for x in np.linspace(49,62,10):
  for y in np.linspace(-60,-52,9):
   q=floor.vertical_hits(x,y);q=q[(q>=18)&(q<29)]
   if len(q):floor_samples.append(float(q.max()))
 rec=dict(top=top.tolist(),bottom_z=baseZ,hard_cross=hc,leg_cross=hit,boot_near=int(np.sum(dist<=.3)),boot_gap=float(dist.min()),floor_top_minmax=[min(floor_samples),max(floor_samples)],floor_gap_min=baseZ-max(floor_samples),floor_gap_max=baseZ-min(floor_samples),floor_samples=len(floor_samples),mounts=mounts,note='OEM driver footrest confirmed; 13x8cm source-constrained visual prototype, not exact real XYZ, floor base and heel support separate.')
 print(rec,flush=True);(p/'road-mc20-deadpedal-plate-supported-proof.json').write_text(json.dumps(rec,indent=2))
 if hc or any(hit) or rec['boot_near']<1:return
 # Self-contained visual helper; parent installs only on the V2 vehicle.
 lines=['// Source-calibrated MC20 visual dead pedal, neutral candidate only.',
 '// OEM footrest present; local scale/placement inferred from actual model floor and adult contact.',
 'inline FMesh MeasuredMC20Footrest()','{','    FMesh M;']
 for piece_id,piece in enumerate(mesh):
  centre=piece.reshape(-1,3).mean(0)
  for i,tri in enumerate(piece):
   n0=unit(np.cross(tri[1]-tri[0],tri[2]-tri[0]))
   if np.dot(n0,tri.mean(0)-centre)<0:n0=-n0
   shade='FColor(142,146,151,163)' if piece_id==0 and i%4<2 else 'FColor(36,38,40,205)'
   xyz=lambda q:'FVector('+','.join(f'{float(x):.7f}' for x in q)+')'
   lines.append('    {const int32 K=M.P.Num();')
   for point in tri:lines.append(f'        M.Vertex({xyz(point)},{xyz(n0)},{shade});')
   lines.append('        M.Tri(K,K+1,K+2);}')
 lines+=['    return M;','}']
 (root/'ue/Source/RaceSpectator/RoadMC20Footrest.inl').write_text('\n'.join(lines)+'\n',encoding='utf-8')
if __name__=='__main__':main()

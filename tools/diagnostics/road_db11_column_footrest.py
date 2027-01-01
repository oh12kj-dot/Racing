"""DB11 OEM-style footrest (genuine HY53-3N328-AC bracket, HY53-044J09-AA pad)
and +2cm extended steering column (OEM electric reach). Grounded in current
RFIT and exact static 12 skin poses. Not verified real CAD dimensions.
"""
from road_roof_seat_pose import *
from road_camaro_lowseat import closed_grid

def rod(A,B,R,N=18):
 A=np.asarray(A,dtype=float);B=np.asarray(B,dtype=float);ax=unit(B-A);right=unit(np.cross(ax,[0,0,1] if abs(ax[2])<.97 else [0,1,0]));up=unit(np.cross(ax,right));rad=np.array([R*(right*np.cos(2*np.pi*i/N)+up*np.sin(2*np.pi*i/N)) for i in range(N)]);v=np.concatenate([A+rad,B+rad,[A,B]]);t=[]
 for i in range(N):
  j=(i+1)%N;t.extend([[i,j,i+N],[i+N,j,j+N],[2*N,i,j],[2*N+1,i+N,j+N]])
 return v[np.array(t)]

def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';fresh=p/'runtime-road-seat-supercar-rfit-current';_,parts=load_export(fresh/'cockpit.txt.fit-export.11.bin');skins=np.load(p/'road-db11-operator-static-skins.npy');hard=TriangleHash(merged(parts,(1,2,3)),5.);floor=TriangleHash(parts[2],3.);bs=[TriangleHash(t,3.) for t in skins];f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[11];c=f['wheel'];new=rod(c+[0,0,0],c+[16.5,0,-1.2],3.97);orig=rod(c+[2,0,0],c+[16.5,0,-1.2],3.97);nh=TriangleHash(new,3.);old=TriangleHash(orig,3.);wheel_local=(parts[7]-c)@rot_y(14);records=[]
 for a in [-30,0,30]:
  wc=TriangleHash(wheel_local@(rot_y(14)@axis_rot([1,0,0],a)).T+c+[-2,0,0],2.5);records.append(dict(angle=a,column_wheel_pairs=len(wc.intersection_pairs(new))))
 body=[int(len(b.intersection_pairs(new))) for b in bs];print('column new body',body,'wheel',records,flush=True)
 xs=np.array([51.36,55.36,64.36]);ys=np.array([-60.,-52.]);z0=np.array([25.179,26.559,27.439]);top=np.array([[[x,y,z] for y in ys] for x,z in zip(xs,z0)]);fl=[]
 for x in np.linspace(xs[0],xs[-1],20):
  for y in np.linspace(ys[0],ys[-1],12):
   q=floor.vertical_hits(x,y);q=q[(q>=18)&(q<29)]
   if len(q):fl.append(float(q.max()))
 if min(z0)<=max(fl)+.1:print('base gap impossible',min(z0),max(fl));return
 baseZ=max(fl)+.08;bot=top.copy();bot[:,:,2]=baseZ;n=6;v=np.concatenate([top.reshape(-1,3),bot.reshape(-1,3)]);idx=[]
 for j in range(2):
  a=j*2;b=a+1;c0=a+2;d=c0+1;idx.extend([[a,c0,b],[b,c0,d],[a+n,b+n,c0+n],[b+n,d+n,c0+n]])
 edge=[0,1,3,5,4,2]
 for a,b in zip(edge,edge[1:]+edge[:1]):idx.extend([[a,a+n,b],[b,a+n,b+n]])
 mesh=[v[idx]];mounts=[]
 for mx in (53.36,62.36):
  for my in (-58.8,-53.2):
   rr=[]
   for x in np.linspace(mx-.75,mx+.75,5):
    for y in np.linspace(my-.75,my+.75,5):
     q=floor.vertical_hits(x,y);q=q[(q>=18)&(q<29)];
     if len(q):rr.append(float(q.max()))
   z=max(rr)+.03
   if z>=baseZ:raise ValueError('mount base gap impossible')
   cub=np.array([[x,y,z0] for z0 in [z,baseZ] for y in [my-.75,my+.75] for x in [mx-.75,mx+.75]]);ci=[[0,1,2],[1,3,2],[4,6,5],[5,6,7],[0,4,1],[1,4,5],[2,3,6],[3,7,6],[0,2,4],[2,6,4],[1,5,3],[3,5,7]];mesh.append(cub[ci]);mounts.append(dict(x=mx,y=my,bottom=z,top=baseZ,floor_top=[min(rr),max(rr)]))
 t=np.concatenate(mesh);g=TriangleHash(t,2.5);hc=len(hard.intersection_pairs(t));bc=[int(len(b.intersection_pairs(t))) for b in bs];v0=np.unique(skins[0].reshape(-1,3),axis=0);vv=v0[(v0[:,0]>=xs[0])&(v0[:,0]<=xs[-1])&(v0[:,1]>=ys[0])&(v0[:,1]<=ys[-1])&(v0[:,2]<35)];d=point_surface_dist(vv,t);rec=dict(column_body=body,column_wheel=records,footrest_hard=hc,footrest_body=bc,footrest_near=int(sum(d<=.3)),footrest_min=float(d.min()),floor=[min(fl),max(fl)],baseZ=baseZ,top=top.tolist(),mounts=mounts);print(rec,flush=True)
 with (p/'road-db11-actual-column-footrest-static-proof.json').open('x') as o:json.dump(rec,o,indent=2)
 if any(body) or hc or any(bc) or rec['footrest_near']<1:return
 lines=['// Static source-constrained DB11 visual footrest; genuine OEM pad/bracket present, exact dimensions unavailable.','inline FMesh MeasuredDB11Footrest()','{','    FMesh M;']
 for pi,piece in enumerate(mesh):
  ctr=piece.reshape(-1,3).mean(0)
  for i0,tri in enumerate(piece):
   normal=unit(np.cross(tri[1]-tri[0],tri[2]-tri[0]));normal=-normal if np.dot(normal,tri.mean(0)-ctr)<0 else normal;shade='FColor(105,109,115,163)' if pi==0 and i0%4<2 else 'FColor(36,38,40,205)';xyz=lambda q:'FVector('+','.join(f'{float(x):.7f}' for x in q)+')';lines.append('    {const int32 K=M.P.Num();')
   for pt in tri:lines.append(f'        M.Vertex({xyz(pt)},{xyz(normal)},{shade});')
   lines.append('        M.Tri(K,K+1,K+2);}')
 lines+=['    return M;','}'];(p/'RoadDB11FootrestCandidate.inl').write_text('\n'.join(lines)+'\n',encoding='utf-8')
if __name__=='__main__':main()
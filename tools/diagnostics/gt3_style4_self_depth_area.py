"""Ion synchronized self intersections: source component + signed local surface-depth/area."""
from gt3_style1_4_grounded_package import *
from road_molded_seat import clip_polygon
from collections import defaultdict
tc=np.load(p/'gt3-v17-skin-connected-components.npy');idsL=np.flatnonzero(low);idsA=np.flatnonzero(arms)
dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
# Welded closed main-suit source topology. Other strips are decorative seam meshes.
def category(a,b):
 la=dom[m.triangles[a]];aa=dom[m.triangles[b]]
 if tc[a]!=1 or tc[b]!=1:return f'decorative-{tc[a]}-{tc[b]}'
 if any(x.startswith(('thigh','shin','foot'))for x in la):return 'true-arm-leg'
 if any(x.startswith('forearm')for x in aa):return 'true-forearm-torso'
 if any(x.startswith(('upperarm','clavicle'))for x in la):return 'suit-weighted-arm-junction'
 return 'true-upperarm-torso'
# Oriented local projection onto each opposite face. For a crossing pair
# this measures actual surface signed intrusion along local normal, not
# global inside/outside of already self-intersecting suit or infinite plane.
def clip_negative(poly,ds):
 if not len(poly):return poly,ds
 out=[];D=[];a=poly[-1];da=ds[-1]
 for b,db in zip(poly,ds):
  if (da<=0)!=(db<=0):
   t=da/(da-db);out.append(a+(b-a)*t);D.append(0.)
  if db<=0:out.append(b);D.append(db)
  a,da=b,db
 return np.asarray(out),np.asarray(D)
def measure(A,B,sg):
 e=unit(B[1]-B[0]);N=unit(np.cross(B[1]-B[0],B[2]-B[0]))*sg
 if np.linalg.norm(e)<.5 or np.linalg.norm(N)<.5:return 0.,0.
 f=np.cross(N,e);M=np.column_stack([e,f]);a=(A-B[0])@M;b=(B-B[0])@M;P=np.column_stack([a,np.ones(3)])
 if abs(np.linalg.det(P))<1e-9:return 0.,0.
 poly=clip_polygon(a,b)
 if len(poly)<3:return 0.,0.
 ds=np.column_stack([poly,np.ones(len(poly))])@np.linalg.solve(P,(A-B[0])@N)
 pp,dd=clip_negative(poly,ds)
 if len(pp)<3:return 0.,0.
 area=.5*abs(float(np.dot(pp[:,0],np.roll(pp[:,1],-1))-np.dot(pp[:,1],np.roll(pp[:,0],-1))))
 return max(0.,-float(dd.min())),area
def report(t,label):
 a=t[idsL];b=t[idsA];pa=TriangleHash(b,3.).intersection_pairs(a)
 # Main suit closed source winding. Compute signed oriented volume; use its sign.
 suit=t[tc==1];vol=float(np.einsum('ij,ij->i',suit[:,0],np.cross(suit[:,1],suit[:,2])).sum()/6.);sg=1. if vol>0 else -1.
 groups=defaultdict(list)
 for i,j in pa:
  ia,ib=idsL[i],idsA[j];cat=category(ia,ib);d1,area1=measure(a[i],b[j],sg);d2,area2=measure(b[j],a[i],sg);groups[cat].append((int(ia),int(ib),d1,area1,d2,area2))
 rows={}
 for k,g in groups.items():
  z=np.asarray(g,dtype=float);i=int(np.argmax(np.maximum(z[:,2],z[:,4])));q=g[i];A=t[int(q[0])];B=t[int(q[1])];depth=np.maximum(z[:,2],z[:,4]);rows[k]=dict(pairs=len(g),max_local_signed_depth_cm=float(depth.max()),pairs_over_0_3=int((depth>.3).sum()),projected_penetrating_area_cm2=float(z[:,3].sum()+z[:,5].sum()),worst_pair=[int(q[0]),int(q[1])],worst_directions=[q[2],q[4]],worst_bounds=[np.minimum(A.min(0),B.min(0)).tolist(),np.maximum(A.max(0),B.max(0)).tolist()],worst_source_dominant=[dom[m.triangles[int(q[0])]].tolist(),dom[m.triangles[int(q[1])]].tolist()])
 rec=dict(label=label,total_pairs=len(pa),suit_orientation_volume=vol,categories=rows,limitation='Local oriented projected penetration depth of actual crossing faces, projected area sum may double-count adjacent triangles, no global signed volume claim.')
 print(rec,flush=True);return rec
q=json.loads((p/'gt3-style4-mounted-pedal-deeper-proof.json').read_text());U=json.loads((p/'gt3-style4-reclined-outboard-proof.json').read_text());L={}
for k in (0,1):L.update({n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in q['records'][str(k)]['rows'][0]['pose'].items()})
out=[]
for rec in U:
 P={n:(np.asarray(z['rotation_from_reference']),np.asarray(z['position_cm']))for n,z in rec['upper_poses'].items()};v=deform_skin(m,{**P,**L})[m.triangles];out.append(report(v,rec['angles']))
out.append(report(m.vertices[m.triangles],'source_rest'))
(p/'gt3-ion-reclined-self-depth-area-proof.json').write_text(json.dumps(out,indent=2))

"""ZR1 visual-only fixed pedal pivot brackets and deadpedal floor supports.
Exact toe wall and carpet rays, no hardware collision or CAD metrology claims.
"""
from road_roof_seat_pose import *
from road_exact_pedal_face_fit import nominal,ray_first_x
def box(lo,hi):
 x0,y0,z0=lo;x1,y1,z1=hi;v=np.array([[x,y,z]for z in(z0,z1)for y in(y0,y1)for x in(x0,x1)])
 return v[[[0,1,2],[1,3,2],[4,6,5],[5,6,7],[0,4,1],[1,4,5],[2,3,6],[3,7,6],[0,2,4],[2,6,4],[1,5,3],[3,5,7]]]
def main():
 p=Path.cwd()/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');hardtri=np.concatenate([parts[1],np.load(p/'zr1-trim-profile-fit-part2.npy'),parts[3]]);hard=TriangleHash(hardtri,4.);floor=TriangleHash(parts[2],3.);toe=hardtri[hardtri[:,:,0].min(1)>85.];pieces=[];rows=[]
 for k in (1,2):
  c,half,piv=nominal(f,k);d=np.array([16.,0.,1.3 if k==1 else 2.7]);piv+=d;src=parts[9+k]+d;y,z=piv[1:]
  # Thin pair of bearing channel cheeks straddle genuine pivot centre,
  # never occupy the rotating shaft volume; their rear ends attach to
  # a common cross wall bracket at sampled exact toe surface.
  for sign in(-1,1):
   yy=np.sort(y+sign*np.array([.90,1.65]));zz=[z-.85,z+.85];samples=np.array([[0.,q,r]for q in np.linspace(*yy,5)for r in np.linspace(*zz,5)]);xx=ray_first_x(samples,toe);end=float(xx.min())-.03;lo=np.array([piv[0]-.10,yy[0],zz[0]]);hi=np.array([end,yy[1],zz[1]]);tri=box(lo,hi);g=TriangleHash(tri,2.5);counts=[];gap=[]
   for tr in np.linspace(0,1,5):
    R=rot_y(-12.*tr);op=piv+(src-piv)@R.T;counts.append(int(len(g.intersection_pairs(op))));v=op.reshape(-1,3);v=v[np.linalg.norm(v-piv,axis=1)<2.]
    gap.append(float(point_surface_dist(v,tri).min()))
   row=dict(pedal=k,side=sign,lo=lo.tolist(),hi=hi.tolist(),toe_wall_gap_min=float(xx.min()-end),toe_wall_gap_max=float(xx.max()-end),hard=int(len(hard.intersection_pairs(tri))),sweep_cross=counts,shaft_near_minmax=[min(gap),max(gap)])
   pieces.append(tri);rows.append(row);print(row,flush=True)
 # Four tapered simple supports beneath the known 14x9 dead pedal, all within
 # the actual footprint. Top plate is separately verified. Floor tolerance .03.
 plate=json.loads((p/'zr1-deadpedal-static-screen.json').read_text());base=plate['base'];legs=[]
 for mx in (52.5,63.5):
  for my in (-55.,-49.):
   xx=[];aa=.45
   for x in np.linspace(mx-aa,mx+aa,5):
    for y in np.linspace(my-aa,my+aa,5):
     z=floor.vertical_hits(x,y);z=z[(z>=24)&(z<=30)];xx.append(float(z.max()))
   z=max(xx)+.03
   if z>=base:raise ValueError('no support thickness')
   lo=[mx-aa,my-aa,z];hi=[mx+aa,my+aa,base];tri=box(lo,hi);pieces.append(tri);legs.append(dict(lo=lo,hi=hi,floor_gap_min=z-max(xx),floor_gap_max=z-min(xx),hard=int(len(hard.intersection_pairs(tri)))))
 print('plate supports',legs,flush=True)
 result=dict(pedal_supports=rows,deadpedal_supports=legs,source='GM 2025 Corvette guide p10 specifies actual two pedal roles & broad left deadpedal; mount channel is source geometry visual candidate, not OEM internal CAD.',note='All mechanical mounts distinct from moving pedal, supporting existing proven control geometry; no cabin physics/exterior change. Contact gaps measured but exact live skin tests remain.')
 (p/'zr1-pedal-mount-and-floor-support-screen.json').write_text(json.dumps(result,indent=2));np.save(p/'zr1-pedal-mount-and-floor-support-triangles.npy',np.concatenate(pieces))
if __name__=='__main__':main()
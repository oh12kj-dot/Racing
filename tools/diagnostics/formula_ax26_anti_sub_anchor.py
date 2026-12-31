"""Finalize local measured conformal patch and route rearwards to actual floor."""
from formula_ax26_turn33_interpolation import *
from formula_ax26_wheel44_harness import strip
from formula_ax26_lap_geodesic import closest

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json');_,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin');hard=TriangleHash(a[1]);seat=TriangleHash(a[4])
 d=json.loads((p/'formula-ax26-anti-sub-conformal-proof.json').read_text());rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text())['triangles'];fix={k:TriangleHash(np.asarray(rest[k])) for k in ('lap_R','lap_L','hub','mount_R','mount_L')}
 body=TriangleHash(deform_skin(m,s[0])[m.triangles]);out={}
 for sg in (-1,1):
  Q=np.asarray(d[str(sg)]['geometry_rows']).copy()
  if sg<0:
   # One actual remaining triangle intersected the skin by measured max
   # 0.06879cm. Restore .05cm margin at the same local shared vertices.
   dist=np.linalg.norm(Q[:,:,[0,2]]-np.array([59.23951,34.20181]),axis=2)
   w=np.clip((.65-dist)/.30,0,1);Q[:,:,1]-=.12*w
  # The shaped seat stops at X29. Use a rearward lead parallel to its
  # surface first; do not notch a structural floor or go over the front.
  A=Q[-1].copy();B=A.copy();B[:,0]=np.minimum(28.7,A[:,0]-.4)
  C=np.column_stack([np.full(len(A),20.),sg*5.+np.linspace(-1.8,1.8,len(A)),np.full(len(A),10.05)])
  # Actual floor ray verification for each mounting edge.
  floors=[max(hard.vertical_hits(x,y)[hard.vertical_hits(x,y)<15.]) for x,y,z in C]
  C[:,2]=np.asarray(floors)+.05
  E=np.array([(1-f)*A+f*B for f in np.linspace(0,1,6)[1:]]+[(1-f)*B+f*C for f in np.linspace(0,1,25)[1:]])
  Q=np.concatenate([Q,E])
  # Actual rear-edge gap is 0.19--0.36cm across the web. Follow the
  # curved supported surface through that gap before descending, rather
  # than sending a flat chord through the cushion edge.
  nRear=0;maxDz=0.;minGap=100.
  for i in range(len(Q)):
   for j in range(Q.shape[1]):
    x,y,z=Q[i,j]
    if not (28.7<=x<=30.2 and 2.5<=abs(y)<=7.2):continue
    hits=body.vertical_hits(x,y);ss=seat.vertical_hits(max(x,29.),y)
    if not len(hits):continue
    ceiling=float(min(hits));below=ss[ss<ceiling+.05]
    if len(below):
     floor=float(max(below));gap=ceiling-floor;minGap=min(minGap,gap)
     if gap<=.05:continue
     zz=(floor+ceiling)*.5
    else:zz=min(z,ceiling-.1)
    if x>30.:zz=(1.-(30.2-x)/.2)*z+((30.2-x)/.2)*zz
    Q[i,j,2]=zz;nRear+=1;maxDz=max(maxDz,abs(zz-z))
  # Keep the two 3.6cm webs separately under the seat panel. Translate
  # whole rows outward only by measured edge clearance deficit, then
  # reproject to the actual body/seat midpoint; never narrow a web.
  maxSpread=0.
  for i in range(len(Q)):
   row=Q[i];X=float(np.mean(row[:,0]));Z=float(np.mean(row[:,2]))
   if not(30.5<=X<=49.5 and Z<25):continue
   need=max(0.,1.2-float(np.min(sg*row[:,1])))
   if need<=0:continue
   maxSpread=max(maxSpread,need)
   row[:,1]+=sg*need
   for j,(x,y,z) in enumerate(row):
    b=body.vertical_hits(x,y);se=seat.vertical_hits(x,y)
    if len(b) and len(se):
     upper=float(min(b));lo=se[se<upper+.05]
     if len(lo) and upper-float(max(lo))>.05:row[j,2]=(upper+float(max(lo)))*.5
  T=strip(Q)
  hub=np.asarray(rest['hub']);HubAnchor=np.array([closest(V,hub)[0] for V in Q[0]])
  # Separate short visual buckle tongues from each lower web edge into
  # the actual central hub; no overlap with the other lap/shoulder web.
  tongue=strip(np.asarray([Q[0],HubAnchor]))
  floor_anchor=Q[-1,len(Q[-1])//2].copy()
  bracket=rod(floor_anchor+np.array([0,0,-.10]),floor_anchor+np.array([0,0,.15]),.35,12,1.)
  r=dict(body=len(body.intersection_pairs(T)),seat=len(seat.intersection_pairs(T)),hard=len(hard.intersection_pairs(T)),fixed={k:len(g.intersection_pairs(T))for k,g in fix.items()},max_spread_cm=maxSpread,tongue_body=len(body.intersection_pairs(tongue)),tongue_seat=len(seat.intersection_pairs(tongue)),tongue_hard=len(hard.intersection_pairs(tongue)),tongue_fixed={k:len(g.intersection_pairs(tongue))for k,g in fix.items()},bracket_body=len(body.intersection_pairs(bracket)),bracket_hard=len(hard.intersection_pairs(bracket)),tongue_triangles=tongue.tolist(),bracket_triangles=bracket.tolist(),rear_samples=nRear,rear_gap_cm=minGap,max_rear_dz_cm=maxDz,anchor_gap_cm=float(min(point_surface_dist(C,hard.triangles[hard.query(C.min(0)-2,C.max(0)+2)]))),anchor=[C[0].tolist(),C[-1].tolist()],geometry_rows=Q.tolist())
  print(sg,{k:v for k,v in r.items()if k not in ('geometry_rows','tongue_triangles','bracket_triangles')},flush=True);out[str(sg)]=r
 print('mutual',len(TriangleHash(strip(np.asarray(out['-1']['geometry_rows']))).intersection_pairs(strip(np.asarray(out['1']['geometry_rows'])))),flush=True)
 (p/'formula-ax26-anti-sub-conformal-anchor-proof.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

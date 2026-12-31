"""ZR1 measured visual centre tunnel correction, exact authored source ring mapping.
Only simulated driver-side trim; retain divider top, floor and exterior. Not OEM CAD.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;H=np.array([-22.,-35.,42.85]);ns=np.array(m.names);src=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0]['pedals'];old=parts[2].astype(float)
 # Exact original RoadGmArt.h M.Loft, not an arbitrary crop of hard meshes.
 sections=[(-87,11.5,28.,49.),(-58,12.5,28.,54.),(-19,13.,28.,54.),(2,12.,31.,59.),(22,14.,34.,65.),(43,16.,36.,73.),(55,13.,41.,75.)]
 ang=np.arange(24)*2*np.pi/24;rounding=lambda t:np.sign(t)*abs(t)**.58
 rings=np.array([np.column_stack([np.full(24,x),w*rounding(np.cos(ang)),.5*(zt+zb+(zt-zb)*rounding(np.sin(ang)))]) for x,w,zb,zt in sections])
 # Caps include center vertex. Tolerance roughly the float32 RFIT conversion.
 reference=np.concatenate([rings.reshape(-1,3),np.array([[x,0,(zb+zt)/2]for x,w,zb,zt in (sections[0],sections[-1])])])
 from scipy.spatial import cKDTree
 tree=cKDTree(reference);d,i=tree.query(old.reshape(-1,3));matched=(d<.0025).reshape(-1,3);sel=np.all(matched,axis=1);print('exact loft triangles',int(sel.sum()),'expected',(len(sections)-1)*24*2+48,flush=True)
 pred=old[sel];changed=old.copy();oldj=i.reshape(-1,3)[sel]
 cross=json.loads((p/'zr1-throttle-hard-geometry-classification.json').read_text());hit=np.unique([j for a in cross for j in a['hits'].get('2',{}).get('hard_triangle_ids',[])]);print('collided source triangles',len(hit),'mapped',int(sel[hit].sum()),flush=True)
 if not np.all(sel[hit]):raise ValueError('source collided triangles not all mapped')
 # The measured target body envelope has Y interior-most -10.83. Maintain
 # center spine, rear and front source rings; use no retreat beyond actual
 # lower driver trim Y -10.2 with .63cm clearance from that measured envelope.
 # Retain current source section height, central crest and passenger side;
 # at x2/22/43 use smoothly rounded cross section rather than a planar cutout.
 newref=reference.copy()
 for j in range(3,6):
  x,w,zb,zt=sections[j]
  # 10.2cm half width at lower/middle trim, source top and floor tips Y=0 remain.
  for k in range(24):
   v=newref[j*24+k]
   if v[1]<-1e-6:v[1]*=10.2/w
 changed[sel]+=newref[oldj]-reference[oldj]
 # Verify non-tunnel hard primitives byte-for-byte exact and all positive Y
 # surfaces and loft X/Z retained. Triangles keep source topology.
 geom={1:TriangleHash(parts[1],3.),2:TriangleHash(changed,3.),3:TriangleHash(parts[3],3.),7:TriangleHash(parts[7],2.5)}
 rows=[]
 for rec in src:
  a,b,c=('thigh_L','shin_L','foot_L');hip=H+rest[a];ank=np.array(rec['ankle']);z=next(v for v in rec['options'] if v['theta']==(-25. if rec['pedal']==1 else -20.));k=np.array(z['knee']);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(np.eye(3),ank)};weights=np.sum(np.isin(ns[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tr=m.triangles[np.all(weights[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);tt=skin_subset(m,ids,ps)[ix.reshape(-1,3)]
  hard={key:int(len(g.intersection_pairs(tt))) for key,g in geom.items() if key!=7}
  wh=[TriangleHash((parts[7]-f['wheel'])@rot_y(14.)@(rot_y(14.)@axis_rot([1.,0.,0.],r)).T+f['wheel'],2.5)for r in(-30.,0.,30.)]
  wheel=[int(len(g.intersection_pairs(tt))) for g in wh]
  row=dict(pedal=rec['pedal'],travel=rec['travel'],theta=z['theta'],hard=hard,wheel=wheel,knee=z['angle'])
  rows.append(row);print(row,flush=True)
 oldq=old[sel];newq=changed[sel];delta=newq-oldq
 summary=dict(exact_source_triangles=int(sel.sum()),max_driver_side_trim_relief=float(delta[:,:,1].max()),all_non_tunnel_unchanged=bool(np.array_equal(old[~sel],changed[~sel])),XZ_exact=bool(np.array_equal(oldq[:,:,[0,2]],newq[:,:,[0,2]])),positive_side_exact=bool(np.array_equal(oldq[oldq[:,:,1]>=0],newq[oldq[:,:,1]>=0])),rows=rows,reference='GM 2025 Corvette Essential Operating and Safety Guide p10 photo confirms left deadpedal, broad brake and narrow long gas; does not provide CAD dimensions of the center tunnel. Source RoadGmArt::Cabin loft had wide artificial oval lower trim. Candidate 10.2cm driver half-width at X2/22/43 keeps entire original passenger side and upper centre, no chassis claim.')
 print(summary,flush=True)
 (p/'zr1-oem-tunnel-lower-profile-screen.json').write_text(json.dumps(summary,indent=2))
 if summary['positive_side_exact'] and all(not sum(r['hard'].values())+sum(r['wheel']) for r in rows):
  np.save(p/'zr1-trim-profile-fit-part2.npy',changed)
if __name__=='__main__':main()
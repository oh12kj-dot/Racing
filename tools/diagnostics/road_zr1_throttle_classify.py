"""Classify previously measured ZR1 throttle knee clashes; no fit search."""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';rf=p/'runtime-road-v2-fit-export-null';f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[9];_,parts=load_export(rf/'cockpit.txt.fit-export.09.bin');m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;H=np.array([-22.,-35.,42.85]);ns=np.array(m.names);dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];wheel=TriangleHash(parts[7],2.5);old=json.loads((p/'zr1-pedal-floor-raised-static-screen.json').read_text())['results'][0]['pedals'];hard={k:TriangleHash(parts[k],3.) for k in (1,2,3)}
 rows=[]
 for x in old:
  if x['pedal']!=2:continue
  for z in x['options']:
   if z['theta'] not in (-15.,-20.):continue
   a,b,c=('thigh_L','shin_L','foot_L');hip=H+rest[a];ank=np.array(x['ankle']);k=np.array(z['knee']);ps={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(np.eye(3),ank)};weights=np.sum(np.isin(ns[m.joints],[a,b,c])*m.weights,axis=1)>.9999;tr=m.triangles[np.all(weights[m.triangles],axis=1)];ids,ix=np.unique(tr,return_inverse=True);tt=skin_subset(m,ids,ps)[ix.reshape(-1,3)];hits={}
   for key,g in {**hard,7:wheel}.items():
    pp=g.intersection_pairs(tt)
    if len(pp):
     ii=np.unique(pp[:,0]);jj=np.unique(pp[:,1]);t=tt[ii];q=g.triangles[jj];un,ct=np.unique(dom[tr[ii]],return_counts=True)
     hits[key]=dict(pairs=len(pp),hard_triangle_ids=jj.tolist(),hard_bounds=[q.reshape(-1,3).min(0).tolist(),q.reshape(-1,3).max(0).tolist()],body_bounds=[t.reshape(-1,3).min(0).tolist(),t.reshape(-1,3).max(0).tolist()],bones=dict(zip(un,ct.astype(int).tolist())),hard_tris=q.tolist())
   rec=dict(travel=x['travel'],theta=z['theta'],hits=hits);rows.append(rec)
   print(x['travel'],z['theta'], {k:{n:v for n,v in val.items() if n not in ['hard_tris','hard_triangle_ids']} for k,val in hits.items()},flush=True)
 (p/'zr1-throttle-hard-geometry-classification.json').write_text(json.dumps(rows,indent=2))
if __name__=='__main__':main()
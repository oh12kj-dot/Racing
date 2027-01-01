"""Surface-conformal anti-sub visual web screening for actual AX26 candidate.
Refine only curved outer-thigh patch; no real-world restraint certification.
"""
from formula_ax26_turn33_interpolation import *
from formula_ax26_wheel44_harness import strip

def densify(P):
 # The 3.6cm material width is retained; insert width samples between
 # existing physical columns, not narrowing the strip.
 Q=[]
 for i in range(len(P)-1):
  A,B=P[i:i+2];Q.append(A)
  region=np.concatenate([A,B])
  if region[:,0].max()>53.5 and region[:,0].min()<62 and abs(region[:,1]).max()>14.5 and region[:,2].max()>29.5 and region[:,2].min()<37.5:
   Q.extend([(2*A+B)/3,(A+2*B)/3])
  elif region[:,0].max()>54.5 and region[:,0].min()<58 and abs(region[:,1]).max()>6.5 and region[:,2].max()>21 and region[:,2].min()<24.5:
   Q.extend([(2*A+B)/3,(A+2*B)/3])
 Q.append(P[-1]);Q=np.asarray(Q);R=np.empty((len(Q),17,3));R[:,::2]=Q;R[:,1::2]=(Q[:,:-1]+Q[:,1:])*.5
 return R

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json');_,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin')
 v=deform_skin(m,s[0]);tri=v[m.triangles];body=TriangleHash(tri);bodyy=TriangleHash(tri[:,:,[0,2,1]],3);seat=TriangleHash(a[4]);hard=TriangleHash(a[1]);src=json.loads((p/'formula-ax26-anti-sub-thigh-loop-local-proof.json').read_text())
 rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text())['triangles'];parts={name:TriangleHash(np.asarray(rest[name])) for name in ('lap_R','lap_L','hub','mount_R','mount_L')};result={}
 for sg in (-1,1):
  P=densify(np.asarray(src[str(sg)]['rows']));Q=P.copy();n=0;nz=0;maxdy=0.;maxdz=0.;gapmin=100.;seatfail=[]
  for i in range(len(Q)):
   for j in range(Q.shape[1]):
    x,y,z=Q[i,j]
    if 53.5<=x<=62 and 29.5<=z<=37.5 and abs(y)>=14.5:
     h=bodyy.vertical_hits(x,z);h=h[h*sg>0]
     if len(h):
      # Exact actual outer body ray and a small 0.12cm visual stand-off.
      # No extra arbitrary enlargement: existing clearance is kept if larger.
      yy=max(abs(y),float(max(abs(h)))+.12);Q[i,j,1]=sg*yy;n+=1;maxdy=max(maxdy,yy-abs(y))
    if sg<0 and 54.5<=x<=58. and -13<=y<=-6.5 and 21<=z<=24.5:
     lo=body.vertical_hits(x,y);hi=seat.vertical_hits(x,y)
     if len(lo) and len(hi):
      ceiling=float(min(lo));below=hi[hi<ceiling+.05]
      if len(below):
       floor=float(max(below));gap=ceiling-floor;gapmin=min(gapmin,gap)
       if gap>.05:
        zz=float(np.clip(z,floor+.025,ceiling-.025));Q[i,j,2]=zz;nz+=1;maxdz=max(maxdz,abs(zz-z))
       else:seatfail.append([float(x),float(y),floor,ceiling,gap])
  T=strip(Q)
  r=dict(body=len(body.intersection_pairs(T)),seat=len(seat.intersection_pairs(T)),hard=len(hard.intersection_pairs(T)),
    fixed={k:len(g.intersection_pairs(T))for k,g in parts.items()},rows=len(Q),cols=Q.shape[1],
    lateral_samples=n,vertical_samples=nz,max_lateral_change_cm=maxdy,max_vertical_change_cm=maxdz,
    min_body_seat_gap_cm=gapmin,seat_too_thin=seatfail,
    width_percentiles_cm=np.percentile(np.linalg.norm(np.diff(Q,axis=1),axis=2).sum(1)[30:],[0,5,50,95,100]).tolist())
  r['geometry_rows']=Q.tolist();result[str(sg)]=r;print(sg,{k:v for k,v in r.items()if k not in ('geometry_rows','seat_too_thin')},'thin_samples',len(seatfail),flush=True)
 t0=strip(np.asarray(result['-1']['geometry_rows']));t1=strip(np.asarray(result['1']['geometry_rows']))
 own=len(TriangleHash(t0).intersection_pairs(t1));print('mutual',own,flush=True)
 result['mutual']=own
 (p/'formula-ax26-anti-sub-conformal-proof.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()

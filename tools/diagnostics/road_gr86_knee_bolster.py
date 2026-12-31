"""GR86-only lower driver bolster: exact RFIT and loaded V17 legs.
Only source-owned fascia, vent shoulder and v2 upper loft are recessed.
This is the frozen source-candidate check, not a UE runtime pass.
"""
from road_knee_clearance import *
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';r=p/'runtime-road-camaro-gr86-partition';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;_,parts=load_export(r/'cockpit.txt.fit-export.08.bin');Q,ps,err=parse_pose((r/'cockpit.txt.gr86-neutral').read_text(),rest);names=np.array(m.names);leg=[n+'_'+s for s in ('R','L') for n in ('thigh','shin','foot')];fully=np.sum(np.isin(names[m.joints],leg)*m.weights,axis=1)>.9999;tri=m.triangles[np.all(fully[m.triangles],axis=1)];ii,ix=np.unique(tri,return_inverse=True);t=skin_subset(m,ii,ps)[ix.reshape(-1,3)]
 trim=parts[2];u=trim[:,:,1]/78.22;h=(trim[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(trim[:,:,0]-xx),axis=1)<.002
 ids=np.arange(len(trim));cap=(ids>=24116)&(ids<=24133);sel=fas|((ids>=24116)&(ids<=24203))|((ids>=25340)&(ids<=25385))
 def ease(x):x=np.clip(x,0,1);return x*x*(3-2*x)
 def bump(v):
  v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
 def radial(src,n,reverse):
  out=[]
  for a,b,c in src:
   for j in range(n):
    t0=j/n;t1=(j+1)/n;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1
    if reverse:
     out.append([v,w,v1]) if j else None;out.append([v1,w,w1])
    else:
     out.append([v,v1,w1]);out.append([v,w1,w]) if j else None
  return np.array(out)
 tr=trim.copy();tr[sel]=bump(tr[sel]);base=TriangleHash(trim,5).intersection_pairs(t);direct=len(TriangleHash(tr,5).intersection_pairs(t));cases=[]
 for reverse in (False,True):
  v=np.concatenate([tr[~cap],bump(radial(trim[cap],16,reverse))]);pairs=TriangleHash(v,5).intersection_pairs(t)
  cases.append(dict(reversed_diagonal=reverse,trim_cross=len(pairs),triangles=len(v)))
 result=dict(original_trim=len(base),original_fascia=int(np.sum(fas[base[:,1]])),direct_recess_without_radial_cap=direct,cap_cases=cases,reference_delta_cm=err,source_scope='Fascia lower driver, upper v2 loft, positive GR86 round-vent shoulder below Z72; not wheel/replay acceptance')
 print(result,flush=True)
 with (r/'exact-v17-gr86-knee-bolster-candidate.json').open('x') as o:json.dump(result,o,indent=2)
if __name__=='__main__':main()

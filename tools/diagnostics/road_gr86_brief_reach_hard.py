"""Classify actual remaining GR86 shift hard contact against reconstructed trim."""
from road_knee_clearance import *
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';base=p/'runtime-road-camaro-gr86-partition';rr=p/'runtime-road-gr86-brief-reach';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;_,parts=load_export(base/'cockpit.txt.fit-export.08.bin');f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[8]
 trim=parts[2];u=trim[:,:,1]/78.22;h=(trim[:,:,2]-49.83+2.96*u*u)/33.89;xx=22.9+5.17*u*u+7.35*(h-.56)**2+7.42*u**4;fas=np.max(abs(trim[:,:,0]-xx),axis=1)<.002;ids=np.arange(len(trim));cap=(ids>=24116)&(ids<=24133);sel=fas|((ids>=24116)&(ids<=24203))|((ids>=25340)&(ids<=25385))
 def ease(x):x=np.clip(x,0,1);return x*x*(3-2*x)
 def bump(v):
  v=v.copy();x,y,z=v.transpose(2,0,1);v[:,:,0]+=12.*ease((y-10)/7)*ease((68-y)/11)*ease((72-z)/4)*ease((42-x)/10);return v
 def radial(src,n):
  out=[]
  for a,b,c in src:
   for j in range(n):
    t0=j/n;t1=(j+1)/n;v=a+(b-a)*t0;w=a+(c-a)*t0;v1=a+(b-a)*t1;w1=a+(c-a)*t1
    out.append([v,v1,w1]);out.append([v,w1,w]) if j else None
  return np.array(out)
 tt=trim.copy();tt[sel]=bump(tt[sel]);g=np.concatenate([tt[~cap],bump(radial(trim[cap],16))]);hh=TriangleHash(g,5.);results=[]
 for tag in ('gr86-shift','gr86-shift2','gr86-return'):
  log=(rr/f'cockpit.txt.{tag}').read_text()
  for side in ('R','L'):
   ps,leg,vid,ix,geom,old,err,ntri=setup(m,rest,parts,f,log,side);tri=skin_subset(m,vid,ps)[ix];pairs=hh.intersection_pairs(tri);rec=dict(tag=tag,side=side,base=len(pairs))
   if len(pairs):rec['box']=pair_detail(g,tri)
   if len(pairs):
    a,b,c=leg;hip,knee,ankle=[ps[n][1] for n in leg];span=unit(ankle-hip);ww=TriangleHash(geom['wheel'],5.);other=old['other_leg'];rows=[]
    for d in (-3.,-2.,-1.,1.,2.,3.):
     k=hip+axis_rot(span,d)@(knee-hip);pp=dict(ps);pp[a]=(align(rest[b]-rest[a],k-hip),hip);pp[b]=(align(rest[c]-rest[b],ankle-k),k);t=skin_subset(m,vid,pp)[ix];rows.append(dict(deg=d,hard=len(hh.intersection_pairs(t)),wheel=len(ww.intersection_pairs(t)),other=len(other.intersection_pairs(t))))
    rec['knee_offsets']=rows
   results.append(rec);print({k:v for k,v in rec.items() if k!='box'},flush=True)
 (p/'gr86-brief-reach-hard-detail.json').write_text(json.dumps(results,indent=2))
if __name__=='__main__':main()

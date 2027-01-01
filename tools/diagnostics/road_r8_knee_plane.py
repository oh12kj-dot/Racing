"""Exact R8 loaded peak knee-plane candidate, fixed hip/ankle/seat."""
from road_knee_clearance import *
def seat_mesh(path,key):
 s=path.read_text();nr,nc=map(int,re.search(r'R8'+key+r'Rows=(\d+), R8'+key+r'Cols=(\d+)',s).groups());g=np.array([list(map(float,g)) for g in re.findall(r'FVector\(('+NUM+r'),('+NUM+r'),('+NUM+r')\)',re.search(r'R8'+key+r'Surface\[\]=\{(.*?)\};',s,re.S)[1])]);assert len(g)==nr*nc
 d=np.array([-2.2,0,0] if key=='Back' else [0,0,-2.]);o=[];n=len(g);v=np.concatenate([g,g+d])
 for r in range(nr-1):
  for c in range(nc-1):
   a=r*nc+c;b=a+1;cc=a+nc;dd=cc+1
   o.extend([[a,cc,b],[b,cc,dd],[a+n,b+n,cc+n],[b+n,dd+n,cc+n]])
 e=list(range(nc))+[r*nc+nc-1 for r in range(1,nr)]+[(nr-1)*nc+c for c in range(nc-2,-1,-1)]+[r*nc for r in range(nr-2,0,-1)]
 for a,b in zip(e,e[1:]+e[:1]):o.extend([[a,a+n,b],[b,a+n,b+n]])
 return v[o]
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';r=p/'runtime-road-r8-gr86-v17';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);rest=m.rest;f=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h')[5];_,parts=load_export(p/'runtime-road-v2-fit-export-null/cockpit.txt.fit-export.05.bin');log=(r/'cockpit.txt.r8-turn').read_text();ps,leg,ids,ix,geo,hh,err,ntri=setup(m,rest,parts,f,log,'L')
 source=root/'ue/Source/RaceSpectator/RoadR8LowSeat.inl'
 for key,n in (('Cushion','seat_cushion'),('Back','seat_back')):
  geo[n]=seat_mesh(source,key);hh[n]=TriangleHash(geo[n],cell=5.);print(n,len(geo[n]),flush=True)
 a,b,c=leg;hip,knee,ankle=[ps[n][1] for n in leg];u=unit(ankle-hip)
 base=None;res=[]
 for v in (0.,-5.,-10.,-15.,-20.,5.,10.,15.):
  pose=dict(ps);k=hip+axis_rot(u,v)@(knee-hip)
  if v:
   pose[a]=(align(rest[b]-rest[a],k-hip),hip);pose[b]=(align(rest[c]-rest[b],ankle-k),k)
  t=skin_subset(m,ids,pose)[ix];counts={n:len(h.intersection_pairs(t)) for n,h in hh.items()};rec=dict(deg=v,counts=counts,knee_delta=(k-knee).tolist());res.append(rec);print(rec,flush=True)
 with (r/'exact-v17-r8-knee-plane.json').open('x') as o:json.dump(dict(results=res,reference_error_cm=err,limitation='original RFIT hard geometry; source-generated present seat exact. Leg-only; torso/backrest crossings independent; actual pedal travel not represented.'),o,indent=2)
if __name__=='__main__':main()

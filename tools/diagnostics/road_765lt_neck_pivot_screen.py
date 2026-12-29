from road_roof_seat_audit import *
from pathlib import Path
import json
p=Path('target/driver-redesign-20261229');b=p/'runtime-road-seat-supercar-rfit-current';old=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'))[14];_,parts=load_export(b/'cockpit.txt.fit-export.14.bin');tri=TriangleHash(merged(parts,(1,2,3)),5);floor=TriangleHash(parts[2],5);prof=load_profile(old,14);hi=m.names.index('head');hv=m.vertices[((m.joints==hi)*m.weights).sum(axis=1)>.95]-m.rest['head'];hv=hv[hv[:,2]>3];bins={}
for a in hv:
 k=tuple(np.floor(a[:2]/3).astype(int))
 if k not in bins or a[2]>bins[k][2]:bins[k]=a
hv=np.array(list(bins.values()));res=[]
for dx in [12,16]:
 xx=f['H'][0]+dx;fl=[]
 for x in [xx-7,xx,xx+7]:
  for y in [-44,-37,-30]:
   a=floor.vertical_hits(x,y);a=a[(a>=f['floor']-4)&(a<=f['floor']+8)]
   if len(a):fl.append(float(a.max()))
 z=max([f['floor']]+fl)+12.35;h=np.array([xx,-37,z]);
 for tilt in [28,30,32,34,35]:
  R=rot_y(-tilt);hn=h+R@m.rest['neck']+m.rest['head']-m.rest['neck']
  for nod in [-10.,-8.,-6.,-4.,0.]:
   vs=(hv+(m.rest['head']-m.rest['neck']))@rot_y(nod).T+h+R@m.rest['neck'];g=[]
   for v in vs:
    a=tri.vertical_hits(*v[:2]);a=a[a>max(f['floor']+45,85.)]
    if len(a):g.append(float(a.min()-v[2]))
   if not g:continue
   ok=[]
   for wd in ([0,0,0],[-2,0,0],[-4,0,0],[-2,0,3],[-4,0,3]):
    ff=dict(f);ff['wheel']=f['wheel']+np.array(wd);a=arm_screen(ff,m.rest,R,h,prof)
    if a:ok.append(dict(wd=wd,elbow=max(v['elbow'] for v in a),wrist=max(v['wrist'] for v in a)))
   res.append(dict(h=h.tolist(),tilt=tilt,nod=nod,gap=min(g),missing=len(hv)-len(g),arm=ok))
roof=sorted([r for r in res if not r['missing']],key=lambda x:x['gap'],reverse=True);arms=sorted([r for r in roof if r['arm']],key=lambda x:x['gap'],reverse=True);print('roof best',roof[:5]);print('arm best',arms[:5]);print('roof valid',sum(r['gap']>=.3 for r in roof),'both',sum(r['gap']>=.3 and bool(r['arm']) for r in roof));(p/'road-765lt-neck-pivot-screen.json').write_text(json.dumps(dict(results=res,best_roof=roof[:5],best_arm=arms[:5]),indent=2))
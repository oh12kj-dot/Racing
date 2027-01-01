"""Current RFIT roof and kinematic package for 765LT and Revuelto. Thin 2cm carbon shell/support above measured actual floor, guided by real racing seats, no body scaling.
Screen only, no physical source changes. Existing exact wheel/pedal profiles
verified identical to prior export; current hard crop includes full roof.
"""
from road_roof_seat_audit import *
from pathlib import Path
import json
p=Path('target/driver-redesign-20261229');b=p/'runtime-road-seat-supercar-rfit-current';old=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');f0=load_fits(Path('ue/Source/RaceSpectator/RoadDriverFitV2.h'));rows=json.loads((old/'road-calibrated-pedal-endpoints-v17.json').read_text())['rows'];hi=m.names.index('head');hv=m.vertices[((m.joints==hi)*m.weights).sum(axis=1)>.95]-m.rest['head'];hv=hv[hv[:,2]>3.];bins={}
for a in hv:
 k=tuple(np.floor(a[:2]/3).astype(int))
 if k not in bins or a[2]>bins[k][2]:bins[k]=a
hv=np.array(list(bins.values()));out=[]
for i in [14,15]:
 f=f0[i];_,parts=load_export(b/f'cockpit.txt.fit-export.{i:02}.bin');tri=TriangleHash(merged(parts,(1,2,3)),5);floor=TriangleHash(parts[2],5);prof=load_profile(old,i);res=[]
 for dx in [-4.,0.,4.,8.,12.,16.]:
  xx=f['H'][0]+dx;ff=[]
  for x in [xx-7,xx,xx+7]:
   for y in [f['H'][1]-7,f['H'][1],f['H'][1]+7]:
    a=floor.vertical_hits(x,y);a=a[(a>=f['floor']-3)&(a<=f['floor']+8)]
    if len(a):ff.append(float(a.max()))
  z=max([f['floor']]+ff)+12.35;H=np.array([xx,f['H'][1],z])
  for tilt in [0.,5.,10.,15.,20.,25.,30.,35.]:
   R=rot_y(-tilt);hn=H+R@m.rest['neck']+m.rest['head']-m.rest['neck'];gaps=[]
   for v in hv+hn:
    a=tri.vertical_hits(*v[:2]);a=a[a>max(f['floor']+45,85.)]
    if len(a):gaps.append(float(a.min()-v[2]))
   if len(gaps)!=len(hv) or min(gaps)<.3:continue
   left=m.rest['thigh_L']+H;cal=next(x for x in rows if x['family_id']==i and x['pedal']==2);ank=np.array(cal['neutral_ankle_cm']);k=chain(left,ank,np.array([0.,.12,1.]),43.5,43.)
   if k is None:continue
   for wd in ([0,0,0],[-2,0,0],[-4,0,0],[-2,0,3],[-4,0,3]):
    ff=dict(f);ff['wheel']=f['wheel']+np.array(wd);a=arm_screen(ff,m.rest,R,H,prof)
    if not a:continue
    res.append(dict(H=H.tolist(),tilt=tilt,wheel=wd,roof_gap=min(gaps),knee=k[1],elbow=max(z['elbow'] for z in a),wrist=max(z['wrist'] for z in a),score=abs(k[1]-110)+max(0,max(z['elbow'] for z in a)-130)*1.5+sum(abs(x) for x in wd)*.6+tilt*.1))
 res.sort(key=lambda x:x['score']);out.append(dict(family=NAMES[i],count=len(res),best=res[:12]));print(NAMES[i],len(res),res[:3],flush=True)
with (p/'road-low-profile-supercar-operator-screen.json').open('x') as q:json.dump(out,q,indent=2)
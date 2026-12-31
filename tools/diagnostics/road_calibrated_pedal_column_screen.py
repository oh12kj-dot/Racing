"""Calibrated pedal package: bounded real-style fixed column offsets.
OEM confirms tilt/reach, not exact travels; ±2/3 cm conditional screen only.
"""
from road_roof_seat_pose import *
from road_exact_glove_fit import skin_subset
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');m=load_v15(p/'driver-crest-v17-anatomical.glb');rows=json.loads((p/'road-calibrated-pedal-package-screen.json').read_text())['results'];out=[]
 for family in (9,11,12,15):
  f=fits[family];r=next(x for x in rows if x['family']==NAMES[family]);h=np.array(r['H']);R=rot_y(-r['tilt']);_,parts=load_export(base/f'cockpit.txt.fit-export.{family:02}.bin');prof=load_profile(base,family);model=load_v15(p/'driver-crest-v17-mc20-pad.glb') if family==12 else m;rest=model.rest;names=np.array(model.names);wl=(parts[7]-f['wheel'])@rot_y(14);geom=[]
  for case in r['cases']:
   side=case['side'];leg=[n+'_'+side for n in ('thigh','shin','foot')];a,b,c=leg;hip=h+rest[a];weight=np.sum(np.isin(names[model.joints],leg)*model.weights,axis=1)>.9999;tri=model.triangles[np.all(weight[model.triangles],axis=1)];ids,ix=np.unique(tri,return_inverse=True);ix=ix.reshape(-1,3)
   sel=sorted((x for x in case['candidates'] if x['hard']==0),key=lambda x:(max(x['wheel']),sum(x['wheel']),abs(x['theta'])))[:2];ts=[]
   for z in sel:
    k=np.array(z['knee']);ank=np.array(z['ankle']);pose={a:(align(rest[b]-rest[a],k-hip),hip),b:(align(rest[c]-rest[b],ank-k),k),c:(np.eye(3),ank)};ts.append((z,skin_subset(model,ids,pose)[ix]))
   geom.append((case,ts))
  res=[]
  for dx,dz in [(0.,3.),(-2.,3.),(2.,3.),(-3.,2.),(3.,2.)]:
   wd=np.array([dx,0.,dz]);ff=dict(f);ff['wheel']=f['wheel']+wd;arms=arm_screen(ff,rest,R,h,prof)
   if arms is False:continue
   wh=[TriangleHash(wl@(rot_y(14.)@axis_rot([1.,0.,0.],a)).T+f['wheel']+wd,2.5) for a in (-30.,0.,30.)];legs=[]
   for case,ts in geom:
    opts=[dict(theta=z['theta'],counts=[int(len(g.intersection_pairs(t))) for g in wh]) for z,t in ts];opts.sort(key=lambda x:(max(x['counts']),sum(x['counts'])));legs.append(dict(side=case['side'],pedal=case['pedal'],best=opts[0] if opts else None))
   row=dict(dx=dx,dz=dz,arms=arms,legs=legs);res.append(row);print(NAMES[family],dx,dz,[(x['side'],x['pedal'],x['best']) for x in legs],flush=True)
  out.append(dict(family=NAMES[family],results=res))
 with (p/'road-calibrated-pedal-column-screen.json').open('x') as o:json.dump(dict(results=out,limitations='Conditional offset screening, no real quantified travel range. Exact fixed knee candidates from calibrated neutral contact; active boot orientation 0deg in these four families. Arms analytic neutral only; no all-body/column geometry assertion.'),o,indent=2)
if __name__=='__main__':main()

"""Outer canopy evidence audit, no geometry change. Checks actual roof surfaces
including surfaces below helmet (previous low ray could discard collisions).
"""
from road_roof_seat_audit import *
def main():
 root=Path.cwd();p=root/'target/driver-redesign-20261229';base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');head=m.rest['head'];hi=m.names.index('head');hv=m.vertices[((m.joints==hi)*m.weights).sum(axis=1)>.95]-head;hv=hv[hv[:,2]>3.];bins={}
 for a in hv:
  k=tuple(np.floor(a[:2]/3).astype(int))
  if k not in bins or a[2]>bins[k][2]:bins[k]=a
 hv=np.array(list(bins.values()));results=[]
 refs={9:123.4,11:129.,12:122.4,13:118.7,14:115.9,15:116.}
 for i in refs:
  f=fits[i];_,parts=load_export(base/f'cockpit.txt.fit-export.{i:02}.bin');shell=TriangleHash(parts[1],5);glass=TriangleHash(parts[3],5);trim=TriangleHash(parts[2],5);pr=load_profile(base,i);r=[]
  # conservative floor top+4 support, +10.35 pelvis. Candidate lowest
  # available across floor x already proven in prior audit.
  for dx in (-12,0,12,16):
   for tilt in (15,25,35):
    h=np.array([f['H'][0]+dx,f['H'][1],f['floor']+14.35]);R=rot_y(-tilt);hn=h+R@m.rest['neck']+m.rest['head']-m.rest['neck'];pairs=[];missing=[];low_miss=0
    for v in hv+hn:
      # roof or windshield above local belt; use all surfaces even if the
      # helmet is already above them. Lowest upper ray conservatively represents an installed hard surface; paint and trim are not exterior/interior partitions.
      vals=np.array([*shell.vertical_hits(*v[:2]),*glass.vertical_hits(*v[:2]),*trim.vertical_hits(*v[:2])]);vals=vals[vals>max(f['floor']+45,85.)]
      if not len(vals):missing.append(v.tolist());continue
      if vals.max()<max(f['floor']+45,hn[2]-10):low_miss+=1
      pairs.append(float(vals.min()-v[2]))
    arm=arm_screen(f,m.rest,R,h,pr);r.append(dict(H=h.tolist(),tilt=tilt,min_outer_gap=min(pairs,default=None),max_outer_gap=max(pairs,default=None),missing=len(missing),old_low_miss=low_miss,arm=arm,helmet_top=float((hv+hn)[:,2].max()),missing_xy=missing[:3]))
  valid=[x for x in r if x['missing']==0 and x['min_outer_gap'] is not None and x['arm'] is not False]
  best=sorted(valid,key=lambda x:x['min_outer_gap'],reverse=True)[:3];allbest=sorted([x for x in r if x['min_outer_gap'] is not None],key=lambda x:(x['missing'],-x['min_outer_gap']))[:3];outer=merged(parts,(1,3));rec=dict(family=NAMES[i],official_height=refs[i],near_export_z_cap=f['roof']+10 if 'roof' in f else None,rfitted_peak=float(outer[:,:,2].max()),roof_gap_best=best,allbest=allbest,all=r);results.append(rec);print(NAMES[i], 'RFIT peak',rec['rfitted_peak'],'best',best[:1],'allbest',allbest[:1],flush=True)
 with (p/'road-real-dimension-roof-audit-all-hard.json').open('x') as o:json.dump(results,o,indent=2)
if __name__=='__main__':main()



"""Ford GT MT three upper-mounted pedals, exact 21 contact samples per operator."""
from road_supra_mounted_pedals import *

def main():
 p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(base/'cockpit.txt.fit-export.02.bin');newtrim,toe=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.)
 # Source top/bottom are same FCoach loft dimensions, but real Ford gas is
 # suspended, not the Toyota floor hinge. Deeper narrow accelerator
 # face means the previously observed high gas knee can lower.
 layout=[(0,[66.5,-49.,31.],[70.5,-49.,47.5],-15.,(3.05,3.1,.82),0.),
         (1,[66.5,-36.5,31.],[70.5,-36.5,47.5],-12.,(3.05,3.1,.82),0.),
         (2,[69.,-25.5,27.],[71.,-25.5,47.5],-7.,(2.55,5.0,.65),0.)]
 specs={};fixed={};groups={}
 for k,c,pv,ang,half,tilt in layout:
  c=np.array(c);pv=np.array(pv);pad,face,N=plate(c,half,tilt);moving=np.concatenate([pad,rod(pv,c+N*half[2],.48 if k==2 else .50)]);specs[k]=dict(center=c,pivot=pv,angle=ang,moving=moving,face=face)
  fixed[k]=box([pv[0]-.45,pv[1]-1.7,pv[2]-.7],[72.95,pv[1]+1.7,pv[2]+.7])
 fh=TriangleHash(np.concatenate(list(fixed.values())),3.);results={}; previous=json.loads((p/'road-mustang-mounted-pedal-travel-proof.json').read_text()) if (p/'road-mustang-mounted-pedal-travel-proof.json').exists() else None
 def op(k,t):
  s=specs[k];R=rot_y(s['angle']*t);return ((s['moving']-s['pivot'])@R.T+s['pivot'],(s['face']-s['pivot'])@R.T+s['pivot'])
 for k in specs:
  if previous and k in (0,1) and previous['layout'][str(k)]['center']==specs[k]['center'].tolist() and previous['layout'][str(k)]['travel']==specs[k]['angle'] and previous['layout'][str(k)]['pivot']==specs[k]['pivot'].tolist():
   results[k]=previous['samples'][str(k)];print(k,'reuse unchanged 21 exact samples',flush=True);continue
  rel,tv,ix=boot_geom(m,'R' if k==0 else 'L');pitch=0.;z=20.15-float(rel[:,2].min());y=specs[k]['center'][1];vv=rel+np.array([0.,y,z]);front=rel[:,0]>rel[:,0].max()-5.;allr=[]
  for t in np.linspace(0.,1.,21):
   op0,face=op(k,t);hit=ray_first_x(vv[front],face);good=np.isfinite(hit)
   if not good.any():allr.append(dict(t=t,fail='no physical toe ray'));continue
   x=float(np.min(hit[good]-vv[front,0][good]))-.06;A=np.array([x,y,z]);shoe=(tv+A)[ix];gap=point_surface_dist(rel+A,face);r=dict(t=float(t),ankle=A.tolist(),pitch=pitch,gap=float(gap.min()),near=int((gap<=.3).sum()),active=len(TriangleHash(op0,2.).intersection_pairs(shoe)),adjacent=sum(len(TriangleHash(op(j,a)[0],2.).intersection_pairs(shoe)) for j in specs if j!=k for a in (0.,1.)),fixed=len(fh.intersection_pairs(shoe)),hard=len(hard.intersection_pairs(shoe)),operator_hard=len(hard.intersection_pairs(op0)))
   allr.append(r)
  results[k]=allr;print(k,'maxgap',max(x.get('gap',99.) for x in allr),'fails',[x for x in allr if x.get('gap',99)>.3 or not x.get('near') or sum(x.get(a,0) for a in ('active','adjacent','fixed','hard','operator_hard'))], 'endpoints',[x['ankle'] for x in allr[::20] if 'ankle' in x],flush=True)
 proof=dict(source='Ford M-2301-BM three replacement pads and accelerator module, 2024 PR3Z-2455-E brake/clutch pedalbox; 2024 owner manual. Exact factory travel/geometry unavailable, source visual mounting only.',layout={k:dict(center=v['center'].tolist(),pivot=v['pivot'].tolist(),travel=v['angle']) for k,v in specs.items()},samples=results,mount_hard={k:len(hard.intersection_pairs(t)) for k,t in fixed.items()})
 (p/'road-mustang-mounted-pedal-travel-proof.json').write_text(json.dumps(proof,indent=2))
 if any(proof['mount_hard'].values()) or any(r.get('gap',99)>.3 or not r.get('near') or sum(r.get(a,0) for a in ('active','adjacent','fixed','hard','operator_hard')) for sample in results.values() for r in sample):return
 for k,v in specs.items():groups[f'Pedal{k}']=v['moving'];groups[f'Face{k}']=v['face'];groups[f'Mount{k}']=fixed[k]
 np.savez(p/'road-mustang-mounted-pedal-meshes.npz',**groups)
if __name__=='__main__':main()



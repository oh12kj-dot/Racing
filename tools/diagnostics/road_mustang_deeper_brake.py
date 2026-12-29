"""Single model-root correction: deeper hanging brake face within fixed Mustang toe board."""
from road_supra_mounted_pedals import *

def main():
 p=Path('target/driver-redesign-20261229');base=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb');_,parts=load_export(base/'cockpit.txt.fit-export.02.bin');newtrim,_=make_toe_board(parts[2]);hard=TriangleHash(np.concatenate([parts[1],parts[3],newtrim]),5.);prior=json.loads((p/'road-mustang-mounted-pedal-travel-proof.json').read_text());oldmesh=np.load(p/'road-mustang-mounted-pedal-meshes.npz');groups={k:oldmesh[k] for k in oldmesh.files};q=prior['layout']['1'];c=np.array(q['center'])+[1.,0,0];pv=np.array(q['pivot']);ang=q['travel'];pad,face,n=plate(c,(3.05,3.1,.82),0.);groups['Pedal1']=np.concatenate([pad,rod(pv,c+n*.82,.50)]);groups['Face1']=face
 def op(k,t):
  d=prior['layout'][str(k)];v=np.array(d['pivot']);R=rot_y(d['travel']*t);return ((groups[f'Pedal{k}']-v)@R.T+v,(groups[f'Face{k}']-v)@R.T+v)
 fh=TriangleHash(np.concatenate([groups[f'Mount{k}'] for k in (0,1,2)]),3.);rel,tv,ix=boot_geom(m,'L');z=20.15-float(rel[:,2].min());y=c[1];vv=rel+np.array([0,y,z]);front=rel[:,0]>rel[:,0].max()-5.;rows=[]
 for t in np.linspace(0.,1.,21):
  o,fa=op(1,t);hit=ray_first_x(vv[front],fa);good=np.isfinite(hit);x=float(np.min(hit[good]-vv[front,0][good]))-.06;A=np.array([x,y,z]);shoe=(tv+A)[ix];gap=point_surface_dist(rel+A,fa);rows.append(dict(t=float(t),pitch=0.,ankle=A.tolist(),gap=float(gap.min()),near=int((gap<=.3).sum()),active=len(TriangleHash(o,2.).intersection_pairs(shoe)),adjacent=sum(len(TriangleHash(op(k,a)[0],2.).intersection_pairs(shoe)) for k in (0,2) for a in (0.,1.)),fixed=len(fh.intersection_pairs(shoe)),hard=len(hard.intersection_pairs(shoe)),operator_hard=len(hard.intersection_pairs(o))))
 # Evaluate unchanged boot contact against moved brake only, rather than
 # rerunning their already proved geometry.
 adjacent={}
 for k in (0,2):
  _,tv0,ix0=boot_geom(m,'R' if k==0 else 'L');adjacent[k]=sum(len(TriangleHash(op(1,a)[0],2.).intersection_pairs((tv0+np.array(q['ankle']))[ix0])) for a in (0.,1.) for q in prior['samples'][str(k)])
 bad=[r for r in rows if r['gap']>.3 or not r['near'] or sum(r[x] for x in ('active','adjacent','fixed','hard','operator_hard'))]
 print('deeper brake',c,'bad',bad,'adjacent unchanged',adjacent,'endpoints',[r['ankle'] for r in rows[::20]],flush=True)
 result=dict(prior='road-mustang-mounted-pedal-travel-proof.json',brake_center=c.tolist(),brake_samples=rows,other_boot_adjacent=adjacent,failing=bad)
 (p/'road-mustang-mounted-deeper-brake-proof.json').write_text(json.dumps(result,indent=2))
 if bad or any(adjacent.values()):return
 prior['layout']['1']['center']=c.tolist();prior['samples']['1']=rows;prior['deeper_brake_change']=result
 (p/'road-mustang-mounted-pedal-travel-final.json').write_text(json.dumps(prior,indent=2));np.savez(p/'road-mustang-mounted-pedal-meshes-final.npz',**groups)
if __name__=='__main__':main()

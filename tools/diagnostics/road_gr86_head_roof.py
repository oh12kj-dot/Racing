"""Exact actual helmet rigid transform from logged vertices, bounded GR86 gaze."""
from road_knee_clearance import *
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';rr=p/'runtime-road-gr86-brief-reach';rf=p/'runtime-road-camaro-gr86-partition';m=load_v15(p/'driver-crest-v17-anatomical.glb');rest=m.rest;_,parts=load_export(rf/'cockpit.txt.fit-export.08.bin');vpat=r'X=('+NUM+r') Y=('+NUM+r') Z=('+NUM+r')';pattern=r'actual='+vpat+r' ref='+vpat+r' weights=head:65535,'
 # Only fully head-weighted triangles; actual source hit triangles all head.
 names=np.array(m.names);wt=np.sum((names[m.joints]=='head')*m.weights,axis=1);t=m.vertices[m.triangles[np.all(wt[m.triangles]>.9999,axis=1)]];geo={k:TriangleHash(v,cell=5.) for k,v in [('shell',parts[1]),('trim',parts[2]),('glass',parts[3])]};results=[]
 for tag in ('gr86-shift','gr86-shift2'):
  log=(rr/f'cockpit.txt.{tag}').read_text();pairs=np.array([list(map(float,x)) for x in re.findall(pattern,log)]);act,ref=pairs[:,:3],pairs[:,3:];A=act-act.mean(0);B=ref-ref.mean(0);u,d,vt=np.linalg.svd(B.T@A);R=vt.T@u.T;assert np.linalg.det(R)>.999;shift=act.mean(0)-R@ref.mean(0);err=np.max(np.linalg.norm(ref@R.T+shift-act,axis=1));assert err<.005
  neck=shift+R@rest['neck'];rows=[]
  for a in (0.,-1.,-2.,-3.,-4.,1.,2.,3.,4.):
   Q=rot_y(a)@R;tri=(t-rest['neck'])@Q.T+neck
   counts={k:len(g.intersection_pairs(tri)) for k,g in geo.items()}
   rows.append(dict(add_pitch_deg=a,counts=counts))
  results.append(dict(tag=tag,fit_maxerr=err,neck_cm=neck.tolist(),rows=rows));print(results[-1],flush=True)
 (p/'gr86-actual-head-roof-proof.json').write_text(json.dumps(results,indent=2))
if __name__=='__main__':main()

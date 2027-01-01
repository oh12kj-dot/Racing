"""Surface comparison of candidate and actual native source, not proof of material
preservation. Compare lateral outer ray of the actual exported visible region.
"""
from formula_ax26_adult_candidate import *

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229'
 _,a=load_export(p/'runtime-formula-wheel44-support-null/formula-candidate-fit-export.22.bin')
 b=np.load(p/'formula-ax26-parametric-turn33-final-shell.npz')['hard']
 g=TriangleHash(a[1][:,:,[0,2,1]],3);h=TriangleHash(b[:,:,[0,2,1]],3);out=[]
 for X in np.arange(-94,145,2.):
  for Z in np.arange(6,100,2.):
   u=g.vertical_hits(X,Z);v=h.vertical_hits(X,Z)
   if len(u)==0 and len(v)==0:continue
   for side in (-1,1):
    U=u[u*side>=0];V=v[v*side>=0]
    if not len(U) and not len(V):continue
    aa=float(max(abs(U))) if len(U) else None;bb=float(max(abs(V))) if len(V) else None
    delta=bb-aa if aa is not None and bb is not None else None
    if delta is None or abs(delta)>.01:
     out.append([X,Z,side,aa,bb,delta])
 local=[r for r in out if 15<=r[0]<=57 and 29<=r[1]<=58]
 remote=[r for r in out if r not in local]
 report={'changes':len(out),'local_count':len(local),'remote_count':len(remote),'remote':remote,'local':local,'resolution_cm':2.,'limits':'actual RFIT near crop, worst lateral ray only. Not complete outer and wall thickness, materials or runtime'}
 (p/'formula-ax26-native-to-offline-outer-rays.json').write_text(json.dumps(report,indent=2));print('local',len(local),'remote',len(remote),'remote max',max((abs(r[-1])for r in remote if r[-1] is not None),default=0.),'missing',sum(r[-1] is None for r in remote),flush=True)
 print('top remote',sorted([r for r in remote if r[-1] is not None],key=lambda r:abs(r[-1]),reverse=True)[:12])
if __name__=='__main__':main()

"""Screen-space restrained ribbon LOD proposals from measured close geometry.
Do not replace close collision-approved geometry; no real safety claim.
"""
from pathlib import Path
import sys,json,numpy as np

from road_v2_geometry import TriangleHash
from formula_ax26_adult_candidate import point_surface_dist

def unpack(T):
 # Exact old two-triangle strip (row-major source) into rows.
 n=len(T)//16+1;P=np.zeros((n,9,3))
 for i in range(n-1):
  for j in range(8):
   a,b,c=T[(i*8+j)*2];q=T[(i*8+j)*2+1]
   P[i,j]=a;P[i,j+1]=b;P[i+1,j]=c;P[i+1,j+1]=q[2]
 return P

def ribbon(arr,tol,cols=5):
 # Common row indices across dynamic samples. At every retained row include
 # actual outer edges and interior width points; endpoint anchors exact.
 R=np.asarray(arr);assert len(R.shape)==4
 selected=np.linspace(0,R.shape[2]-1,cols).round().astype(int)
 # Independent per-sample arc coordinate to avoid changing body movement.
 arcs=np.column_stack([np.r_[0,np.cumsum(np.linalg.norm(np.diff(P[:,P.shape[1]//2],axis=0),axis=1))] for P in R]).T
 chosen={0,R.shape[1]-1}
 def recurse(a,b):
  if b-a<=1:return
  maxerr=0.;idx=a
  for i,P in enumerate(R):
   S=arcs[i];t=(S[a+1:b]-S[a])/max(S[b]-S[a],1.e-12)
   lhs=P[a,selected];rhs=P[b,selected]
   diff=P[a+1:b,selected]-(lhs[None]+t[:,None,None]*(rhs-lhs)[None])
   e=np.linalg.norm(diff,axis=2).max(1);j=int(np.argmax(e))
   if e[j]>maxerr:maxerr=float(e[j]);idx=a+1+j
  if maxerr>tol:chosen.add(idx);recurse(a,idx);recurse(idx,b)
 recurse(0,R.shape[1]-1)
 ids=sorted(chosen);Q=R[:,ids][:,:,selected]
 return Q,ids,selected.tolist()

def faces(P):
 out=[]
 for i in range(len(P)-1):
  for j in range(P.shape[1]-1):
   a,b,c,d=P[i,j],P[i,j+1],P[i+1,j],P[i+1,j+1]
   out.extend([(a,b,c),(c,b,d)])
 return np.asarray(out)

def check(a,b):
 T=faces(b);v=a.reshape(-1,3);G=TriangleHash(T,4);vals=[]
 for q in v:
  ids=G.query(q-4,q+4)
  if not len(ids):ids=np.arange(len(T))
  vals.append(float(point_surface_dist(q[None],T[ids])[0]))
 return {'tri':len(T),'source_sample_error_p95_cm':float(np.percentile(vals,95)),'source_sample_error_max_cm':max(vals),
         'source_width_median_cm':float(np.median(np.linalg.norm(np.diff(a,axis=1),axis=2).sum(1))),
         'lod_width_median_cm':float(np.median(np.linalg.norm(np.diff(b,axis=1),axis=2).sum(1)))}

def main():
 p=Path(sys.argv[1]).resolve();root=Path(__file__).resolve().parents[2]
 if not p.is_relative_to(root/'target'):raise ValueError('target-only source proposal')
 rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text())['triangles'];anti=json.loads((p/'formula-ax26-anti-sub-conformal-anchor-proof.json').read_text());should=json.loads((p/'formula-ax26-native-dynamic-shoulders.json').read_text())
 out={}
 for k in ('-1','1'):
  out[k]={}
  for name,A in [('lap',unpack(np.asarray(rest['lap_R' if k=='-1'else 'lap_L']))[None]),('anti',np.asarray(anti[k]['geometry_rows'])[None]),('shoulder',np.array([should[str(st)][k]['rows'] for st in (-33,-15,0,15,33)]))]:
   Q,ids,cols=ribbon(A,.18,5);checks=[check(a,b)for a,b in zip(A,Q)]
   out[k][name]={'row_ids':ids,'column_ids':cols,'geometry_rows':Q.tolist(),'checks':checks}
   print(k,name,'mid tris',checks[0]['tri'],'error',max(c['source_sample_error_max_cm']for c in checks),flush=True)
   if name=='shoulder':
    # Upper visible shoulder wrap only; use LOD2 only when lower torso and
    # belt portions are occluded by the actual cockpit in that view.
    B=A[:,55:];far,fi,fc=ribbon(B,.25,3);fchecks=[check(a,b)for a,b in zip(B,far)]
    out[k]['shoulder_far']={'row_ids':[i+55 for i in fi],'column_ids':fc,'geometry_rows':far.tolist(),'checks':fchecks}
    print(k,'shoulder_far',fchecks[0]['tri'],'error',max(c['source_sample_error_max_cm']for c in fchecks),flush=True)
 (p/'driver-lod-native-design'/'formula-harness-lod-proposal.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

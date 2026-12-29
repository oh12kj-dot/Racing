"""Full signed static fixture for new six-point visual restraint candidate."""
from formula_ax26_turn33_interpolation import *
from formula_ax26_wheel44_harness import strip
from scipy.spatial import cKDTree
import sys

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json')
 _,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin')
 r=json.loads((p/'formula-ax26-anti-sub-conformal-anchor-proof.json').read_text());shoulders=json.loads((p/'formula-ax26-native-dynamic-shoulders.json').read_text())
 # Quantized actual diagnostic coordinates, not ideal infinite precision.
 rows={k:np.rint(np.asarray(r[k]['geometry_rows'])*1000)*.001 for k in ('-1','1')}
 compact=json.loads((p/'formula-ax26-anti-sub-compact-proof.json').read_text()) if '--compact' in sys.argv else None
 parts={k:np.concatenate([np.asarray(compact[k]['triangles']) if compact else strip(v),np.rint(np.asarray(r[k]['tongue_triangles'])*1000)*.001,np.rint(np.asarray(r[k]['bracket_triangles'])*1000)*.001])for k,v in rows.items()}
 fixed=TriangleHash(np.concatenate(list(parts.values())))
 hard=TriangleHash(a[1]);seat=TriangleHash(a[4]);rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text())['triangles']
 # Compare the web itself to hard, seat and old fixed restraints. Hardware
 # attachment intersections are separate intentional contact.
 base={k:np.asarray(compact[k]['triangles']) if compact else strip(v) for k,v in rows.items()}
 local={k:{'hard':len(hard.intersection_pairs(T)),'seat':len(seat.intersection_pairs(T)),
  'fixed':{name:len(TriangleHash(np.rint(np.asarray(rest[name])*1000)*.001).intersection_pairs(T)) for name in ('lap_R','lap_L','hub','mount_R','mount_L')}}for k,T in base.items()}
 # Opposite web minimum sampled distance; exclude intentional separate hub tongues.
 A=rows['-1'].reshape(-1,3);B=rows['1'].reshape(-1,3);D,ix=cKDTree(B).query(A);j=int(np.argmin(D));out={'fixed_web':local,'mutual':len(TriangleHash(parts['-1']).intersection_pairs(parts['1'])),'min_web_vertex_distance_cm':float(D[j]),'nearest': [A[j].tolist(),B[ix[j]].tolist()]}
 for k,P in rows.items():
  width=np.linalg.norm(np.diff(P,axis=1),axis=2).sum(1)
  out[k]={'triangles':len(parts[k]),'strap_width_cm':np.percentile(width[40:],[0,5,50,95,100]).tolist()}
 print('fixed',out,flush=True)
 if out['mutual'] or any(v['hard'] or v['seat'] or any(v['fixed'].values()) for v in local.values()):
  (p/'formula-ax26-anti-sub-compact-signed-envelope-proof.json').write_text(json.dumps(out,indent=2))
  raise SystemExit('fixed geometry failed; no signed sample repetition')
 signs=sorted(s);angles=sorted(set(signs+[(a+b)/2 for a,b in zip(signs,signs[1:])]))
 e=[-33,-15,0,15,33];checks={}
 for st in angles:
  i=max(0,min(len(signs)-2,int(np.searchsorted(signs,st,side='right')-1)));sa,sb=signs[i:i+2]
  ps=s[st] if st in s else interpolate_grip(s[sa],s[sb],(st-sa)/(sb-sa),sa,sb)
  body=TriangleHash(deform_skin(m,ps)[m.triangles]);k=max(0,min(len(e)-2,int(np.searchsorted(e,st,side='right')-1)));u,v=e[k:k+2];f=(st-u)/(v-u)
  shoulder=np.concatenate([strip(np.rint(((1-f)*np.asarray(shoulders[str(u)][j]['rows'])+f*np.asarray(shoulders[str(v)][j]['rows']))*1000)*.001)for j in ('-1','1')])
  checks[str(st)]={'body':len(body.intersection_pairs(fixed.triangles)),'shoulder':len(fixed.intersection_pairs(shoulder))}
  print(st,checks[str(st)],flush=True)
 out['checks']=checks
 (p/'formula-ax26-anti-sub-compact-signed-envelope-proof.json' if compact else 'formula-ax26-anti-sub-signed-envelope-proof.json').write_text(json.dumps(out,indent=2))
if __name__=='__main__':main()

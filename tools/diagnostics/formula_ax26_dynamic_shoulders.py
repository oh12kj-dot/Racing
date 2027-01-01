"""Visual shoulder belt route on actual sampled V17 pose and native AX26 turn cabin.
One continuous strap per side from separate upper buckle tongue to fixed rear anchor.
No stress or real-world safety certification.
"""
from formula_ax26_turn33_interpolation import *
from formula_ax26_wheel44_harness import strip,patch_grid
import collections

def shoulders(m,ps,hub):
 H=ps['pelvis'][1];R=rot_y(-50);v=deform_skin(m,ps);q=(v-H)@R
 dom=np.array(m.names)[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]];ns=dom[m.triangles];local=q[m.triangles];body=TriangleHash(local)
 torso=local[np.any(np.isin(ns,['pelvis','spine_lower','spine_upper','chest','clavicle_R','clavicle_L']),axis=1)]
 gx=TriangleHash(torso[:,:,[1,2,0]],3);allg=TriangleHash(local[:,:,[1,2,0]],3);C=np.array([-15.,0,43.]);hl=(hub-H)@R
 out={}
 for sign in (-1,1):
  # Narrow separated buckle tongue expanding to the actual 3.6cm webbing.
  # The upper tongue must approach the hub from above, not cross the lap sides.
  rows=[];delta=.75
  for z in np.arange(hl[2]+1.6,43.01,.5):
   z=min(float(z),43.);center=sign*np.interp(z,[hl[2]+1.6,8,12,34,43],[.8,2.,5.,6.5,11.5])
   half=np.interp(z,[hl[2]+1.6,8,12],[.45,1.8,1.8]);row=[]
   for w in np.linspace(-half,half,9):
    y=center+w;hs=[gx.vertical_hits(y+a,z+b)for a in (-.15,0,.15)for b in(-.15,0,.15)]
    h=[float(x.max())for x in hs if len(x)];x=max(h)+delta if h else hl[0]
    # Strap exits the buckle slightly forward of the suit. Blend to body arc.
    if z<6.:x=max(x,float(np.interp(z,[hl[2]+1.6,6],[hl[0]+.1,x])))
    row.append([x,y,z])
   rows.append(row)
  # Terminal front row exactly at 43cm for smooth shoulder roll-over.
  if abs(rows[-1][0][2]-43)>.01:
   z=43.;row=[]
   for y in sign*11.5+np.linspace(-1.8,1.8,9):
    hs=[gx.vertical_hits(y+a,z+b)for a in (-.15,0,.15)for b in(-.15,0,.15)]
    h=[float(x.max())for x in hs if len(x)];row.append([max(h)+delta if h else np.nan,y,z])
   rows.append(row)
  for a in np.linspace(0,np.pi,37)[1:]:
   A=np.array([np.cos(a),0,np.sin(a)]);B=np.array([-np.sin(a),0,np.cos(a)])
   rot=np.stack([[0,1,0],B,A],axis=1);ray=TriangleHash((torso-C)@rot,3);line=[]
   for y in sign*11.5+np.linspace(-1.8,1.8,9):
    hh=[ray.vertical_hits(y+dy,d) for dy in (-.15,0,.15) for d in (-.15,0,.15)]
    h=[x.max() for x in hh if len(x)]
    line.append(C+np.array([0,y,0])+A*(max(h)+delta) if h else np.full(3,np.nan))
   rows.append(line)
  anchor=np.column_stack([np.full(9,-25.),sign*11.5+np.linspace(-1.8,1.8,9),np.full(9,35.)])
  rows.append((anchor-H)@R);P=np.asarray(rows);tr=strip(P)
  out[str(sign)]=dict(triangles=tr@R.T+H,rows=P@R.T+H,body=len(body.intersection_pairs(tr)),missing=int(np.sum(~np.isfinite(P))))
 return out

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json')
 _,a=load_export(p/'runtime-formula-turn-corridor-native-v2/formula-turn-candidate-fit-export.22.bin');hard=TriangleHash(a[1])
 rest=json.loads((p/'formula-ax26-restraint-attachment-proof.json').read_text());hub=np.asarray(rest['hub_center_cm']);lap=TriangleHash(np.concatenate([np.asarray(rest['triangles'][k])for k in ('lap_R','lap_L')]))
 result={}
 for angle in (0,15,-15,33,-33):
  q=shoulders(m,s[angle],hub)
  for k,r in q.items():
   tr=r['triangles'];r['hard']=len(hard.intersection_pairs(tr));r['lap']=len(lap.intersection_pairs(tr));r['other']=len(TriangleHash(q['1' if k=='-1' else '-1']['triangles']).intersection_pairs(tr));r['triangles']=tr.tolist();r['rows']=r['rows'].tolist()
  result[str(angle)]=q;print(angle,{k:{n:v for n,v in r.items()if n not in ('triangles','rows')} for k,r in q.items()},flush=True)
 (p/'formula-ax26-native-dynamic-shoulders.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()

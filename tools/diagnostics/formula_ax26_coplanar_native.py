"""Exact area/plane equivalent source triangle collapse feasibility on actual RFIT."""
from formula_ax26_turn33_interpolation import *

def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';_,a=load_export(p/'runtime-formula-wheel44-support-null/formula-candidate-fit-export.22.bin')
 b=np.load(p/'formula-ax26-native-turn-direct-lip-proof.npz')['hard'];g=TriangleHash(b,4)
 L=np.max(np.linalg.norm(a[1]-np.roll(a[1],1,axis=1),axis=2),axis=1);long=np.flatnonzero(L>4)
 used=set();found=[];replacements=[];removed=0
 def visit(i,t,depth=0):
  nonlocal removed
  A,B,C=t;u=B-A;v=C-A;n=np.cross(u,v);area=np.linalg.norm(n)
  if area<1.e-7:return
  nn=n/area;idx=g.query(t.min(0)-.002,t.max(0)+.002)
  if len(idx)<2:return
  z=b[idx].astype(float);r=z-A;aa=u@u;bb=u@v;cc=v@v;de=aa*cc-bb*bb
  if de<1.e-10:return
  U=(cc*(r@u)-bb*(r@v))/de;V=(aa*(r@v)-bb*(r@u))/de
  valid=np.all((abs(r@nn)<.001)&(U>=-1.e-5)&(V>=-1.e-5)&(U+V<=1.+1.e-5),axis=1)
  sel=np.asarray(idx)[valid]
  if len(sel)>=2 and not any(int(j) in used for j in sel):
   zz=b[sel];tot=np.linalg.norm(np.cross(zz[:,1]-zz[:,0],zz[:,2]-zz[:,0]),axis=1).sum()
   if abs(tot-area)<=max(.004,area*2.e-5):
    used.update(map(int,sel));removed+=len(sel)-1;found.append([int(i),len(sel),float(area),float(tot),depth]);replacements.append(t.copy());return
  # Exact unchanged children only. A full triangle or no matched subfaces
  # at all does not warrant exploring the subdivision tree.
  if depth>=6 or len(sel)<2 or max(np.linalg.norm(t-np.roll(t,1,axis=0),axis=1))<=2:return
  ab=(A+B)*.5;bc=(B+C)*.5;ca=(C+A)*.5
  for q in ((A,ab,ca),(ab,B,bc),(ca,bc,C),(ab,bc,ca)):visit(i,np.array(q),depth+1)
 for i in long:visit(i,a[1][i].astype(float))
 print('long source',len(long),'exact equivalent collapsed',len(found),'triangles removed',removed,'before',len(b),'projected',len(b)-removed,flush=True)
 result=np.concatenate([b[np.array(sorted(set(range(len(b)))-used),int)],np.array(replacements)])
 G=TriangleHash(result);W=np.array([44,0,56.8]);Q=rot_y(-9);_,old=load_export(p/'runtime-formula-turn-corridor-native/formula-turn-candidate-fit-export.22.bin');wheel=(old[7]-W)@Q
 m=load_v15(p/'driver-crest-v17-anatomical.glb',None);s=samples_from(p/'formula-ax26-turn33-pose-samples.json');checks={}
 for st in (0,15,-15,33,-33):
  t=deform_skin(m,s[st])[m.triangles];w=wheel@(Q@axis_rot([1,0,0],st)).T+W
  checks[str(st)]={'body':len(G.intersection_pairs(t)),'wheel_all':len(G.intersection_pairs(w))};print(st,checks[str(st)],flush=True)
 (p/'formula-ax26-native-coplanar-recursive-proof.json').write_text(json.dumps({'source_long':len(long),'equivalent':len(found),'triangle_reduction':removed,'before':len(b),'after':len(result),'details':found,'checks':checks,'limits':'actual RFIT area/plane equivalence, not topology/material certification'},indent=2))
if __name__=='__main__':main()

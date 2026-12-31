"""Bounded wheel-local V17 batch refinement from verified reference grasps.
Exact skin/contact/triangle checks; no vehicle or runtime fit conclusion.
"""
from road_exact_glove_fit import *
import time

GROUPS=('palm','little','ring','middle','index','thumb')
def chains(side):
 return {k:[f'finger_{i}_{j}_{side}' for j in (1,2,3)] for i,k in enumerate(GROUPS[1:5])}|{'palm':['hand_'+side],'thumb':[f'thumb_{j}_{side}' for j in (1,2,3)]}
class Solver:
 def __init__(self,m,wheel):
  self.m=m; self.wheel=wheel;self.hash=TriangleHash(wheel,cell=2.)
  ns=np.array(m.names);self.dom=ns[m.joints[np.arange(len(m.vertices)),np.argmax(m.weights,axis=1)]]
  self.groups={s:chains(s) for s in ('R','L')};self.tri={};self.vid={};self.full={}
  for s,groups in self.groups.items():
   for lab,names in groups.items():
    t=m.triangles[np.all(np.isin(self.dom[m.triangles],names),axis=1)];i,j=np.unique(t,return_inverse=True);self.tri[s,lab]=(i,j.reshape(-1,3));self.vid[s,lab]=np.flatnonzero(np.isin(self.dom,names))
   n=sum(groups.values(),[]); t=m.triangles[np.all(np.isin(self.dom[m.triangles],n),axis=1)];i,j=np.unique(t,return_inverse=True);self.full[s]=(i,j.reshape(-1,3))
 def gap(self,v):
  near=self.hash.query(v.min(0)-2,v.max(0)+2)
  d=point_surface_dist(v,self.wheel[near]) if len(near) else np.full(len(v),10.)
  return {'vertex_count':len(v),'near_le_0_3':int((d<=.3).sum()),'min_gap_cm':float(d.min())}
 def mesh(self,pose,s,lab):
  i,j=self.tri[s,lab];return skin_subset(self.m,i,pose)[j]
 def stats(self,p,s):
  i,j=self.full[s];v=skin_subset(self.m,i,p);wc=len(self.hash.intersection_pairs(v[j]));cs={lab:self.gap(skin_subset(self.m,self.vid[s,lab],p)) for lab in GROUPS}
  meshes={lab:self.mesh(p,s,lab) for lab in GROUPS[1:]};selfc={}
  for i,(lab,t) in enumerate(meshes.items()):
   for lab2,u in list(meshes.items())[i+1:]:
    d=pair_detail(t,u)
    if d:selfc[lab+'/'+lab2]=d
  return {'wheel_crossings':int(wc),'self':selfc,'contacts':cs,'wheel_local_joints':{n:{'rotation_from_reference':R.tolist(),'position_cm':q.tolist()} for n,(R,q) in p.items()}}
 def score(self,record):
  return (record['wheel_crossings']+10*sum(x['triangle_pairs'] for x in record['self'].values()),sum(x['near_le_0_3']==0 for x in record['contacts'].values()),sum(max(0,x['min_gap_cm']-.3) for x in record['contacts'].values()))
 def local_digit(self,p,lab,deadline):
  # Search absolute flex within physiological bounds with unchanged palm.
  s='R';m=self.m;rest=m.rest;H,W=p['hand_R'];dn=self.groups[s][lab];a,b,c=dn
  rp=W+H@(rest[a]-rest['hand_R']);v1=rest[b]-rest[a];v2=rest[c]-rest[b]
  U=H@unit(rest['finger_2_1_R']-rest['hand_R']);V=H@unit(rest['finger_3_1_R']-rest['finger_0_1_R']);V=unit(V-U*np.dot(U,V));N=np.cross(U,V);straight=unit(H@v1-N*np.dot(H@v1,N))
  # Include all triangles touching this digit, including skin transitions.
  t=m.triangles[np.any(np.isin(self.dom[m.triangles],dn),axis=1)&np.all(np.isin(self.dom[m.triangles],list(p)),axis=1)];ids,ix=np.unique(t,return_inverse=True);ix=ix.reshape(-1,3)
  other={k:TriangleHash(self.mesh(p,s,k),cell=1.) for k in GROUPS[1:] if k!=lab};vid=self.vid[s,lab]
  def evaluate(x):
   v=skin_subset(m,ids,x);wc=len(self.hash.intersection_pairs(v[ix]));ds=self.gap(skin_subset(m,vid,x));mesh=self.mesh(x,s,lab);selfn=sum(len(g.intersection_pairs(mesh)) for g in other.values());return (wc+10*selfn,ds['near_le_0_3']==0,max(0,ds['min_gap_cm']-.3),-ds['near_le_0_3'])
  best=evaluate(p),p;tested=0
  for fan in (0,-10,10,-15,15):
   for mcp in (50,75,25,85,0):
    for pip in (75,50,100,25,0):
     for dip in (30,0,50):
      if time.monotonic()>deadline:return best[1],tested,best[0]
      ray=unit(axis_rot(N,fan)@straight);axis=unit(np.cross(ray,-N));d0=axis_rot(axis,mcp)@ray;d1=axis_rot(axis,mcp+pip)@ray;d2=axis_rot(axis,mcp+pip+dip)@ray
      R0=align(H@v1,d0)@H;R1=align(R0@v2,d1)@R0;R2=align(R1@v2,d2)@R1;b0=rp+R0@v1;c0=b0+R1@v2;x=dict(p);x.update({a:(R0,rp),b:(R1,b0),c:(R2,c0)});v=evaluate(x);tested+=1
      if v<best[0]:best=v,x
      if best[0][0]==0 and not best[0][1]:return best[1],tested,best[0]
  return best[1],tested,best[0]

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--seconds',type=float,default=115);ap.add_argument('--cases',nargs='+',default=['8:7','2:0','4:0']);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);M=np.diag([1.,-1.,1.]); refs={i:json.loads((wp/n).read_text())['hands']['R'] for i,n in [(0,'exact-glove-v17-supra-refined-middle.json'),(7,'exact-glove-v17-civic-refined.json')]};start=time.monotonic();records=[]
 for id,ref in [tuple(map(int,c.split(':'))) for c in a.cases]:
  begin=time.monotonic();deadline=min(start+a.seconds,begin+a.seconds/len(a.cases));_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');S=Solver(m,(parts[7]-fits[id]['wheel'])@Q);pose={n:(np.array(v['rotation_from_reference']),np.array(v['position_cm'])) for n,v in refs[ref]['wheel_local_joints'].items()};base=S.stats(pose,'R');best=(S.score(base),pose,base);print(NAMES[id], 'start',best[0],flush=True)
  # Section-centre offset seed (measured outer ring near calibrated grip angle,
  # no change in scale/segment length). Validate exact geometry after mapping.
  _,parts0=load_export(wp/f'cockpit.txt.fit-export.{ref:02}.bin');source=(parts0[7]-fits[ref]['wheel'])@Q
  palm=pose['finger_2_1_R'][1];theta=np.arctan2(palm[2],palm[1]);defects=[]
  def section_center(mesh):
   v=np.unique(mesh.reshape(-1,3),axis=0);r=np.linalg.norm(v[:,1:],axis=1);angle0=np.arctan2(v[:,2],v[:,1]);d=np.abs(np.arctan2(np.sin(angle0-theta),np.cos(angle0-theta)));mask=(d<.09)&(r>.75*np.max(r));v=v[mask];r=r[mask]
   if not len(v):return None
   return np.array([.5*(v[:,0].min()+v[:,0].max()),np.cos(theta)*.5*(r.min()+r.max()),np.sin(theta)*.5*(r.min()+r.max())])
  C0,C1=section_center(source),section_center(S.wheel)
  if C0 is not None and C1 is not None:
   delta=C1-C0
   if np.linalg.norm(delta)<8:
    for factor in (1,.5):
     x={n:(R,q+factor*delta) for n,(R,q) in pose.items()};rec=S.stats(x,'R');score=S.score(rec)
     if score<best[0]:best=score,x,rec
    pose=best[1];print(NAMES[id],'section offset',delta.tolist(),'score',best[0],flush=True)
  # Fixed-FK local translations: only subcentimeter shifts, no resizing.
  for axis in (1,0,2):
   for d in (.10,-.10,.20,-.20,.30,-.30):
    if time.monotonic()>deadline:break
    v=np.eye(3)[axis]*d;x={n:(R,q+v) for n,(R,q) in pose.items()};record=S.stats(x,'R');score=S.score(record)
    if score<best[0]:best=score,x,record
    if score==(0,0,0):break
   if best[0]==(0,0,0):break
   pose=best[1]
  pose=best[1]; print(NAMES[id], 'translated',best[0],flush=True);checks=[]
  # Refine missing digits and any exact intersecting digit. Palm/thumb remain
  # fixed; do not relax contact/clearance criterion or alter fit.
  for lab in ('index','little','ring','middle'):
   if time.monotonic()>deadline or best[0]==(0,0,0):break
   if best[2]['contacts'][lab]['near_le_0_3'] and not len(S.hash.intersection_pairs(S.mesh(pose,'R',lab))):continue
   x,n,score=S.local_digit(pose,lab,deadline);record=S.stats(x,'R');checks.append({'digit':lab,'tested':n,'local_score':list(score)});bscore=S.score(record)
   if bscore<best[0]:best=bscore,x,record;pose=x
   print(NAMES[id],lab,'full',best[0], 'n',n,flush=True)
  pose=best[1];left={n[:-1]+'L':(M@R@M,M@q) for n,(R,q) in pose.items()};hands={'R':best[2],'L':S.stats(left,'L')};ok=all(S.score(v)==(0,0,0) for v in hands.values());record=dict(family=NAMES[id],family_id=id,reference=NAMES[ref],geometric_pass=ok,seconds=time.monotonic()-begin,initial_score=list(S.score(base)),final_scores={k:list(S.score(v)) for k,v in hands.items()},checks=checks,hands=hands);records.append(record);print(NAMES[id], 'final',record['final_scores'],ok, 's',record['seconds'],flush=True)
  if ok:
   with (a.out.parent/f'exact-glove-v17-{NAMES[id].lower()}-batch.json').open('x',encoding='utf-8') as f:json.dump(record,f,indent=2)
 with a.out.open('x',encoding='utf-8') as f:json.dump({'results':records,'limitations':'Exact neutral wheel-local hand-only skin/collision. No arm/cabin/dynamic/runtime pass.'},f,indent=2)
if __name__=='__main__':main()
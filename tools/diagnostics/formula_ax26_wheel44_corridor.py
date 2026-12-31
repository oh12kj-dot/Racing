"""AX26 wheel44 visual cabin feasibility. Source surfaces matched to actual RFIT;
only inner surface corridor and obsolete steering column/harness are considered.
No changes to actual car, physics, or production. Exact triangle tests mandatory.
"""
from formula_ax26_cabin_envelope import *

def aperture_new():
 X=47.;th=np.arange(32)*2*np.pi/32;rd=lambda t:np.sign(t)*abs(t)**.55;out=np.column_stack([np.full(32,X),24*rd(np.cos(th)),27+19*rd(np.sin(th))]);Y,z0,z1=19.4,16.7,40.2;C=np.array([X,0,(z0+z1)/2]);d=out-C;ty=np.divide(Y,abs(d[:,1]),out=np.full(32,np.inf),where=abs(d[:,1])>1e-9);tz=np.divide((z1-z0)/2,abs(d[:,2]),out=np.full(32,np.inf),where=abs(d[:,2])>1e-9);s=np.minimum(np.minimum(ty,tz),1-.8/np.linalg.norm(d,axis=1));inner=C+d*s[:,None]
 return np.array([q for j in range(32) for q in ((out[j],out[(j+1)%32],inner[j]),(inner[j],out[(j+1)%32],inner[(j+1)%32]))])
def clip_lap(g,mesh):
 # The source strip has 89 rows by nine width samples. Stop each column at
 # its first exact hard-wall ray hit, preserving the prior skin contact span.
 n=len(mesh)//16+1;P=np.empty((n,9,3))
 for i in range(n-1):
  for j in range(8):
   a,b,c=mesh[i*16+j*2];d=mesh[i*16+j*2+1,2];P[i,j]=a;P[i,j+1]=b;P[i+1,j]=c;P[i+1,j+1]=d
 ends=[];rows=[]
 for j in range(9):
  hit=None
  for i in range(n-1):
   a,b=P[i,j],P[i+1,j];D=b-a;idx=g.query(np.minimum(a,b)-1e-6,np.maximum(a,b)+1e-6);t=g.triangles[idx];u=t[:,1]-t[:,0];v=t[:,2]-t[:,0];cross=np.cross(D,v);det=np.einsum('ij,ij->i',u,cross);ok=abs(det)>1e-9;iv=np.divide(1,det,out=np.zeros_like(det),where=ok);d=a-t[:,0];s=np.einsum('ij,ij->i',d,cross)*iv;Q=np.cross(d,u);r=Q@D*iv;T=np.einsum('ij,ij->i',v,Q)*iv;valid=ok&(s>=-1e-7)&(r>=-1e-7)&(s+r<=1+1e-7)&(T>=0)&(T<=1)
   if np.any(valid):
    k=float(T[valid].min());hit=a+D*max(0,k-.02/np.linalg.norm(D));rows.append(i);ends.append(hit);break
  if hit is None:return None,None
 i0=min(rows);print('lap clipped row',rows,'original last',n-1,flush=True);P=np.concatenate([P[:i0+1],np.asarray(ends)[None]])
 out=np.array([r for i in range(len(P)-1) for j in range(8) for r in ((P[i,j],P[i,j+1],P[i+1,j]),(P[i+1,j],P[i,j+1],P[i+1,j+1]))]);return out,np.asarray(ends).mean(0)
def main():
 p=Path(__file__).resolve().parents[2]/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);pr=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];H,ps,_=pose(m,pr,head=(-11,0,63),tilt=50,floor=27,px=143,wheel_x=44,poles=(.45,));t=deform_skin(m,ps)[m.triangles];_,parts=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');geo=parts[1];wheel=parts[7]+[10,0,0];sh=source_shapes();outer=TriangleHash(np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')])[:,:,[0,2,1]],3);body=TriangleHash(np.concatenate([t,wheel])[:,:,[0,2,1]],3)
 x=np.arange(-28.,76.);z=np.arange(15.,70.);raw=np.zeros((len(x),len(z)));cap=np.full_like(raw,np.inf)
 for i,a in enumerate(x):
  for j,b in enumerate(z):
   h=body.vertical_hits(a,b);o=outer.vertical_hits(a,b)
   if len(h):raw[i,j]=max(abs(h))
   if len(o):cap[i,j]=max(0,max(abs(o))-1.2)
 env=maximum_filter(raw,size=5);env=np.where(env>0,env+.65,0);env=np.minimum(env,cap)
 cap_cache={}
 def exact_cap(a):
  key=(round(float(a[0]),6),round(float(a[2]),6))
  if key not in cap_cache:
   ray=outer.vertical_hits(*key);cap_cache[key]=max(0,max(abs(ray))-1.2) if len(ray) else np.inf
  return cap_cache[key]
 tree=cKDTree(geo.mean(1));excluded=set();corrected=[];stats={};original=[]
 for name in ('rail','upperpod','lowerpod','nose','belt','column'):
  source=sh[name];dist,near=tree.query(source.mean(1),k=4);ids=[]
  for tr,ds,row in zip(source,dist,near):
   for d,i in zip(ds,row):
    if d>.003:break
    if np.linalg.norm(tr[:,None,:]-geo[i][None,:,:],axis=2).min(1).max()<.003:ids.append(int(i));break
  h=TriangleHash(source,5);lo=source.min((0,1))-.003;hi=source.max((0,1))+.003;known=set(ids)
  for i in np.flatnonzero(np.all(geo.min(1)>=lo,1)&np.all(geo.max(1)<=hi,1)):
   if i in known or i in excluded:continue
   tr=geo[i];local=h.query(tr.min(0)-.003,tr.max(0)+.003)
   if len(local) and np.max(point_surface_dist(tr,source[local]))<.003:ids.append(int(i))
  excluded.update(ids);base=geo[np.array(sorted(set(ids)),int)]
  if name in ('belt','column'):continue
  original.append(base)
  if name=='nose':
   capids=np.all(abs(base[:,:,0]-47)<.002,axis=1);base=base[~capids];ring=aperture_new();corrected.append(ring);print('aperture',len(TriangleHash(ring).intersection_pairs(t)),flush=True)
  out,st=change(base,x,z,env,name,exact_cap);cg=TriangleHash(out);pairs=cg.intersection_pairs(t);st.update(body_pairs=len(pairs),wheel_pairs=len(cg.intersection_pairs(wheel)));st["hit_bounds_cm"]=[out[pairs[:,1]].min((0,1)).tolist(),out[pairs[:,1]].max((0,1)).tolist()] if len(pairs) else [];stats[name]=st;corrected.append(out);print(name,st,flush=True)
 remain=geo[np.array(sorted(set(range(len(geo)))-excluded),int)];rg=TriangleHash(remain);r=len(rg.intersection_pairs(t));rw=len(rg.intersection_pairs(wheel));result=np.concatenate([remain,*corrected]);g=TriangleHash(result);bp=len(g.intersection_pairs(t));wp=len(g.intersection_pairs(wheel));print('untouched',r,rw,'total',bp,wp,flush=True)
 # New column projects forward from hub (wheel rear extent X47.74) to
 # existing bulkhead; vertical clearance from legs/actual pillar is checked.
 col=rod([48.0,0,57.0],[59,0,49.],2.5,16,1.);cg=TriangleHash(col);print('column body',len(cg.intersection_pairs(t)),'wheel attachment intersections deliberate:',len(cg.intersection_pairs(wheel)),flush=True)
 # Compare actual matched source outer ray envelopes, not a nominal width.
 # RFIT only exports triangles intersecting this near-driver AABB. Supplement
 # both sides with provably unchanged procedural source outside that box.
 src=np.concatenate([sh[k] for k in ('rail','upperpod','lowerpod','nose')]);lo=np.array([-95,-48,5]);hi=np.array([145,48,100]);extra=src[~(np.all(src.max(1)>=lo,axis=1)&np.all(src.min(1)<=hi,axis=1))];assert np.all((abs(extra[:,:,1]).min(1)>48)|(extra[:,:,0].max(1)<-95)|(extra[:,:,0].min(1)>145)|(extra[:,:,2].max(1)<5)|(extra[:,:,2].min(1)>100))
 og=TriangleHash(np.concatenate([*original,extra])[:,:,[0,2,1]],3);ng=TriangleHash(np.concatenate([*corrected,extra])[:,:,[0,2,1]],3);deltas=[];missing=0;new=0
 for X in np.arange(-28.,76.,.5):
  for Z in np.arange(15.,70.,.5):
   b0=og.vertical_hits(X,Z);b1=ng.vertical_hits(X,Z)
   if len(b0) and len(b1):deltas.append((X,Z,max(abs(b1))-max(abs(b0))))
   elif len(b0):missing+=1
   elif len(b1):new+=1
 d=np.array(deltas);outer_proof=dict(samples=len(d),missing=missing,new=new,max_outward_cm=float(d[:,2].max()),max_inward_cm=float(d[:,2].min()),worst_outward=d[np.argmax(d[:,2])].tolist(),worst_inward=d[np.argmin(d[:,2])].tolist());print('outer',outer_proof,flush=True)
 contact={};seat=json.loads((p/'formula-ax26-wheel44-seat.json').read_text());harness=json.loads((p/'formula-ax26-wheel44-harness.json').read_text())
 for k in ('cushion','back'):
  a=np.array(seat[k]['triangles']);contact[k]=dict(hard_pairs=len(g.intersection_pairs(a)),column_pairs=len(cg.intersection_pairs(a)),wheel_pairs=len(TriangleHash(wheel).intersection_pairs(a)))
 for sign in ('-1','1'):
  a=np.array(harness[sign]['shoulder_triangles']);contact['strap'+sign]=dict(hard_pairs=len(g.intersection_pairs(a)),column_pairs=len(cg.intersection_pairs(a)),wheel_pairs=len(TriangleHash(wheel).intersection_pairs(a)))
 for sign in ('-1','1'):
  a=np.array(harness[sign]['lap_triangles']);clipped,anchor=clip_lap(g,a)
  if clipped is not None:
   a=clipped;harness[sign]['lap_triangles']=a.tolist();harness[sign]['lap_anchor_world_cm']=anchor.tolist()
  contact['lap'+sign]=dict(hard_pairs=len(g.intersection_pairs(a)),skin_pairs=len(TriangleHash(t).intersection_pairs(a)),column_pairs=len(cg.intersection_pairs(a)),wheel_pairs=len(TriangleHash(wheel).intersection_pairs(a)))
  for k in ('anchor_world_cm','lap_anchor_world_cm'):
   pos=np.array(harness[sign][k]);near=g.query(pos-5,pos+5);contact[sign+k]=float(point_surface_dist(pos[None],result[near])[0]) if len(near) else None
 print('seat & shoulder straps',contact,flush=True)
 (p/'formula-ax26-wheel44-harness-clipped.json').write_text(json.dumps(harness,indent=2),encoding='utf8')
 np.savez(p/'formula-ax26-wheel44-corridor-triangles.npz',hard=result,column=col,wheel=wheel)
 out=dict(outer_proof=outer_proof,contact=contact,x=x.tolist(),z=z.tolist(),half_width_cm=env.tolist(),stats=stats,body_pairs=bp,wheel_pairs=wp,untouched_body=r,untouched_wheel=rw,column_body=len(cg.intersection_pairs(t)),limitations='offline candidate only, outer silhouette/seat/harness/dynamic remain required')
 (p/'formula-ax26-wheel44-corridor-clipped-proof.json').write_text(json.dumps(out,indent=2),encoding='utf8')
if __name__=='__main__':main()

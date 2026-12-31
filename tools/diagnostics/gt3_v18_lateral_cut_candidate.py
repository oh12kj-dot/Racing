"""V18 private GT3-only branch cut of fused suit sleeve/torso interface.
Original visible rest vertices retained. New interface points duplicate lower
branch weights; anatomical shoulder blend is shared. Offline screen before GLB."""
from gt3_style1_4_grounded_package import *
from road_v2_geometry import SkinModel
from collections import defaultdict
from scipy.spatial import Delaunay
N0=14941;F0=25000
nm=np.array(m.names)[m.joints[:N0]]
aw={s:np.sum(np.isin(nm,[x for x in m.names if x.endswith('_'+s) and x.startswith(('clavicle','upperarm','forearm'))])*m.weights[:N0],axis=1)for s in 'RL'}
oldaw=aw;aa=np.load(p/'gt3-v18-loft-branch-scores.npz');aw={z:aa[z] for z in 'RL'};local=np.zeros(N0,bool);local[aa['ids']]=True
print('arm weight labels',[(s,int((a>.5).sum()))for s,a in aw.items()],flush=True)
V=list(m.vertices[:N0]);J=list(m.joints[:N0]);WT=list(m.weights[:N0]);origin=[(i,)for i in range(N0)];faces=[];groups=[];sourcefaces=[];segments=defaultdict(list)
def wpack(ww):
 ix=np.argsort(ww)[-4:][::-1];w=ww[ix];w/=w.sum();return ix,w
def segdist(p,a,b):
 t=np.clip(np.dot(p-a,b-a)/np.dot(b-a,b-a),0,1);return np.linalg.norm(p-(a+(b-a)*t))
def smooth(x):
 x=np.clip(x,0.,1.);return x*x*(3.-2.*x)
def anatom(p,group):
 ww=np.zeros(len(m.names))
 if group in 'RL':
  a,b,c=[r[x+'_'+group] for x in ('upperarm','forearm','hand')];d1=segdist(p,a,b);d2=segdist(p,b,c);w=smooth(.5+(d1-d2)/7.)
  ww[m.names.index('upperarm_'+group)]=1.-w;ww[m.names.index('forearm_'+group)]=w
 else:
  n=['pelvis','spine_lower','spine_upper','chest'];axis=unit(r['neck']-r['pelvis']);q=np.dot(p-r['pelvis'],axis);s=np.array([np.dot(r[x]-r['pelvis'],axis)for x in n]);i=np.clip(np.searchsorted(s,q)-1,0,len(s)-2);w=smooth((q-s[i])/(s[i+1]-s[i]));ww[m.names.index(n[i])]=1.-w;ww[m.names.index(n[i+1])]=w
 return ww
# Correct only source branch-classified wrong palettes inside actual lower
# contact region. Preserve coherent source arm/elbow weights, untouched thighs,
# hands and non-suit primitives. Smooth toward original at natural shoulder.
corrected=[]
for i in np.flatnonzero(local):
 pos=V[i];group='R'if aw['R'][i]>.5 else 'L'if aw['L'][i]>.5 else'T';old='R'if oldaw['R'][i]>.5 else'L'if oldaw['L'][i]>.5 else'T'
 ww=np.zeros(len(m.names));np.add.at(ww,J[i],WT[i])
 shoulderwrong=sum(ww[k]for k,n in enumerate(m.names)if n.startswith('clavicle'))>.12 and pos[2]<40.5
 armwrong=group=='T' and sum(ww[k]for k,n in enumerate(m.names)if n.startswith(('upperarm','forearm','clavicle')))>.12
 if group!=old or shoulderwrong or armwrong:
  mix=smooth((45.-pos[2])/4.5)*smooth((abs(pos[1])-10.)/5.);Wnew=(1.-mix)*ww+mix*anatom(pos,group);J[i],WT[i]=wpack(Wnew);corrected.append(int(i))
print('locally corrected original weight rows',len(corrected),flush=True)
def scalar(b,ids,s):return float(b@aw[s][ids])-.5
def clip(poly,ids,s,keep):
 out=[];a=poly[-1];da=scalar(a,ids,s)*keep
 for b in poly:
  db=scalar(b,ids,s)*keep
  if (da>=-1e-10)!=(db>=-1e-10):out.append(a+(b-a)*da/(da-db))
  if db>=-1e-10:out.append(b)
  a,da=b,db
 return np.asarray(out)
def newpoint(ids,b,group):
 if np.max(b)>1.-1e-8:return int(ids[np.argmax(b)])
 pos=b@m.vertices[ids];ww=np.zeros(len(m.names))
 for i,k in enumerate(ids):
  np.add.at(ww,J[k],WT[k]*b[i])
 # Anatomical shoulder common palette above 45 cm; lower fused sleeve
 # interface must follow its own branch, not interpolate unrelated pelvis.
 mix=np.clip((45.-pos[2])/4.5,0.,1.);mix=mix*mix*(3.-2.*mix)*smooth((abs(pos[1])-10.)/5.)
 side=anatom(pos,group)
 ww=(1.-mix)*ww+mix*side
 ix=np.argsort(ww)[-4:][::-1];w=ww[ix];w/=w.sum();j=len(V);V.append(pos);J.append(ix);WT.append(w);origin.append((ids.tolist(),b.tolist(),group));return j
for fi,ids in enumerate(m.triangles[:F0]):
 vals=[aw[s][ids] for s in 'RL']
 if all(np.all(x>.5)or np.all(x<.5)for x in vals):
  faces.append(ids.tolist());groups.append('R'if np.all(vals[0]>.5)else'L'if np.all(vals[1]>.5)else'T');sourcefaces.append(fi);continue
 I=np.eye(3);polys={}
 for s in 'RL':
  pp=clip(I,ids,s,1.)
  if len(pp)>=3:polys[s]=pp
 pp=clip(I,ids,'R',-1.)
 if len(pp)>=3:pp=clip(pp,ids,'L',-1.)
 if len(pp)>=3:polys['T']=pp
 for group,pp in polys.items():
  ip=[newpoint(ids,b,group)for b in pp]
  for j in range(1,len(ip)-1):
   faces.append([ip[0],ip[j],ip[j+1]]);groups.append(group);sourcefaces.append(fi)
  for s in 'RL':
   if not (group==s or group=='T'):continue
   bd=[j for j,b in enumerate(pp)if abs(scalar(b,ids,s))<1e-7]
   if len(bd)==2:segments[(s,group)].append([ip[bd[0]],ip[bd[1]]])
v=np.asarray(V);j=np.asarray(J);w=np.asarray(WT);f=np.asarray(faces);groups=np.array(groups);sourcefaces=np.array(sourcefaces)
# Weld interface by original exact position; diagnostic only. Ear-clipping
# projection tests whether one simple anatomical closing curve is available.
def loop_ids(segs):
 d=defaultdict(list);mapping={};edges=set()
 for a,b in segs:
  ka=tuple(np.round(v[a],5));kb=tuple(np.round(v[b],5));mapping[ka]=a;mapping[kb]=b
  if ka==kb:continue
  edges.add(tuple(sorted([ka,kb])))
 for a,b in edges:d[a].append(b);d[b].append(a)
 if any(len(n)!=2 for n in d.values()):return None,[len(n)for n in d.values()if len(n)!=2]
 seen=set();out=[]
 for st in d:
  if st in seen:continue
  seq=[st];prev=None;cur=st
  while True:
   nxt=next(k for k in d[cur]if k!=prev)
   if nxt==st:break
   seq.append(nxt);prev,cur=cur,nxt
  seen.update(seq);out.append(np.array([mapping[k]for k in seq]))
 return out,[]
def simple_project(P):
 from scipy.spatial import ConvexHull
 _,s,Vt=np.linalg.svd(P-P.mean(0),full_matrices=False);Y=(P-P.mean(0))@Vt[:2].T
 def cross(a,b):return a[0]*b[1]-a[1]*b[0]
 n=len(Y);bad=0
 for i in range(n):
  a,b=Y[i],Y[(i+1)%n]
  for k in range(i+2,n):
   if (k+1)%n==i:continue
   c,d=Y[k],Y[(k+1)%n];z1=cross(b-a,c-a)*cross(b-a,d-a);z2=cross(d-c,a-c)*cross(d-c,b-c)
   if z1<-1e-10 and z2<-1e-10:bad+=1
 return Y,bad,s
proof={};loop_arrays={}
for key,ss in segments.items():
 loops,bad=loop_ids(ss);rec=dict(edges=len(ss),bad_degree=bad,loops=[])
 if loops is not None:
  for nloop,ll in enumerate(loops):
   loop_arrays[key[0]+'_'+key[1]+'_'+str(nloop)]=ll
   yy,nb,ssv=simple_project(v[ll]);rec['loops'].append(dict(n=len(ll),projection_crossings=nb,singular_values=ssv.tolist(),bounds=[v[ll].min(0).tolist(),v[ll].max(0).tolist()]))
 proof[str(key)]=rec;print(key,rec,flush=True)
np.savez_compressed(p/'gt3-v18-lateral-cut-loops.npz',**loop_arrays)
np.savez_compressed(p/'gt3-v18-lateral-cut-uncapped.npz',vertices=v,joints=j,weights=w,triangles=f,groups=groups,sourcefaces=sourcefaces)
(p/'gt3-v18-lateral-cut-lineage.json').write_text(json.dumps(dict(original_vertices=N0,original_faces=F0,new_vertices=len(v),new_faces=len(f),corrected_original_vertices=corrected,proof=proof),indent=2))

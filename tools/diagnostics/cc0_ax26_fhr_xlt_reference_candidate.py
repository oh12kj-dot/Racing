"""XLT-inspired open visual collar and continuous tether screen. Not safety hardware design.
Reference: SCHROTH 30-degree XLT Medium official oblique photograph; only silhouette
ratios and visible horizontal strap route are inferred, not unpublished CAD dimensions.
Preserve actual body, shoulder/lap straps, outer collar coordinates and helmet posts.
"""
from pathlib import Path
import time,hashlib,sys
start=time.perf_counter();p=Path('target/driver-redesign-20261229')
s=Path('tools/diagnostics/cc0_ax26_actual_yaw_fhr_screen.py').read_text(encoding='utf8');exec(s[:s.index('result=[]; meshes={}')]);
from scipy.interpolate import PchipInterpolator
from scipy.optimize import brentq
ref=D/'fhr-xlt-official-reference/A_SCHROTH__XtraL_HANS_side_large.jpg'
assert hashlib.sha256(ref.read_bytes()).hexdigest()=='277703446d99c3155249e22433b6fd1701a1181c6f0126a7fcc3a168cfc06b6c'
# Retain outer generic collar envelope. Rounded central opening follows the roughly
# 60%-wide, two-thirds-high opening seen in the official oblique photo.
Y=np.linspace(-13,13,53);U=np.linspace(0,1,27)
def collar_point(y,u):
 t=abs(y)/13.;h=np.clip((13-abs(y))/4,0,1);h=h*h*(3-2*h)
 return np.array([-16.5+8.5*t**3-6.5*h*u,y,60.66+.35*(1-t*t)+13.4*h*u])
front=np.asarray([[collar_point(y,u) for y in Y] for u in U]);back=front.copy();back[:,:,0]-=.4
# Rounded rectangle, aperture only in central area; solid lower bridge remains.
inside=lambda y,u: (max(abs(y)-4.0,0)/1.4)**2+(max(abs(u-.60)-.23,0)/.10)**2<1
mask=np.array([[not inside((Y[j]+Y[j+1])*.5,(U[i]+U[i+1])*.5) for j in range(len(Y)-1)] for i in range(len(U)-1)])
faces=[]
for i,j in zip(*np.where(mask)):
 q=[(i,j),(i,j+1),(i+1,j+1),(i+1,j)];F0=[front[x] for x in q];B0=[back[x] for x in q];faces.extend([[F0[0],F0[1],F0[2]],[F0[0],F0[2],F0[3]],[B0[0],B0[2],B0[1]],[B0[0],B0[3],B0[2]]])
 for k,(di,dj) in enumerate([(-1,0),(0,1),(1,0),(0,-1)]):
  a,b=i+di,j+dj
  if 0<=a<mask.shape[0] and 0<=b<mask.shape[1] and mask[a,b]:continue
  l=(k+1)%4;faces.extend([[F0[k],B0[k],B0[l]],[F0[k],B0[l],F0[l]]])
collar=np.asarray(faces);collar=collar[np.linalg.norm(np.cross(collar[:,1]-collar[:,0],collar[:,2]-collar[:,0]),axis=1)>1e-8]
# Strap crosses behind the upper aperture, at ~73% collar height (photo ratio).
# Run behind the existing shell before routing around the outer yoke to the post.
ys=np.linspace(-7.5,7.5,81);center=np.array([collar_point(y,.73)-[.8,0,0] for y in ys]);eyes={'R':center[0],'L':center[-1]};ends={k:np.array(v['post_end']) for k,v in endpoints.items()}
S0={};length=lambda q:float(np.linalg.norm(np.diff(q,axis=0),axis=1).sum())
for side,sg in [('R',-1),('L',1)]:
 q0=[eyes[side],[-23.0,sg*11.5,71.0],[-21.5,sg*11.5,70.5],[-18.5,sg*11.8,68.7]]
 if "--side-route" in sys.argv:q0.append([-14.9,sg*12.,67.0])
 q=np.array(q0+[ends[side]])
 u=np.r_[0,np.cumsum(np.linalg.norm(np.diff(q,axis=0),axis=1))];S0[side]=PchipInterpolator(u,q,axis=0)(np.linspace(0,u[-1],81))
neutral_total=length(S0['R'])+length(center)+length(S0['L']);t=np.linspace(0,1,81)[:,None];bow={k:S0[k]-((1-t)*eyes[k]+t*ends[k]) for k in ends}
def path(k,b,a):return (1-t)*eyes[k]+t*b+a*bow[k]
def ribbon(q):
 d=np.gradient(q,axis=0);d/=np.linalg.norm(d,axis=1)[:,None];e=np.cross(d,[1,0,0]);e/=np.linalg.norm(e,axis=1)[:,None];v=q[:,None]+np.linspace(-.5,.5,5)[None,:,None]*e[:,None];a=v[:-1,:-1];b=v[1:,:-1];c=v[1:,1:];d=v[:-1,1:];return np.stack((np.stack((a,b,c),axis=-2),np.stack((a,c,d),axis=-2)),axis=-3).reshape(-1,3,3)
fixedparts={k:v for k,v in native.items() if k not in (130,133,134,135,136,137,138)};fixed={k:TriangleHash(v,3.) for k,v in fixedparts.items()};ch=TriangleHash(collar,3.)
rows=[];meshes={'collar':collar,'old_collar':native[130]}
for label,theta in [('neutral',0.),('negative',float(yaw.min())),('positive',float(yaw.max()))]:
 P,Q=pose(theta,0.,0.,0.);Vn=deform_skin(M,P);body=Vn[F];B={k:head+Q@(ends[k]-head) for k in ends};a=brentq(lambda aa:length(path('R',B['R'],aa))+length(path('L',B['L'],aa))+length(center)-neutral_total,0.,2.)
 q=np.concatenate([path('R',B['R'],a)[::-1],center[1:],path('L',B['L'],a)[1:]]);web=ribbon(q);posts={k:(native[k]-head)@Q.T+head for k in (133,134,136,137)}
 collar_body=len(ch.intersection_pairs(body[affected]));collar_web=len(ch.intersection_pairs(web));web_body=len(TriangleHash(body,3.).intersection_pairs(web));web_hard={k:len(h.intersection_pairs(web)) for k,h in fixed.items()};web_hard={k:v for k,v in web_hard.items() if v};post_body={k:len(TriangleHash(body,3.).intersection_pairs(v)) for k,v in posts.items()};
 row={'label':label,'yaw_deg':theta,'collar_body':collar_body,'collar_web':collar_web,'web_body':web_body,'web_fixed_hard':web_hard,'posts_body':post_body,'length_error_cm':abs(length(q)-neutral_total),'anchor_error_cm':[float(np.linalg.norm(q[0]-B['R'])),float(np.linalg.norm(q[-1]-B['L']))]};rows.append(row);meshes[label+'_web']=web;meshes[label+'_helmet']=body[helmet];print(json.dumps(row),flush=True)
 if collar_body or collar_web or web_body or web_hard or any(post_body.values()):break
stem='cc0-ax26-xlt-reference-side-route' if '--side-route' in sys.argv else 'cc0-ax26-xlt-reference-candidate'
out=D/(stem+'-proof.json');out.write_text(json.dumps({'scope':'New photo-based open collar visual candidate, existing outer surface retained; no real hardware or safety validation, photo ratios approximate','reference':'https://www.schroth.com/en/racing/racing/details/show/id-30-xlt-medium/','rows':rows,'seconds':time.perf_counter()-start},indent=2));np.savez_compressed(D/(stem+'-samples.npz'),**meshes);print('elapsed',time.perf_counter()-start)

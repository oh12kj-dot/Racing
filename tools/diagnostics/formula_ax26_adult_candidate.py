"""AX26 exact authored visual cabin-fit candidate, using actual RFIT and V17 skin.
No real vehicle engineering or FIA homologation claim; no runtime changes.
"""
from road_exact_glove_fit import *
def skin(p):
 out=[];N=p.shape[1]
 for i in range(len(p)-1):
  for j in range(N):
   k=(j+1)%N;out.extend([(p[i,j],p[i,k],p[i+1,j]),(p[i+1,j],p[i,k],p[i+1,k])])
 for i in (0,-1):
  for j in range(N):out.append((p[i].mean(0),p[i,j],p[i,(j+1)%N]))
 return np.array(out)
def loft(a,power,sides=24):
 th=np.arange(sides)*2*np.pi/sides;rd=lambda t:np.sign(t)*abs(t)**power
 return skin(np.array([np.column_stack([np.full(sides,x),c+w*rd(np.cos(th)),.5*(hi+lo+(hi-lo)*rd(np.sin(th)))]) for x,w,lo,hi,c in a]))
def rod(a,b,r,n,depth):
 a=np.array(a);b=np.array(b);ax=unit(b-a);right=unit(np.cross(ax,[0,0,1] if abs(ax[2])<.97 else [0,1,0]));up=np.cross(ax,right);t=np.arange(n)*2*np.pi/n
 return skin(np.array([c+r*(np.cos(t)[:,None]*right+depth*np.sin(t)[:,None]*up) for c in (a,b)]))
def source_shapes():
 return {
 'rail':np.concatenate([loft([(-49,10,18,61,17*s),(-30,7,15,62,22*s),(8,5,14,56,24*s),(40,6,13,54,23*s),(59,10,11,55,18*s),(68,12,13,54,14*s)],.49) for s in (-1,1)]),
 'upperpod':np.concatenate([loft([(-133,7,21,27,28*s),(-104,14,21,33,34*s),(-73,22,24,38,39*s),(-32,25,27,45,44*s),(4,25,30,49,45*s),(24,26,32,51,45*s),(37,25.4,33,51.6,44.5*s)],.61,36) for s in (-1,1)]),
 'lowerpod':np.concatenate([loft([(-136,10,12,25,27*s),(-110,15,11,28,32*s),(-86,19,10,33,36*s),(-47,23,11,39,39*s),(-5,23,13,43,41*s),(16,20,18,45,40*s),(27,18,23,46,39*s),(35,15,26,43,38*s)],.63) for s in (-1,1)]),
 'nose':loft([(x,w,z0,z1,0) for x,w,z0,z1 in [(47,24,8,46),(55,27,7,54),(75,28,7,56),(99,25,8,54),(125,21,14,51),(158,17,19,47.8),(190,14,22,44.8),(217,12,22,39),(245,10,19,32),(269,9,14,25),(279,7,13,21),(282,4,14,19)]],.55,32),
 'rear':loft([(x,w,z0,z1,0) for x,w,z0,z1 in [(-223,8,20,31),(-201,13,17,42),(-147,19,12,52),(-105,28,9,64),(-62,30,9,72),(-41,27,10,72),(-27,25,12,64),(-25,19,18,49)]],.72),
 'belt':np.concatenate([rod([-10,7*s,61],[10,5*s,35],2.3,9,.56) for s in (-1,1)]),
 'column':rod([50,0,49],[35,0,55],2.5,9,1.),
 }
def pose(m,proof,head=(-10,0,62.5),tilt=55,px=144,floor=21,steer=0,poles=(-.45,-.2,.12),wheel_x=34,wheel_z=56.8):
 r=m.rest;idx=m.names.index('head');hv=m.vertices[((m.joints==idx)*m.weights).sum(1)>.95];off=(hv.max(0)+hv.min(0))/2-r['head']
 R=rot_y(-tilt);hn=R@r['neck']+r['head']-r['neck'];H=np.array(head)-off-hn;ps={n:(R,H+R@r[n]) for n in r};ps['head']=(np.eye(3),H+hn);ps['neck']=(np.eye(3),H+R@r['neck']);ps['pelvis']=(np.eye(3),H);Q=rot_y(-9)@axis_rot([1,0,0],steer);W=np.array([wheel_x,0,wheel_z]);metrics=[]
 for side,sg in [('R',-1),('L',1)]:
  u,l,w=[z+'_'+side for z in ('upperarm','forearm','hand')];cl='clavicle_'+side
  for n,d in proof[side]['wheel_local_joints'].items():ps[n]=(Q@np.array(d['rotation_from_reference']),W+Q@np.array(d['position_cm']))
  D,wr=ps[w];refU=unit(r['finger_2_1_'+side]-r[w]);refV=unit(r['finger_3_1_'+side]-r['finger_0_1_'+side]);sh=H+R@r[u];cr=H+R@r[cl];opts=[]
  for pro in (0,5):
   sq=axis_rot(R@np.array([0,0,1]),-sg*pro);root=cr+sq@(sh-cr)
   for pole in poles:
    sol=bounded_chain(root,wr,np.array([-.42,sg*pole,-1]),33.9,27.2)
    if sol and sol[3]<.3:opts.append((angle(wr-sol[1],D@refU),sol[0],sol[1],sol[2],sol[3],sq))
  if not opts:raise ValueError('arm unreachable')
  wa,root,e,el,err,sq=min(opts,key=lambda z:z[0]);ru=align(r[l]-r[u],e-root);rl=align(r[w]-r[l],wr-e);along=unit(wr-e);pp=lambda z:unit(z-along*np.dot(z,along));tw=np.clip(signed_axis(along,pp(rl@refV),pp(D@refV)),-70.,70.);rl=axis_rot(along,tw)@rl;ha=unit(e-root);rn=ru@unit(np.cross(r[l]-r[u],r[w]-r[l]));en=unit(np.cross(e-root,wr-e));roll=np.clip(signed_axis(ha,rn,en)-.45*tw,-45.,45.);ru=axis_rot(ha,roll)@ru;ps.update({u:(ru,root),l:(rl,e),cl:(sq@R,cr)})
  a,b,c=[z+'_'+side for z in ('thigh','shin','foot')];hp=H+r[a];an=np.array([px-21.859,sg*9.,floor+6.35]);k,ang=chain(hp,an,np.array([0,sg*.05,1]),43.5,43);ps.update({a:(align(r[b]-r[a],k-hp),hp),b:(align(r[c]-r[b],an-k),k),c:(np.eye(3),an)})
  metrics.append(dict(side=side,wrist=wa,elbow=el,root_error=err,knee=ang,ankle=an.tolist(),knee_pos=k.tolist()))
 return H,ps,metrics
def classify(geo,pairs,shapes):
 ids=np.unique(pairs[:,1]);t=geo[ids];remaining=np.ones(len(ids),bool);out={}
 for name,shape in shapes.items():
  # Match every actual colliding triangle vertex to the source surface.
  lo=t.min((0,1))-1;hi=t.max((0,1))+1;near=shape[np.all(shape.max(1)>=lo,1)&np.all(shape.min(1)<=hi,1)]
  if not len(near):continue
  d=point_surface_dist(t.reshape(-1,3),near).reshape(-1,3);sel=(d.max(1)<.003)&remaining;remaining &=~sel;selected=np.isin(pairs[:,1],ids[sel]);out[name]=int(sum(selected))
 out['unclassified']=int(sum(np.isin(pairs[:,1],ids[remaining])))
 return out
def main():
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);proof=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];_,parts=load_export(p/'runtime-formula-cabin-partition-null/formula-fit-export.22.bin');geo=parts[1];g=TriangleHash(geo);shapes=source_shapes()
 H,ps,metrics=pose(m,proof);v=deform_skin(m,ps);t=v[m.triangles];pairs=g.intersection_pairs(t);classification=classify(geo,pairs,shapes)
 out=dict(H_cm=H.tolist(),metrics=metrics,structural_crossings=len(pairs),provenance=classification,pose={n:dict(rotation=D.tolist(),position=b.tolist()) for n,(D,b) in ps.items()},limitations='static UE RFIT, approximate reference roll line; no dynamic or actual pose claim')
 print(out['H_cm'],metrics,classification)
 with (p/'formula-ax26-adult-static-candidate.json').open('x',encoding='utf8') as w:json.dump(out,w,indent=2)
if __name__=='__main__':main()

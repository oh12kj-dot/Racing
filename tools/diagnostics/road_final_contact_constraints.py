"""Resolve measured final four V17 grip constraints (actual wheel, fixed anatomy).
Palm penetration is separated by exact intersecting face planes; fingertip
contact is targeted by closest actual surface and local bounded anatomical FK.
No vehicle or hand scaling, no visual/runtime claim.
"""
from road_cross_section_transfer import *
from scipy.optimize import minimize,least_squares

def move_palm(S,p,s,delta,retain):
 m=S.m;rest=m.rest;h='hand_'+s;H,W=p[h];out=dict(p);out[h]=(H,W+delta);metrics=[]
 for lab in GROUPS[1:]:
  a,b,c=S.groups[s][lab];R0,A=p[a];R1,B=p[b];R2,C=p[c];A1=A+delta;C1=C+(1-retain)*delta;L=np.linalg.norm(rest[b]-rest[a]);M0=np.linalg.norm(rest[c]-rest[b]);v=C1-A1;length=np.linalg.norm(v)
  if length>L+M0-1e-5 or length<abs(L-M0)+1e-5:return None,[]
  u=v/length;along=(L*L-M0*M0+length*length)/(2*length);center=A1+along*u;radius=np.sqrt(max(0,L*L-along*along));pole=B+delta*.5-center;pole=unit(pole-u*np.dot(u,pole));B1=center+radius*pole;old0=B-A;old1=C-B;new0=B1-A1;new1=C1-B1;d0=angle(old0,new0);d1=angle(old1,new1);bend=angle(new0,new1)
  if max(d0,d1)>20 or bend>110:return None,[]
  D0=align(old0,new0);D1=align(old1,new1);out.update({a:(D0@R0,A1),b:(D1@R1,B1),c:(R2,C1)});metrics.append((lab,d0,d1,bend))
 return out,metrics

def palm_separation(S,p,s):
 # Constraints come exclusively from actual intersecting palm/control faces.
 mesh=S.mesh(p,s,'palm');pairs=S.hash.intersection_pairs(mesh);verts=skin_subset(S.m,S.vid[s,'palm'],p);centre=verts.mean(0);normals=[];depth=[]
 if not len(pairs):return None,{}
 for i,j in pairs:
  a,b,c=S.wheel[j];n=unit(np.cross(b-a,c-a));n=n if np.dot(centre-a,n)>=0 else -n;d=-min((mesh[i]-a)@n);normals.append(n);depth.append(max(0,d)+.005)
 N=np.array(normals);d=np.array(depth);res=minimize(lambda v:np.dot(v,v),np.zeros(3),constraints=[{'type':'ineq','fun':lambda v:N@v-d}],method='SLSQP',bounds=[(-.8,.8)]*3,options={'maxiter':50,'ftol':1e-10});return (res.x if res.success else None),{'pairs':len(pairs),'max_plane_depth_cm':float(d.max()),'success':bool(res.success),'delta_cm':res.x.tolist(),'control_triangles':sorted(set(int(j) for i,j in pairs))}

def digit_pose(S,p,s,lab,angles):
 # A small perturbation in physical MCP fan/flex and phalange local flex axes.
 rest=S.m.rest;h='hand_'+s;H,W=p[h];a,b,c=S.groups[s][lab];R0,A=p[a];R1,B=p[b];R2,C=p[c];u=unit(H@(rest['finger_2_1_'+s]-rest[h]));v=unit(H@(rest['finger_3_1_'+s]-rest['finger_0_1_'+s]));v=unit(v-u*np.dot(v,u));n=np.cross(u,v)*(1 if s=='R' else -1);axis=unit(np.cross(unit(B-A),-n));
 D=axis_rot(n,angles[0])@axis_rot(axis,angles[1]);E=axis_rot(D@axis,angles[2]);F=axis_rot(E@D@axis,angles[3]);q0=D@R0;q1=E@D@R1;q2=F@E@D@R2;B1=A+q0@(rest[b]-rest[a]);C1=B1+q1@(rest[c]-rest[b]);out=dict(p);out.update({a:(q0,A),b:(q1,B1),c:(q2,C1)});return out

def closest_vertex(S,p,s,lab):
 ids=S.vid[s,lab];v=skin_subset(S.m,ids,p);near=S.hash.query(v.min(0)-2,v.max(0)+2)
 if not len(near):return None
 d=point_surface_dist(v,S.wheel[near]);i=int(d.argmin());gap,delta=closest_surface(v[i:i+1],S.wheel[near]);return int(ids[i]),gap,v[i]+delta

def make_digit_contact(S,p,s,lab,deadline):
 contact=closest_vertex(S,p,s,lab)
 if contact is None:return p,{}
 idx,gap,target=contact;start=skin_subset(S.m,[idx],p)[0];direction=unit(target-start);best=(S.score(S.stats(p,s)),p,{});candidates=[]
 for depth in (.20,.27,.10):
  desired=target-direction*depth
  def residual(q):
   x=digit_pose(S,p,s,lab,q);v=skin_subset(S.m,[idx],x)[0];return np.r_[v-desired,.005*q]
  fit=least_squares(residual,np.zeros(4),bounds=(-12,12),max_nfev=30);x=digit_pose(S,p,s,lab,fit.x);rec=S.stats(x,s);score=S.score(rec);info=dict(lab=lab,source_gap_cm=gap,target_gap_cm=depth,angles_deg=fit.x.tolist(),score=score);candidates.append(info)
  if score<best[0]:best=score,x,info
  if score==(0,0,0) or time.monotonic()>deadline:break
 return best[1],{'chosen':best[2],'candidates':candidates}

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);ap.add_argument('--seconds',type=float,default=100);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);old=json.loads((wp/'exact-opposite-side-completion-v17.json').read_text())['results'];start=time.monotonic();out=[]
 for row in old:
  id=row['family_id'];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');S=Solver(m,(parts[7]-fits[id]['wheel'])@Q);hands=dict(row['hands']);side=next(s for s,h in hands.items() if S.score(h)!=(0,0,0));seed=unpack(hands[side]);base=S.stats(seed,side);best=(S.score(base),seed,base);details={};deadline=min(start+a.seconds,time.monotonic()+a.seconds/4);print(row['family'],side,'base',best[0],flush=True)
  if id in (12,15):
   delta,info=palm_separation(S,seed,side);details['separation']=info;print(row['family'],info,flush=True)
   if delta is not None:
    options=[]
    for factor in (1.,.8,1.2):
     for retain in (1.,.75,.5,0.):
      x,met=move_palm(S,seed,side,delta*factor,retain)
      if x is None:continue
      rec=S.stats(x,side);sc=S.score(rec);options.append((factor,retain,sc))
      if sc<best[0]:best=sc,x,rec
      if sc==(0,0,0):break
     if best[0]==(0,0,0):break
    details['alternatives']=options
  elif id==13:
   # A measured radial/axial palm support displacement, then bounded digit FK.
   verts=skin_subset(m,S.vid[side,'palm'],seed);near=S.hash.query(verts.min(0)-3,verts.max(0)+3);gap,delta=closest_surface(verts,S.wheel[near]);delta*=1-.2/gap;details['palm_gap_cm']=gap;details['palm_delta_cm']=delta.tolist();options=[]
   for retain in (.25,0.,.5,.75,1.):
    x,met=move_palm(S,seed,side,delta,retain)
    if x is None:continue
    rec=S.stats(x,side);sc=S.score(rec);options.append((retain,sc))
    if sc<best[0]:best=sc,x,rec
   details['alternatives']=options
  for lab in ('ring','little','middle','index','thumb'):
   if best[0]==(0,0,0) or time.monotonic()>deadline:break
   if best[2]['contacts'][lab]['near_le_0_3']:continue
   x,meta=make_digit_contact(S,best[1],side,lab,deadline);rec=S.stats(x,side);sc=S.score(rec);details[lab]=meta
   if sc<best[0]:best=sc,x,rec
  hands[side]=best[2];ok=all(S.score(h)==(0,0,0) for h in hands.values());new=dict(family=row['family'],family_id=id,geometric_pass=ok,hands=hands,details=details);out.append(new);print(row['family'],'final',{s:S.score(h) for s,h in hands.items()},flush=True)
  if ok:
   with (a.out.parent/f'exact-glove-v17-{row["family"].lower()}-contact-resolved.json').open('x',encoding='utf8') as f:json.dump(new,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Static exact actual side hand geometry only, no runtime/arm/cabin pass.'),f,indent=2)
if __name__=='__main__':main()
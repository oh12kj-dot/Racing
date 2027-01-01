"""Palm pivot constrained by actual surface contact and current finger roots.
A proximal palm rotation about the MCP row can clear an asymmetric rim/local
spoke without sliding the already supported fingertips. Exact FK and checks.
"""
from road_final_contact_constraints import *
from scipy.spatial.transform import Rotation

def palm_pivot(S,p,s,pivot,rot,delta,retain):
 rest=S.m.rest;h='hand_'+s;H,W=p[h];out=dict(p);transform=lambda v:pivot+rot@(v-pivot)+delta;out[h]=(rot@H,transform(W));metrics=[]
 for lab in GROUPS[1:]:
  a,b,c=S.groups[s][lab];R0,A=p[a];R1,B=p[b];R2,C=p[c];A1=transform(A);C1=retain*C+(1-retain)*transform(C);L=np.linalg.norm(rest[b]-rest[a]);M0=np.linalg.norm(rest[c]-rest[b]);v=C1-A1;length=np.linalg.norm(v)
  if length>L+M0-1e-5 or length<abs(L-M0)+1e-5:return None,[]
  u=v/length;along=(L*L-M0*M0+length*length)/(2*length);center=A1+along*u;radius=np.sqrt(max(0,L*L-along*along));pole=(B+transform(B))*.5-center;pole=unit(pole-u*np.dot(u,pole));B1=center+radius*pole;old0=B-A;old1=C-B;new0=B1-A1;new1=C1-B1;d0=angle(old0,new0);d1=angle(old1,new1);bend=angle(new0,new1)
  if max(d0,d1)>25 or bend>110:return None,[]
  D0=align(old0,new0);D1=align(old1,new1);out.update({a:(D0@R0,A1),b:(D1@R1,B1),c:(R2,C1)});metrics.append((lab,d0,d1,bend))
 return out,metrics

def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--out',required=True,type=Path);a=ap.parse_args();root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';wp=p/'runtime-road-v2-fit-export-null';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);fits=load_fits(root/'ue/Source/RaceSpectator/RoadDriverFitV2.h');Q=rot_y(14.);recent=json.loads((wp/'exact-final-contact-constraints-v17.json').read_text())['results'];old=json.loads((wp/'exact-opposite-side-completion-v17.json').read_text())['results'];start=time.monotonic();out=[]
 for row in recent:
  if row['geometric_pass']:continue
  id=row['family_id'];_,parts=load_export(wp/f'cockpit.txt.fit-export.{id:02}.bin');S=Solver(m,(parts[7]-fits[id]['wheel'])@Q);hands=dict(row['hands']);s=next(s for s,h in hands.items() if S.score(h)!=(0,0,0));actual=unpack(hands[s]);best=(S.score(hands[s]),actual,hands[s]);seeds=[('recent',actual)]
  if id==15:seeds.append(('collision',unpack(next(x for x in old if x['family_id']==id)['hands'][s])))
  attempts=[]
  for label,seed in seeds:
   pivot=np.mean([seed[S.groups[s][g][0]][1] for g in GROUPS[1:5]],axis=0);mesh=S.mesh(seed,s,'palm');pair=S.hash.intersection_pairs(mesh);verts=skin_subset(m,S.vid[s,'palm'],seed);centre=verts.mean(0);proposals=[]
   if len(pair):
    A=[];d=[]
    for i,j in pair:
     v0,v1,v2=S.wheel[j];n=unit(np.cross(v1-v0,v2-v0));n=n if np.dot(centre-v0,n)>=0 else -n
     for q in mesh[i]:A.append(np.r_[n,np.cross(q-pivot,n)]);d.append(-np.dot(q-v0,n)+.005)
    A=np.array(A);d=np.array(d);res=minimize(lambda v:np.dot(v[:3],v[:3])+6*np.dot(v[3:],v[3:]),np.zeros(6),method='SLSQP',constraints=[dict(type='ineq',fun=lambda v:A@v-d)],bounds=[(-.6,.6)]*3+[(-np.radians(15),np.radians(15))]*3,options={'maxiter':80,'ftol':1e-9});attempts.append(dict(seed=label,collision_pairs=len(pair),linearized_success=bool(res.success),proposal=res.x.tolist()));
    if res.success:proposals.append(res.x)
   else:
    contact=closest_vertex(S,seed,s,'palm');idx,gap,target=contact;v=skin_subset(m,[idx],seed)[0];dir=unit(target-v);desired=target-dir*.20
    def residual(q):return np.r_[pivot+Rotation.from_rotvec(q[3:]).apply(v-pivot)+q[:3]-desired,.15*q[:3],.3*q[3:]]
    fit=least_squares(residual,np.zeros(6),bounds=([-0.6]*3+[-np.radians(15)]*3,[0.6]*3+[np.radians(15)]*3),max_nfev=40);proposals.append(fit.x);attempts.append(dict(seed=label,palm_gap=gap,proposal=fit.x.tolist()))
   for q in proposals:
    for scale in (1.,.8,.6):
     for retain in (1.,.75,.5):
      x,met=palm_pivot(S,seed,s,pivot,Rotation.from_rotvec(scale*q[3:]).as_matrix(),scale*q[:3],retain)
      if x is None:continue
      rec=S.stats(x,s);sc=S.score(rec);attempts.append(dict(seed=label,scale=scale,retain=retain,score=sc))
      if sc<best[0]:best=sc,x,rec
      if best[0]==(0,0,0):break
     if best[0]==(0,0,0):break
   if best[0]==(0,0,0):break
  hands[s]=best[2];ok=all(S.score(h)==(0,0,0) for h in hands.values());new=dict(family=row['family'],family_id=id,geometric_pass=ok,hands=hands,attempts=attempts);out.append(new);print(row['family'],s,best[0],flush=True)
  if ok:
   with (a.out.parent/f'exact-glove-v17-{row["family"].lower()}-contact-resolved.json').open('x',encoding='utf8') as f:json.dump(new,f,indent=2)
 with a.out.open('x',encoding='utf8') as f:json.dump(dict(results=out,seconds=time.monotonic()-start,limitations='Static exact wheel/hand only.'),f,indent=2)
if __name__=='__main__':main()
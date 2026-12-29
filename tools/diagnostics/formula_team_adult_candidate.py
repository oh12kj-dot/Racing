"""Formula team static source/seat candidates from actual RFIT and V17.
Same fixed unscaled skeleton/control grip; no homologation/runtime claim.
"""
from formula_ax26_adult_candidate import *

TEAM_FILES=('FormulaMCL40.h','FormulaW17.h','FormulaRB22.h','FormulaSF26.h',
            'FormulaFW48.h','FormulaVCARB03.h','FormulaAMR26.h','FormulaVF26.h',
            'FormulaR26.h','FormulaA526.h','FormulaMAC26.h')
def keys(src,label):
 import re
 raw=re.search(r'B\.'+label+r'=\{(.*?)\};',src,re.S).group(1)
 return np.array([list(map(float,z.split(','))) for z in re.findall(r'\{([^{}]+)\}',raw)])
def curve(a,x):
 a=a if a[0,0]<a[-1,0] else a[::-1];xs=a[:,0];y=a[:,1:];d=np.diff(y,axis=0)/np.diff(xs)[:,None];s=np.zeros_like(y);s[0]=d[0];s[-1]=d[-1]
 for i in range(1,len(xs)-1):
  A,B=d[i-1],d[i];s[i]=np.divide(2*A*B,A+B,out=np.zeros_like(A),where=A*B>0)
 j=np.clip(np.searchsorted(xs,x)-1,0,len(xs)-2);h=xs[j+1]-xs[j];t=np.clip((x-xs[j])/h,0,1);u=1-t
 t=np.asarray(t)[...,None];u=np.asarray(u)[...,None];h=np.asarray(h)[...,None]
 return y[j]*(1+2*t)*u*u+h*s[j]*t*u*u+y[j+1]*t*t*(3-2*t)-h*s[j+1]*t*t*u

def rnd(v,power):return np.sign(v)*abs(v)**power
def radial(a,x,angle,side):
 w,lo,hi,be,ab,bl,c=np.moveaxis(curve(a,x),-1,0);si=np.sin(angle);co=np.cos(angle);pw=np.where(si>=0,ab,bl)
 shape=np.broadcast_shapes(np.shape(x),np.shape(si))
 return np.stack([np.broadcast_to(x,shape),side*c+w*rnd(co,pw),be+np.where(si>=0,hi-be,be-lo)*rnd(si,pw)],axis=-1)

def hull(a,step,sides,side):
 rows=round(abs(a[-1,0]-a[0,0])/step)+1
 x=np.linspace(a[0,0],a[-1,0],rows)[:,None];angle=np.arange(sides)[None,:]*2*np.pi/sides
 return skin(radial(a,x,angle,side))

def pods(src,a,side):
 import re
 sweep=float(re.search(r'B.PodSweep=([0-9.]+)',src).group(1));angle=np.arange(60)[None,:]*2*np.pi/60.;F=a[0,0];rear=a[-1,0];rows=round((F-rear)/3.5)+1
 first=F-sweep*(.5+.5*rnd(np.cos(angle if side>0 else np.pi-angle),.55))**1.3
 x=first+(rear-first)*np.linspace(0,1,rows)[:,None]
 p=radial(a,x,angle,side);out=[]
 for j in range(rows-1):
  for k in range(60):
   z=(k+1)%60;out.extend([(p[j,k],p[j,z],p[j+1,k]),(p[j+1,k],p[j,z],p[j+1,z])])
 return np.array(out)

def main():
 import re
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--teams',nargs='+',type=int,default=[0]);ap.add_argument('--out',type=Path,required=True);args=ap.parse_args()
 root=Path(__file__).resolve().parents[2];p=root/'target/driver-redesign-20261229';m=load_v15(p/'driver-crest-v17-anatomical.glb',None);proof=json.loads((p/'formula-v17-vertical-grip-final.json').read_text())['hands'];idx=m.names.index('head');hv=m.vertices[((m.joints==idx)*m.weights).sum(1)>.95];hv-=.5*(hv.max(0)+hv.min(0))
 rows=[]
 for team in args.teams:
  slot=2*team;src=(root/'ue/Source/RaceSpectator'/TEAM_FILES[team]).read_text()
  D=np.array(list(map(float,re.search(r'B.Cockpit=FVector\((.*?)\)',src).group(1).split(','))))
  _,parts=load_export(p/f'runtime-formula-cabin-partition-null/formula-fit-export.{slot:02}.bin');geo=parts[1]-D;g=TriangleHash(geo,5)
  pf=keys(src,'PillarFront')[0];pb=keys(src,'PillarBack')[0];front=.5*(pf+pb);air=np.array(list(map(float,re.search(r'B.AirRim=\{([^{}]+)\}',src).group(1).split(','))))
  rear=np.array([air[0],air[3]-7.5]);nose=keys(src,'NoseKeys');rail=keys(src,'RailKeys');pod=keys(src,'PodKeys')
  shapes={'rail':np.concatenate([hull(rail,4,28,s)-D for s in (-1,1)]),
          'pod':np.concatenate([pods(src,pod,s)-D for s in (-1,1)]),
          'nose':hull(nose,3.2,64,1)-D,
          'belt':np.concatenate([rod([-10,7*s,61],[10,5*s,35],2.3,9,.56) for s in (-1,1)]),
          'column':rod([50,0,49],[35,0,55],2.5,9,1.)}
  opts=[]
  for hx in (-14.,-10.):
   wx=hv[:,0]+hx+D[0];line=rear[1]+(front[1]-rear[1])*(wx-rear[0])/(front[0]-rear[0]);limit=float(np.min(line-hv[:,2])-D[2]);hz=min(67.,limit-1.)
   for tilt in (50.,55.):
    # Visual raised heel support from the source nose lower surface, and
    # above the candidate seated pelvis as modern single-seater ergonomics.
    try:
     H,_,_=pose(m,proof,head=(hx,0,hz),tilt=tilt,px=136,floor=28.)
     base=float(curve(nose,136.+D[0])[1]-D[2])+2.
     floor=max(base,H[2]-4.);px=136.
     H,ps,met=pose(m,proof,head=(hx,0,hz),tilt=tilt,px=px,floor=floor)
    except (ValueError,TypeError):continue
    v=deform_skin(m,ps);tri=v[m.triangles];pairs=g.intersection_pairs(tri);hit=geo[pairs[:,1]]
    # Fixed exterior forward of cabin should not be changed to fit legs.
    far=int(np.sum(hit[:,:,0].max(1)>=70))
    score=far*100+len(pairs)+sum(max(0,q['wrist']-45)*50 for q in met)
    opts.append((score,H,ps,met,hx,hz,tilt,px,floor,pairs,far,limit))
  if not opts:rows.append(dict(team=team,status='no reachable candidate'));continue
  _,H,ps,met,hx,hz,tilt,px,floor,pairs,far,limit=min(opts,key=lambda q:q[0])
  provenance=classify(geo,pairs,shapes)
  result=dict(team=team,slot=slot,centre= D.tolist(),head=[hx,0,hz],roll_line_max_cm=limit,approx_roll_margin_cm=limit-hz,tilt=tilt,px=px,floor=floor,H_cm=H.tolist(),metrics=met,hard_pairs=len(pairs),far_outer_pairs=far,provenance=provenance,pose={n:dict(rotation=a.tolist(),position=b.tolist()) for n,(a,b) in ps.items()})
  rows.append(result);print(TEAM_FILES[team],hx,hz,tilt,'H',H.round(2),'floor',floor,'far',far,'hard',len(pairs),provenance,flush=True)
 with args.out.open('x',encoding='utf8') as w:json.dump(dict(results=rows,limitations='actual source geometry, approximate roll-line source visual landmarks; no FIA homologation, no corrected runtime cabin'),w,indent=2)
if __name__=='__main__':main()

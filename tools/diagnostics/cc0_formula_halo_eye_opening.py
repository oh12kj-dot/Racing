"""Focused native Halo visual opening: preserve lower/front and rear mounting geometry.
Use measured adult optical origin; six degrees is a visual clearance target, NOT FIA CAD.
No simulation/verification of unchanged body or physics."""
from pathlib import Path
import sys,json,math,re,time,numpy as np
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference';sys.path.insert(0,str(p/'formula-team-origin-design'));sys.path.insert(0,'tools/diagnostics');from read_fto import read_fto;from road_v2_geometry import TriangleHash
sources=['MCL40','W17','RB22','SF26','FW48','VCARB03','AMR26','VF26','R26','A526','MAC26'];pre=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8').split('for deg in (-33,0,33):')[0]
def smooth(t):t=np.clip(t,0,1);return t*t*(3.-2*t)
def halo_params(name,D,H):
 text=Path(f'ue/Source/RaceSpectator/Formula{name}.h').read_text();arr=lambda k:np.array([[float(x) for x in a.split(',')] for a in re.findall(r'\{([^{}]+)\}',re.search(r'B\.'+k+r'=\{(.*?)\};',text,re.S).group(1))]);path=arr('HaloPath');front=arr('PillarFront');back=arr('PillarBack');fx=path[0,0]-D[0];fz=path[0,2]-D[2];rx=path[-1,0]-D[0];base=max(front[0,1],back[0,1])-D[2]+1.;zfull=fz-3.3-.4;V=H.reshape(-1,3);a=V[(abs(V[:,1])<=7)&(V[:,0]>=fx-6.)&(V[:,0]<=fx+3.)&(V[:,2]>=fz-3.3-.3)];assert len(a)>30
 lift=max(0.,float(np.max(77.4+np.tan(np.radians(6))*(a[:,0]-12)-a[:,2])));lift=math.ceil((lift+.1)*10)/10 if lift>0 else 0.;assert lift<=5.5
 def warp(V):
  V=V.copy();V[...,2]+=lift*smooth((V[...,0]-(rx+5))/(fx-7-(rx+5)))*smooth((V[...,2]-base)/(zfull-base));return V
 angle=lambda T:float(np.degrees(np.arctan2(T[:,2]-77.4,T[:,0]-12)).min());return lift,warp,angle(a),angle(warp(a)),fx,fz,rx,base
out=[]
for i,n in enumerate(sources):
 start=time.monotonic();slot=i*2;x=read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{slot:02d}.bin');D=x['D'];H=x['triangles'][x['kinds']==43];raw=np.array([v for k,v in x['raw'].values() if k==43]);lift,warp,old,new,fx,fz,rx,base=halo_params(n,D,raw);G=warp(H);hash=TriangleHash(G,3.);r=json.loads((q/f'team{i:02d}-full-angle-source-tilted.json').read_text());sys.argv=['diag','--slot',str(slot),'--wheel-x',str(r['wheel_x']),'--wheel-z',str(r['wheel_z']),'--elbow',str(r['elbow_pole_deg']),'--knee',str(r['knee_inward_deg']),'--foot-x',str(r['foot_x']),'--foot-z',str(r['foot_z'])];e={};exec(compile(pre,'halo','exec'),e);ns=e['ns'];ns['BASE']=ns['axis_rot']([0.,1.,0.],r['wheel_pitch']);wheel=e['wheel'];cases=[];lo=G.min((0,1));hi=G.max((0,1))
 for deg in (-66,-45,-33,0,33,45,66):
  pose,qr,_=e['team_pose'](deg);B=ns['baseActual']+ns['deform_skin'](ns['oldM'],pose)-ns['baseS'];C=ns['WHEEL'];V=np.concatenate([B[ns['keepv']],C+ns['approved']@qr.T,C+(ns['approved']@ns['M'].T)@qr.T]);T=V[ns['Fnew']];W=wheel@qr.T+C
  count=lambda A:len(hash.intersection_pairs(A[np.all(A.max(1)>=lo,1)&np.all(A.min(1)<=hi,1)]));cases.append([deg,count(T),count(W)])
 fixed=(raw[...,0]<=rx+5)|(raw[...,2]<=base);assert np.max(abs(warp(raw)[fixed]-raw[fixed]),initial=0.)<1e-10
 d={'team':n,'slot':slot,'before_deg':old,'after_deg':new,'lift_cm':lift,'cases':cases,'base_and_rear_fixed':True,'seconds':time.monotonic()-start};out.append(d);print(n,round(old,2),round(new,2),'lift',lift,'hard',sum(a+b for _,a,b in cases),'s',round(d['seconds'],1),flush=True)
 if any(a or b for _,a,b in cases):break
(p/'halo-eye-opening-native-candidate.json').write_text(json.dumps(out,indent=2));assert len(out)==11 and all(x['after_deg']>=6 and all(not a and not b for _,a,b in x['cases']) for x in out)

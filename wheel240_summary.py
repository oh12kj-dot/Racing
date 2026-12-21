
import ast,json,math,statistics
from pathlib import Path
spec=json.loads(Path('assets/vehicles/gt3_mesa.spec.json').read_text())
drive=spec['drivetrain'];engine=spec['engine'];tyre=spec['tyre'];curve=engine['torque_curve']
r=tyre['rear']['radius'];inertia=tyre.get('wheel_inertia_factor',.35)*spec['mass']['unsprung_kg_per_wheel']*r*r
ratio=drive['gear_ratios'][0]*drive['final_drive']; eff=drive.get('driveline_efficiency',.92)
def torque(rpm):
 if rpm<=curve[0][0]:return curve[0][1]
 for (x,y),(xx,yy)in zip(curve,curve[1:]):
  if rpm<=xx:return y+(rpm-x)*(yy-y)/(xx-x)
 return curve[-1][1]
def parse(s):
 k=s.strip().split(',',11)
 return k[1],int(k[2]),[*map(float,k[3:11])],ast.literal_eval('['+k[11]+']')
# columns 3..10: pre physics velocity/RPM, gear and previous actual pedal-th/br/cl, fuel, damage.
# radius is a CSV field before two wheel arrays; peel it from parsed nesting.
def data():
 logs={}
 lines=Path('wheel240.csv').read_text(encoding='utf-8-sig').splitlines()
 for text in lines:
  if not text.startswith('TRACE,'):continue
  a,b,c,state=parse(text)
  radius,left,right=state
  assert radius==r
  logs.setdefault(a,{})[b]=(*c,left,right)
 return logs
for wet,rows in data().items():
 print('wets',wet,'rows',len(rows))
 errs=[]
 for k in [24,31,36,40,47,48,53,56,57,58,59,60,61,64,80,100,120,180,236]:
  pre=rows[k-1];post=rows[k]
  v,rpm,oldgear,_,_,_,fuel,loss,L,R=pre
  vp,rpm1,g,th,br,cl,fuel1,loss1,Lp,Rp=post
  assert g==1 and fuel>0 and loss==0 and br==0 and max(rpm,rpm1)<engine['limiter_rpm'] and oldgear==1
  ax=(torque(rpm)*th-engine.get('engine_brake_torque',55)*(rpm/engine['max_rpm'])*(1-th))*(1-cl)*ratio*eff
  ax_inverse=sum((q[0]-p[0])*inertia*240 + q[2]*r + q[4]*q[7]*r for p,q in ((L,Lp),(R,Rp)))
  existing=th*max(y for x,y in curve)*ratio*eff/r
  tyre_reserve=sum(math.sqrt(max(0,q[5]**2-q[3]**2))for q in (Lp,Rp))
  proxy=max((q[0]*r-vp)/max(abs(vp),2.0) for q in (Lp,Rp))
  errs.append(abs(ax_inverse-ax))
  print('phys',k,'t',round(k/240,4),'drive/th/rpm/e',*[round(x,5)for x in (vp*3.6,th,rpm,1-cl)], 'N.m model/inverse',round(ax,6),round(ax_inverse,6),
    'Fx/full-cap-equivalent/remaining-circle (N)',*[round(x,3)for x in (Lp[2]+Rp[2],existing,tyre_reserve)],
    'slip-L/R/raw-proxy',*[round(x,6)for x in (Lp[1],Rp[1],proxy)],'max usage',round(max(Lp[6],Rp[6]),4))
 print('max inverse torque abs err Nm:',max(errs))

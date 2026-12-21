from pathlib import Path
import json,sys
from PIL import Image
import numpy as np
d=Path(sys.argv[1])
def slopes(f,real):
 a=np.array(Image.open(f).convert('RGB'),dtype=float);ch=a[:,:,0]-a[:,:,1] if real else a[:,:,2]-.5*(a[:,:,0]+a[:,:,1]);out={}
 for t in ([36,40,44] if real else [18,22,26]):
  out[t]=[]
  for side in ('left','right'):
   p=[]
   for v in np.linspace(.2,.8,11):
    x=round((90 if real else 495)+v*((223-90) if real else (666-495)))
    col=x if side=='left' else a.shape[1]-1-x
    s=np.convolve(ch[:,col-1:col+2].mean(1),np.ones(3)/3,'same')
    lo,hi=(226,263) if real else (462,530)
    q=np.flatnonzero(s[lo:hi]<t)
    if not len(q):continue
    if q[0]==0:continue
    p.append([x,lo+q[0]])
   if len(p)<10:
    out[t].append([len(p),None,None]);continue
   p=np.array(p);m,b=np.polyfit(p[:,0],p[:,1],1)
   out[t].append([len(p),round(np.degrees(np.arctan(m)),2),round(np.sqrt(np.mean((p[:,0]*m+b-p[:,1])**2)),3)])
 return out
source=Path('../racing-sol-road-metrology/whole-r8/cam_front_basis.jpg')
r={}
for tag,f,real in [('real',source,True),('stock',d/'stock/m3_cam_fascia_axis.png',False),('candidate',d/'candidate/m3_cam_fascia_axis.png',False)]:
 if f.exists():r[tag]=slopes(f,real)
print(json.dumps(r,indent=1)); (d/'brow_grade.json').write_text(json.dumps(r,indent=2))
if 'candidate' in r:
 for k,(fit0,fit1) in enumerate(zip(r['stock'][22],r['candidate'][22])):
  target=r['real'][40][0][1] # the left real datum; right-photo glare/registration is not an independent measurement
  assert fit1[0]>=10 and fit1[2]<1.8 and fit1[1]>0 and abs(fit1[1]-target)<.6*abs(fit0[1]-target),(target,fit0,fit1)
 print('Same native/car brow direction vs photo: both sides positive; predefined ≥40% angular-residual reduction. This gate does not assert a whole-car match.')


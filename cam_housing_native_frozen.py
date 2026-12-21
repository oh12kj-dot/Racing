from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01')
for n,src,outer,inner,lo,hi,th in [('real',Path('../racing-sol-road-metrology/whole-r8/cam_front_basis.jpg'),90,223,226,263,40),('old',D/'stock/m3_cam_fascia_axis.png',487,666,465,515,22),('new',D/'candidate/m3_cam_fascia_axis.png',495,666,467,518,22)]:
 a=np.array(Image.open(src).convert('RGB'),dtype=float);ch=a[:,:,0]-a[:,:,1] if n=='real' else a[:,:,2]-(a[:,:,0]+a[:,:,1])*.5
 for side in ('left','right'):
  pts=[]
  for fr in np.linspace(.2,.8,11):
   x=round(outer+(inner-outer)*fr)
   xx=x if side=='left' else a.shape[1]-1-x
   col=ch[:,xx-1:xx+2].mean(1);s=np.convolve(col,np.ones(3)/3,'same');q=np.where(s[lo:hi]<th)[0]
   if not len(q):continue
   y=lo+q[0];pts.append((x,y))
  pts=np.array(pts);m,b=np.polyfit(pts[:,0],pts[:,1],1);e=np.mean((np.polyval([m,b],pts[:,0])-pts[:,1])**2)**.5;print(n,side,np.round(np.rad2deg(np.arctan(m)),1),round(e,1),[(int(x),int(y)) for x,y in pts])

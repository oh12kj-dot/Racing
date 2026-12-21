from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01')
for n,src,outer,inner,lo,hi in [('truth',Path('../racing-sol-road-metrology/whole-r8/cam_front_basis.jpg'),90,223,226,260),('stock',D/'stock/m3_cam_fascia_axis.png',487,666,471,504),('cand',D/'candidate/m3_cam_fascia_axis.png',495,666,468,518)]:
 im=np.array(Image.open(src).convert('RGB'),dtype=float);s=im[:,:,0]-im[:,:,1] if n=='truth' else im[:,:,2]-.5*(im[:,:,0]+im[:,:,1])
 pts=[]
 for frac in np.linspace(.2,.8,11):
  x=int(round(outer+(inner-outer)*frac)); col=s[:,x-1:x+2].mean(1);smooth=np.convolve(col,np.ones(3)/3,'same');diff=smooth[3:]-smooth[:-3];y=np.argmin(diff[lo:hi])+lo+1
  pts.append((x,y))
 pts=np.array(pts);m,b=np.polyfit(pts[:,0],pts[:,1],1);err=np.mean((np.polyval([m,b],pts[:,0])-pts[:,1])**2)**.5
 print(n,'upper edge', [(int(x),int(y)) for x,y in pts],round(np.rad2deg(np.arctan(m)),2),round(err,2))


import numpy as np
from pathlib import Path
from PIL import Image
d=Path('native-mc-arch-from-523-01')
for tag,cx,cy in [('front_angle',808,676),('rear_angle',1188,672)]:
 a=np.asarray(Image.open(d/'candidate'/('m3_mc_wheelhouse_'+tag+'.png')).convert('RGB'),dtype=float)
 g=[]
 for x in range(cx-12,cx+13,2):
  p=np.median(a[:,x-1:x+2,:],axis=1)
  y=next(i for i in range(305,390) if max(p[i])<20)
  tire=next(i for i in range(y+3,415) if p[i,0]>34 and p[i,0]>p[i,1]+1)
  g.append((y,tire,100*(tire-y)/(2*(cy-tire))))
 print(tag,'black lip, visible tread, gap/observed vertical tyre diameter',np.round([np.min(g,0),np.max(g,0)],2).tolist())
for x0 in [192,532]:
 a=np.asarray(Image.open('../racing-sol-road-metrology/whole-r8/mc_side_basis.jpg').convert('RGB'),dtype=float);g=[]
 for x in range(x0-3,x0+4):
  p=np.median(a[:,x-1:x+2,:],axis=1).mean(1); lip=next(i for i in range(104,115) if p[i]<45)
  tire=next(i for i in range(lip+2,122) if p[i]>29)
  g.append((lip,tire,100*(tire-lip)/(2*(156-tire))))
 print(x0, np.round([np.min(g,0),np.max(g,0)],2).tolist())

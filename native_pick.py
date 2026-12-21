from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import numpy as np,sys
O=Path('native-nonzr-8e5a-01')
def plate(arm,k,box,out):
 p=O/arm/('m3_'+k+'.png')
 v=Image.open(p).convert('RGB').crop(box);v.thumbnail(out)
 ar=np.asarray(v)/255.;v=Image.fromarray((np.clip(ar**.45,0,1)*255).astype(np.uint8))
 d=ImageDraw.Draw(v)
 for x in range(0,v.width,50):d.line((x,0,x,6),fill='yellow');d.text((x,3),str(x),fill='yellow')
 for y in range(50,v.height,50):d.line((0,y,6,y),fill='yellow');d.text((0,y),str(y),fill='yellow')
 v.save(O/f'x-{arm}-{k}.jpg',quality=84)
for arm in ('stock','candidate'):
 for k,b,wh in [('cam_fascia_axis',(0,0,1920,1080),(548,310)),('db_side_registered',(330,265,1590,930),(568,300)),('db_driver_side_dials',(600,500,1320,1040),(400,300)),('mc_passenger_seated',(85,90,765,790),(350,300))]:
  if (O/arm/f'm3_{k}.png').exists():plate(arm,k,b,wh)

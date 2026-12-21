from pathlib import Path
import json,sys
from PIL import Image
import numpy as np
def evaluate(d):
 res={}
 for tag,cx,cy,rx,ry in [('mc_wheelhouse_front_angle',202,169,47,51),('mc_wheelhouse_rear_angle',297,168,45,49)]:
  a=np.asarray(Image.open(d/('m3_'+tag+'.png')).convert('RGB'),dtype=np.int16)
  assert a.shape==(1080,1920,3)
  # Axle picture coordinates from native frame 1030 measured BEFORE the new binary existed.
  y,x=np.ogrid[:1080,:1920];dx=(x/4-cx)/rx;dy=(y/4-cy)/ry;s=dx**2+dy**2
  face=(s<.865**2)&(s>.36**2)&(dy<-.34)
  chrome=(s<.15**2); test=(a[:,:,1]-a[:,:,0]>35)&(a[:,:,2]-a[:,:,0]>35)&(abs(a[:,:,1]-a[:,:,2])<28)&(a[:,:,1]>65)
  # Unchanged paint patch exercises chroma detection, not the aperture itself.
  paint=a[4*(cy-86):4*(cy-80),4*(cx-6):4*(cx+6),:]
  ptest=(paint[:,:,1]-paint[:,:,0]>35)&(paint[:,:,2]-paint[:,:,0]>35)&(abs(paint[:,:,1]-paint[:,:,2])<28)
  r= {'roi_px':int(face.sum()),'cyan_px':int(test[face].sum()),'cyan_fraction':round(float(test[face].mean()),5),'fender_control':round(float(ptest.mean()),5),'hub_cyan_fraction':round(float(test[chrome].mean()),5)}
  res[tag]=r
 return res
if __name__=='__main__':
 stock=evaluate(Path(sys.argv[1]));print(json.dumps(stock,indent=2))
 if len(sys.argv)>2:
  after=evaluate(Path(sys.argv[2]));print(json.dumps(after,indent=2))
  for k,x in stock.items():
   y=after[k];assert x['cyan_fraction']>.20 and y['cyan_fraction']<.15*x['cyan_fraction'],(k,'residual cyan paint behind spokes')
   assert x['fender_control']>.8 and y['fender_control']>.8 and max(x['hub_cyan_fraction'],y['hub_cyan_fraction'])<.05,(k,'lost exposure/paint or bad registration')
  print('Focused upper-spoke cyan masks pass. Still inspect outer arch shape and the two new steering views manually.')

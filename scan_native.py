from pathlib import Path
from PIL import Image,ImageOps,ImageDraw
import numpy as np
D=Path('native-nonzr-8e5a-01'); q=Path('../racing-sol-road-metrology')
keys=['db_passenger_seated','db_driver_side_dials','db_side_registered','mc_passenger_seated','mc_hero_registered','mc_wheelhouse_front_angle','cam_fascia_axis','cam_hero_held']
for k in keys:
 canvas=Image.new('RGB',(440,256))
 for j,arm in enumerate(['stock','candidate']):
  a=Image.open(D/arm/f'm3_{k}.png').convert('RGB').resize((440,248))
  if 'side_reg' in k: b=a.crop((65,63,365,200))
  elif 'dials' in k: b=a.crop((100,115,330,228))
  elif 'mc_pass' in k: b=a.crop((10,65,218,200))
  elif 'db_pass' in k: b=a.crop((20,60,280,215))
  else: b=a
  b=Image.fromarray((255*(np.asarray(b)/255.)**.68).astype(np.uint8))
  b.thumbnail((440,127));canvas.paste(b,((440-b.width)//2,j*128))
 canvas.save(D/f'pair-{k}.jpg',quality=79)

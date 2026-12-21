from pathlib import Path
from PIL import Image
import numpy as np
D=Path('native-nonzr-8e5a-01'); ks=['mc_wheelhouse_front_angle','mc_wheelhouse_rear_angle','mc_passenger_seated','db_driver_side_dials']
for k in ks:
 img=lambda arm:np.array(Image.open(D/arm/f'm3_{k}.png').convert('RGB'),dtype=np.int16)
 a,b=img('stock'),img('candidate'); print(k,'changed by >15',np.sum(np.abs(a-b).max(2)>15))
 if 'front_angle' in k:
  for x,y in [(206,122),(212,129),(184,131),(168,139),(181,119),(199,130),(202,146),(196,84)]:
   print(x,y,a[y*4,x*4],b[y*4,x*4])

import sys
from pathlib import Path
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
import summary
from compare_data import read
import numpy as np
for seed in (1,4,1812594824):
 d=read(Path(f'../race-dynamics-review-20261212/inward-{seed}.csv'))
 mask=(d['sec']>10)&(d['run']==0)&(d['pit']==0)&(d['v']>25)&(d['edge']>.7)&(np.abs(d['kappa'])<.002)&(d['leadgap']>6)&(d['leadgap']<19)&(d['leadrel']>2.5)&(d['brake']<.05)
 h=np.histogram(d['s'][mask],bins=np.arange(0,4250,100))
 print(seed,[(i*100,int(n)) for i,n in enumerate(h[0]) if n>15])


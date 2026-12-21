from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
d=read(p/'align3spin-swept1-37.csv')
for t in [276,277,278,279,279.2,279.35,279.45,279.5,279.55,279.6,279.65,280.,281.]:
 i=np.searchsorted(d['sec'][:,0],t)
 print(t,[(j+1,*[round(d[k][i,j],3) for k in ('s','t','v','heading','brake','throttle')],round(float((d['s'][i+1,j]-d['s'][i-1,j])/.1),2),round(float((d['t'][i+1,j]-d['t'][i-1,j])/.1),2)) for j in (14,19,22)])

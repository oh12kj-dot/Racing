from pathlib import Path
import sys,numpy as np
p=Path(__file__).parent
sys.path.insert(0,str(p.parent/'drive-audit-20261211'))
from compare_data import read
d=read(p.parent/'race-passing-20261212'/'queueonly-37.csv')
for t in [357,357.5,358,358.25,358.5,359,359.25,359.5,359.7,360,361,362]:
 k=np.searchsorted(d['sec'][:,0],t)
 print(t,[(j+1,*(round(float(d[z][k,j]),2) for z in ('s','t','v','heading','brake','throttle','edge','leadgap'))) for j in [1,5,7]])

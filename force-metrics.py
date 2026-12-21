from pathlib import Path
from collections import defaultdict
import numpy as np,sys,json
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
for arm in ('stock','settled'):
    p=Path(f'forces-{arm}.csv')
    if not p.with_suffix('.hits').exists():
        print(arm,'pending');continue
    d=read(p)
    pair=defaultdict(list)
    for line in p.with_suffix('.err').read_text().splitlines():
        if not line.startswith('CONTACT '):continue
        _,n,i,j,s,t,depth,dv,f=line.split()
        sec=int(n)/240.-2.0
        k=np.searchsorted(d['sec'][:,0],sec)
        if k>=len(d['sec']):continue
        i,j=int(i)-1,int(j)-1
        active=(d['lap'][k,[i,j]]>=1)&(d['lap'][k,[i,j]]<=5)&(d['run'][k,[i,j]]==0)
        if not np.all(active):continue
        arr=pair[i+1,j+1]
        if len(arr)==0 or sec-arr[-1][1]>2.0:
            arr.append([sec,sec,float(s),0.,0.,0.,0.])
        e=arr[-1]; e[1]=sec; e[3]=max(e[3],float(f));e[4]+=float(f)/240.0;e[5]=max(e[5],float(dv));e[6]=max(e[6],float(depth))
    groups=[(k,e) for k,gs in pair.items() for e in gs]
    report={'events':len(groups),'over_force':{t:sum(e[3]>=t for _,e in groups) for t in (1000,3000,5000,10000,20000)},'over_impulse':{t:sum(e[4]>=t for _,e in groups) for t in (30,100,250,500,1000)},'total_impulse':sum(e[4] for _,e in groups),'total_in_look_pair':sum(e[4] for k,e in groups if e[0]>208.6 and 12 in k),'late':sorted((round(e[0],3),k,round(e[2],1),round(e[3],1),round(e[4],1),round(e[5],2),round(e[6],3)) for k,e in groups if e[0]>208.6)}
    print(arm,json.dumps(report),flush=True)

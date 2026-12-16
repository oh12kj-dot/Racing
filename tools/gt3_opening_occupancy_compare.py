"""Matched opening review of one opt-in with unchanged steering ownership."""
import csv, argparse, math
from pathlib import Path

def read(path):
    return {(int(x['tick'])+120,int(x['car'])):x for x in csv.DictReader(Path(path).open())}

def summary(a,b,car=2):
    common=sorted(set(a)&set(b))
    print('common',len(common),'ident physical',all(a[k]==b[k] for k in common))
    print('first diff',next((k for k in common if a[k]!=b[k]),None))
    def compare(t,c):
        x,y=a[t,c],b[t,c]
        return tuple(tuple(z[k] for k in ('s','t','v','target','br','th','steer','restriction','safe','hit')) for z in [x,y])
    for t,c in common:
        if c==car and 816<=t<=1056 and (t%24==0 or t in (840,900,924,948)):
            print(t,compare(t,c))
    for data in (a,b):
        subset=[q for (t,c),q in data.items() if c==car and 828<=t<=960]
        others=[q for (t,c),q in data.items() if 828<=t<=1080]
        print('actuator window',car,'max br',max(float(q['br']) for q in subset),
              'speed min',min(float(q['v']) for q in subset),
              'point9 above 50kN',sum(float(q['hit'])>=50000 for q in others),
              'outside centre samples',sum(float(q['paint'])<0. for q in others))
if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('baseline');p.add_argument('test');p.add_argument('--car',type=int,default=2);a=p.parse_args()
    summary(read(a.baseline),read(a.test),a.car)


from pathlib import Path
import csv,math,sys
from collections import defaultdict
for f in map(Path,sys.argv[1:]):
    traces=defaultdict(dict); forces=defaultdict(list)
    for r in csv.DictReader(f.open()):
        try:
            t=float(r['sec']); i=int(r['car'])+1
            if not 600<=t<=606.8 or i not in (14,20,22):continue
            traces[t][i]=(float(r['s']),float(r['t']),float(r['v']),float(r['heading']),float(r['brake']),float(r['throttle']))
        except (TypeError,ValueError):continue
    for l in f.with_suffix('.err').open():
        z=l.split()
        if len(z)!=9 or z[0]!='CONTACT':continue
        try:k,i,j=map(int,z[1:4]); t=k/240-2; force=float(z[-1])
        except ValueError:continue
        if 600<=t<=606.8:forces[i,j].append((k,force))
    print(f.name)
    for lo,hi in [(600.6,601.5),(601.5,603),(603,604.5),(604.5,606.5)]:
        a=[(t,*g[20],g[14][0]-g[20][0],g[14][1]-g[20][1],g[20][0]-g[22][0]) for t,g in sorted(traces.items()) if all(i in g for i in (14,20,22)) and lo<=t<hi]
        if a:
            mn=min(a,key=lambda z:z[7]); b=max(a,key=lambda z:z[5])
            print('window',lo,hi,'min longitudinal center gap:',round(mn[7],3),'lateral',round(mn[8],3),'time',mn[0],'rear min',round(min(z[9] for z in a),3),'max brake',b[5])
    for pair,g in forces.items():
        blocks=[]
        for k,f in g:
            if not blocks or k>blocks[-1][-1][0]+1:blocks.append([])
            blocks[-1].append((k,f))
        print(pair,'force-positive ticks',len(g),'duration',round(len(g)/240,3),'impulse',round(sum(x[1] for x in g)/240,1),'peak',round(max(x[1] for x in g)/1000,1),'max continuous duration',round(max(map(len,blocks))/240,3))

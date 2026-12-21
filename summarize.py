from pathlib import Path
import collections as C, re, statistics as S
from sys import argv

for p in [Path(x) for x in argv[1:]]:
    try: lines=p.read_text(encoding='utf-8-sig').splitlines()
    except UnicodeDecodeError: lines=p.read_text(encoding='utf-16').splitlines()
    d=[]; s=[]
    for ln in lines:
        dm=re.search(r'TEAMDECISION car=(\d+) lap=(\d+) reason=(\w+) now=(\S+) wait=(\S+)',ln)
        if dm: d.append((int(dm[1]),int(dm[2]),str(dm[3]),float(dm[4]),float(dm[5])))
        sm=re.search(r'GT3STOP car=(\d+) lap=(\d+) service=(\d+) wait=(\d+) total=(\d+) forced=(\S+)',ln)
        if sm: s.append((*(int(x) for x in sm.groups()[:5]),sm[6]=='true'))
    finished=[x for x in lines if 'GT3RESULT ' in x]
    print(p.name, 'decisions',len(d), ', '.join(f'{lap}:{reason} {count}' for (lap,reason),count in sorted(C.Counter((r[1],r[2]) for r in d).items())),flush=True)
    print(' stops:',len(s), 'by lap',dict(sorted(C.Counter(r[1] for r in s).items())),flush=True)
    if s:
        print(' wait median/max',round(S.median(r[3] for r in s)/60,2),round(max(r[3] for r in s)/60,2),
              ' total median/max',round(S.median(r[4] for r in s)/60,2),round(max(r[4] for r in s)/60,2),flush=True)
    print(*finished,sep='\n',flush=True)

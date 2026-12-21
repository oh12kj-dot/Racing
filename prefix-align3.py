from pathlib import Path
import csv
from itertools import zip_longest
d=Path(__file__).resolve().parent
stock=d.parent/'race-passing-20261212'
for seed in (1,4,1812594824,37):
    a=stock/f'queueonly-{seed}.csv'; b=d/f'align3-{seed}.csv'
    if not b.exists(): continue
    low=None; last=None
    for old,new in zip(a.open(),b.open()):
        if old!=new:
            low=(old.strip(),new.strip());break
        last=new
    print(seed,'first divergence',low,'latest exact',last.strip() if last else None,flush=True)


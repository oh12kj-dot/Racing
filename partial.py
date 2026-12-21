import sys,json
from pathlib import Path
import numpy as np
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import events
from compare_data import read
from itertools import combinations
seeds=(1,4,1812594824)
L=float(json.loads(Path('assets/tracks/aoyama_ring.frames.json').read_text())['length'])
for seed in seeds:
 for arm in sys.argv[2:]:
  p=(Path('../race-dynamics-review-20261212')/f'inward-{seed}.csv') if arm=='installed' else Path(f'{arm}-{seed}.csv')
  if not p.exists(): continue
  key=Path('__part.csv')
  cap=float(sys.argv[1])
  with p.open() as f,key.open('w') as g:
   g.write(next(f))
   for l in f:
    if not l.endswith('\n') or float(l.split(',',2)[1])>cap:break
    g.write(l)
  d=read(key)
  off=d['edge']<-.5
  print(seed,arm,'secs',d['sec'][-1,0],'deep_episode',int(np.sum(off[1:] & ~off[:-1])),'net_p',len(events(d,laps=5)),flush=True)

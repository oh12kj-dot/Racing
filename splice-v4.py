from pathlib import Path
import json,sys
from itertools import zip_longest
p=Path(__file__).parent
src=p.parent/'eight-queue-20261212/baseline-4.csv'; suffix=p/'tactile-absolute-v4-8-4.csv'; merged=p/'tactile-absolute-v4-spliced-8-4.csv'
base=src.open('rb'); trial=suffix.open('rb')
hdr=next(trial); first=next(trial)
start=int(first.split(b',')[0])
prefix=equal=0; fail=last=None
with merged.open('wb') as out:
 out.write(hdr)
 next(base)
 for x in base:
  t=int(x.split(b',')[0])
  if t>=start:break
  out.write(x);prefix+=1
 for y in [first]:
  out.write(y)
  if x!=y:fail=(x,y)
  else:equal+=1
 for x,y in zip_longest(base,trial):
  if y is None or not y.endswith(b'\n'):break
  if fail is None:
   if x!=y:fail=(x or b"baseline-ended",y)
   else:equal+=1
  out.write(y);last=y.split(b',')[1]
print('inferred baseline rows before t514:',prefix,'exact overlapping records before first actuation:',equal,'last:',last)
if fail:print('first divergence:',fail[0].decode().strip(),fail[1].decode().strip())
if suffix.with_suffix('.hits').exists():
 q=json.load(src.with_suffix('.hits').open())
 w=json.load(suffix.with_suffix('.hits').open())
 merged.with_suffix('.hits').write_text(json.dumps([x for x in q if x[0]<(start-120)/60]+w))
 merged.with_suffix('.log').write_bytes(suffix.with_suffix('.log').read_bytes())


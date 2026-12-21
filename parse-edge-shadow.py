import json,re,sys
from pathlib import Path
for p in map(Path,sys.argv[1:]):
 txt=p.read_text()
 print(p.name)
 for m in re.finditer(r'EDGE_SHADOW (\d+) (\d+) (.*?)(?=\r?\n(?:EDGE_SHADOW|$))',txt,re.S):
  k=int(m[1]); a=' '.join(m[3].split()); base=dict(re.findall(r'\b(s|t|v|psi|yr|body|target_t|target_v|steer|brake|throttle|avail|path|req|mode|lead)=([^ ]+)',a))
  s=float(base['s'])
  if not 1350<=s<=1570:continue
  if k%12 and base['body'] and float(base['body'])>0.05:continue
  arr={key: json.loads(v) for key,v in re.findall(r'(grip|ahead0|ahead20|ahead45)=([\[\]0-9. ,e+-]+)',a)}
  c=re.search(r'peer=Some\((\[[^]]+\])',a)
  if c:arr['peer']=json.loads(c[1])
  print(round(k/60-2,2), *(base[q] for q in ('s','t','v','body','target_t','target_v','path','req','mode','steer','brake','avail')),
    *([q,*[round(a,3)for a in arr.get(q,[])]]for q in ['ahead0','ahead20','ahead45','grip','peer']))

from pathlib import Path
import json
from pre_admission import load
lines=Path('target/exp/wetAdmissionPeer.err').read_text(encoding='utf8').splitlines()
d={}
for key,mark in [('attack_23','contract,3363,1638.486'),('other_attack_5','contract,2714,1634.465')]:
 line=next(l for l in lines if l.startswith(mark))
 v,f,c=load(line)
 d[key]={'values':v,'frames':f.tolist(),'cars':c}
Path('tools/fixtures/gt3_wet_pre_admission_547197.json').write_text(json.dumps(d,separators=(',',':')),encoding='utf8')

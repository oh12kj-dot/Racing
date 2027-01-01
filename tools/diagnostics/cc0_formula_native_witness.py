from pathlib import Path
import numpy as np,sys,json,re,struct,functools
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference'
sys.path.insert(0,str(p/'formula-team-origin-design'));from read_fto import read_fto
h=Path('ue/Source/RaceSpectator/FormulaTeamRBProof.h').read_text(encoding='utf8')
def arr(n):return list(map(int,re.findall(r'\d+',re.search(r'constexpr uint32 '+n+r'\[\]=\{(.*?)\};',h,re.S).group(1))))
fnv=lambda b:functools.reduce(lambda a,x:((a^x)*0x100000001b3)&0xffffffffffffffff,b,0xcbf29ce484222325)
specs={0:(arr('MCLRemovable'),'d08ec99b3968d806'),4:(arr('Removable')+arr('PreviewAdditional'),'27333952cf921e6a'),6:(arr('SFRemovable'),'1f366bd3bf53fc77'),20:(arr('MACRemovable'),'5b5b8065221bf7ba')}
for f in q.glob('team*-extended-manifest.json'):
 d=json.loads(f.read_text());slot=d['meta'][0]['slot'];roots=np.frombuffer((q/(d['stem']+'-extended-roots.fcr')).read_bytes(),dtype='<u4',offset=8).tolist();specs[slot]=(roots,d['meta'][0]['hash'])
assert len(specs)==11
for slot,(roots,expected) in sorted(specs.items()):
 x=read_fto(p/f'runtime-formula-team-origin-native/formula-team-origin-export.{slot:02d}.bin');b=b''.join(struct.pack('<IH9d',r,x['raw'][r][0],*x['raw'][r][1].ravel()) for r in roots)
 actual=f'{fnv(b):016x}';assert actual==expected,(slot,actual,expected)
 (q/f'team{slot//2:02d}-native-witness.fco').write_bytes(b);print(slot,len(roots),actual)
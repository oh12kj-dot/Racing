from pathlib import Path
import sys
from public_roster_preview import assess,profiles,summary
from roster_perceived_preview import read as snap
sys.path.insert(0,str(Path('../gt3-closed-20261212').resolve()))
from genuine_pass import read,events
path=Path('wave-public-control.txt')
profiles_by,stock=profiles(path)
fs=snap(path)
events_found=events(read(path.with_suffix('.csv')),8)
print('Measured passes',events_found)
# Existing genuinely separated, near equal-speed parallel cases independently
# selected from delayed view at current tick. Avoid comparing hypothetical path
# agreement to itself: the objective lane labels use only recorded geometry.
examined=[0,0]; hits=[0,0]; rows=[]
for sec,ego,peer in events_found:
 if not 13<=sec<=65: continue
 for tick in range(round((sec+2)*60)-36,round((sec+2)*60)+1,6):
    if (tick,ego) not in profiles_by or ego not in fs.get(tick,{}):continue
    f=fs[tick][ego]
    if peer not in f or abs(f[ego]['t']-f[peer]['t'])<2.65:continue
    result=summary(assess(ego,f,profiles_by[tick,ego],(0.,))[0.],ego)
    examined[0]+=1
    if (ego,peer) in result[2] or (peer,ego) in result[2]:
        rows.append((round(tick/60-2,2),ego,peer,result))
        hits[0]+=1
for tick,scene in sorted(fs.items()):
 if tick%15 or not 540<=tick<=1500 or examined[1]>=80:continue
 for ego,f in scene.items():
    if (tick,ego) not in profiles_by: continue
    o=f.get(ego)
    if o is None:continue
    valid=[i for i,p in f.items() if i!=ego and abs(p['ds'])<5. and 2.7<abs(o['t']-p['t'])<3.7 and abs(o['sd']-p['sd'])<.6]
    if not valid:continue
    result=summary(assess(ego,f,profiles_by[tick,ego],(0.,))[0.],ego)
    examined[1]+=len(valid)
    for peer in valid:
        if (ego,peer) in result[2] or (peer,ego) in result[2]:
            rows.append((round(tick/60-2,2),ego,peer,result))
            hits[1]+=1
print('Separated sustained-pass / close parallel samples and projected warning counts',examined,hits)
for r in rows[:12]:print(r)

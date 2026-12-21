from collections import defaultdict
from pathlib import Path
import json, statistics, sys
data=defaultdict(dict)
for path in sys.argv[1:]:
    for line in Path(path).read_text(encoding='utf-8-sig').splitlines():
        fields=line.split(' ',2)
        if len(fields)!=3 or not fields[0].isdigit():continue
        seed,arm,payload=fields
        data[arm][seed]=json.loads(payload)
s=data['installed']
add=('finish','dnf','hits','deep','off','spin','passes_clean','passes_top12','passes_genuine','follow_pair_s','side_pair_s','offset_pair_s')
def aggregate(m):
    return {**{k:round(sum(arm[k] for arm in m.values()),3) for k in add},
      'mean_active_kmh':round(statistics.mean(arm['mean_active_kmh'] for arm in m.values()),3),
      'median_finish_s':statistics.median(arm['median'] for arm in m.values())}
report={}
for arm,metrics in data.items():
    if arm=='installed':continue
    if set(metrics)!=set(s):continue
    sv,av=aggregate(s),aggregate(metrics)
    pace={}
    for seed,m in metrics.items():
        old=s[seed]['finish_times']; new=m['finish_times']
        pace[seed]=round(statistics.median(new[i]-old[i] for i in old.keys()&new.keys()),3)
    checks={
       'no loss of finishers in any tested seed':all(m['finish']>=s[seed]['finish'] for seed,m in metrics.items()),
       'no net contact increase, seed increase at most two':av['hits']<=sv['hits'] and all(m['hits']<=s[seed]['hits']+2 for seed,m in metrics.items()),
       'no net deep departure increase, seed increase at most three':av['deep']<=sv['deep'] and all(m['deep']<=s[seed]['deep']+3 for seed,m in metrics.items()),
       'no average active speed loss over 1 km/h, matched pace stable per seed':av['mean_active_kmh']>=sv['mean_active_kmh']-1 and max(pace.values())<=5,
       'clean and top 12 passes preserved':av['passes_clean']>=sv['passes_clean'] and av['passes_top12']>=sv['passes_top12'],
       'material and visible: more clean passes or sustained nearby lateral battles without more following':(av['passes_clean']>=sv['passes_clean']+2 or (av['side_pair_s']>=sv['side_pair_s']*1.03 and av['follow_pair_s']<sv['follow_pair_s']) or (av['outside_signal'] if 'outside_signal' in av else False)),
    }
    report[arm]={'baseline':sv,'candidate':av,'paired_median_finish_delta':pace,'checks':checks,'passes_all':all(checks.values())}
print(json.dumps(report, indent=2))

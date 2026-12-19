import csv,sys,statistics
def p95(v): v=sorted(v); return v[max(int(len(v)*0.95)-1,0)]
for p in sys.argv[1:]:
    rows=[r for r in csv.DictReader(open(p)) if float(r['race_s'])>10 and r['paused']=='0' and r['waiting']=='0']
    out=[]
    for k in ('wall_ms','game_ms','render_ms','gpu_ms'):
        v=[float(r[k]) for r in rows]; out.append(f'{k} p50 {statistics.median(v):.2f} p95 {p95(v):.2f}')
    print(p.split('scratchpad')[-1][:30],'n',len(rows),' | '.join(out))

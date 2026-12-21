import csv, json, pathlib, re
root=pathlib.Path(__file__).parent
base=root.parent.parent/'astra-driving-audit-1213'/'target'
def metrics(file,log,laps):
    counts={k:0 for k in ('contact_s','off_track_s','slow_s','queue_s')}
    finals={}
    with file.open(encoding='utf-8',newline='') as f:
        for z in csv.reader(f):
            if z[0]=='tick':
                i={key:x for x,key in enumerate(z)}
                continue
            car=int(z[2]); lap=int(z[4]); t=float(z[1]); state=int(z[i['run']]); pit=int(z[i['pit']]); v=float(z[7])
            finals[car]=(lap,state,int(z[i['stops']]))
            if t<15 or state or pit or lap>laps:continue
            counts['contact_s']+=float(z[i['force_n']])>0
            counts['off_track_s']+=float(z[i['body_out_m']])>0
            counts['slow_s']+=abs(v)<2
            counts['queue_s']+=abs(v)<16.667 and int(z[i['lead']])>=0 and 0<=float(z[i['leadgap']])<20
    m=re.search(r'sec=(\d+\.\d+) passed=(\d+)',log.read_text(encoding='ascii'))
    assert m and len(finals)==24, (file,len(finals))
    return dict(finish=sum(x[0]>laps for x in finals.values()), pits={n:sum(x[2]==n for x in finals.values()) for n in (0,1,2)}, seconds=float(m[1]), passes=int(m[2]), **{k:round(n/20,2) for k,n in counts.items()})
for k in ['42','d1812594824','w1812594824','w42']:
    laps=5 if k=='42' else 8
    a=metrics(base/f'k_{k}.csv',base/f'k_{k}.txt',laps)
    b=metrics(root/f'{k}.csv',root/f'{k}.log',laps)
    print(json.dumps({'case':k,'current':a,'candidate':b},ensure_ascii=True))

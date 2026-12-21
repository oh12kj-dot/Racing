"""Compare matched Race Spectator drive_review traces. Python 3 stdlib only.

The legacy CSV does NOT prove lane availability, flag status or loaded wheel
positions. A geometric opportunity is reported separately from a v2 native
certificate. Optional fields native_open, yellow, loaded_out are explicit
capabilities; absent fields produce null rather than a positive result.
"""
import argparse, collections as C, csv, hashlib, itertools as I, json, math, re
from pathlib import Path
from statistics import median

HZ=60
MARKS=(100,200,280,350,460,600,900)
WIDTH={'F':2.0,'G':2.05,'W':2.05,'R':1.90}
LENGTH={'F':5.50,'G':4.70,'W':4.70,'R':4.50}
REQ={'tick','car','lap','s','t','v','heading','th','br','pit','profile','hit','paint','attack','restriction','safe'}


def delta(a,b,L):
    return (b-a+L/2)%L-L/2


def pct(xs,q):
    if not xs:return None
    x=sorted(xs);j=(len(x)-1)*q;k=int(j)
    return x[k]+(x[min(k+1,len(x)-1)]-x[k])*(j-k)


def manifest_log(p):
    x=p.with_suffix('.log').read_text(encoding='utf-8').splitlines()
    last=next((a for a in reversed(x) if a.startswith('m=')),None)
    finish=x[-1].startswith('order ')
    if not (last and finish):raise ValueError(f'No terminal summary: {p}')
    m=dict(re.findall(r'(\w+)=(\S+)',last))
    pits=re.search(r'pits (\[[^\]]*\])',x[-1]); stops=re.search(r'stops (\[[^\]]*\])',x[-1])
    if int(m['chk'])+int(m['dnf'])!=24: raise ValueError(f'Trace ended before classification: {p}')
    m.update({k:int(m[k]) for k in ('seed','chk','dnf','bad','passes','hard','spin')})
    m['service_lap']=json.loads(pits[1]) if pits else None
    m['service_count']=json.loads(stops[1]) if stops else None
    m['launch_native']=next((a for a in x if a.startswith('launch ') and a.endswith('kmh=100')),None)
    return m


def analyze(p,L):
    m=manifest_log(p); variant=m['m'][0]; mode=m['m']; width=WIDTH[variant]; length=LENGTH[variant]
    inferred_grid=[]; train=[]; prev_train={}; platform=C.Counter(); open_rows=[]; witnessed={}; route_records=[]
    occupancy={z:{'present':0,'two':0,'three':0} for z in MARKS}
    blocked_counts=C.Counter(); observed_counts=C.Counter(); classified_swaps=[]; launch={}; started={}; motion={}; release={}; held=C.Counter(); last={}; pairs={}; hits=[]
    first=None; dt=None; prev=None; active=0; drawn=0; next_h=0; next_w=0; fastslow=0
    with p.open(newline='') as f:
        reader=csv.DictReader(f); fs=set(reader.fieldnames)
        if not REQ<=fs:raise ValueError(f'Missing fields {REQ-fs} in {p}')
        native='native_open' in fs; flags='yellow' in fs; loaded='loaded_out' in fs
        for tick,group in I.groupby(reader,key=lambda x:int(x['tick'])):
            rs={}
            for x in group:
                for k in ('car','lap','pit'): x[k]=int(x[k])
                for k in ('s','t','v','heading','th','br','profile','hit','paint','safe'): x[k]=float(x[k])
                rs[x['car']]=x
            if first is None: first=tick;inferred_grid=list(rs)
            elif dt is None:dt=tick-prev
            elif tick-prev!=dt:raise ValueError(f'Nonuniform interval @ {tick}: {p}')
            prev=tick
            for cid,x in rs.items():
                if 'track_length_m' in fs and abs(float(x['track_length_m'])-L)>1e-3:raise ValueError(f"Wrong track length for {p}: {x['track_length_m']}")
                y=last.get(cid)
                for threshold,out in ((.1,started),(2,motion),(100,launch)):
                    if y and cid not in out and y['v']<threshold<=x['v']:
                        out[cid]=(tick-dt*(x['v']-threshold)/(x['v']-y['v']))/HZ
                if y and tick<=HZ and cid not in release and x['th']>=.10 and x['br']<.20 and (y['th']<.10 or y['br']>=.20):
                    release[cid]=tick/HZ if y['br']>=.20 or y['th']>=x['th'] else (tick-dt*(x['th']-.10)/(x['th']-y['th']))/HZ
                if cid not in launch and tick<=25*HZ:
                    hl=float(x.get('vehicle_length',length))/2; hw=float(x.get('vehicle_width',width))/2
                    if any(j['car']!=cid and not j['pit'] and 0<delta(x['s'],j['s'],L)<hl+float(j.get('vehicle_length',length))/2+max(1.5,x['v']/3.6*.5) and abs(x['t']-j['t'])<hw+float(j.get('vehicle_width',width))/2 for j in rs.values()): held[cid]+=1
                if y and x['lap'] in (0,1) and tick<45*HZ:
                    for z,bucket in occupancy.items():
                        if not (0<x['s'] and y['s']<z<=x['s'] and x['s']-y['s']<100):continue
                        peers=[j['t'] for j in rs.values() if abs(delta(x['s'],j['s'],L))<=length and j['paint']>=0 and not j['pit']]
                        spaced=[]
                        for t in sorted(peers):
                            if not spaced or t-spaced[-1]>=width:spaced.append(t)
                        bucket['present']+=1
                        bucket['two']+=len(spaced)>=2
                        bucket['three']+=len(spaced)>=3
                if loaded and not x['pit']:next_w+=int(float(x['loaded_out'])>0)
                if tick>45*HZ and not x['pit'] and x['profile']>110 and x['v']<60:fastslow+=1
                if x['hit']>0:hits.append((tick,cid,x['hit']/1000,x['s'],x['t']))
            if tick>10*HZ:
                rs_items=list(rs.items())
                for ia,(aid,a) in enumerate(rs_items):
                    for bid,b in rs_items[ia+1:]:
                        if a['lap']!=b['lap'] or a['pit'] or b['pit']:continue
                        g=delta(a['s'],b['s'],L)
                        if abs(g)>30:continue
                        pk=(aid,bid) if aid<bid else (bid,aid); sign=1 if ((g<0)==(aid==pk[0])) else -1
                        q=pairs.setdefault(pk,[0,0,0,tick])
                        if tick-q[3]>dt:q[:3]=[0,0,0]
                        q[3]=tick
                        if sign!=q[1]:q[1]=sign;q[2]=tick
                        if q[0] and q[0]!=q[1] and tick-q[2]>=HZ:
                            if abs(g)>=2:
                                kind='start' if q[2]<45*HZ else 'track'
                                if flags and (a['yellow']=='1' or b['yellow']=='1'):kind='yellow'
                                i,j=pk[::sign]
                                classified_swaps.append((q[2]/HZ,i,j,kind,round(a['s'],1)));q[0]=q[1]
                        if not q[0] and tick-q[2]>=HZ:q[0]=q[1]
            capable=[]
            if tick>45*HZ:
                eligible=[r for r in rs.values() if not r['pit'] and 0<=r['v']<80 and r['profile']>100 and abs(r['heading'])<.35]
                for h in eligible:
                    seq=[e for e in eligible if abs(e['t']-h['t'])<2 and -27<delta(h['s'],e['s'],L)<=0]
                    if len(seq)<3 or not 50<=median([e['v'] for e in seq])<80:continue
                    capable.append(h['car'])
                    if flags and h['yellow']=='1':continue
                    # Straight static vehicle occupancy, centered in a lateral
                    # interval supported by the current trace, not asserted open.
                    blockers=[e for e in rs.values() if e['car']!=h['car'] and not e['pit']]
                    road_half=h['paint']+abs(h['t'])
                    xlate=[h['t']+d*(width+.25) for d in (-1,1)]
                    indicative=any(abs(t)+width/2+.15<=road_half and not any(-12<delta(h['s'],a['s'],L)<45 and abs(a['t']-t)<width+.25 for a in blockers) for t in xlate)
                    observed_counts['adjacent_empty']+=indicative
                    is_native=native and h['native_open']=='1'
                    if is_native:open_rows.append((tick,h['car'],h['s']))
                    if is_native and h['car'] not in witnessed:witnessed[h['car']]=(tick,h['s'])
                    if indicative: route_records.append((tick,h['car'],round(h['s'],1),h['restriction'],h['attack']))
                    if not native:continue
                    blocked_counts['certified_heads']+=is_native
                for cid,(beg,s) in list(witnessed.items()):
                    x=rs.get(cid)
                    if not x or x['pit'] or tick-beg>12*HZ:
                        blocked_counts['certified_no_release_or_censored']+=1;witnessed.pop(cid);continue
                    if x['th']>=.45 and x['br']<=.05 and x['v']>=80:
                        blocked_counts['certified_releases']+=1
                        platform['latency_sum']+=(tick-beg)/HZ;witnessed.pop(cid)
            # Fleet time has no duplicated overlapping queue references.
            if capable:
                if train and train[-1][1]+dt==tick:train[-1][1]=tick
                else:train.append([tick,tick])
            last=rs
    if not dt:raise ValueError(f'No sample period: {p}')
    time=dt/HZ
    durations=[(b-a+dt)/HZ for a,b in train]
    grip=[e for e in hits if e[2]>50]
    to100=[launch[k] for k in inferred_grid if k in launch]
    moving=[b-motion[k] for k,b in launch.items() if k in motion and b>=motion[k]]
    qtiles=lambda v: [pct(v,x) for x in (.25,.5,.75)]
    cohort={}
    for name,ids in [('low_ahead_exposure',[k for k in launch if held[k]*time<.4]),('geometric_headway_exposure_ge_0p4',[k for k in launch if held[k]*time>=.4]),('front8',[k for k in launch if inferred_grid.index(k)<8]),('middle8',[k for k in launch if 8<=inferred_grid.index(k)<16]),('back8',[k for k in launch if inferred_grid.index(k)>=16])]:
        cohort[name]={'n':len(ids),'green_to_100_p25_p50_p75':qtiles([launch[k] for k in ids]),'visible_motion_0p1_to_100_p25_p50_p75':qtiles([launch[k]-started[k] for k in ids if k in started]),'green_to_detected_pedal_p25_p50_p75':qtiles([release[k] for k in ids if k in release]),'green_to_visible_motion_0p1_p25_p50_p75':qtiles([started[k] for k in ids if k in started])}
    return {
      'config':{'mode':mode,'seed':m['seed'],'step':dt,'track_m':L,'flags_known':flags,'native_route_cert_known':native,'loaded_wheel_known':loaded},
      'input_sha256':hashlib.sha256(p.read_bytes()).hexdigest(),
      'launch':{'grid_cars':len(inferred_grid),'hits_100':len(to100),'green_to_100_median_s':pct(to100,.5),'green_to_100_p90_s':pct(to100,.9),'2_to_100_median_s':pct(moving,.5),'native_aggregate':m['launch_native'],'by_car_s':launch,'green_to_motion_p25_p50_p75':qtiles(list(started.values())),'green_to_detected_pedal_p25_p50_p75':qtiles(list(release.values())),'green_to_100_p25_p50_p75':qtiles(to100),'2_to_100_p25_p50_p75':qtiles(moving),'cohorts':cohort,'headway_note':'Geometric same-corridor proximity count only, not a certified speed constraint. First pedal threshold and .1km/h are sampled response/motion, not the configured reaction timer.'},
      'opening_station_crossings':occupancy,
      'passes':{'stable_local_physical':len(classified_swaps),'categories':dict(C.Counter(x[3] for x in classified_swaps)),'state_completion':m['passes'],'events':classified_swaps},
      'queue':{'fleet_total_s':sum(durations),'fleet_longest_s':max(durations,default=0),'intervals_s':[[a/HZ,b/HZ] for a,b in train],'fast_profile_below_60_car_s_at_sample_rate':fastslow*time,'empty_adjacent_head_car_s_not_certificate':observed_counts['adjacent_empty']*time,'observed_witnesses':route_records[:100],'certified_head_car_s':blocked_counts['certified_heads']*time if native else None,'certified_release_mean_s':platform['latency_sum']/max(1,blocked_counts['certified_releases']) if native and blocked_counts['certified_releases'] else None,'certified_no_release_or_censored':blocked_counts['certified_no_release_or_censored'] if native else None},
      'edge':{'loaded_wheel_out_car_s':next_w*time if loaded else None,'paint_center_car_s_full_tick':float(m['centreOff'])},
      'incident':{'yaw_episodes':m['spin'],'force_over_50kN_full_tick_car_samples':m['hard'],'peak_kN_full_tick':float(m['peak']),'sampled_contact_rows':len(hits)},
      'finish':{'classified_finish':m['chk'],'dnf':m['dnf'],'invalid':m['bad'],'winner_green_s':float(m['win']),'stops':m['service_count'],'service_lap':m['service_lap']},
    }


def compare(a,b):
    if a['config']!=b['config']:raise ValueError(f'Not identical simulation preset/sample capabilities: {a["config"]} vs {b["config"]}')
    keys={'launch':['green_to_100_median_s','green_to_100_p90_s','2_to_100_median_s'],'passes':['stable_local_physical','state_completion'],'queue':['fleet_total_s','fleet_longest_s','fast_profile_below_60_car_s_at_sample_rate','empty_adjacent_head_car_s_not_certificate','certified_head_car_s','certified_release_mean_s'],'edge':['loaded_wheel_out_car_s','paint_center_car_s_full_tick'],'incident':['yaw_episodes','force_over_50kN_full_tick_car_samples','peak_kN_full_tick'],'finish':['classified_finish','dnf','invalid','winner_green_s']}
    return {f'{p}.{k}':(a[p][k],b[p][k],None if None in (a[p][k],b[p][k]) else round(b[p][k]-a[p][k],4)) for p,ks in keys.items() for k in ks}


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--track-m',type=float,required=True)
    p.add_argument('--trace',action='append',type=Path,default=[])
    p.add_argument('--pair',nargs=2,action='append',type=Path,default=[]);p.add_argument('--output',type=Path,required=True)
    o=p.parse_args();out={};cache={}
    def get(x):
        if x not in cache:cache[x]=analyze(x,o.track_m)
        return cache[x]
    for x in o.trace:out[x.name]=get(x)
    for a,b in o.pair:out[f'{a.name}->{b.name}']={'delta':compare(get(a),get(b)),'base':get(a),'candidate':get(b)}
    o.output.write_text(json.dumps(out,indent=2),encoding='utf-8')
    for k,r in out.items():
        if 'delta' in r:print(k,r['delta'])
        else:print(k,r['config'],{p:r[p][k] for p,k in [('launch','green_to_100_median_s'),('passes','stable_local_physical'),('queue','fleet_total_s'),('edge','loaded_wheel_out_car_s'),('finish','classified_finish')]})
if __name__=='__main__':main()

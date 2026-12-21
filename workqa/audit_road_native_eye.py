import collections,csv,math,sys
from pathlib import Path
folder=Path(sys.argv[1])
must={
 42:{'abort_42_6':(6,2429,7),'pass_42_14':(14,2679,12)},
 66231:{'pass_66231_9':(9,2341,7),'pass_66231_13':(13,2553,11),'abort_66231_13':(13,9649,6)}
}
for seed,cases in must.items():
 p=folder/f'witness-{seed}-capture'
 observations={}
 for suffix in ['native','eyes','axles']:
  with Path(f'{p}.{suffix}.csv').open(newline='') as f:
   rows=csv.DictReader(f)
   out=collections.defaultdict(list)
   for row in rows:
    assert None not in row and all(x is not None for x in row.values()),(seed,suffix,rows.line_num)
    out[(row['case'],int(row['world_raw']))].append(row)
   observations[suffix]=out
 for tag,(ego,entered,opp) in cases.items():
  seq=[v[0] for (q,t),v in observations['native'].items() if q==tag]
  target=[r for r in seq if 1200.<float(r['self_s'])<1260.]
  pre=[r for r in seq if 1150.<float(r['self_s'])<1200.]
  assert target and pre,(seed,tag)
  act=[r for r in seq if r['phase']=='Attack' and int(r['phase_tick'])==entered and int(r['opponent'])==opp]
  assert act,(seed,tag,entered,opp)
  for r in target+pre:
   t=int(r['world_raw']);assert int(r['car'])==ego
   assert r['complete']=='true' and r['raw_complete']=='true',(seed,tag,t,r['raw_issue'])
   assert (int(r['eye_actors']),int(r['raw_actors']))==(23,23),(seed,tag,t)
   rows=observations['eyes'][(tag,t)]
   assert len(rows)==46 and len({(v['stream'],v['peer']) for v in rows})==46,(seed,tag,t)
   assert {x['axle'] for x in observations['axles'][(tag,t)]}=={'front','rear'}
  r0=act[0]
  probe=[r for r in seq if math.isfinite(float(r['preview_s']))]
  assert probe,(seed,tag,'no winning native horizon')
  print(f'{seed} {tag}: {len(seq)} native ticks, {len(target)+len(pre)} full pre-s1260 pairs, first observed raw {r0["world_raw"]}, lookahead winners {len(probe)}')
  print('  native move:', {k:r0[k] for k in ('decision_tick','sample_tick','age','self_s','opponent','reaction_s','smoothed_target_t','clamped_aim_t','controller_actual_t','preview_k')})

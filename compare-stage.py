import pathlib,re,sys,math,statistics
cases=['gt3-dry-1812594824','gt3-dry-3','gt3-wet-42']
for case in cases:
 print(case)
 for dir in ('pit-release-audit-1214/snapshot','pit-team-strategy-v3-1214'):
  p=pathlib.Path('build')/dir/(case+'.log')
  sl=p.read_text().splitlines()
  a=sorted(int(m.group(1))/60 for l in sl if (m:=re.search(r'^GT3STOP .*\bwait=(\d+)',l)))
  tail=[t for t in sl if t.startswith('GT3RESULT')]
  print(dir, len(a), (tuple(round(x,3) for x in [statistics.median(a),a[math.ceil(.95*len(a))-1],a[-1]]) if a else None),
        sum(1 for t in sl if t.startswith('PITCONTACT')), *(tail or ['pending']))

"""Full steering source candidate from measured pelvis/rim collision. Heights are
real wheel center locations; the adult and exact measured wheel are unchanged."""
from pathlib import Path
import numpy as np,json,sys,time,collections
p=Path('target/driver-redesign-20261229');q=p/'hand-posing-axis-corrected/real-grip-reference'
sys.path[:0]=[str(p/'formula-team-origin-design'),'tools/diagnostics'];from road_v2_geometry import TriangleHash
pre=Path('tools/diagnostics/cc0_formula_team_rb_cavity_screen.py').read_text(encoding='utf8').split('for deg in (-33,0,33):')[0]
specs={}
for f in q.glob('team*-extended-manifest.json'):
 m=json.loads(f.read_text());r=json.loads((q/m['source']).read_text());specs[r['slot']]=r
for sp,rfile in [(0,'team00-operator-cavity-ancestry-w39.50-z56.80-e5.0-k6.0-screen.json'),(4,'rb-operator-cavity-ancestry-knee4-screen.json'),(6,'team03-operator-cavity-ancestry-w39.50-z56.80-e5.0-k6.0-screen.json'),(20,'team10-operator-cavity-ancestry-w39.50-z56.80-e5.0-k6.0-screen.json')]:specs[sp]=json.loads((q/rfile).read_text())
slots=[int(s) for s in sys.argv[1:]] or list(range(0,22,2))
for sp in slots:
 r=specs[sp];wx=38. if sp in (0,6) else r['wheel_x'];z=59.5;pitch=-32. if sp==4 else -25.;el=r.get('elbow_pole_deg',20.);k=r.get('knee_inward_deg',4.);fx=r.get('foot_x',0.);fz=r.get('foot_z',0.);sys.argv=['diag','--slot',str(sp),'--wheel-x',str(wx),'--wheel-z',str(z),'--elbow',str(el),'--knee',str(k),'--foot-x',str(fx),'--foot-z',str(fz)]
 env={};exec(compile(pre,'cavity','exec'),env);ns=env['ns'];ns['BASE']=ns['axis_rot']([0.,1.,0.],pitch);G=env['G'];parents=env['parents'];raw=env['raw'];hx=env['hx'];hz=env['hz'];wheel=env['wheel'];loG=G.min(1);hiG=G.max(1);roots=set();rows=[];startt=time.monotonic();pose_data={}
 for deg in(-66,-45,-33,0,33,45,66):
  pose,qr,arms=env['team_pose'](deg);B=ns['baseActual']+ns['deform_skin'](ns['oldM'],pose)-ns['baseS'];H=ns['WHEEL'];V=np.concatenate([B[ns['keepv']],H+ns['approved']@qr.T,H+(ns['approved']@ns['M'].T)@qr.T]);T=V[ns['Fnew']];W=wheel@qr.T+H;pose_data[deg]=(T,W)
  row={'angle':deg,'elbow_max':max(v['elbow_deg'] for v in arms.values())}
  for label,A in [('body',T),('wheel',W)]:
   ii=np.flatnonzero(np.all(hiG>=A.min((0,1)),1)&np.all(loG<=A.max((0,1)),1));pa=TriangleHash(G[ii],3.).intersection_pairs(A);hit=ii[pa[:,1]];roots.update(map(int,parents[hit]));row[label]=hit
  nh=T[:len(ns['F0'])];ii=np.flatnonzero(np.all(nh.max(1)>=W.min((0,1)),1)&np.all(nh.min(1)<=W.max((0,1)),1));row['nonhand']=len(TriangleHash(W,3.).intersection_pairs(nh[ii]));rows.append(row)
 allowed={10,11,13,20,21,30,31,34,35,46};rem=[];protected=[]
 for root in sorted(roots):
  kind,t=raw[root];reason=kind not in allowed
  if not reason and kind not in (11,13):
   ch=G[parents==root];pts=np.unique(np.round(np.concatenate([t,t.mean(0)[None],ch.reshape(-1,3),ch.mean(1)]),5),axis=0)
   for v in pts:
    hh=hx.vertical_hits(v[0],v[2]);hh=hh[hh*np.sign(v[1])>=0];outer=max(abs(hh),default=-1.);zz=hz.vertical_hits(v[0],v[1]);bottom=min(zz,default=1e9)
    if (outer>=0 and abs(v[1])>=outer-.05) or (bottom<1e8 and v[2]<=bottom+.05):reason=True;break
  if reason:protected.append({'root':root,'kind':int(kind)})
  else:rem.append(root)
 remaining=[]
 for row in rows:
  d={'angle':row['angle'],'elbow_max':row['elbow_max'],'nonhand':row['nonhand']}
  for label in ('body','wheel'):
   ids=row[label];ii=ids[~np.isin(parents[ids],rem)];d[label]=dict(collections.Counter(map(int,env['kind'][ii])))
  remaining.append(d)
 out={'slot':sp,'wheel_x':wx,'wheel_z':z,'wheel_pitch':pitch,'elbow_pole_deg':el,'knee_inward_deg':k,'foot_x':fx,'foot_z':fz,'removable_roots':rem,'protected_roots':protected,'remaining':remaining,'seconds':time.monotonic()-startt}
 (q/f'team{sp//2:02d}-full-angle-source-tilted.json').write_text(json.dumps(out,indent=2))
 print(sp,'roots',len(rem),'protected',len(protected),'remaining',[(v['angle'],v['body'],v['wheel'],v['nonhand'])for v in remaining],round(out['seconds'],1),flush=True)
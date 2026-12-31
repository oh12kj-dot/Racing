"""Source measurement of V14 rigid boot contact under the Stage1 pedal pivot.
No UE or physics rerun; compare planted heel/ankle solution against old rigid hinge."""
import json,math,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'tools/diagnostics'))
from driver_fit_geometry import load_glb,buffer
p=Path("target/driver-redesign-20261229");d,b=load_glb(p/'driver-crest-v14.glb')
boots={0:[],1:[]}
for pr in d['meshes'][0]['primitives']:
 if d['materials'][pr['material']]['name'].startswith('Boot_'):
  for x,y,z in buffer(d,b,pr['attributes']['POSITION']): boots[0 if z<0 else 1].append((x*100,y*100))

pivot=(83.6,-20.1);ankle=(61.,-16.);floor=-22.45
# Actual pad rear extremum is -0.86cm (stud ends); +0.04cm clearance
# instead of the old V14 boot horizon at -0.7409cm (0.1191cm overlap).
target_plane=-.90

rot=lambda p,a:(p[0]*math.cos(a)+p[1]*math.sin(a),-p[0]*math.sin(a)+p[1]*math.cos(a))
def rotate_at(v,q,a):
 x,z=rot((v[0]-q[0],v[1]-q[1]),a);return (x+q[0],z+q[1])
out={}
for index,(side,limit) in enumerate([('brake',15),('gas',23)]):
 boot=set(boots[index]);heel=[(x,z) for x,z in boot if x<=73.];restmax=target_plane;restheel=min(z for x,z in heel)-floor
 rows=[];last=(0,0,0)
 for step in range(25):
  A=math.radians(step*limit/24);c=math.cos(A);s=math.sin(A)
  old=[rotate_at(v,pivot,A) for v in heel];old_gap=min(z for x,z in old)-floor
  old_max=max(z for x,z in old)-floor
  best=None
  for k in [-(5.0 if side=="brake" else 4.5)*(step/24.)*4]:
   F=math.radians(k*.25)
   vv=[rotate_at(v,ankle,F) for v in boot];hh=[rotate_at(v,ankle,F) for v in heel]
   # Maintain heel gap measured at rest; toe sole must stay above original floor.
   dz=max(floor+restheel-min(z for x,z in hh),-23.+.12-min(z for x,z in vv))
   maxx=max((x-pivot[0])*c-(z+dz-pivot[1])*s for x,z in vv)
   dx=(restmax-maxx)/c
   heel_gap=min(z+dz-floor for x,z in hh)
   minz=min(z for x,z in hh);minheelx=min(x+dx for x,z in hh if z<=minz+.12);maxheelx=max(x+dx for x,z in hh if z<=minz+.12)
   contact=[((x+dx-pivot[0])*c-(z+dz-pivot[1])*s,(x+dx-pivot[0])*s+(z+dz-pivot[1])*c) for x,z in vv]
   zcontact=[z for x,z in contact if x>=restmax-.15]
   if not zcontact or minheelx<49 or maxheelx>73 or not any(2<=z<=9.6 for z in zcontact) or heel_gap>.65:continue
   target=math.degrees(A)*.58
   score=abs(dx)*.6+max(0,heel_gap-restheel)*2+abs(math.degrees(F)-target)*.04+abs(math.degrees(F)-last[0])*.03
   if best is None or score<best[0]:best=(score,(math.degrees(F),dx,dz),heel_gap, minheelx,maxheelx,min(zcontact),max(zcontact))
  if best is not None:last=best[1]
  rows.append({'input':step/24,'press_deg':math.degrees(A),'old_heel_gap_cm':old_gap,'old_heel_top_cm':old_max,'candidate':best[1] if best else None,'heel_gap_cm':best[2] if best else None,'heel_x_range':best[3:5] if best else None,'contact_z_range':best[5:7] if best else None})
 out[side]=rows
(p/'stage2-pedal-source-heel.json').write_text(json.dumps({'rest_heel_cm':restheel,'rest_toe_plane_x_cm':restmax,'rows':out},indent=2))
for side,rows in out.items():print(side,'missing',sum(r['candidate'] is None for r in rows),'old full',rows[-1]['old_heel_gap_cm'],'candidate full',rows[-1])

assert all(r['candidate'] is not None for rows in out.values() for r in rows)
header='// V14 boot mesh/seat floor/pedal plane; 25 measured pressure samples per physical side.\nstatic constexpr double FootCurve[2][25][3]={\n'
for rows in out.values():
 header+='    {\n'+''.join('        {%.8f,%.8f,%.8f},\n'%tuple(r['candidate']) for r in rows)+'    },\n'
header+='};\n'
Path('ue/Source/RaceSpectator/HumanDriverFootCurve.inl').write_text(header,encoding='utf8')
# Validate linear time interpolation between the measured input anchors.
fine={}
for index,(side,limit) in enumerate([('brake',15),('gas',23)]):
 boot=set(boots[index]);heel=[(x,z) for x,z in boot if x<=73.]
 restmax=target_plane;restheel=min(z for x,z in heel)-floor
 rows=out[side];err=[];heelg=[];sole=[]
 for i in range(241):
  u=i/10.;k=min(23,int(u));t=u-k
  f,dx,dz=[(1-t)*x+t*y for x,y in zip(rows[k]['candidate'],rows[k+1]['candidate'])]
  A=math.radians(limit*i/240);c,s=math.cos(A),math.sin(A)
  q=[rotate_at(v,ankle,math.radians(f)) for v in boot]
  h=[rotate_at(v,ankle,math.radians(f)) for v in heel]
  err.append(max((x+dx-pivot[0])*c-(z+dz-pivot[1])*s for x,z in q)-restmax)
  heelg.append(min(z+dz-floor for x,z in h))
  sole.append(min(z+dz+23. for x,z in q))
 fine[side]={'points':len(err),'max_toe_plane_err_cm':max(abs(x) for x in err),'min_heel_gap_cm':min(heelg),'max_heel_gap_cm':max(heelg),'min_sole_floor_gap_cm':min(sole)}
 assert max(abs(x) for x in err)<.03 and .1<=min(heelg)<=max(heelg)<=.4 and min(sole)>.10
(p/'stage2-pedal-heel-interpolation.json').write_text(json.dumps(fine,indent=2));print(json.dumps(fine))
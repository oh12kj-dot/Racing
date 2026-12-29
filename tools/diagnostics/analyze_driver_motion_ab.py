"""Focused A/B recorded pose evidence; no simulation rerun.
Uses actual emitted A/B motion CSV and exact per-event UE contact reports.
"""
import argparse,csv,json,math,re,statistics
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('run',type=Path);p.add_argument('out',type=Path);p.add_argument('--baseline-run',type=Path);a=p.parse_args();base=a.baseline_run or a.run
scale=math.degrees(.5)*8.4
clamp=lambda d:max(-53.,min(53.,d))
def motion(path,mode):
 rows=[r for r in csv.DictReader(path.open(encoding='utf-8-sig')) if int(r['mode'])==mode]
 def val(r,k):return float(r[k])
 exact=[r for r in rows if abs(float(r['alpha']))<1e-6 and int(r['steer_valid'])==1]
 e=[abs(val(r,'wheel_command_deg')-clamp(clamp(val(r,'steer_input')*scale)+(.25*val(r,'surface') if mode==2 else 0.))) for r in exact]
 # At actual sampled whole frames, compare command to the *current* input
 # and its intended mechanical limit. No claim of a fitted delay without coverage.
 tracks={}
 for r in rows:
  if int(r['car'])!=1 or int(r['steer_valid'])!=1:continue
  f=int(r['frame']);old=tracks.get(f)
  if old is None or val(r,'alpha')<val(old,'alpha'):tracks[f]=r
 lag=[]
 for j in range(9):
  errors=[]
  for f,r in tracks.items():
   if val(r,'alpha')>.18 or f-j not in tracks:continue
   older=tracks[f-j]
   if val(older,'alpha')>.18 or abs(val(r,'steer_input')*scale)>=53 or abs(val(older,'steer_input')*scale)>=53:continue
   errors.append(abs(val(r,'wheel_command_deg')-val(older,'steer_input')*scale))
  if errors:lag.append({'lag_frames':j,'samples':len(errors),'mean_abs_error_deg':statistics.mean(errors)})
 return {'rows':len(rows),'valid_input_rows':sum(int(r['steer_valid'])==1 for r in rows),'whole_valid':len(exact),
  'whole_input_abs_error_mean_deg':statistics.mean(e) if e else None,'whole_input_abs_error_max_deg':max(e,default=None),
  'actuator_limit_saturated_rows':sum(int(r['steer_valid']) and abs(float(r['steer_input'])*scale)>53 for r in rows),
  'max_wheel_render_error_deg':max((val(r,'wheel_render_error_deg') for r in rows),default=None),'max_hand_error_cm':max((val(r,'hand_error_cm') for r in rows),default=None),
  'max_head_yaw_deg':max((abs(val(r,'yaw')) for r in rows),default=None),
  'max_braking_cue_deg':max((abs(val(r,'actual_pitch')) for r in rows if val(r,'gx')< -3),default=None),
  'max_accel_cue_deg':max((abs(val(r,'actual_pitch')) for r in rows if val(r,'gx')>3),default=None),
  'max_lateral_roll_deg':max((abs(val(r,'actual_roll')) for r in rows),default=None),
  'max_rough_surface':max((abs(val(r,'surface')) for r in rows),default=None),'rough_rows':sum(abs(val(r,'surface'))>.001 for r in rows),
  'paddle_peak_by_side':{str(k):max((val(r,'pull') for r in rows if int(r['paddle_side'])==k),default=None) for k in (0,1)},
  'lag_fit_diagnostic':lag}
def event_report(label):
 f=(base if label.startswith('b-') else a.run)/f'cockpit.txt.{label}'
 if not f.exists():return {'missing':True}
 t=f.read_text(encoding='utf-8-sig',errors='replace')
 return {'pedal_surfaces':[s for s in t.splitlines() if s.startswith('human_v2_pedal_surface car=1 ')],**{k:next((s for s in t.splitlines() if s.startswith(k+' car=1 ')),None) for k in ('human_v2','human_v2_pedals','human_v2_paddle','human_v2_net','human_v2_cushion','human_v2_cabin_tri','human_v2_pose','human_v2_motion','human_v2_motion_axes','human_v2_nearplane')}}
report={'input_scale_deg':scale,'wheel_limit_deg':53.,'baseline':motion(base/'cockpit.txt.b-after.motion.csv',1),'new':motion(a.run/'cockpit.txt.n-after.motion.csv',2),
 'events':{m+'-'+k:event_report(m+'-'+k) for m in 'bn' for k in ('7','turn','up','down','brake','kerb','after')}}
log=(a.run/'runtime.log').read_text(encoding='utf8',errors='replace')
report['event_log']=[s for s in log.splitlines() if 'SIMAPP driver motion event' in s]
if base!=a.run:
 report['baseline_event_log']=[s for s in (base/'runtime.log').read_text(encoding='utf8',errors='replace').splitlines() if 'SIMAPP driver motion event' in s]
report['pose_rejections_in_log']=[s for s in log.splitlines() if 'adult driver pose rejected' in s]
a.out.write_text(json.dumps(report,indent=2),encoding='utf8');print(json.dumps({k:report[k] for k in ('baseline','new','event_log','pose_rejections_in_log')},indent=2))

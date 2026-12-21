from pathlib import Path
import subprocess,difflib
D=Path('crates/sim-driver/src')
parts=[]
for stem in ['driver','interaction']:
 p=D/(stem+'.rs')
 old=subprocess.check_output(['git','show','c8706f04:'+p.as_posix()]).decode()
 cur=p.read_text(encoding='utf8')
 if stem=='driver':
  cur=cur.replace('            let r = crate::interaction::assess_with_grid(\n','            crate::interaction::assess_with_grid(\n')
  a='            );\n            if (240..=560).contains(&obs.sim_tick) {'
  b='            r\n        };\n        // Telemetry only'
  assert cur.count(a)==cur.count(b)==1
  cur=cur[:cur.index(a)]+ '            )\n        };\n        // Telemetry only'+cur[cur.index(b)+len(b):]
 else:
  a='    /// Diagnostic only. Forecast old assignments, not a controller input.'
  b="    /// The ego's predicted lateral position at the station"
  assert cur.count(a)==cur.count(b)==1
  cur=cur[:cur.index(a)]+cur[cur.index(b):]
 assert 'grid_trace' not in cur
 parts += difflib.unified_diff(old.splitlines(True),cur.splitlines(True),'a/'+p.as_posix(),'b/'+p.as_posix())
Path('target/non_torque_hold_forecast.patch').write_bytes(''.join(parts).encode())

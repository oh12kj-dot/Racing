from pathlib import Path
import subprocess, difflib
p=Path(__file__).parent
name='crates/sim-driver/src/driver.rs'
before=subprocess.check_output(['git','show',f'HEAD:{name}'],cwd=p).decode()
after=(p/name).read_text(encoding='utf8')
lo=after.index('        // Scratch replay: positive stop margin')
hi=after.index('        // Front-lock release (docs/phase-4-lock-release.md):',lo)
mark='        // Front-lock release (docs/phase-4-lock-release.md):'
block=after[lo:hi]
n=block.index('                let gap = c.ds - own_long - lead_long;')
m=block.index('                // At a small gap',n)
old='''                let end_lat = d_lat + 0.60*(c.t_dot - own_lat_v);
                let lat_gap = if d_lat*end_lat <= 0.0 { 0.0 } else { d_lat.abs().min(end_lat.abs()) };
                if lat_gap > own_lat + lead_lat + 0.25 {
                    continue;
                }
                let gap = c.ds - own_long - lead_long;
'''
block=block[:n]+old+block[m:]
block=block.replace('                let room = (gap', '                let v_lead = c.s_dot.max(0.0);\n                let room = (gap',1)
safe=before.replace(mark,block+mark)
patch='diff --git a/'+name+' b/'+name+'\n'+''.join(difflib.unified_diff(before.splitlines(keepends=True),safe.splitlines(keepends=True),fromfile='a/'+name,tofile='b/'+name))
(p/'spin-timed-fixture.patch').write_bytes(patch.encode())

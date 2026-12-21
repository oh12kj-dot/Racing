from pathlib import Path
import subprocess, difflib
p=Path(__file__).parent
name='crates/sim-driver/src/driver.rs'
before=subprocess.check_output(['git','show',f'HEAD:{name}'],cwd=p).decode()
after=(p/name).read_text(encoding='utf8')
lo=after.index('        // Scratch replay: positive stop margin')
hi=after.index('        // Front-lock release (docs/phase-4-lock-release.md):',lo)
mark='        // Front-lock release (docs/phase-4-lock-release.md):'
assert before.count(mark)==1
block=after[lo:hi]
safe=before.replace(mark,block+mark)
patch='diff --git a/'+name+' b/'+name+'\n'+''.join(difflib.unified_diff(before.splitlines(keepends=True),safe.splitlines(keepends=True),fromfile='a/'+name,tofile='b/'+name))
(p/'spin-road2-opt-experiment.patch').write_bytes(patch.encode())


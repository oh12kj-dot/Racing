from pathlib import Path
p=Path('pair-replay.py')
src=Path('../race-passing-20261212/expanded_probe.py').read_text()
target='            assert lib.sim_race_step(p,3)==0 and lib.sim_race_clock(p,C.byref(r))==0'
assert src.count(target)==1
# Same exact physics/grouping, omit stat export before checkpoint.
src=src.replace(target,'''            stride=60 if r.tick < 60*516 else 3
            assert lib.sim_race_step(p,stride)==0 and lib.sim_race_clock(p,C.byref(r))==0
            if r.tick < 60*516: continue''')
p.write_text(src,encoding='utf-8',newline='\n')

import os, pathlib, subprocess, concurrent.futures
root=pathlib.Path.cwd()
test=max((root/"build/target/release/deps").glob("sim_session-*.exe"), key=lambda p:p.stat().st_mtime)
jobs=[("gt3-dry",0,0),("gt3-wet",1,0),("formula-dry",0,1)]
def run(job):
 name,wet,f=job
 env=dict(os.environ,GT3_PIT_SEED="42",GT3_PIT_WET=str(wet),GT3_PIT_FORMULA=str(f),GT3_PIT_LAPS="8")
 with (root/"build"/f"{name}-42.log").open("w") as log:
  return name,subprocess.run([str(test),"gt3_pit_timing_matrix","--ignored","--nocapture"],env=env,stdout=log,stderr=subprocess.STDOUT).returncode
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
 for row in pool.map(run,jobs):print(row,flush=True)

import os,sys,subprocess,pathlib,concurrent.futures
root=pathlib.Path.cwd()
exe=max((root/"target/release/deps").glob("sim_session-*.exe"),key=lambda p:p.stat().st_mtime)
jobs=[(name,seed,wet,f,8) for name,wet,f in [('gt3-dry',0,0),('gt3-wet',1,0),('formula-dry',0,1)] for seed in [42,1812594824,3]]
jobs += [('gt3-dry5',42,0,0,5),('formula-dry5',42,0,1,5)]
prefix=sys.argv[1] if len(sys.argv)>1 else 'baseline'
dst=root/prefix
dst.mkdir(exist_ok=True)
def run(job):
    name,seed,wet,f,laps=job
    path=dst/f'{name}-{seed}.log'
    env=dict(os.environ,PIT_AUDIT="1",GT3_PIT_SEED=str(seed),GT3_PIT_WET=str(wet),GT3_PIT_FORMULA=str(f),GT3_PIT_LAPS=str(laps))
    with path.open('w',encoding='utf8') as out:
        p=subprocess.run([str(exe),'gt3_pit_timing_matrix','--ignored','--nocapture'],env=env,stdout=out,stderr=subprocess.STDOUT)
    print(path.name,p.returncode,flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
    list(pool.map(run,jobs))

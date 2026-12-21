import os,subprocess,tempfile,json
from pathlib import Path
D=Path(__file__).resolve().parent;W=D/'candidate';P='ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp'
def g(*a,env=None):return subprocess.check_output(['git','-C',str(W),*a],env=env,text=True).strip()
known='56c0f0c5';gblob=g('rev-parse',known+':'+P)
states={};met={}
for k,a in [('stock','8e5a1e0e'),('candidate','523bdff3')]:
 parent=g('rev-parse',a);assert g('rev-parse',a+':'+P)==g('rev-parse',known+'^:'+P)
 idx=D/('.index-'+k);assert not idx.exists()
 env={**os.environ,'GIT_INDEX_FILE':str(idx)}
 g('read-tree',parent,env=env);g('update-index','--cacheinfo',f'100644,{gblob},{P}',env=env)
 tree=g('write-tree',env=env)
 ref='refs/heads/dot/astra62-nonzr-qa-'+k+'-8e5a'
 exists=subprocess.run(['git','-C',str(W),'show-ref','--verify',ref],stdout=subprocess.DEVNULL).returncode==0
 rev=g('rev-parse',ref) if exists else g('commit-tree',tree,'-p',parent,'-m','QA only: known calibrated no-ZR three-car camera '+k)
 if exists:assert g('rev-parse',rev+'^{tree}')==tree
 else:g('update-ref',ref,rev,'0'*40)
 assert g('diff','--name-only',parent,rev)==P
 states[k]={'production':parent,'qa':rev,'ref':ref}
 idx.unlink()
states['game_mode_camera_blob']=gblob
(D/'nozr_sources.json').write_text(json.dumps(states,indent=2))
base=Path(r'C:\Users\oh12k\racing-sol-road-metrology\whole-r8')
full=json.loads((base/'morning_followup_cameras.json').read_text())
poses={k:full[k] for k in ('db_side_registered','db_rear_three_quarter_registered','db_driver_side_dials','db_driver_side_dials_later','db_passenger_seated','cam_fascia_axis','cam_hero_held','cam_fascia_low_oblique','mc_hero_registered','mc_wheelhouse_front_angle','mc_wheelhouse_rear_angle','mc_passenger_seated')}
(D/'nozr_poses.json').write_text(json.dumps(poses,indent=2))
tmpl=(base/'mc_side_exact_retake.py').read_text()
a=tmpl.index('inputs=');b=tmpl.index('\ndef rig(',a)
s=tmpl[:a]+'''import json
ROOT=Path(__file__).resolve().parent
inputs=json.loads((ROOT/'nozr_poses.json').read_text())
expected=json.loads((ROOT/'nozr_sources.json').read_text())
assert args.only in ('stock','candidate'), 'one exact source checkout per arm, no in-process geometry toggle'
actual=subprocess.check_output(['git','-C',str(args.worktree),'rev-parse','HEAD'],text=True).strip()
assert actual==expected[args.only]['qa'],('wrong active source',actual,args.only)
assert not subprocess.check_output(['git','-C',str(args.worktree),'status','--porcelain','--untracked-files=no'],text=True).strip()
'''+tmpl[b:]
s=s.replace("name.startswith('mc_passenger_seated')","name.endswith('_passenger_seated')")
s=s.replace("    if name=='stock':prefix += ['-SimAppRoadR8StockRoof']",'    # Each arm has its own exact compiled C++ source, no runtime roof-only toggle.')
s=s.replace("default=Path(r'C:/Users/oh12k/racing-four-integration')","required=True").replace("default='both'","required=True")
# Check frame before closing the per-arm subprocess. No network, no implicit heavy start.
(D/'nozr_capture.py').write_text(s)
print(states);print('fixture',len(poses),'poses; source filters all slots',set(x[0] for x in poses.values()))

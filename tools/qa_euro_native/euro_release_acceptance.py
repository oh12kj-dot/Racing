"""Offline unless BOTH --run-isolated-package and --lane-granted are passed.
Never invokes an editor-build, push or deployment. Uses the native owned tree only.
"""
from argparse import ArgumentParser
from pathlib import Path
import hashlib, json, os, re, subprocess, sys, time
from PIL import Image
ROOT=Path(__file__).resolve().parent
MAT='1c241ea2'; files=['RoadDb11AmrBinnacle.h','RoadDb11AmrSteering.h','RoadDb11Door.h','RoadDb11Glasshouse.h','RoadDb11Mc20Assembly.h','RoadDb11Mc20Cabin.h','RoadDb11Mc20Skin.h']
a=ArgumentParser(description=__doc__);a.add_argument('--source',type=Path);a.add_argument('--package',type=Path);a.add_argument('--expected');a.add_argument('--out',type=Path);a.add_argument('--run-isolated-package',action='store_true');a.add_argument('--lane-granted',action='store_true');a.add_argument('--installed',type=Path,default=Path('C:/AI/App_Dev/Racing/dist/RaceSpectator'),help='installed package that must never be run or written');a.add_argument('--lease',type=Path,default=Path.home()/'racing-sol-road-metrology/whole-r8/native-model-resource.lease',help='shared heavy-lane lease file');v=a.parse_args()
poses=json.loads((ROOT/'package_smoke.json').read_text(encoding="utf-8"))
held=json.loads((ROOT/'frozen_metric.json').read_text(encoding="utf-8"))
def need(b,msg):
 if not b:raise SystemExit(msg)
print('Isolated exact-camera fixture:',','.join(held));print('Actual Shipping smoke fixture:',','.join(poses))
assert len(held)==10 and len(poses)==6 and len(json.loads((ROOT/'heldout_new_views.json').read_text(encoding="utf-8")))==2
if not v.run_isolated_package: print('PREPARED ONLY: no build or application launched.');sys.exit(0)
need(v.lane_granted and v.package and v.source and v.expected and v.out,'Need lane grant, explicit candidate archive, source, commit and fresh output.')
def git(*cmd):return subprocess.check_output(['git','-C',str(v.source),*cmd],text=True).strip()
rev=git('rev-parse',v.expected+'^{commit}');need(git('rev-parse','HEAD')==rev and not git('status','--porcelain'),'Source differs from expected or not clean')
for n in files:
 p=':ue/Source/RaceSpectator/'+n;need(git('rev-parse',rev+p)==git('rev-parse',MAT+p),n+': changed art integration; manual source review and new metric pair required')
need((v.package/'SOURCE_COMMIT.txt').read_text(encoding='utf-8-sig').strip()==rev,'Shipping source receipt mismatch')
exe=(v.package/'RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe').resolve();ffi=exe.with_name('sim_ffi.dll')
need(exe.is_file() and ffi.is_file(),'Missing isolated Shipping exe/FFI')
install=v.installed.resolve()
need(not exe.is_relative_to(install) and not v.out.resolve().is_relative_to(install),'Isolated archive only; never run against or write installed package here.')
need(not v.out.exists(),'Output exists. Never overwrite archived evidence.')
# All Windows heavy users must respect the same lease; reject any pre-existing heavy process too.
import msvcrt
lease=v.lease
with lease.open('r+b') as lock:
 msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
 def procs():
  names="Get-CimInstance Win32_Process|? {$_.Name -match '^(UnrealEditor|UnrealBuildTool|AutomationTool|ShaderCompileWorker|RaceSpectator|UnrealPak|UbaAgent|cl\\.exe)' -or ($_.Name -match '^(dotnet|cmd)\\.exe$' -and $_.CommandLine -match 'BuildCookRun|RunUAT|UnrealBuildTool')}|% {$_.ProcessId}"
  return set(int(x) for x in subprocess.check_output(['powershell','-NoProfile','-Command',names],text=True).split())
 need(not procs(),'External Windows heavy lane active')
 osq=subprocess.check_output(['powershell','-NoProfile','-Command','(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB'],text=True)
 gp=subprocess.check_output(['nvidia-smi','--query-gpu=utilization.gpu,memory.used','--format=csv,noheader,nounits'],text=True).strip().split(',')
 need(float(osq.strip())>=10 and int(gp[0])<8 and int(gp[1])<2048,'Clean memory/GPU window missing')
 d=v.out.resolve();d.mkdir(parents=True)
 ops=['pause','waitframes:125','displaymode:borderless','resolution:1080p','wait:.6','key:Tab','resstate:control']
 for name,(slot,frame,pose) in poses.items():
  ops += [f'select:{slot}',f'waitframes:{frame+3}',f'seek:{frame/60:.9f}']
  inside=pose=='actual_passenger'
  ops += ['venueview:','key:I','wait:.25','cabinmouse:-100,46'] if inside else ['venueview:'+pose]
  ops+=['wait:.67','cabinstate:'+name,'shot:'+name]
  if inside:ops+=['key:I']
 ops+=['quit']; report=d/'UE.log';cmd=[str(exe),'-SimAppNoVenueWalls','-RenderOffscreen','-unattended','-NoSplash','-nosound','-Windowed','-ResX=1920','-ResY=1080','-SimAppRoad','-SimAppLaps=5','-SimAppSeed=1812594824','-SimAppPreroll=2','-SimAppSeconds=31','-SimAppRoadPhotoIsolate','-UserDir='+str(d/'user'),'-abslog='+str(report),'-SimAppOut='+str(d),'-SimAppCockpitMouseReport='+str(d/'camera.txt'),'-SimAppResolutionReport='+str(d/'raster.txt'),'-ExecCmds=t.MaxFPS 30,DisableAllScreenMessages','-SimAppScript='+';'.join(ops)]
 def sha(x):
  with x.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
 (d/'receipt.json').write_text(json.dumps(dict(source=rev,exe_sha256=sha(exe),ffi_sha256=sha(ffi),photo_fixture=poses),indent=2))
 p=subprocess.Popen(cmd,cwd=exe.parent,creationflags=subprocess.CREATE_NO_WINDOW,stdin=subprocess.DEVNULL);until=time.monotonic()+300
 try:
  while p.poll() is None:
   if time.monotonic()>until or procs()-{p.pid}:
    p.terminate();p.wait(10);raise SystemExit('Timeout/competing heavy process: discarded; only our application stopped.')
   time.sleep(4)
  need(p.returncode==0,'Own Shipping process failed')
 finally:
  if p.poll() is None:p.terminate()
 log=report.read_text(encoding='utf8',errors='replace') if report.exists() else ''
 state=(d/'camera.txt').read_text(encoding='utf8')
 raster=(d/'raster.txt').read_text(encoding='utf8')
 need(all(k+'1920x1080' in raster for k in ('view=','render=','viewport=')),'Bad raster')
 slots={};slot=None
 for sel,idx,f,t,fr in re.findall(r'SIMAPP op (?:(select) car=(\d+)|shot=([^\r\n]+?) play_s=([-+.\d]+) frame=(\d+))',log):
  if sel:slot=int(idx)+1
  else:slots[Path(f).stem.removeprefix('m3_')]=(slot,int(fr))
 for n,(idx,fr,view) in poses.items():
  need(slots.get(n)==(idx,fr),'Missing car/frame log; technically unverified: '+n)
  pix=Image.open(d/('m3_'+n+'.png')).convert('RGB');need(pix.size==(1920,1080) and max(y-x for x,y in pix.getextrema())>60,'Bad frame '+n)
  c=re.search('^'+n+r' mode=(\d) capture=(\d) cursor=(\d) yaw=([-\.\d]+) pitch=([-\.\d]+)\s+frame=(\d+)',state,re.M);need(c and int(c[6])==fr and int(c[1])==int(view=='actual_passenger'),'Camera mismatch '+n)
 print('Package smoke structurally valid. Inspect rendered images before any visual approval or installation.')

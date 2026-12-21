"""Isolated three-car native comparison. No installed build is touched."""
import argparse, subprocess, re, sys
from pathlib import Path
from PIL import Image
cli=argparse.ArgumentParser(description=__doc__)
cli.add_argument('--worktree',type=Path,required=True)
cli.add_argument('--out',type=Path,required=True)
cli.add_argument('--only',choices=('stock','candidate'),required=True)
args=cli.parse_args()
outer=args.out.resolve()
import json
ROOT=Path(__file__).resolve().parent
inputs=json.loads((ROOT/'cam_optic_poses.json').read_text())
expected=json.loads((ROOT/'cam_optic_sources.json').read_text())
assert args.only in ('stock','candidate'), 'one exact source checkout per arm, no in-process geometry toggle'
actual=subprocess.check_output(['git','-C',str(args.worktree),'rev-parse','HEAD'],text=True).strip()
assert actual==expected[args.only]['qa'],('wrong active source',actual,args.only)
assert not subprocess.check_output(['git','-C',str(args.worktree),'status','--porcelain','--untracked-files=no'],text=True).strip()

def rig(name,slot,frame,pose):
    start=[f'select:{slot}']
    if frame>100:start.append(f'waitframes:{frame+3}')
    start.append(f'seek:{frame/60.:.9f}')
    tail=['wait:.67',f'cabinstate:{name}',f'shot:{name}']
    if name in ('cam_passenger','db_cabin_control'):
        return start+['venueview:','key:I']+tail+['key:I']
    if name.endswith('_passenger_seated'):
        return start+['venueview:','key:I','wait:.25','cabinmouse:-100,46']+tail+['key:I']
    s=pose if isinstance(pose,str) else "roadsolcam,"+",".join(map(str,pose))
    return start+[f'venueview:{s}']+tail
ops=['pause','waitframes:125','displaymode:borderless','resolution:1080p','wait:.6','key:Tab','select:15','resstate:control']
for name,(slot,frame,pose) in inputs.items():
    ops+=rig(name,slot,frame,pose)
ops+=['quit']
exe=Path(r'C:/Program Files/Epic Games/UE_5.8/Engine/Binaries/Win64/UnrealEditor.exe')
def run(name):
    out=outer/name
    out.mkdir(parents=True,exist_ok=False)
    prefix=[str(exe),str(args.worktree/'ue/RaceSpectator.uproject'),'-game',
            '-RenderOffscreen','-WinX=0','-WinY=0','-Windowed','-ResX=1920','-ResY=1080',
            '-unattended','-NoSplash','-NoSourceControl','-NoCrashDialog','-nosound',
            '-ddc=InstalledNoZenLocalFallback','-SimAppRoad','-SimAppRoadPhotoIsolate','-SimAppRoadPhotoClearWalls',
            '-SimAppLaps=5','-SimAppSeed=1812594824','-SimAppPreroll=2','-SimAppSeconds=31',
            f'-UserDir={out/"user"}',f'-abslog={out/"UE.log"}',f'-SimAppOut={out}',
            f'-SimAppCockpitMouseReport={out/"camera.txt"}', f'-SimAppResolutionReport={out/"raster.txt"}']
    # Each arm has its own exact compiled C++ source, no runtime roof-only toggle.
    meta=subprocess.list2cmdline(prefix)+' -ExecCmds="t.MaxFPS 30,DisableAllScreenMessages" -SimAppScript="'+';'.join(ops)+'"'
    (out/'command.txt').write_text(meta,encoding='utf-8')
    s=subprocess.STARTUPINFO()
    s.dwFlags|=subprocess.STARTF_USESHOWWINDOW
    s.wShowWindow=subprocess.SW_HIDE
    proc=subprocess.run(meta,executable=exe,cwd=args.worktree,startupinfo=s,timeout=310)
    if proc.returncode!=0:raise SystemExit(f'{name} stopped {proc.returncode}: {out}')
    state=(out/'camera.txt').read_text(encoding='utf-8')
    walls=(out/'raster.txt').read_text(encoding='utf-8')
    print(name,walls.strip(),flush=True)
    log=(out/'UE.log').read_text(encoding='utf-8',errors='replace')
    # Both paired camera revisions include road isolation, but NOT the optional wall-omission patch.
    # Eligibility is based on actual visible subject and unoccluded part; do not assert walls were hidden.
    assert any('-SimAppRoadPhotoIsolate' in row for row in log.splitlines() if 'LogInit: Command Line:' in row), 'missing supported photo-isolation flag'
    real_sec=[float(t) for t in re.findall(r'SIMAPP op seek play_s=([0-9.]+)',log)]
    want_sec=[n[1]/60. for n in inputs.values()]
    if len(real_sec)!=len(want_sec) or any(abs(a-b)>0.001 for a,b in zip(real_sec,want_sec)):
        raise RuntimeError(f'{name} clipped poses: {real_sec} vs {want_sec}')
    for m in ('view=', 'render=', 'viewport='):
        if m+'1920x1080' not in walls:raise RuntimeError(walls)
    for key,(_,frame,_) in inputs.items():
        # Photography uses rigid body rig, not the selected in-car camera.
        with Image.open(out/f'm3_{key}.png') as x:
            if x.size!=(1920,1080) or x.getbbox() is None:raise RuntimeError((name,key,x.size))
    print(f'{name} {len(inputs)} verified at scripted frozen poses',flush=True)
for name in ('stock','candidate') if args.only=='both' else (args.only,):
    run(name)

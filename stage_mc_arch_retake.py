from pathlib import Path
import json,subprocess
root=Path(__file__).resolve().parent
q=lambda ref:subprocess.check_output(['git','-C',str(root/'candidate'),'rev-parse',ref],text=True).strip()
orig=json.loads((root/'nozr_poses.json').read_text());p={k:v for k,v in orig.items() if k.startswith('mc_')}
p['mc_wheelhouse_front_reverse']=[18,1470,[230.,355.,76.,108.,64.,45.,32.,0.]]
p['mc_wheelhouse_rear_reverse']=[18,1470,[-230.,355.,79.,-106.,65.,46.,32.,0.]]
p['cam_fascia_unchanged_control']=orig['cam_fascia_axis']
(root/'mc_arch_poses.json').write_text(json.dumps(p,indent=2),encoding='utf8')
m={'stock':{'qa':q('532b1082'),'production':q('523bdff3')},'candidate':{'qa':q('d42fd649'),'production':q('51b86df1')},'game_mode_camera_blob':q('d42fd649:ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')}
assert m['game_mode_camera_blob']==q('532b1082:ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')
(root/'mc_arch_sources.json').write_text(json.dumps(m,indent=2),encoding='utf8')
for aa,bb in [('nozr_capture.py','mc_arch_capture.py'),('nozr_capture_guard.ps1','mc_arch_capture_guard.ps1'),('nozr_native_arm.ps1','mc_arch_native_arm.ps1')]:
 s=(root/aa).read_text(encoding='utf-8-sig').replace('nozr_poses.json','mc_arch_poses.json').replace('nozr_sources.json','mc_arch_sources.json').replace('nozr_capture.py','mc_arch_capture.py').replace('nozr_capture_guard.ps1','mc_arch_capture_guard.ps1')
 # The old QA module is still staged; prefer its original receipt instead of an
 # avoidable A-arm build, but never accept a changed module/source/FFI/content.
 if aa=='nozr_native_arm.ps1':
  start=s.index("  & (Join-Path $root 'tools")
  end=s.index('  if((Sha (Join-Path $b sim_ffi.dll))',start)
  snd=s[start:end]
  s=s[:start]+'''  if($Arm -eq 'stock'){
    $reuse=Get-Content (Join-Path $PSScriptRoot 'native-nonzr-8e5a-01/candidate.build.json') -Raw|ConvertFrom-Json
    $mod=Join-Path $b 'UnrealEditor-RaceSpectator.dll'
    if(Test-Path -LiteralPath $mod){ $hash=Sha $mod }else{ $hash='' }
    if($reuse.source -ne $src -or $hash -ne $reuse.editor -or $reuse.content -ne $asset -or $reuse.ffi -ne $ffi){throw 'Previous exact native editor no longer matches; do not reuse'}
    Write-Output 'Reusing hashed original exact editor (no old-arm rebuild)'
  }else{
'''+snd+'  }'+chr(10)+s[end:]
 (root/bb).write_text(s,encoding='utf8')
print('QA B diff:',subprocess.check_output(['git','-C',str(root/'candidate'),'diff','--name-only','532b1082','d42fd649','--','ue/Source'],text=True));print('7 matched views; stock module reuse is pinned to its preceding successful run.')

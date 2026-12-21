from pathlib import Path
P=Path(__file__).resolve().parent
q=Path(r'C:\Users\oh12k\racing-sol-road-metrology\whole-r8')
p=P/'nozr_capture.py';s=p.read_text().replace('Road Sport four-family matched native measurements.','Isolated three-car native comparison.').replace("choices=('both','stock','candidate')","choices=('stock','candidate')").replace("'select:24'","'select:15'");p.write_text(s)
s=(q/'monitor_render_mc_side_exact_retake.ps1').read_text(encoding='utf-8-sig')
s=s.replace("$root=Join-Path $env:USERPROFILE 'racing-sol-road-global-r8-group-qa'","$root=Join-Path $PSScriptRoot 'candidate'\n$src=(Get-Content (Join-Path $PSScriptRoot 'nozr_sources.json') -Raw | ConvertFrom-Json).$Arm.qa")
s=s.replace('mc_side_exact_retake.py','nozr_capture.py').replace('rev-parse --short HEAD','rev-parse HEAD').replace("'21f29612'","$src")
s=s.replace("$pinnedSha='8BA6D4D53C095AF833A1C77BDEF157829EAABE30FBDF8C5289060E61A0B68875'","$pins=Get-Content (Join-Path $Out ($Arm+'.build.json')) -Raw | ConvertFrom-Json\nif($pins.source -ne $src -or $pins.ffi -ne '142D11DB2C8B057D42217C82C47681B6B7601AC2E43568FFDE0BEE04D9850BD4'){throw 'Wrong build receipt or installed replay engine'}\n$pinnedSha=$pins.editor")
s=s.replace('MC20 studio module differs from verified 21f29612 build','Editor module differs from exact per-arm build receipt')
(P/'nozr_capture_guard.ps1').write_text(s,encoding='utf-8-sig')

$ErrorActionPreference='Stop'
$d=$PSScriptRoot
Set-Location $d
$env:CARGO_TARGET_DIR=(Resolve-Path "$d/../race-dynamics-review-20261212/target").Path
$env:CARGO_BUILD_JOBS='2'
cargo build --release -p sim-ffi --jobs 2
if($LASTEXITCODE){throw 'Cargo build failed'}
Copy-Item "$env:CARGO_TARGET_DIR/release/sim_ffi.dll" "$d/sim_ffi-production.dll"
Get-FileHash "$d/sim_ffi-production.dll" -Algorithm SHA256 | Format-List
param([string]$Mode,[string]$Seed)
[Diagnostics.Process]::GetCurrentProcess().PriorityClass='Idle'
New-Item -ItemType Directory -Force target/bench | Out-Null
& .\target\release\examples\gt3_first_shift_bench.exe $Mode $Seed C:/AI/App_Dev/Racing/assets 1> "target/bench/$Mode-$Seed.csv" 2> "target/bench/$Mode-$Seed.err"
exit $LASTEXITCODE

param([Parameter(Mandatory=$true)][string]$Package,[Parameter(Mandatory=$true)][string]$Tag,[int]$Bay=4,[double]$Start=3.0,[int]$Count=60,[int]$Seed=3,[int]$Seconds=255)
$ErrorActionPreference='Stop'
$angles=((0..($Count-1) | ForEach-Object { ($Start+$_*.05).ToString('0.00',[cultureinfo]::InvariantCulture) }) -join ',')
$out=Join-Path $PSScriptRoot $Tag
& "$PSScriptRoot/tools/ue_build/probe_pit_release_crew.ps1" -Package $Package -Output $out -Seed $Seed -Formula -BayStart $Bay -Bays 1 -AgeList $angles -Seconds $Seconds -WarmBefore 4
$tagged=@(Get-ChildItem $out -Filter "crew.txt.b$Bay-t*" | Sort-Object Name)
if($tagged.Count -ne $Count){throw "Expected $Count tagged dense samples; got $($tagged.Count)"}
$frames=$tagged | ForEach-Object{
 $r=ConvertFrom-StringData -StringData (Get-Content $_.FullName -Raw)
 if([int]$r.selected_workers -ne 10){throw "Dense sample lost selected worker visibility: $($_.Name)"}
 if([int]$r.selected_box -lt 0){throw "Dense sample is missing selected bay: $($_.Name)"}
 [double]$r.selected_probe_tick
}
for($i=1;$i -lt $frames.Count;$i++){
 if([math]::Abs(($frames[$i]-$frames[$i-1])-3.) -gt .10){throw "Non-dense seek: $i $($frames[$i-1]) -> $($frames[$i])"}
}
python "$PSScriptRoot/tools/ue_build/check_pit_release_crew.py" $out --formula --motion-only
$checker=$LASTEXITCODE
python "$PSScriptRoot/motion-stats.py" $out
$stats=$LASTEXITCODE
if($checker -ne 0){exit $checker}; exit $stats

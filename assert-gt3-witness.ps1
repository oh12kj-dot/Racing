# Stock-only witness qualification: a missing or changed rival is not an improvement.
# Focused candidate evaluation must match the same physical situation, not IDs alone.
param([Parameter(Mandatory=$true)][string]$Tag)
$ErrorActionPreference='Stop'
if ($Tag -notmatch '^[A-Za-z0-9_-]+$') { throw 'Invalid run tag' }
$root=(Resolve-Path -LiteralPath 'C:\AI\App_Dev\Racing\build\wt-driving-gt3-1220').Path
if ($PSScriptRoot -ne $root) { throw 'Checker must run in its GT3 worktree' }
function Read-Run($case) {
    $file=Join-Path $root "target\exp\$Tag-$case.gt3-eye.tsv"
    Import-Csv -Delimiter ([char]9) -LiteralPath $file
}
function N($v) { [Double]::Parse($v,[Globalization.CultureInfo]::InvariantCulture) }
function Report($case,$r) {
    [pscustomobject]@{
        Case=$case; Tick=[int]$r.tick; Car=[int]$r.car; Peer=[int]$r.peer
        Cause=$r.cap_reason; Brake=(N $r.brake); ViewerLateralM=(N $r.seen_dt)
        ViewerBumperM=(N $r.seen_bumper); ViewerRelativeMps=(N $r.seen_rel_mps)
        ViewerClosingMps=(N $r.seen_close_mps); Path=$r.path_form; PathOwner=$r.path_owner
    }
}
foreach ($config in @(@('G5-8',774,0.62),@('G5-42',777,0.62),@('W5-42',900,0.42))) {
    $case,$tick,$minBrake=$config
    $found=Read-Run $case | Where-Object {
        ($_.car -eq '2' -and $_.peer -eq '1' -and [math]::Abs([int]$_.tick-$tick) -le 6 -and
        $_.yield_peer -eq '1' -and $_.safe_peer -eq '0' -and $_.cap_reason -eq 'StartYield' -and
        $_.view_complete -eq 'true' -and [int]$_.view_age -gt 0 -and
        [math]::Abs((N $_.seen_dt)) -ge 4.7 -and (N $_.seen_close_mps) -le 0.20 -and
        (N $_.seen_rel_mps) -gt 0 -and (N $_.actual_peer_kmh) -gt (N $_.actual_kmh) -and
        (N $_.brake) -ge $minBrake -and (N $_.throttle) -le 0.01)
    } | Sort-Object { [math]::Abs([int]$_.tick-$tick) } | Select-Object -First 1
    if (!$found) { throw ('{0}: cannot establish same observed case near tick {1}' -f $case,$tick) }
    Report $case $found
}
$needed=Read-Run 'G5-8' | Where-Object {
    ($_.car -eq '16' -and $_.peer -eq '14' -and [math]::Abs([int]$_.tick-951) -le 5 -and
    $_.safe_peer -eq '14' -and $_.cap_reason -eq 'TrafficSafety' -and
    $_.view_complete -eq 'true' -and [math]::Abs((N $_.seen_dt)) -le 0.30 -and
    (N $_.seen_rel_mps) -lt 0 -and (N $_.peer_brake) -ge 0.25 -and (N $_.brake) -ge 0.50)
} | Sort-Object { [math]::Abs([int]$_.tick-951) } | Select-Object -First 1
if (!$needed) { throw 'G5-8: expected necessary same-lane braking witness (#16 -> #14)' }
Report 'G5-8-required-braking' $needed
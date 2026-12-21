$ErrorActionPreference='Stop'
$root=(Resolve-Path 'C:/AI/App_Dev/Racing').Path
$run=Join-Path $root 'build/supra-desktop-4d4ebcc3/deployment'
$base=Get-Content -LiteralPath "$run/desktop-baseline.json" -Raw | ConvertFrom-Json
$pkg=Join-Path $root 'dist/RaceSpectator'
$native='RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping'
$marker='SOURCE_COMMIT.txt'
$commit='9badf3b6ee9bc0f15c3fb7f162db638809db60b4'
$qa=$base.qa
function Hash([string] $Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash }
function CheckShortcut {
    $s=(New-Object -ComObject WScript.Shell).CreateShortcut($base.shortcut)
    if ((Hash $base.shortcut) -ne $base.shortcutHash -or
        $s.TargetPath -ne (Join-Path $pkg 'RaceSpectator.exe') -or
        $s.Arguments -ne $base.args -or $s.WorkingDirectory -ne $base.cwd) {throw 'The desktop shortcut changed during verification'}
}
function IsIdle { -not (Get-Process -Name '*RaceSpectator*' -ErrorAction SilentlyContinue) }
$receipt=Get-Content -LiteralPath "$run/candidate-sha.json" -Raw | ConvertFrom-Json
if ($receipt.source -ne $commit -or (Hash "$qa/$native.exe") -ne $receipt.exe -or
    (Hash "$qa/$native.pdb") -ne $receipt.pdb) {throw 'QA executable or symbols differ from verified candidate'}
CheckShortcut
if (-not (IsIdle)) {throw 'Race Spectator is already open'}
if ((Get-Content -LiteralPath "$pkg/$marker" -Raw).Trim() -ne $base.source -or
    (Hash "$pkg/$native.exe") -ne $base.engineHash -or (Hash "$pkg/$native.pdb") -ne $base.pdbHash -or
    (Hash "$pkg/RaceSpectator/Binaries/Win64/sim_ffi.dll") -ne $base.ffiHash) {throw 'The installed release changed during verification'}
$stamp=[Guid]::NewGuid().ToString('N')
$backup=Join-Path $run "rollback-$stamp"
New-Item -ItemType Directory -Path $backup | Out-Null
$items=@("$native.exe","$native.pdb",$marker)
$changed=@()
$launch=$null
try {
    foreach ($relative in $items) {
        $name=Split-Path -Leaf $relative
        $staged=Join-Path $backup "$name.next"
        Copy-Item -LiteralPath "$qa/$relative" -Destination $staged
        [IO.File]::Replace($staged,"$pkg/$relative","$backup/$name",$false)
        $changed+= $relative
    }
    if ((Hash "$pkg/$native.exe") -ne $receipt.exe -or (Hash "$pkg/$native.pdb") -ne $receipt.pdb -or
        (Hash "$pkg/RaceSpectator/Binaries/Win64/sim_ffi.dll") -ne $base.ffiHash -or
        (Get-Content -LiteralPath "$pkg/$marker" -Raw).Trim() -ne $commit) {throw 'Installed candidate hash does not match'}
    CheckShortcut
    Start-Process -FilePath $base.shortcut -WindowStyle Hidden
    $stable=0
    for ($i=0;$i -lt 70;$i++) {
        $launch=Get-Process -Name 'RaceSpectator-Win64-Shipping' -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq "$pkg/$native.exe".Replace('/','\') } | Select-Object -First 1
        if ($launch) {
            $launch.Refresh()
            if ($launch.Responding) { $stable++ } else { $stable=0 }
            if ($stable -ge 12 -and ($launch.MainWindowHandle -ne 0 -or $stable -ge 30)) {break}
        }
        Start-Sleep -Seconds 1
    }
    if (!$launch -or $launch.HasExited -or $stable -lt 12 -or !$launch.Responding) {throw 'The installed shortcut did not open a responsive window'}
    $result=[ordered]@{source=$commit;previous=$base.source;exe=$receipt.exe;ffi=$base.ffiHash;shortcut=$base.shortcut;verified_path=$launch.Path;window_title=$launch.MainWindowTitle;responsive_observations=$stable;backup=$backup}
    $result | ConvertTo-Json | Set-Content -LiteralPath "$run/installed.json" -Encoding utf8
    $result | ConvertTo-Json
} catch {
    if ($launch -and !$launch.HasExited) { $null=$launch.CloseMainWindow(); $null=$launch.WaitForExit(10000) }
    for ($i=$changed.Count-1;$i -ge 0;$i--) {
        $relative=$changed[$i]
        $name=Split-Path -Leaf $relative
        [IO.File]::Replace("$backup/$name","$pkg/$relative","$backup/$name.failed",$false)
    }
    throw
}
if ($launch -and !$launch.HasExited) { $null=$launch.CloseMainWindow(); $null=$launch.WaitForExit(10000) }

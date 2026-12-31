param([Parameter(Mandatory=$true)][string]$Out, [switch]$Fresh)
$ErrorActionPreference='Stop'
$Repo=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
. (Join-Path $PSScriptRoot 'build_environment.ps1')
$Paths=Get-RacingBuildPaths $Repo (Get-RacingRunName "pa")
$PreviousEnvironment = Save-RacingBuildEnvironment
try {
if (-not $env:RACE_UE_BUILD_RUN) { Initialize-RacingBuildEnvironment $Paths }
$Out=Assert-RacingOutputPath $Paths.Main $Out
New-Item -ItemType Directory -Force -Path $Out | Out-Null
Add-Type -AssemblyName System.Speech
$Synth=[System.Speech.Synthesis.SpeechSynthesizer]::new()
$Voice=$Synth.GetInstalledVoices() | Where-Object {$_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq 'en'} | Select-Object -First 1
if(!$Voice){$Synth.Dispose(); throw 'An English SAPI voice is required for the venue PA'}
$Ffmpeg=(Get-Command ffmpeg -CommandType Application -ErrorAction Stop).Source
$Names=@('green','finish')
$Stamp=Join-Path $Out 'pa-cache.json'
$Inputs=[ordered]@{
    schema=1
    recipe=(Get-FileHash -LiteralPath $PSCommandPath).Hash
    voiceId=$Voice.VoiceInfo.Id
    voiceDescription=$Voice.VoiceInfo.Description
    voiceCulture=$Voice.VoiceInfo.Culture.Name
    ffmpeg=(Get-FileHash -LiteralPath $Ffmpeg).Hash
    # A Windows update or changed voice installation invalidates the recipe.
    osVersion=[Environment]::OSVersion.Version.ToString()
}
$Key=ConvertTo-Json -InputObject $Inputs -Compress
try {
    if (-not $Fresh -and (Test-Path -LiteralPath $Stamp)) {
        try {
            $Saved=Get-Content -LiteralPath $Stamp -Raw -Encoding UTF8 | ConvertFrom-Json
            $Matches=($Saved.key -ceq $Key)
            foreach ($Name in $Names) {
                $Wave=Join-Path $Out "$Name.wav"
                if (-not (Test-Path -LiteralPath $Wave) -or (Get-FileHash -LiteralPath $Wave).Hash -ne $Saved.files.$Name) { $Matches=$false }
            }
            if ($Matches) { Write-Output 'Local PA: verified wave pair reused'; return }
        } catch { Write-Warning "Local PA cache check failed; regenerate: $_" }
    }
    $Synth.SelectVoice($Voice.VoiceInfo.Name)
    $Lines=@('The race is underway.','The race leader has taken the checkered flag.')
    $Synth.Rate=0
    $Synth.Volume=90
    $Format=[System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(48000,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
    for($i=0;$i -lt $Lines.Count;$i++){
        $Temp=Join-Path $Out ($Names[$i]+'.source.wav')
        $Final=Join-Path $Out ($Names[$i]+'.wav')
        $Synth.SetOutputToWaveFile($Temp,$Format)
        $Synth.Speak($Lines[$i])
        $Synth.SetOutputToNull()
        & $Ffmpeg -v error -y -i $Temp -af 'highpass=f=330,lowpass=f=2900,acompressor=threshold=0.09:ratio=3,aecho=0.9:0.76:60|111:0.18|0.10,volume=1.5' -ac 1 -ar 48000 -c:a pcm_s16le $Final
        if($LASTEXITCODE -ne 0){throw 'PA filter failed'}
        # Keep the original generated source wave as evidence, as before.
    }
    $Files=[ordered]@{}
    foreach ($Name in $Names) { $Files[$Name]=(Get-FileHash -LiteralPath (Join-Path $Out "$Name.wav")).Hash }
    [IO.File]::WriteAllText($Stamp, (ConvertTo-Json -InputObject @{key=$Key;files=$Files} -Depth 5), [Text.UTF8Encoding]::new($false))
    Write-Output 'Local PA: wave pair regenerated and recorded'
} finally {$Synth.Dispose()}
} finally { Restore-RacingBuildEnvironment $PreviousEnvironment }

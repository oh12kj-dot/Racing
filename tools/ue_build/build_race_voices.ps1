param([Parameter(Mandatory=$true)][string]$Out)
$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out=(Resolve-Path -LiteralPath $Out).Path
Add-Type -AssemblyName System.Speech
$voice=[System.Speech.Synthesis.SpeechSynthesizer]::new()
$format=[System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(48000,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
$installed=@($voice.GetInstalledVoices() | Where-Object {$_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq 'en'})
$caster=($installed | Where-Object {$_.VoiceInfo.Name -match 'Zira'} | Select-Object -First 1).VoiceInfo.Name
if(!$caster -and $installed.Count){$caster=$installed[0].VoiceInfo.Name}
$lines=@(
    @{ Role=@('team','driver'); Text=@('Box this lap.','Copy. Boxing.') },
    @{ Role=@('team'); Text=@('Service complete. Watch the exit.') },
    @{ Role=@('team'); Text=@('Watch out. Stopped car ahead.') },
    @{ Role=@('driver','team'); Text=@('I cannot continue.','Copy. Understood.') },
    @{ Role=@('caster'); Text=@('Green flag. We are racing!') },
    @{ Role=@('caster'); Text=@('And the lead changes hands!') },
    @{ Role=@('caster'); Text=@('The leader takes the checkered flag!') }
)
$flite=@{team='awb';driver='rms';caster='slt'}
try{
 for($i=0;$i -lt $lines.Count;$i++){
    $cue=$lines[$i]; $sources=@()
    for($j=0;$j -lt $cue.Text.Count;$j++){
        $role=$cue.Role[$j]
        $raw=Join-Path $Out ("raw-$i-$j.wav")
        $dst=Join-Path $Out ("clip-$i-$j.wav")
        if($role -eq 'caster' -and $caster){
            $voice.SelectVoice($caster);$voice.Rate=1;$voice.Volume=95
            $voice.SetOutputToWaveFile($raw,$format);$voice.Speak($cue.Text[$j]);$voice.SetOutputToNull()
        } else {
            # All strings are fixed local lines, with no filter syntax in the script text.
            & ffmpeg -v error -y -f lavfi -i "flite=voice=$($flite[$role]):text='$($cue.Text[$j])'" -ac 1 -ar 48000 -c:a pcm_s16le $raw
            if($LASTEXITCODE -ne 0){throw "Flite failed for cue $i"}
        }
        $trim='areverse,silenceremove=start_periods=1:start_duration=0.022:start_threshold=-46dB,areverse,apad=pad_dur=0.07'
        $filter="highpass=f=320,lowpass=f=3000,acompressor=threshold=0.11:ratio=3,volume=3.3,alimiter=limit=0.72:level=0,$trim"
        if($role -eq 'caster'){$filter="highpass=f=110,lowpass=f=7900,acompressor=threshold=0.12:ratio=2,volume=3.7,alimiter=limit=0.70:level=0,$trim"}
        & ffmpeg -v error -y -i $raw -af $filter -ac 1 -ar 48000 -c:a pcm_s16le $dst
        if($LASTEXITCODE -ne 0){throw "Voice filter failed: $raw"}
        $sources+=@('-i',$dst)
    }
    $final=Join-Path $Out "voice-$i.wav"
    if($cue.Text.Count -eq 1){Copy-Item -LiteralPath $dst -Destination $final -Force}
    else {
        & ffmpeg -v error -y @sources -filter_complex 'aevalsrc=0:s=48000:d=0.22[p];[0:a][p][1:a]concat=n=3:v=0:a=1' -ac 1 -ar 48000 -c:a pcm_s16le $final
        if($LASTEXITCODE -ne 0){throw "Voice assembly failed for cue $i"}
    }
 }
} finally { $voice.Dispose() }
Write-Output "English team: Flite awb | driver: Flite rms | commentary: $(if($caster){$caster}else{'Flite slt'})"

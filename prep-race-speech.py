from pathlib import Path
p=Path('tools/ue_build/package_app.ps1')
s=p.read_text(encoding='utf-8')
l=s.index('# Use locally generated original lines')
r=s.index('$Dll = Join-Path $Game',l)
s=s[:l]+'''# Baked original English speech; no voice model or service is needed in the game.
$VoiceDir=if($env:RACE_SPEECH_ASSETS){$env:RACE_SPEECH_ASSETS}else{Join-Path $Repo 'build/race-speech-generated'}
try {
    if(!(Test-Path (Join-Path $VoiceDir 'speech-manifest.json')) -and $env:RACE_SPEECH_MODEL_DIR){
        python (Join-Path $PSScriptRoot 'render_race_speech.py') --model-dir $env:RACE_SPEECH_MODEL_DIR --out $VoiceDir
        if($LASTEXITCODE -ne 0){throw 'Voice synthesis failed'}
    }
    $Manifest=Get-Content -LiteralPath (Join-Path $VoiceDir 'speech-manifest.json') -Raw -ErrorAction Stop | ConvertFrom-Json
    if($Manifest.Count -ne 27){throw 'Voice bank count must match FRaceAudio::ECall'}
    foreach($I in 0..26){ Copy-Item -LiteralPath (Join-Path $VoiceDir "voice-$I.wav") -Destination $AudioDir -Force -ErrorAction Stop }
} catch { Write-Warning "English speech bank unavailable; see tools/ue_build/README-speech.md. $_" }
'''+s[r:]
p.write_text(s,encoding='utf-8',newline='\n')
p=Path('ue/Source/RaceSpectator/RaceAudio.h')
s=p.read_text(encoding='utf-8').replace('int32 StableLeader=INDEX_NONE','int32 SquelchTailClip=INDEX_NONE, SquelchTailIndex=0;\n    int32 StableLeader=INDEX_NONE')
p.write_text(s,encoding='utf-8',newline='\n')
p=Path('ue/Source/RaceSpectator/RaceAudio.cpp')
s=p.read_text(encoding='utf-8')
s=s.replace('    Clip=INDEX_NONE; ClipIndex=0; ClipPriority=0; SpeechDuck=0.f;', '    Clip=INDEX_NONE; ClipIndex=0; ClipPriority=0; SpeechDuck=0.f;\n    SquelchTailClip=INDEX_NONE; SquelchTailIndex=0;')
s=s.replace('    Clip=Next; ClipIndex=0; ClipPriority=Priority; LastCall=LastKind[Next]=Frame;', '''    if(Speech==ESpeech::Radio && Clip>=0 && SquelchTailClip<0)
    {
        SquelchTailClip=Clip;
        SquelchTailIndex=FMath::Max(ClipIndex,Clips[Clip].Num()-Rate/11);
    }
    Clip=Next; ClipIndex=0; ClipPriority=Priority; LastCall=LastKind[Next]=Frame;''')
s=s.replace('        if(Clip>=0)\n        {\n            const float Sig=Clips[Clip][ClipIndex++]', '''        if(SquelchTailClip>=0)
        {
            const auto& Tail=Clips[SquelchTailClip];
            const float Sig=Tail[SquelchTailIndex++]*.50f;
            L+=Sig; R+=Sig; ++RadioSamples;
            if(SquelchTailIndex>=Tail.Num()) SquelchTailClip=INDEX_NONE;
        }
        else if(Clip>=0)
        {
            const float Sig=Clips[Clip][ClipIndex++]''')
p.write_text(s,encoding='utf-8',newline='\n')


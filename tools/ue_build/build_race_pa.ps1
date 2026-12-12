param([Parameter(Mandatory=$true)][string]$Out)
$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out=(Resolve-Path -LiteralPath $Out).Path
Add-Type -AssemblyName System.Speech
$Synth=[System.Speech.Synthesis.SpeechSynthesizer]::new()
$Voice=$Synth.GetInstalledVoices() | Where-Object {$_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq 'en'} | Select-Object -First 1
if(!$Voice){throw 'An English SAPI voice is required for the venue PA'}
$Synth.SelectVoice($Voice.VoiceInfo.Name)
$Lines=@('The race is underway.','The race leader has taken the checkered flag.')
$Synth.Rate=0
$Synth.Volume=90
$Format=[System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(48000,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
$Names=@('green','finish')
try{
 for($i=0;$i -lt $Lines.Count;$i++){
  $Temp=Join-Path $Out ($Names[$i]+'.source.wav')
  $Final=Join-Path $Out ($Names[$i]+'.wav')
  $Synth.SetOutputToWaveFile($Temp,$Format)
  $Synth.Speak($Lines[$i])
  $Synth.SetOutputToNull()
  ffmpeg -v error -y -i $Temp -af 'highpass=f=330,lowpass=f=2900,acompressor=threshold=0.09:ratio=3,aecho=0.9:0.76:60|111:0.18|0.10,volume=1.5' -ac 1 -ar 48000 -c:a pcm_s16le $Final
  if($LASTEXITCODE -ne 0){throw 'PA filter failed'}
 }
}finally{$Synth.Dispose()}

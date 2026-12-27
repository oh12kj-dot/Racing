// Volumes, mute, subtitles and 5.1: what the viewer chooses, and where it is kept.
#include "RaceAudio.h"
#include "RaceOutputWave.h"

#include "Components/AudioComponent.h"
#include "Misc/ConfigCacheIni.h"

namespace
{
    const TCHAR* AudioSection=TEXT("RaceSpectator.Audio");
    const TCHAR* SubtitleSection=TEXT("RaceSpectator.Subtitles");
    const TCHAR* VolumeKeys[]={TEXT("RadioVolume"),TEXT("CommentaryVolume"),TEXT("CabinVolume"),TEXT("LiveVolume")};
    static_assert(UE_ARRAY_COUNT(VolumeKeys)==static_cast<int32>(ERaceAudioBus::Count));
}

void FRaceAudio::LoadSettings()
{
    if(!GConfig) return;
    GConfig->GetBool(TEXT("RaceSpectator.Speech"),TEXT("TeamRadio"),bRadioEnabled,GGameUserSettingsIni);
    GConfig->GetBool(TEXT("RaceSpectator.Speech"),TEXT("Commentary"),bCommentaryEnabled,GGameUserSettingsIni);
    GConfig->GetBool(AudioSection,TEXT("Muted"),bMuted,GGameUserSettingsIni);
    GConfig->GetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    GConfig->GetBool(SubtitleSection,TEXT("English"),bEnglishSubtitles,GGameUserSettingsIni);
    GConfig->GetBool(SubtitleSection,TEXT("Japanese"),bJapaneseSubtitles,GGameUserSettingsIni);
    for(int32 I=0;I<UE_ARRAY_COUNT(VolumeKeys);++I)
    {
        float Gain=1.f;
        GConfig->GetFloat(AudioSection,VolumeKeys[I],Gain,GGameUserSettingsIni);
        UserVolumes[I]=FMath::IsFinite(Gain)?FMath::Clamp(Gain,0.f,MaxUserVolume):1.f;
    }
}

void FRaceAudio::SaveSettings() const
{
    if(!GConfig) return;
    GConfig->SetBool(AudioSection,TEXT("Muted"),bMuted,GGameUserSettingsIni);
    GConfig->SetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    GConfig->SetBool(SubtitleSection,TEXT("English"),bEnglishSubtitles,GGameUserSettingsIni);
    GConfig->SetBool(SubtitleSection,TEXT("Japanese"),bJapaneseSubtitles,GGameUserSettingsIni);
    for(int32 I=0;I<UE_ARRAY_COUNT(VolumeKeys);++I)
        GConfig->SetFloat(AudioSection,VolumeKeys[I],UserVolumes[I],GGameUserSettingsIni);
    GConfig->Flush(false,GGameUserSettingsIni);
}

void FRaceAudio::SetSurround(bool bOn)
{
    if(bOn==bSurround) return;
    bSurround=bOn;
    if(GConfig) GConfig->SetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    // The procedural wave's channel count is fixed when it is made, so make a new one.
    if(auto* A=Component.Get())
    {
        A->Stop();
        A->DestroyComponent();
    }
    Component.Reset(); Stream.Reset();
    LastQueued=0; bDidPlay=false; LfeA=LfeB=0.f;
    for(auto& V:Voice) V.Front=V.TFront;
    ++SurroundRebuilds;
    CreateOutput();
}

void FRaceAudio::SetVolume(ERaceAudioBus Bus,float Gain)
{
    const int32 I=static_cast<int32>(Bus);
    if(I>=0 && I<UE_ARRAY_COUNT(VolumeKeys) && FMath::IsFinite(Gain))
    {
        UserVolumes[I]=FMath::Clamp(Gain,0.f,MaxUserVolume);
        if(GConfig) GConfig->SetFloat(AudioSection,VolumeKeys[I],UserVolumes[I],GGameUserSettingsIni);
    }
}

void FRaceAudio::ToggleRadio()
{
    bRadioEnabled=!bRadioEnabled;
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Speech"),TEXT("TeamRadio"),bRadioEnabled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
}

void FRaceAudio::ToggleCommentary()
{
    bCommentaryEnabled=!bCommentaryEnabled;
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Speech"),TEXT("Commentary"),bCommentaryEnabled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
}

void FRaceAudio::ToggleSubtitle(ERaceSubtitle Language)
{
    bool& Enabled=Language==ERaceSubtitle::English ? bEnglishSubtitles : bJapaneseSubtitles;
    Enabled=!Enabled;
    SaveSettings();
}

void FRaceAudio::ToggleMute()
{
    bMuted=!bMuted;
    Discontinuity();
    SaveSettings();
}

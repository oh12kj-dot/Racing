from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceAudio.h')
s=p.read_text(encoding='utf-8')
s=s.replace('    TArray<float> Clips[static_cast<int32>(ECall::Count)];','    TArray<float> Clips[static_cast<int32>(ECall::Count)];\n    float SpeechRms[static_cast<int32>(ECall::Count)]={};')
s=s.replace('    float SpeechDuck=0.f;','    float SpeechDuck=0.f, BroadcastBedPower=0.f;')
p.write_text(s,encoding='utf-8',newline='\n')
p=Path('ue/Source/RaceSpectator/RaceAudio.cpp');s=p.read_text(encoding='utf-8')
a='''    for(int32 C=0;C<static_cast<int32>(ECall::Count);++C)
        LoadMono(Assets/FString::Printf(TEXT("Audio/voice-%d.wav"),C),Clips[C]);'''
b='''    for(int32 C=0;C<static_cast<int32>(ECall::Count);++C)
    {
        LoadMono(Assets/FString::Printf(TEXT("Audio/voice-%d.wav"),C),Clips[C]);
        double Sum=0.;
        for(float X:Clips[C]) Sum+=X*X;
        SpeechRms[C]=float(FMath::Sqrt(Sum/FMath::Max(1,Clips[C].Num())));
    }'''
assert a in s;s=s.replace(a,b)
a='        Approach(SpeechDuck,Clip>=0 ? Duck : 0.f,Clip>=0 ? .003f : .00065f);'
b='''        constexpr float CastGain=.72f;
        float TargetDuck=Clip>=0 ? Duck : 0.f;
        float DuckRate=Clip>=0 ? .003f : .00065f;
        if(Speech==ESpeech::Broadcast)
        {
            // Keep the track untouched between lines, but keep the presenter in
            // front of the field when twenty cars are near a single camera.
            const float Bed=.5f*(L*L+R*R);
            Approach(BroadcastBedPower,Bed,Bed>BroadcastBedPower ? .0017f : .00065f);
            if(Clip>=0)
            {
                const float Desired=.66f*CastGain*SpeechRms[Clip];
                TargetDuck=FMath::Clamp(1.f-Desired/FMath::Max(.012f,FMath::Sqrt(BroadcastBedPower)),.10f,.89f);
            }
            DuckRate=TargetDuck>SpeechDuck ? .0025f : .00024f;
        }
        Approach(SpeechDuck,TargetDuck,DuckRate);'''
assert a in s;s=s.replace(a,b)
a='*(Speech==ESpeech::Radio ? .50f : .51f)'
assert a in s;s=s.replace(a,'*(Speech==ESpeech::Radio ? .50f : CastGain)')
s=s.replace('ClipPriority=0; SpeechDuck=0.f;\n    SquelchTailClip','ClipPriority=0; SpeechDuck=0.f; BroadcastBedPower=0.f;\n    SquelchTailClip')
p.write_text(s,encoding='utf-8',newline='\n')


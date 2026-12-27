// What a check reads afterwards: the captured WAV files and the record of what was said.
#include "RaceAudio.h"
#include "RaceAudioTone.h"
#include "RaceOutputWave.h"

#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/MemoryWriter.h"

using namespace RaceTone;

FString FRaceAudio::VoiceCastReport() const
{
    FString Out=FString::Printf(TEXT("voice_seed=%llu\nbroadcast_mask=%d\nbroadcast_presenter_female=%d\nbroadcast_analyst_female=%d\n"),
        VoiceSeed,BroadcastMask,(BroadcastMask&1)!=0,(BroadcastMask&2)!=0);
    int32 Engineers=0,Drivers=0;
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        const uint8 Mask=RadioMask[Car];
        Engineers+=(Mask&1)!=0; Drivers+=(Mask&2)!=0;
        Out+=FString::Printf(TEXT("voice_roster car=%d engineer_female=%d driver_female=%d both_mask=%d crew=%d\n"),
            Car+1,(Mask&1)!=0,(Mask&2)!=0,Mask,RadioCrew[Car]);
    }
    Out+=FString::Printf(TEXT("voice_women_engineers=%d\nvoice_women_drivers=%d\n"),Engineers,Drivers);
    return Out;
}

void FRaceAudio::TraceShot(int64 Frame,int32 Car,int32 Car2,int32 ObjectId,int32 Kind,const FString& Story)
{
    VoiceTrace+=FString::Printf(TEXT("voice_shot tick=%lld car=%d car2=%d object=%d kind=%d story=%s\n"),Frame,Car+1,Car2+1,ObjectId+1,Kind,*Story.Replace(TEXT(" "),TEXT("_")));
}

void FRaceAudio::TraceHitch(int64 Frame,int32 Span)
{
    VoiceTrace+=FString::Printf(TEXT("dir_hitch tick=%lld span=%d\n"),Frame,Span);
}

void FRaceAudio::TraceVisibility(int64 Frame,double Dt,const FSpeakingSubject& S,bool bSeen,bool bSeen2,int32 ShotCar,int32 ShotCar2,int32 ShotKind)
{
    VoiceTrace+=FString::Printf(TEXT("voice_vis tick=%lld dt=%.5f cue=%d start=%lld r1=%d r2=%d vis1=%d vis2=%d shot_car=%d shot_car2=%d kind=%d\n"),
        Frame,Dt,S.Cue,S.Start,S.Car+1,S.Car2+1,bSeen,bSeen2,ShotCar+1,ShotCar2+1,ShotKind);
}

void FRaceAudio::TraceFact(int64 Frame,ECall Cue,int32 Car,int32 Slot,double Value)
{
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_compose tick=%lld cue=%d car=%d slot=%d value=%.3f\n"),Frame,int32(Cue),Car+1,Slot,Value);
}

FString FRaceAudio::SurroundReport() const
{
    return FString::Printf(TEXT("surround51=%d\nsurround_blocks=%lld\nsurround_rebuilds=%d\noutput_channels=%d\n"),
        bSurround?1:0,SurroundBlocks,SurroundRebuilds,Stream.IsValid()?Stream->NumChannels:0);
}

void FRaceAudio::SaveCaptureWave(const FString& Path,const TArray<int16>& PCM)
{
    TArray<uint8> Bytes;
    FMemoryWriter W(Bytes);
    auto Four=[&](const ANSICHAR* P) { W.Serialize(const_cast<ANSICHAR*>(P),4); };
    uint32 Size=uint32(PCM.Num()*2), Riff=Size+36, Fmt=16, SampleRate=Rate, ByteRate=Rate*4;
    uint16 Format=1, Channels=2, Align=4, Bits=16;
    Four("RIFF"); W<<Riff; Four("WAVE"); Four("fmt "); W<<Fmt<<Format<<Channels<<SampleRate<<ByteRate<<Align<<Bits;
    Four("data"); W<<Size; if(Size) W.Serialize(const_cast<int16*>(PCM.GetData()),Size);
    FFileHelper::SaveArrayToFile(Bytes,*Path);
}

void FRaceAudio::Save() const
{
    if(!VoiceReportPath.IsEmpty()) FFileHelper::SaveStringToFile(VoiceCastReport()+VoiceTrace,*VoiceReportPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
    if(CapturePath.IsEmpty() || !bEnabled) return;
    SaveCaptureWave(CapturePath,Capture);
    if(bCaptureStems)
    {
        const FString Base=FPaths::ChangeExtension(CapturePath,TEXT(""));
        SaveCaptureWave(Base+TEXT(".engine.wav"),CaptureEngine);
        SaveCaptureWave(Base+TEXT(".road.wav"),CaptureRoad);
        SaveCaptureWave(Base+TEXT(".other.wav"),CaptureOther);
    }
    const FString Out=FString::Printf(TEXT("blocks=%lld\ntrack_blocks=%d\ncabin_blocks=%d\nmax_voices=%d\n"
        "audible_samples=%lld\nsilent_samples=%lld\npause_blocks=%lld\nhigh_speed_blocks=%lld\n"
        "pa_green_samples=%d\npa_finish_samples=%d\nstart=%d\nfinish=%d\nshift=%d\nfire=%d\n"
        "kerb_blocks=%d\ngravel_blocks=%d\nslide_blocks=%d\nseeks=%d\npeak=%d\ndevice_started=%d\ndevice_frames=%lld\npatches=%d\n"),
        Blocks,TrackBlocks,CabinBlocks,MaxVoices,AudibleSamples,PausedSamples,PausedBlocks,HighSpeedBlocks,
        PA[0].Num(),PA[1].Num(),StartEvents,FinishEvents,ShiftEvents,PopEvents,KerbBlocks,GravelBlocks,SlipBlocks,
        SeekCount,MaxSample,bDidPlay,DeviceSamples,Patches.Num());
    const FString Acoustics=FString::Printf(TEXT("acoustic_walls=%d\nacoustic_bays=%d\nacoustic_cuts=%d\npit_room_blocks=%d\nfence_blocks=%d\ngrid_rev_blocks=%d\n"),
        AcousticWalls.Num(),AcousticBays.Num(),CutCount,PitRoomBlocks,FenceBlocks,GridRevBlocks);
    FString Styles=FString::Printf(TEXT("down_cabin=%d\ndown_track=%d\nup_cabin=%d\nup_track=%d\n"),
        DownCabinEvents,DownTrackEvents,UpCabinEvents,UpTrackEvents);
    for(int32 S=0;S<StyleCount(bRoadSport);++S)
        Styles+=FString::Printf(TEXT("style%d cars=%d blocks=%d shifts=%d texture_samples=%d\n"),
            S,StyleCounts[S],StyleBlocks[S],StyleShifts[S],EngineTexture[S].Num());
    Styles+=FString::Printf(TEXT("radio_samples=%lld\ncommentary_samples=%lld\n"),RadioSamples,CommentarySamples);
    FString Report=Out+Acoustics+Styles+FString::Printf(TEXT("rain_road_blocks=%d\nrain_glass_blocks=%d\nrain_road_peak=%.6f\nrain_glass_peak=%.6f\n"),
        RainRoadBlocks,RainGlassBlocks,RainRoadPeak,RainGlassPeak)+Trace+VoiceCastReport()+VoiceTrace;
    for(const FCaptureTap& Tap:CaptureTaps)
        Report.Appendf(TEXT("engine_tap audio_s=%.3f car=%d style=%d rpm=%.3f trpm=%.3f recorded_rpm=%.3f load=%.5f gear=%d speed=%.4f cabin=%d range=%.4f dop=%.6f target_dop=%.6f rear=%.6f\n"),
            double(Tap.Sample)/Rate,Tap.Car,Tap.Style,Tap.Rpm,Tap.TargetRpm,Tap.RecordedRpm,Tap.Load,Tap.Gear,Tap.Speed,Tap.Cabin,Tap.Range,Tap.Dop,Tap.TargetDop,Tap.Rear);
    for(const FCaptureTiming& Timing:CaptureTimings)
        Report.Appendf(TEXT("audio_generate audio_s=%.6f frames=%d ms=%.6f\n"),double(Timing.Sample)/Rate,Timing.Frames,Timing.Milliseconds);
    FFileHelper::SaveStringToFile(Report,*(CapturePath+TEXT(".txt")));
}

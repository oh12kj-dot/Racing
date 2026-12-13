#pragma once
#include "CoreMinimal.h"

class AActor;
class UAudioComponent;
class URaceOutputWave;
class FSimRecording;
struct FTrackGeometry;
struct SimPassEvent;

enum class ERaceSubtitle : uint8 { English, Japanese };

struct FRaceSubtitleText { FString English, Japanese; };

enum class ERaceAudioBus : uint8 { Radio, Commentary, Cabin, Live, Count };

class FRaceAudio
{
public:
    void Init(AActor* Owner,const FTrackGeometry& Track,const FString& Assets,const TArray<int32>& Styles,uint64 RaceSeed);
    void Update(const FSimRecording& Rec,double Time,double Dt,double Speed,bool bRunning,
        const FTransform& Listener,int32 CabinCar,int64 FinishFrame,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes,bool bGridPreview=false);
    void SetWetness(float Value); // selected environmental rain, 0..1; never modifies physics.
    void Discontinuity();
    void LoadSettings();
    void SaveSettings() const;
    static constexpr float MaxUserVolume=2.f;
    void SetVolume(ERaceAudioBus Bus,float Gain);
    float GetVolume(ERaceAudioBus Bus) const { return UserVolumes[static_cast<int32>(Bus)]; }
    void ToggleMute();
    void ToggleRadio();
    void ToggleCommentary();
    void ToggleSubtitle(ERaceSubtitle Language);
    bool SubtitleEnabled(ERaceSubtitle Language) const { return Language==ERaceSubtitle::English ? bEnglishSubtitles : bJapaneseSubtitles; }
    FRaceSubtitleText CurrentSubtitle() const;
    bool CuePitComparison(bool bResult,int64 Frame,int32 Car);
    bool IsRadioEnabled() const { return bRadioEnabled; }
    bool IsCommentaryEnabled() const { return bCommentaryEnabled; }
    bool IsMuted() const { return bMuted; }
    // Immersion idea 17: optional 5.1 output (FL FR FC LFE SL SR). Off by default; the stereo mix is unchanged.
    bool IsSurround() const { return bSurround; }
    void SetSurround(bool bOn);
    FString SurroundReport() const;
    void Save() const;
    void Stop();
private:
    struct FPatch { FVector P[4]; uint8 Kind; };
    struct FAcousticWall { FVector A,B; double TopA,TopB; };
    struct FPitAcousticBay { FVector Front, Along, Lateral; float HalfWidth=0.f; };
    void SetupAcoustics(const FTrackGeometry& Track,const FString& Assets);
    void RefreshAcousticWalls(const FVector& Ear);
    float PitRoomWeight(const FVector& Ear) const;
    float BarrierWeight(const FVector& Ear,const FVector& Source) const;
    struct FVoice
    {
        float Amp=0., PanL=.7071f, PanR=.7071f, Phase=0., Rev=0., GearPhase=0., GearAmp=0.;
        int32 Style=0;
        float Smooth=0., Rasp=0., EdgeLow=0., Intake=0., Texture=0., TexturePos=0., KerbPhase=0., Noise=0.;
        float Load=0., PreviousLoad=0., Dop=1., Drift=0., LastCycle=0., Pulse=1., Cut=0., Spool=0.;
        float TCabinMix=0., CabinEnvelope=0., Lift=0., ShiftPitch=0., DownAge=1.f, DownStrength=0., DownPhase=0.;
        float Pop=0., PopSize=0., Shift=0., Kerb=0., Gravel=0., Slip=0.;
        float KerbOut=0., GravelOut=0., SlipOut=0.;
        float RoadK[2]={}, RoadS[2]={}, RoadBreak[2]={}, RoadEnvelope[2]={};
        float RoadTone[2]={}, ScrubEnv[2]={}, KerbEdge[2]={};
        bool bContactCabin=false;
        float WetRoad=0.f,WetRoadEnvelope=0.f;
        float Fence=0., TFence=0.,
              TAmp=0., TPan=0., TRpm=0., TDop=1., TLoad=0., TRear=0., TCabin=0., TSpeed=0., TGear=0., TRange=0.;
        float Front=1.f, TFront=1.f; // 5.1 only: 1 = in front of the listener, 0 = behind
    };
    float UserVolumes[static_cast<int32>(ERaceAudioBus::Count)]={1.f,1.f,1.f,1.f};
    float SceneGain=1.f, TargetSceneGain=1.f;
    static constexpr int32 Rate=48000, TableSize=2048, MaxCars=24;
    static constexpr int32 CellCm=1000, VoiceLimit=6;
    static constexpr int32 TargetFrames=2880;
    static FIntPoint Cell(const FVector& P);
    uint8 Ground(const FVector& Hub,double Radius,const FTrackGeometry& Track,double S) const;
    void Generate(int32 Frames,bool bRunning);
    float Sample(const TArray<float>& Wave,float Phase) const;
    float Noise();
    void LoadMono(const FString& File,TArray<float>& Out);
    enum class ECall : uint8
    {
        Box, ServiceDone, StoppedAhead, Retired, RaceGreen, LeadChange, RaceFinish,
        RadioGreen, RadioAlongside, RadioClear, RadioLane, RadioRejoin, RadioPassed, RadioLost, RadioFlag,
        CastFormat5, CastFormat8, CastPitWindow, CastPitEntry, CastPass, CastLeadPressure, CastPackBattle,
        CastLeadClear, CastFinalLap, CastLeadPit, CastClosing, RadioClosing, CastPitCompareRejoin, CastPitCompareResult, CastGridPreview,
        CastQuiet, Count
    };
    enum class ESpeech : uint8 { Off, Radio, Broadcast };
    struct FSubtitleLine { int32 Start=0, End=0; FString English, Japanese; };
    struct FCastClip { TArray<float> PCM; TArray<FSubtitleLine> Lines; float RMS=0.f; };
    void LoadSubtitleTimings(const FString& Assets);
    bool HasSubtitles() const { return bEnglishSubtitles || bJapaneseSubtitles; }
    void AdvanceSilentSpeech(int32 Frames);
    static constexpr int32 CallCount=static_cast<int32>(ECall::Count);
    static uint8 RolesFor(int32 Cue);
    void LoadVoiceCast(const FString& Assets,uint64 RaceSeed);
    uint8 RequestedMask(int32 Cue,ESpeech Mode,int32 Car) const;
    uint8 ResolvedMask(int32 Cue,uint8 Requested) const;
    FString VoiceCastReport() const;
    void ResetSpeech();
    bool PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec=0);
    // Immersion idea 7: other wordings of a cue and a spoken car-number callout ahead of a cue about one car.
    // Both are optional files; an older 78-clip bank plays exactly as before, with the car tag in the subtitles.
    static bool NamesCar(ECall Kind);
    const FCastClip& PickWording(int32 Cue,uint8 Mask,int64 Frame,int32& Wording) const;
    void LoadExtraSpeech(const FString& Assets);
    void DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
        uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes);
    void Dispatch(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin);
    const FTrackGeometry* Geometry=nullptr;
    TMap<FIntPoint,TArray<int32>> Cells;
    TArray<FPatch> Patches;
    TArray<FAcousticWall> AcousticWalls;
    TArray<FPitAcousticBay> AcousticBays;
    TArray<int32> LocalWalls;
    FVector WallQueryAt=FVector::ZeroVector;
    bool bHaveWallQuery=false,bReferenceAcoustics=false;
    float HeardRoom=0.f, TargetRoom=0.f;
    int32 CutFade=0, CutCount=0, PitRoomBlocks=0, FenceBlocks=0, GridRevBlocks=0;
    TWeakObjectPtr<UAudioComponent> Component;
    TWeakObjectPtr<URaceOutputWave> Stream;
    TArray<float> Sine, Soft[5][3], Hard[5][3], PA[2], EngineTexture[5];
    FCastClip Clips[CallCount][4];
    static constexpr int32 MaxWordings=3;
    // Heap-held so the game mode's inline layout does not grow: voice-N-vK(-mX).wav at WordingAt(N,K-1,X),
    // callout-N.wav / callout-N-f.wav at CalloutAt(N-1,Female).
    TArray<FCastClip> Wordings, Callouts;
    static int32 WordingAt(int32 Cue,int32 K,uint8 Mask) { return (Cue*MaxWordings+K)*4+Mask; }
    static int32 CalloutAt(int32 Car,int32 Female) { return Car*2+Female; }
    FCastClip Composed[2];                         // callout + cue, alternated so a radio tail never dangles
    int32 ComposedAt=0;
    FString SpeechTagEn, SpeechTagJa;              // car tag for subtitles when no callout was spoken
    bool bTagEveryLine=false;
    uint64 VoiceSeed=0;
    uint8 BroadcastMask=0;
    uint8 RadioMask[MaxCars]={};
    const FCastClip* ActiveVoice=nullptr;
    const FCastClip* TailVoice=nullptr;
    FString VoiceReportPath,VoiceTrace;
    ESpeech Speech=ESpeech::Off;
    int32 SpeechCar=INDEX_NONE, Clip=INDEX_NONE, ClipIndex=0, ClipPriority=0;
    int32 SquelchTailIndex=0;
    int32 StableLeader=INDEX_NONE, CandidateLeader=INDEX_NONE, Hazard=INDEX_NONE, AnnouncedHazard=INDEX_NONE;
    int64 LeaderSince=0, HazardSince=0, LastCall=-3600;
    int64 LastKind[static_cast<int32>(ECall::Count)]={};
    int32 Alongside=INDEX_NONE, Clearing=INDEX_NONE, ClosingOn=INDEX_NONE;
    int64 AlongsideSince=0, ClearanceSince=0, ClosingSince=0;
    int32 TrackedLeader=INDEX_NONE, TrackedSecond=INDEX_NONE;
    double TrackedGap=0.;
    int64 GapSince=0;
    bool bGridPreviewPlayed=false;
    bool bCalledAlongside=false, bMentionedFormat=false, bMentionedPitWindow=false, bMentionedFinal=false, bRadioFinished=false;
    int64 RadioSamples=0, CommentarySamples=0;
    float SpeechDuck=0.f, BroadcastBedPower=0.f;
    bool bRadioEnabled=true, bCommentaryEnabled=true;
    bool bEnglishSubtitles=false, bJapaneseSubtitles=false;
    static constexpr int32 ReflectionSize=8192;
    TArray<float> RefL, RefR; // delay buffers stay off the game-mode inline property layout
    int32 RefAt=0, Solo=-1, StyleCounts[5]={}, StyleBlocks[5]={}, StyleShifts[5]={};
    TArray<int16> Block, Capture;
    TArray<int16> Surround;          // 6-channel copy of the block when 5.1 is on; Block itself stays stereo
    bool bSurround=false;
    TWeakObjectPtr<AActor> OutputOwner;
    float LfeA=0.f, LfeB=0.f;
    int64 SurroundBlocks=0;
    int32 SurroundRebuilds=0;
    void CreateOutput();
    int32 OutputChannels() const { return bSurround ? 6 : 2; }
    int32 OutputFrameBytes() const { return OutputChannels()*int32(sizeof(int16)); }
    FString CapturePath, Trace;
    FVector Stands[2]={}, LastListener=FVector::ZeroVector;
    FVoice Voice[MaxCars];
    uint32 Random=0x1c0773bdu;
    bool bHaveListener=false,bMuted=false,bEnabled=false,bWasAudible=false,bDidPlay=false,bCaptureNoDownshift=false;
    int64 LastFrame=-1, Blocks=0, PausedSamples=0, AudibleSamples=0, PausedBlocks=0, HighSpeedBlocks=0;
    int32 DownCabinEvents=0, DownTrackEvents=0, UpCabinEvents=0, UpTrackEvents=0;
    int32 MaxVoices=0, CabinBlocks=0, TrackBlocks=0, PopEvents=0, ShiftEvents=0, KerbBlocks=0, GravelBlocks=0,
        SlipBlocks=0, SeekCount=0, StartEvents=0, FinishEvents=0, PAKind=-1, PAIndex=0, MaxSample=0;
    int64 DeviceSamples=0;
    bool bReferenceCabinContacts=false;
    int32 CabinKerbCount[2]={}, CabinBrakeScrubBlocks=0;
    int32 LastQueued=0;
    double FracSamples=0.;
    float Master=0., Crowd=0., CrowdT=0., CrowdPan=0., Cheer=0., PAClock=0., PAPan=0.;
    float Wetness=0.f,RainTargetGlass=0.f,RainGlass=0.f,RainTick=0.f,RainTickPan=.5f;
    uint32 RainRandom=0xe93481a5u;
    int32 RainCountdown=0,RainRoadBlocks=0,RainGlassBlocks=0;
    float RainRoadPeak=0.f,RainGlassPeak=0.f;
    float WindL=0., WindR=0., MidL=0., MidR=0., PACarrier=0., CrowdPhase=0., Distant=0., DistantT=0., DistantRPM=0.;
};

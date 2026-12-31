#pragma once
#include "RaceStewardSpeech.h"
#include "CoreMinimal.h"
#include "CornerTable.h"
#include "RoadSportRoster.h"
#include "RaceLineup.h"
#include "RaceDirector.h"
#include "BroadcastReplay.h"
#include "RaceVenuePA.h"
#include "CommentaryMemory.h"
#include "CornerCompare.h"
#include "PitComparison.h"
#include "SeriesStore.h"
#include "RaceAbilityTalk.h"

class AActor;
class UAudioComponent;
class URaceOutputWave;
class FSimRecording;
struct FSimFrame;
struct FTrackGeometry;
struct SimPassEvent;

enum class ERaceSubtitle : uint8 { English, Japanese };

struct FRaceSubtitleText { FString English, Japanese; };

enum class ERaceAudioBus : uint8 { Radio, Commentary, Cabin, Live, Count };

// Commentary facts found by the game mode's incident scan (docs/broadcast-liveliness.md). Appended in
// frame order at the frame of detection and never changed, so what is said does not depend on how far
// the recording has been simulated. Kind: 0 off, 1 spin, 2 slow, 3 retired, 4 incident over, 5 turned round.
struct FRaceIncidentNote
{
    // Contact and Yellow (docs/commentary-common-gaps.md item 3): a new car/car touch, with the other car
    // in Car2, and a car that the yellow-flag display has just started to show as stopped.
    enum EKind : uint8 { Off, Spin, Slow, Retired, End, Turned, Contact, Yellow };
    int64 Frame=0;
    int32 Car=INDEX_NONE;
    uint8 Kind=Off;
    bool bMinor=false;
    uint8 Dnf=0;
    int32 Car2=INDEX_NONE;
};

// What the live director showed at one recording frame; all INDEX_NONE when it is not broadcasting.
struct FRaceAudioOnAir
{
    int32 Car=INDEX_NONE, Car2=INDEX_NONE;
    int32 ObjectId=INDEX_NONE; // E1: spectator/object being shown
    FString Story;
    double StartT=0.;
    int64 Frame=-1;
    bool Shows(int32 Which) const { return Which>=0 && (Which==Car || Which==Car2 || Which==ObjectId); }
    bool ShowsAny() const { return Car!=INDEX_NONE || Car2!=INDEX_NONE || ObjectId!=INDEX_NONE; }
};

class FRaceAudio
{
public:
    // Call before Update each frame. Shown is a ring indexed by recording frame % size (empty when not
    // broadcasting), Newest its latest frame; it has to outlive the tick. Notes only until Update returns.
    // docs/commentary-phase456.md section 4: the instant replay on air (nullptr otherwise), the live clock and
    // whether it is the finish recap. Call before Update each frame.
    void SetReplay(const FBroadcastReplay::FClip* Shown,double LiveSeconds,bool bRecap,int32 Broke=0);
    void SetBroadcastContext(TConstArrayView<FRaceAudioOnAir> Shown,int64 Newest,TConstArrayView<FRaceIncidentNote> InNotes)
    { Ring=Shown; NewestShot=Newest; Notes=InNotes; OnAir=ShotAt(Newest); }
    // Screen match (docs/screen-match.md): what the commentary asks of the director at a recording frame.
    void DirectorAsks(int64 Frame,FDirectorCall& Request,FDirectorLock& Lock) const;
    void TraceShot(int64 Frame,int32 Car,int32 Car2,int32 ObjectId,int32 Kind,const FString& Story);
    void TraceHitch(int64 Frame,int32 Span);
    void Init(AActor* Owner,const FTrackGeometry& Track,const FString& Assets,const TArray<int32>& Styles,uint64 RaceSeed,bool bFormula=false,bool bRoad=false,bool bPenalties=false);
    void Update(const FSimRecording& Rec,double Time,double Dt,double Speed,bool bRunning,
        const FTransform& Listener,int32 CabinCar,int64 FinishFrame,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes,bool bGridPreview=false);
    void SetWetness(float Value); // selected environmental rain, 0..1; never modifies physics.
    void Discontinuity();
    // A replay or the finish review starts or ends: the sound stops, but what was said, and when, is kept.
    void ReplayCut(double LiveSeconds);
    // A line is being said, or a pass call is waiting for its turn: a replay starting now would cut or lose it.
    bool HoldsReplay(int64 Frame) const;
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
    // The time before the race: Seconds from -Length to 0 while Grid, the recording's first frame, is shown. Called
    // after Update. The venue announcer speaks, and between its two sentences and the opening call the commentary has two
    // lines at most (docs/commentary/design-contract-2.md 5). Shown: the car the camera has as its subject, or none.
    void UpdateGridShow(double Seconds,double Length,const FSimFrame& Grid,uint32 RaceLaps,int32 Shown,double ShownSince,double ShownLeft)
    {
        const int64 Frame=FMath::FloorToInt64(Seconds*SimFrameHz), Show=FMath::RoundToInt64(Length*SimFrameHz);
        if(GridFrame==0) GridTold=GridTopics=0;
        GridFrame=FMath::Min<int64>(Frame,-1); bGridTicked=true;
        if(!bEnabled || !bWasAudible) return;
        VenuePA.DispatchGrid(Frame,Show,Grid);
        DispatchGridTalk(Frame,Show,Grid,RaceLaps,Shown,ShownSince,ShownLeft);
    }
    // The recorded lines about the length of a race know two races: 5 laps without a stop and 8 with one that must be
    // made. In any other race they are left out, and so is what they say about cars that still have to stop.
    void SetRaceFormat(uint32 Laps,bool bNoStops,bool bInMustStop) { SpokenLaps=(Laps==5 && bNoStops) || (Laps==8 && bInMustStop) ? Laps : 0; bMustStop=bInMustStop; }
    // The series this race belongs to (null: a race on its own): the results before it and, once the leader has finished,
    // the order at the shown frame; bTopTen: the places that score are settled. Set before Update.
    void SetSeries(const RaceSeries::FStore* Before,const RaceSeries::FRace* Now,bool bTopTen);
    bool CuePitComparison(const FPitComparison::FView& V,int64 Frame);
    // Screen match (docs/screen-match.md): the cars the playing broadcast clip is about.
    struct FSpeakingSubject { int32 Cue=INDEX_NONE, Car=INDEX_NONE, Car2=INDEX_NONE, ObjectId=INDEX_NONE; int64 Start=-1; };
    bool SpeakingSubject(FSpeakingSubject& Out) const;
    bool HasVoiceReport() const { return !VoiceReportPath.IsEmpty(); }
    void TraceVisibility(int64 Frame,double Dt,const FSpeakingSubject& S,bool bSeen,bool bSeen2,int32 ShotCar,int32 ShotCar2,int32 ShotKind);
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
    void ReadOptions();
    /** One kind of engine in this race. One class: every model of it. Two: only the ones on the grid. */
    struct FSoundModel { ERaceClass Class; int32 Model; bool operator==(const FSoundModel&) const=default; };
    TArray<FSoundModel> Sounds;
    void GiveEngines(const TArray<int32>& Styles);
    void LoadTyreWidth(int32 S,const FString& Assets);
    void SetupAcoustics(const FTrackGeometry& Track,const FString& Assets);
    void RefreshAcousticWalls(const FVector& Ear);
    float PitRoomWeight(const FVector& Ear) const;
    float BarrierWeight(const FVector& Ear,const FVector& Source) const;
    struct FVoice
    {
        float Amp=0., PanL=.7071f, PanR=.7071f, Phase=0., Rev=0., GearPhase=0., GearAmp=0.;
        int32 Style=0;                      // which of Sounds
        int32 Model=0;                      // its model in its class
        bool bFormula=false, bRoad=false;   // its class; neither: GT3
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
    int32 FramesToMake(URaceOutputWave* W,double Dt);
    void QueueBlock(URaceOutputWave& W);
    template<bool bCapture>
    void Generate(int32 Frames,bool bRunning,int32 CaptureFrames=0);
    void CaptureEngineTap(int32 Sample,int32 Car);
    static void SaveCaptureWave(const FString& Path,const TArray<int16>& PCM);
    float Sample(const TArray<float>& Wave,float Phase) const;
    float Noise();
    void LoadMono(const FString& File,TArray<float>& Out);
    enum class ECall : uint8
    {
        Box, ServiceDone, StoppedAhead, Retired, RaceGreen, LeadChange, RaceFinish,
        RadioGreen, RadioAlongside, RadioClear, RadioLane, RadioRejoin, RadioPassed, RadioLost, RadioFlag,
        CastFormat5, CastFormat8, CastPitWindow, CastPitEntry, CastPass, CastLeadPressure, CastPackBattle,
        CastLeadClear, CastFinalLap, CastLeadPit, CastClosing, RadioClosing, CastPitCompareRejoin, CastPitCompareResult, CastGridPreview,
        CastQuiet,
        // December 2026 variation work. Every cue from CastQuiet on is optional; a missing situational
        // cue falls back to its plain cue (CueFallback), so an older bank plays as before.
        RadioFlagWin, RadioFlagPodium, RadioFlagGained, RadioFlagLost, CastPassFront, CastFinalLapClose,
        RaceFinishClose, RetiredGravel, RadioGreenWet, RaceGreenWet, CastGridPreviewWet, CastQuietWet,
        CastFastestLap, RadioFastestLap, RadioPersonalBest, RadioTyresIn, RadioTyresCold, RadioPush,
        RadioSave, RadioTwoToGo, RadioLastLap, RadioGoodStart, RadioBadStart, RadioDefend,
        RadioNumPosition, RadioNumGapAhead, RadioNumGapBehind, CastQuietLate,
        CastOpenGT3Dry5, CastOpenGT3Dry8, CastOpenGT3Wet5, CastOpenGT3Wet8,
        CastOpenFormula5, CastOpenFormula8, CastOpenRoad5, CastLaunchGain,
        // Radio variety: gap trend openers (a number piece follows), lap milestones and quiet-time facts.
        RadioNumGapAheadDown, RadioNumGapAheadUp, RadioNumGapBehindDown, RadioNumGapBehindUp,
        RadioThreeToGo, RadioHalfway, RadioTyresGood, RadioTyresHot, RadioLapImproved, RadioLapConsistent,
        RadioQuickerThanAhead, RadioAheadQuicker, RadioBehindQuicker, RadioBehindLostTime, RadioEncourage,
        // Broadcast liveliness (docs/broadcast-liveliness.md): incidents, composed calls, wrap-up, hot delivery.
        CastSpin, CastMoment, CastOffTrack, CastOffTrackMinor, CastSlowCar, CastRetiredGravel, CastRetired,
        CastBackUnderway, CastDownTo, CastUpInto, CastLeadingBy, CastGapChasing, CastBigMover, CastFastestRecap,
        CastWinner, CastMargin, CastSecond, CastThird, CastWrapLedAll, CastWrapStarted, CastWrapClose, CastWrapClean,
        LeadChangeHot, CastPassFrontHot, RaceFinishHot, CastFinalLapHot,
        // Screen match revision 2: the battle on screen.
        CastOnAirBattle,
        CastContact, CastYellow, CastRadioPush, CastRadioSave, CastRadioLaps, CastRadioBest,
        CastAskBattle, CastAskLate, CastAskTyres, CastRecapTime, CastStopTime, CastFromNation, CastTeam, CastStartedFrom,
        CastBio,   // 123: lead-in to a driver backstory (docs/driver-backstories.md)
        // 124-145 (docs/commentary-phase456.md): where and why a pass happened, corner talk, tally, gaps, replay talk.
        CastPassWhere, CastWhyBrake, CastWhyExit, CastWhyTow,
        CastCornerHairpin, CastCornerEsses, CastCornerFast, CastCornerMedium, CastCornerStraight,
        CastPassTally, CastRecallPass, CastGapDown, CastGapUp, CastTalkCraft, CastTalkTyres, CastTalkTrack,
        CastReplayBrake, CastReplayExit, CastReplayTow, CastReplayInside, CastReplayOutside, CastReplayPlain,
        // 146-160 (docs/commentary/design-contract.md): the analyst on a gap's trend, storyline payoff, projection,
        // predictions, asides, driver of the day, the pit reporter after a box call, strategy, a hot closing gap,
        // and the driver asking for the gap ahead.
        CastGapTrendCloser, CastGapTrendSteady, CastGapTrendWider, CastStoryPayoff, CastProjectCatch,
        CastPredictMove, CastPredictRight, CastPredictWrong, CastAside, CastDriverOfDay, CastDriverOfDayWhy,
        CastRadioBox, CastStillToStop, CastGapDownHot, RadioAskGapAhead,
        // 161-168 (docs/commentary/design-contract-2.md 1): the analyst over the replay of an incident ("On" and "Out" once
        // the recording of the same clip shows it), the word that opens a replay and the one that hands back to live.
        CastReplaySpin, CastReplaySpinOn, CastReplayContact, CastReplayContactOut, CastReplayOff, CastReplayOffOn,
        CastReplayIntro, CastReplayBack,
        // 169-179 (docs/commentary/design-contract-2.md 2 and 3): where one car gains on the next over two laps, and
        // what the stops, the tyres and the pace mode say about the strategy.
        CastCornerGain, CastCornerLose, CastStraightBehind, CastStraightAhead, CastBrakeLater,
        CastUndercut, CastOvercut, CastPitSame, CastFresherTyres, CastPacePush, CastPaceSave,
        // 180-189 (docs/commentary/design-contract-2.md 4 and 5): calm and hot versions of the battle lines, and the
        // time before the race.
        CastBattleCalm, CastBattleHot, CastPressureCalm, CastPressureHot,
        CastGridDry, CastGridWet, CastGridFormat5, CastGridFormat8, CastGridPair, CastGridBio,
        // 190-201 (docs/commentary/design-contract-2.md 8): the series, before, during and after a race.
        CastSeriesOpen, CastSeriesFinale, CastSeriesPole, CastSeriesGrid, CastSeriesTight, CastSeriesRivals,
        CastSeriesTraded, CastSeriesProvisional, CastSeriesWinLead, CastSeriesSameLead, CastSeriesNewLead, CastSeriesChampion,
        CastStewardReview, CastStewardWarning, CastStewardFive, CastStewardTen, CastFinishPending,
        CastStrategyGridChoice, CastStrategySecondCompound, CastStrategyOldTyres, CastStrategyUndercutFailed,
        // 211-217: a driver's strong or weak point, only when the record shows it (RaceAbilityTalk.h).
        CastAbilityRainStrong, CastAbilityRainWeak, CastAbilityStartStrong, CastAbilityStartWeak,
        CastAbilityPole, CastAbilityFrontThree, CastAbilityStint,
        Count
    };
    enum class ESpeech : uint8 { Off, Radio, Broadcast };
    struct FSubtitleLine { int32 Start=0, End=0; FString English, Japanese; };
    struct FCastClip { TArray<int16> PCM; TArray<FSubtitleLine> Lines; float RMS=0.f; }; // 16-bit, as on disk
    void LoadSubtitleTimings(const FString& Assets);
    bool HasSubtitles() const { return bEnglishSubtitles || bJapaneseSubtitles; }
    void AdvanceSilentSpeech(int32 Frames);
    static constexpr int32 CallCount=static_cast<int32>(ECall::Count);
    static uint8 RolesFor(int32 Cue);
    static bool IsRadioCue(int32 Cue);
    static int32 CueFallback(int32 Cue);
    static bool CombinesLines(int32 Cue);
    int32 CrewFor(int32 Cue) const;
    bool HasCue(ECall Kind,uint8 Mask) const;
    void LoadVoiceCast(const FString& Assets,uint64 RaceSeed,bool bPenalties);
    uint8 RequestedMask(int32 Cue,ESpeech Mode,int32 Car) const;
    uint8 ResolvedMask(int32 Cue,uint8 Requested) const;
    FString VoiceCastReport() const;
    void ResetSpeech();
    void ResetSpeechAtReplay(int64 Live);
    void ResetBroadcastHistory();
    bool PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec=0,int32 Car2=INDEX_NONE);
    // Every wording of these cues may point at a second car, so both must be on air.
    static bool IsPairCue(ECall Kind);
    /** Cars of two classes do not race each other: no battle, pass or comparison between them is spoken of. */
    bool SameClass(int32 Car,int32 Other) const;
    bool RefusePair(ECall Kind,int32 Car,int32 Other);
    static void RequiredCars(ECall Kind,int32 Car,int32 Car2,int32 TailCar,bool bSlotOnly,int32& R1,int32& R2);
    FSpeakingSubject Speaking;
    ECall RaceOpeningCue(uint32 Laps) const;
    uint32 SpokenLaps=0;
    bool bMustStop=false;
    bool HasOpeningDeck(ECall Kind) const;
    bool PlayRaceOpening(ECall Kind,int64 Frame);
    int32 RaceOpeningWording=INDEX_NONE, ForcedOpeningWording=INDEX_NONE;
    bool bRaceOpeningCommitted=false, bLaunchNews=false;
    int32 LaunchNewsCar=INDEX_NONE;
    uint32 LaunchNewsPosition=0;
    int64 LaunchNewsSince=0;
    // Immersion idea 7: other wordings of a cue and a spoken car-number callout ahead of a cue about one car.
    // Both are optional files; an older 78-clip bank plays exactly as before, with the car tag in the subtitles.
    static bool NamesCar(ECall Kind);
    const FCastClip& PickWording(int32 Crew,int32 Cue,uint8 Mask,int64 Frame,int32& Wording);
    // Situational cue (idea 3), or the plain cue it falls back to when the bank lacks it.
    ECall Situational(ECall Wanted) const;
    bool PlayNumber(ECall Prefix,int32 Slot,int64 Frame,int32 Car,int32 RepeatSec);
    // Joins pieces of clips into one buffer that is neither playing nor fading out.
    struct FPiece { const FCastClip* Source=nullptr; int32 Start=0, End=0, GapAfter=0; };
    const FCastClip* Compose(TConstArrayView<FPiece> Pieces,int32 FirstCaption,const FSubtitleLine* Lead);
    struct FLapNews { int32 Fastest=INDEX_NONE; uint32 Best=0; }; // new race fastest lap; cars with a new personal best
    FLapNews TrackFrame(const FSimFrame& A,const FSimFrame& B,int64 Frame);
    void ScanHistory(const FSimRecording& Rec,int64 To);
    void LoadExtraSpeech(const FString& Assets);
    void DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
        uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes);
    void Dispatch(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin);
    const FTrackGeometry* Geometry=nullptr;
    TArray<RaceCorners::FCorner> Corners; // docs/commentary-phase456.md 2.1
    const FSimRecording* Recording=nullptr; // set by DispatchSpeech: the evidence of a pass looks back up to 12 s
    struct FPassEvidence
    {
        bool bValid=false;
        int64 SwapTick=-1; double SwapS=-1.;
        int32 Corner=0, Part=0, Side=0;        // Part: 0 straight, 1 entry, 2 exit. Side: 0 none, 1 inside, 2 outside
        double SideM=0., BrakeC=-1., BrakeO=-1., ExitDv=-1000., TowGap=-1.;
        bool bThrottle=false, bInline=false;
        int32 Why=0;                           // 0 none, 1 brake, 2 exit, 3 tow
    };
    FPassEvidence GatherPassEvidence(int32 Car,int32 Opp,int64 Frame) const;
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
    static constexpr int32 EngineBandCapacity=5, SoundCapacity=MaxCars;
    static_assert(SoundCapacity>=RoadSportRoster::FamilyCount);
    TArray<float> Sine, Soft[SoundCapacity][EngineBandCapacity], Hard[SoundCapacity][EngineBandCapacity], PA[2], EngineTexture[SoundCapacity];
    float RoadTyreWidth[SoundCapacity]={};
    static constexpr int32 MaxWordings=6, CrewSets=3, MaxReplies=3, NumberSlots=59;
    // Heap-held so the game mode's inline layout does not grow. Bank: voice-N(-vK)(-cS)(-mX).wav at
    // BankAt(S,N,K,X) with K=0 for the plain wording; the spoken car callout is two pieces played in
    // sequence, calloutnum-N(-f).wav ("Car fourteen,") at CalloutNumberAt(N-1,Female) and
    // calloutsur-P(-f).wav (the surname alone) at CalloutSurnameAt(P-1,Female), where P is the pool
    // index RaceRoster drew for the car this race (names rotate between races, so number and surname
    // are separate clips); reply-N-K(-cS)(-f).wav at ReplyAt(S,N,K-1,Female);
    // num-*(-cS)(-f).wav at NumberAt(S,Slot,Female).
    TArray<FCastClip> Bank, CalloutNumbers, CalloutSurnames, Replies, Numbers;
    static int32 BankAt(int32 Crew,int32 Cue,int32 K,uint8 Mask) { return ((Crew*CallCount+Cue)*(1+MaxWordings)+K)*4+Mask; }
    static int32 CalloutNumberAt(int32 Car,int32 Female) { return Car*2+Female; }
    static int32 CalloutSurnameAt(int32 Pool,int32 Female) { return Pool*2+Female; }
    // Numbers the presenter appends to a composed call: P1-P24, 0.1-2.9 s, 3-9 s, 2-7 laps to go.
    // Cast slots, in the order of cast_pieces() in render_race_speech.py: 0-23 P1-P24, 24-52 0.1-2.9 s, 53-59
    // 3-9 s, 60-65 2-7 laps to go, then (common gaps) 66-96 10-40 s, 97-99 lap minutes, 100-159 lap seconds,
    // 160-169 lap tenths, 170-185 nations, 186-209 teams.
    // 233-238 (docs/commentary/design-contract.md): "about two laps." ... "about seven laps." (castnum-lc2 ... lc7).
    // 239-249: the real Formula teams (castnum-kf1 ... kf11), in the order of FormulaRoster::ETeam.
    static constexpr int32 CastSlotCount=250, CastFirstRealTeam=239, CastFirstCatchLaps=233, CastFirstTurnIn=210, CastFirstTurnOut=220, CastSideInside=230, CastSideOutside=231, CastDownStraight=232, CastFirstLapMinute=97, CastFirstLapSecond=100, CastFirstLapTenth=160,
        CastFirstNation=170, CastFirstTeam=186;
    static int32 CastPositionSlot(uint32 Position) { return Position>=1 && Position<=24 ? int32(Position)-1 : INDEX_NONE; }
    static int32 CastGapSlot(double Seconds);
    static int32 CastLapsSlot(int32 Laps) { return Laps>=2 && Laps<=7 ? 60+Laps-2 : INDEX_NONE; }
    static int32 CastCatchLapsSlot(int32 Laps) { return Laps>=2 && Laps<=7 ? CastFirstCatchLaps+Laps-2 : INDEX_NONE; }
    static int32 CastSecondsSlot(int32 Seconds) { return Seconds>=3 && Seconds<=9 ? 53+Seconds-3 : Seconds>=10 && Seconds<=40 ? 66+Seconds-10 : INDEX_NONE; }
    static bool CastLapTimeSlots(double Seconds,int32& Minute,int32& Second,int32& Tenth);
    static int32 CastNationSlot(int32 Car);
    int32 CastTeamSlot(int32 Car) const;
    static FString CastSlotName(int32 Slot);
    TArray<FCastClip> CastSlots; // [slot*2+female]
    // A call built from parts: [car callout] + cue + [number] or [car name]. A missing part refuses the call.
    // Slot2 and Slot3 follow Slot (a lap time is three pieces). Follow is a broadcast line said after the clip:
    // the analyst's word after team radio heard in the broadcast (common gaps item 4).
    struct FParts { int32 Slot=INDEX_NONE, TailCar=INDEX_NONE, Car2=INDEX_NONE, Slot2=INDEX_NONE, Slot3=INDEX_NONE;
        bool bForceCallout=false, bSlotOnly=false; ECall Follow=ECall::Count;
        int32 BioWording=0; bool bNoCallout=false;
        bool bGridBio=false, bGridLead=false;   // before the race: the car's story without the analyst, with or without the lead-in
        bool bNameInTurn=false;   // no name when the line before this one opened with a name
        bool bYield=false, bTerminalOfficial=false; int32 Topic=0; };   // BioWording 1-2: lead + the car's story + the analyst's note
    FParts PendingParts;
    // docs/commentary-phase456.md section 3: topic fills, which a pass, an incident or a contact may cut short.
    enum ETopic : int32 { TopicNone=0, TopicGapDown, TopicGapUp, TopicRecall, TopicTally, TopicCorner, TopicCraft, TopicTyres, TopicTrack, TopicCount };
    struct FPassNote { int32 Car=INDEX_NONE, Corner=0, Part=0; int64 Tick=0; };
    TArray<FPassNote> PassNotes;
    int64 TopicAt[TopicCount]={};
    int64 CornerKindAt[5]={};
    uint8 TopicUses[TopicCount]={};
    bool bTallySaid=false;
    uint8 CornerUses[5]={};
    TArray<int32> RecentReplay;                    // the last eight replay wordings, cue*16+wording
    uint8 ReplayUsed[6]={};                        // wordings of the replay lines already spoken, per cue (bit per wording)
    FPassEvidence EvidenceCache; int32 EvidenceCar=INDEX_NONE, EvidenceOpp=INDEX_NONE; int64 EvidenceFrame=-36000;
    int64 SilenceFrom=-1; int32 SilenceBy[6]={};   // voice_silence: frames of a quiet spell and what held the fills back
    bool bYieldable=false;
    uint32 CornerKindSaid=0;
    struct FReplayVoice
    {
        bool bActive=false, bDecided=false, bPlayed=false, bCarried=false;
        double Start=0., End=0., SwapT=0., Live=0., V0=0.;
        int32 Car=INDEX_NONE, Opp=INDEX_NONE, Wording=-1, Outcome=1;
        int32 Cue=-1, Frames=0, LastDrop=0; double LastPicture=0.;
        uint8 Kind=0; int32 Intro=-1; bool bIntroSaid=false; // the opening word, when it fits before the line
    } ReplayVoice;
    void DispatchReplay(const FSimRecording& Rec,int64 I,double PictureSeconds);
    bool bPrevReplay=false, bRecapShown=false;     // the finish review is on air: older pictures, no speech
    bool bIncidentReplay=true;                     // -SimAppNoIncidentReplay: also the opening and closing words
    int64 ReplayBackAt=-1;                         // live frame at which a replay ran to its end
    int32 IncidentReplayCue(int64 Live,int32& Skip) const;
    int64 InsertSince=-1;                          // live frame at which the replay or review now on air began
    bool DispatchTopics(int64 Frame,const FSimFrame& B,int32 Lead,uint32 LapNow,bool bNoNameOnly=false);
    int32 CornerOfS(double S,int32& Part) const;
    bool bAoyama() const { return Geometry && Corners.Num()==7 && Geometry->Length>3500. && Geometry->Length<4200.; }
    bool PlayComposed(ECall Kind,int32 Priority,int64 Frame,int32 Car,const FParts& Parts,int32 RepeatSec=0);
    bool CalloutClips(int32 Car,const FCastClip*& Number,const FCastClip*& Surname) const;
    static bool IsUrgentClass(ECall Kind);
    static bool IsHot(ECall Kind) { return Kind==ECall::CastSpin || (Kind>=ECall::LeadChangeHot && Kind<=ECall::CastFinalLapHot) || Kind==ECall::CastGapDownHot ||
        Kind==ECall::CastBattleHot || Kind==ECall::CastPressureHot; }
    float ClipGain=1.f;
    TArray<int16> FadeOut; int32 FadeIndex=0; float FadeBase=1.f; // the tail of a clip that a new call replaced
    static int32 ReplyAt(int32 Crew,int32 Cue,int32 K,int32 Female) { return ((Crew*CallCount+Cue)*MaxReplies+K)*2+Female; }
    static int32 NumberAt(int32 Crew,int32 Slot,int32 Female) { return (Crew*NumberSlots+Slot)*2+Female; }
    const FCastClip& BankClip(int32 Crew,int32 Cue,int32 K,uint8 Mask) const;
    FCastClip Composed[3];                         // pieces joined at play time; never the playing or fading buffer
    int32 ComposedAt=0;
    // Idea 2: the wording, reply and lead take last heard per cue, so the next call picks another one.
    int8 LastWording[CallCount]={}, LastReply[CallCount]={}, LastLead[CallCount]={};
    uint8 RadioCrew[MaxCars]={};
    // Ideas 3, 4 and 6: what the radio and the broadcast follow beyond the original cues. Rebuilt after a seek.
    bool bHistoryKnown=false;
    int64 HistoryTo=-1;
    int8 GridPos[MaxCars]={};
    double PersonalBest[MaxCars]={}, FastestLap=0.;
    int32 FastestCar=INDEX_NONE;
    bool bTyresIn=false, bTyresCold=false, bMentionedTwoToGo=false, bMentionedLastLap=false, bMentionedStart=false;
    int32 PendingNumber=INDEX_NONE;                // number slot PlayNumber hands to PlaySpeech
    uint32 PaceShown=0, PaceCandidate=0;
    int64 PaceSince=0, StintSince=-1;
    int32 HeardPosition=0, CandidatePosition=0;
    int64 PositionSince=0;
    // Radio variety. Lap times are rebuilt with the history; the rest is cleared by ResetSpeech (no backfill).
    double LastLap[MaxCars]={}, PrevLap[MaxCars]={};
    struct FLapFact { int32 Cue=INDEX_NONE; int32 Rule=0; int64 Expires=0; double Own=0., Rival=0.; };
    FLapFact PendingLapFact;
    int64 LastFillerAt=-3600, LastReplyAt=-3600, CabinCrossAt=-3600, HotSince=-1;
    bool bMentionedThreeToGo=false, bMentionedHalfway=false, bTyresGood=false;
    int32 EncourageCount=0;
    // No car alongside, no stopped car ahead, no clearance due, and six seconds since any of those was said.
    bool RadioCalm(int64 Frame) const;
    static int32 ReplyChance(int32 Cue);
    FString SpeechTagEn, SpeechTagJa;              // car tag for subtitles when no callout was spoken
    bool bTagEveryLine=false;
    int32 TagLines=1;                              // lines that carry the car tag when not every line does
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
    int64 DropLogAt[static_cast<int32>(ECall::Count)]={};   // diagnostic speech-drop log throttle
    // Broadcast pass calls that were refused (cooldown / clip playing) wait here and are revalidated every frame.
    // Depth 1; never holds PCM; cleared by ResetSpeech so seek, pause and non-1x playback never backfill.
    struct FDeferredPass { bool bValid=false; int32 Car=INDEX_NONE, Opp=INDEX_NONE; int64 EventFrame=0; };
    FDeferredPass PendingPass;
    int32 LastDropReason=0;                                  // 0 spoken, else PlaySpeech's refusal reason (see voice_drop)
    int64 ClipEndedAt=-3600, LastPassClassAt=-3600;
    bool bClipSeen=false;
    static bool IsPassClass(ECall Kind) { return Kind==ECall::CastPass || Kind==ECall::CastPassWhere || Kind==ECall::CastPassFront || Kind==ECall::LeadChange || Kind==ECall::CastLeadPit ||
        Kind==ECall::LeadChangeHot || Kind==ECall::CastPassFrontHot || Kind==ECall::CastUpInto; }
    void DropPendingPass(int64 Frame,const TCHAR* Why);
    enum class EBattleBeat : uint8 { None, Closing, Pressure, Alongside, Clear, Passed };
    struct FBattleStory
    {
        EBattleBeat Beat=EBattleBeat::None, Heard=EBattleBeat::None;
        int64 Observed=-1, Since=0, HeardAt=-1;
        double HeardGap=0.;
    };
    TMap<int32,FBattleStory> BroadcastStories, RadioStories[MaxCars];
    static int32 StoryKey(int32 A,int32 B) { return FMath::Min(A,B)*MaxCars+FMath::Max(A,B); }
    bool PlayBattle(TMap<int32,FBattleStory>& Stories,EBattleBeat Beat,ECall Cue,
        int64 Frame,int32 Car,int32 Opp,double Gap,int32 Priority=1);
    void RememberPass(TMap<int32,FBattleStory>& Stories,int64 Frame,int32 Car,int32 Opp);
    int32 PendingFastest=INDEX_NONE;
    int64 PendingFastestAt=-1;
    FRaceAudioOnAir OnAir;
    TConstArrayView<FRaceIncidentNote> Notes;
    // Screen match: the director's shots, what is waiting to be said about a car, the open request and lock.
    TConstArrayView<FRaceAudioOnAir> Ring;
    int64 NewestShot=-1;
    FRaceAudioOnAir ShotAt(int64 Frame) const;
    static constexpr int32 SettleFrames=24, AskDelay=15;
    bool Settled(int64 Frame,int32 Car) const;
    bool SpeechOffAir(ECall Kind,int64 Frame,int32 Car,int32 R1,int32 R2) const;
    enum class EWant : uint8 { Pass, Lead, Fastest, Pit, Battle, Launch, Final, Winner, Second, Third, Steward };
    struct FWant { EWant Source=EWant::Pass; int32 Car=INDEX_NONE, Car2=INDEX_NONE, Score=0; bool bUrgent=false; int64 First=0, Expiry=0, Deadline=0; };
    TArray<FWant,TInlineAllocator<8>> Wants;
    void Want(EWant Source,int32 Car,int32 Car2,int32 Score,bool bUrgent,int64 Frame,int32 Hold,int64 Deadline);
    void ResolveRequest(int64 Frame);
    struct FAsk { int64 Post=0, End=MAX_int64; FDirectorCall Call; };
    TArray<FAsk,TInlineAllocator<4>> Asks;
    int32 NextAsk=0;
    struct FSpokenLock { int64 Start=-1, Until=-1; int32 Car=INDEX_NONE, Car2=INDEX_NONE; } Lock;
    bool bLastOffAir=false;
    int32 PitCar=INDEX_NONE;
    int64 PitAt=0, ThirdTick=0;
    int64 LastOnAirBattleAt=-36000;
    // Common gaps (docs/commentary-common-gaps.md).
    int32 InsertCar=INDEX_NONE;                    // item 4: the car whose team radio PlaySpeech is putting on air
    enum class EPhase : uint8 { Early, Middle, Closing };
    EPhase RacePhase=EPhase::Early;                    // item 8: from the leader's laps to go, set per frame
    int64 FillSpacing() const;                     // between quiet fills: 28 s early, 24 s middle, 16 s closing
    int64 HotSpacing() const;                      // between hot calls: 20 s, 12 s in the closing laps
    struct FPendingRadio { ECall Radio=ECall::Count, Follow=ECall::Count; int32 Car=INDEX_NONE; int64 Frame=0; };
    FPendingRadio PendingRadio;
    int64 LastInsertAt=-36000;
    uint32 InsertPace[MaxCars]={};
    uint8 InsertLapsSaid[MaxCars]={};
    struct FPendingPair { bool bValid=false; int32 Car=INDEX_NONE, Car2=INDEX_NONE; int64 Frame=0; };
    FPendingPair PendingContact, PendingYellow, PendingStop;
    double StopSeconds=0.;
    int64 StationarySince[MaxCars]={};
    TMap<int32,int64> ContactSaid;                 // pair -> frame of the last touch called
    uint32 YellowSaid=0, BackgroundSaid=0;
    int32 BackgroundCount=0, AskBattleCount=0;
    bool bAskLateSaid=false, bAskTyresSaid=false;
    int64 LastAskBattleAt=-36000;
    int64 BroadcastLastFull[MaxCars]={};           // item 6: when the full "Car seven, Smith." was last said
    void TakeRadioInserts(int64 Frame,const FSimFrame& A,const FSimFrame& B,uint32 BestMask,uint32 RaceLaps);
    void DispatchRadioInsert(int64 Frame,const FSimFrame& B);
    bool DispatchBackground(int64 Frame,const FSimFrame& B);
    // Driver backstories (docs/driver-backstories.md): bio-<pool>-<kind>(-f).wav for this race's 24 drivers, held per car,
    // and bioa-<kind>-<option>-<wording>(-f).wav (the analyst's note) at BioNoteAt. Optional files.
    bool DispatchBio(int64 Frame,const FSimFrame& B,uint32 RaceLaps);
    static int32 BioNoteAt(int32 Kind,int32 Option,int32 Wording) { return Kind*16+Option*2+(Wording-1); }
    TArray<FCastClip> BioPresenter, BioNote;
    TArray<int8> BioKindOf, BioOptionOf;
    TArray<int64> WhoSaidAt;                       // per car: when a background fact or a backstory was last said
    uint32 BioSaid=0;
    int32 BioCount=0;
    // Commentary variety (docs/commentary/design-contract.md). Switches: each defaults on, -SimAppNo... turns it off.
    bool bTopicScore=true, bFactMemory=true, bHeardMemory=true, bStorylines=true, bPredictions=true, bRadioStrategy=true,
        bAsides=true, bPostRace=true, bCornerCompare=true, bStrategyTalk=true, bIntensity=true, bGridTalk=true;
    // Stage 3 K: how excited the talk about a pair is (the memory is Variety->Intensity).
    double TimeGap(int32 Front,int32 Back,int64 Frame) const;   // seconds since the car in front was where the other is now
    ECall ByIntensity(ECall Calm,ECall Plain,ECall Hot,int64 Frame,int32 Front,int32 Back) const;
    int32 IntensityTier(int64 Frame,int32 Front,int32 Back) const;
    void NoteIntensity(int64 Frame,int32 Front,int32 Back,bool bEvent,ECall Cue);
    // Stage 3 Q: the commentary before the race. GridFrame is negative while the show runs.
    void DispatchGridTalk(int64 Frame,int64 ShowFrames,const FSimFrame& Grid,uint32 RaceLaps,int32 Shown,double ShownSince,double ShownLeft);
    void EndGridTalk();
    // RaceAudioSpeechAbility.cpp. Grid: a line about the car in the picture (rain, qualifying), within Room samples.
    bool DispatchAbilityGrid(int64 Frame,const FSimFrame& Grid,int32 Shown,int64 Room);
    void DispatchAbilityRace(int64 Frame,const FSimRecording& Rec,double SinceGreen);
    bool SayAbility(RaceAbilityTalk::ELine Line,int64 Frame,int32 Car);
    RaceAbilityTalk::FSaid AbilitySaid;
    enum EGridTopic : int32 { GridWeather=0, GridFormat, GridPair, GridBio, GridSeries, GridTopicCount };
    int64 GridFrame=0;
    uint8 GridTold=0, GridTopics=0;                 // bits: the two places for a line, the topics used
    int32 GridCar=INDEX_NONE;                       // the car the grid camera has settled on
    bool bGridTicked=false;
    // Stage 1 A: the quiet-time topics are scored and drawn, not taken in a fixed order (DispatchScored).
    enum ECandidate : int32 { CandAskBattle, CandGapChasing, CandGapTrend, CandProject, CandPredict, CandPredictSaid, CandAskLate,
        CandLeadingBy, CandLapsToGo, CandRecap, CandBigMover, CandStoryPayoff, CandStillToStop, CandWho, CandAskTyres, CandQuiet,
        CandRecall, CandTally, CandCorner, CandTalk, CandAside, CandBattle,
        CandCompareCorner, CandCompareStraight, CandCompareBrake, CandFresher, CandPace, CandSeriesPair, CandSeriesLead, CandSteward, CandCount };
    int64 CandidateAt[CandCount]={};               // when each kind of topic was last spoken
    int64 LastScoredAt=-36000, HushFrames=0;
    // A topic that may be left out is left out when all its sentences were said in the last five minutes.
    static constexpr int64 SentenceRest=300*SimFrameHz;
    bool bFreshOnly=false, bLastCallNamed=false;
    int32 CallsSaid=0, CallsNamed=0;                // broadcast lines of this race, and those with a name
    bool SentenceRested(int32 Cue,int32 Wording,int64 Frame) const { return Frame-Variety->WordingAt[Cue][Wording]>=SentenceRest; }
    bool HasRestedSentence(int32 Crew,int32 Cue,uint8 Mask,int64 Frame) const;
    bool DispatchScored(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet,bool bNoNameOnly);
    // The memories live on the heap: this object is a member of the game mode, and the engine keeps the offsets of a
    // reflected class in 16 bits, so the class has to stay under 64 KB.
    struct FVarietyMemory
    {
        RaceCommentary::FFactMemory Facts;
        RaceStewardSpeech::Ledger Steward;
        RaceCommentary::FHeardMemory HeardBefore, HeardThisRace;
        RaceCommentary::FStoryLedger StoryLedger;
        RaceCommentary::FPrediction Prediction;
        RaceCommentary::FIntensity Intensity;
        RaceCompare::FHistory Compare;               // recorded history, rebuilt after a seek like LineCross
        int64 WordingAt[CallCount][1+MaxWordings];   // when each broadcast sentence was last said
    };
    TUniquePtr<FVarietyMemory> Variety=MakeUnique<FVarietyMemory>();
    // Stage 1 B: what was said about which facts (gaps by pair, the lead, who talked about which pair).
    RaceCommentary::FFactMemory& Facts=Variety->Facts;
    RaceStewardSpeech::Ledger& PenaltyTalk=Variety->Steward;
    RaceStewardSpeech::FinalOffer OfficialWinner;
    bool SpeakOfficialWinner(const FSimRecording& Rec,int64 I,const FSimFrame& B,bool bTerminal);
    void RetryOfficialWinner(const FSimRecording& Rec,int64 I,double Dt,bool bLive);
    RaceStewardSpeech::Candidate StewardCandidate(int64 Frame,const FSimFrame& B,bool bOnScreen=true,uint64_t OnlyId=0,uint32_t OnlyCue=0) const;
    RaceStewardSpeech::CameraIntent StewardCamera;
    int64 OfficialShotFrame=-1;
    int32 OfficialShotCar=INDEX_NONE;
    void RefreshStewardCamera(int64 Frame,const FSimFrame& B);
    void CancelStewardCamera();
    bool TryQuietSteward(int64 Frame,const FSimFrame& B);
    bool SpeakSteward(const RaceStewardSpeech::Candidate& C,int64 Frame,const FSimFrame& B);
    void TraceStewardFacts(const FSimRecording& Rec,int64 Frame,const FSimFrame& B);
    void DispatchStewardFinish(const FSimRecording& Rec,int64 I,const FSimFrame& B);
    void SpeakStewardFlag(int64 I);
    bool HandleBroadcastFinish(const FSimRecording& Rec,int64 I,int64 Finish,const FSimFrame& A,const FSimFrame& B,int32 Lead,double Margin);
    void ClearFinishPending(int64 I);
    void UpdateSpeechHistory(const FSimRecording& Rec,int64 I,bool bReplayNow);
    bool SpeakScoredTopic(ECall Cue,int32 T,int32 Car,FParts Parts,int32 Corner,double Value,int64 Frame,const FSimFrame& B,int32 Cars);
    // Stage 1 C: lines heard in earlier races (loaded per race, saved once after the flag), and the ones heard in this race.
    RaceCommentary::FHeardMemory& HeardBefore=Variety->HeardBefore;
    RaceCommentary::FHeardMemory& HeardThisRace=Variety->HeardThisRace;
    bool bHeardSaved=false;
    void LoadHeardMemory();
    void SaveHeardMemory();
    // Stage 2 G and J: storylines set up and paid off, the analyst's open prediction and its outcome waiting to be said.
    RaceCommentary::FStoryLedger& StoryLedger=Variety->StoryLedger;
    RaceCommentary::FPrediction& Prediction=Variety->Prediction;
    int32 PredictionCount=0, PredictionSaid=0, AsideCount=0;     // PredictionSaid: 1 right, -1 wrong, waiting to be said
    int64 PredictionSaidUntil=-1;
    // Stage 2 I and H of docs/commentary/design-contract-2.md.
    struct FCompareFact { bool bValid=false; int32 Kind=0, Zone=0, Sign=0; double Value=0.; RaceCompare::FPairLaps Laps; };
    FCompareFact FindCompare(int32 Kind,int32 Front,int32 Back,int64 Frame) const;   // Kind 1 corner, 2 straight, 3 braking
    static uint32 CompareKey(const RaceCompare::FZone& Z,int32 Kind,int32 Sign)
    { return RaceCommentary::FactKey(RaceCommentary::EFact::CornerCompare,Z.Corner*8+Z.Part,Kind*4+Sign+1); }
    int32 CompareCount=0;
    // Strategy v2 commentary budget is race-owned, not seek-owned. Pending facts expire;
    // heard event ids survive rewind, and no future events are read at the playhead.
    int32 StrategyV2Lines=0;
    bool bStrategyGridHeard=false,bStrategyOldHeard=false;
    TSet<uint64> StrategyV2HeardEvents;
    TSet<int64> StrategyV2PitHeard;
    struct FStrategySpeechPending { ECall Cue=ECall::Count; int32 Car=INDEX_NONE; uint64 Event=0; int64 Frame=-1; } StrategyV2Pending;
    void DispatchStrategyV2(const FSimRecording& Rec,int64 I,const FSimFrame& A,const FSimFrame& B,uint32 RaceLaps,bool bGreen);
    struct FPaceNews { int32 Car=INDEX_NONE; uint32 Mode=0; int64 Frame=0; } PaceNews;   // the car on screen changed pace
    void JudgePrediction(int64 Frame,const FSimFrame& B);
    // Stage 4 S: the series.
    bool bSeriesTalk=true, bSeriesTraced=false, bSeriesTopTen=false, bSeriesLeadSaid=false;
    const RaceSeries::FStore* SeriesBefore=nullptr;
    const RaceSeries::FRace* SeriesNow=nullptr;
    int32 SeriesLeads=INDEX_NONE, SeriesPairs=0;    // who leads the standings as they run
    int64 SeriesLeadsSince=0, SeriesSeen=-1;
    static int32 SeriesLeaderWith(const RaceSeries::FStore& Before,const RaceSeries::FRace& Now);
    static RaceSeries::FRace SeriesOrder(const FSimFrame& B);
    void TrackSeries(int64 Frame,const FSimFrame& B);
    void TraceSeries(int64 Frame,ECall Cue,int32 Car,int32 Car2,const RaceSeries::FRace* Order);
    bool bDriverOfDaySaid=false;
    int64 LastBioAt=-36000, LastWhoAt=-36000;
    uint64 BioNoteUsed=0;
    bool bLastWhoBio=false, bBioReady=false, bLastBioLead=false;
    void DispatchStopTime(int64 Frame,const FSimFrame& A,const FSimFrame& B);
    TMap<int32,int64> OnAirBattleSaid; // pair -> frame last named
    // Screen match revision 2: broadcast timing is counted in recording frames, not mixer samples, so it
    // does not depend on the frame rate. A clip the mixer has not finished yet makes the next one wait.
    int64 ClipEndFrame=-1;
    // The same question for the venue PA, whose frames are read after the commentary has already run to the end of
    // the picture's step: a line that starts later than Frame does not cover it. Team radio is not in the venue.
    int64 CastFrom=-1, CastPrevEnd=-1;
    bool CommentaryCovers(int64 Frame) const { return Speech==ESpeech::Broadcast && Frame<(Frame<CastFrom ? CastPrevEnd : ClipEndFrame); }
    bool Busy(int64 Frame) const { return Speech==ESpeech::Broadcast ? Frame<ClipEndFrame : Clip>=0; }
    const FCastClip* QueuedVoice=nullptr;
    int32 QueuedClip=INDEX_NONE, QueuedPriority=0;
    void StartQueued();
    bool bQuietAnalysis=false;
    // Broadcast liveliness (docs/broadcast-liveliness.md). Line crossings and who has led are history, rebuilt
    // after a seek; the rest belongs to one speech session and is never backfilled.
    struct FLineCross { uint32 Laps=0; uint64 Tick=0; };
    FLineCross LineCross[MaxCars][3];
    uint32 LedMask=0;
    struct FPendingIncident
    {
        bool bValid=false, bMinor=false, bTurned=false;
        int32 Car=INDEX_NONE, Rank=0;
        uint8 Kind=0, Dnf=0;
        int64 Frame=0;
    };
    FPendingIncident PendingIncident;
    // Zero here (as the UObject zero fill already gave); ResetSpeech sets the real start value -36000.
    int64 IncidentSpokenAt[MaxCars]={}, BackAt[MaxCars]={}, LastIncidentAt=-3600, LastMinorAt=-36000,
        LastHotAt=-3600, LastFillAt=-3600, LastRecapAt=-36000, LastLeadingByAt=-36000;
    uint8 SpokenPosition[MaxCars]={};
    int32 LapsSaid=0, QuietFills=0, WrapStage=0, WrapWinner=INDEX_NONE, WrapSecond=INDEX_NONE, WrapThird=INDEX_NONE;
    bool bFinishHeard=false, bBigMoverSaid=false;
    uint64 FinishTick=0, SecondTick=0;
    // What the broadcast has said and when: kept when a replay or the finish review starts or ends.
    struct FSpeechMemory
    {
        int64 Kind[static_cast<int32>(ECall::Count)], Spoken[MaxCars], Back[MaxCars];
        uint8 Position[MaxCars], LapsSaid[MaxCars];
        int64 Call, Pass, Ended, Insert, ThirdAt;
        uint64 FinishAt, SecondAt;
        int32 Stage, Winner, Second, Third;
        bool bFinish;
        // The line being said, restored only for a replay line that runs on over the live picture (bCarryLine).
        int32 Clip, ClipIndex, ClipPriority; const FCastClip* Voice; float ClipGain, Duck, Bed, Master; int64 From, End;
    };
    bool bCarryLine=false;
    FSpeechMemory SpeechMemory() const;
    void RestoreSpeechMemory(const FSpeechMemory& M);
    bool HasCastSlots() const;
    // Seconds between the two cars at the line on the last lap both have completed, or -1.
    double GapFact(int32 Ahead,int32 Behind,uint64 Now) const;
    ECall HotOr(ECall Hot,ECall Plain,bool bHot,int64 Frame) const;
    bool PlayPass(int32 Car,int32 Opp,int64 Frame,const FSimFrame& B,double GapSeconds);
    void TakeIncidentNotes(int64 Frame,const FSimFrame& B);
    void DispatchIncidents(int64 Frame,const FSimFrame& B);
    void DispatchQuiet(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet);
    void DispatchWrapUp(int64 Frame,const FSimFrame& A,const FSimFrame& B);
    void TraceFact(int64 Frame,ECall Cue,int32 Car,int32 Slot,double Value);
    struct FRadioGap
    {
        int32 Candidate=INDEX_NONE;
        int64 Since=0, LastSeen=-1;
        double Sample=0.;
    };
    struct FHeardRadioGap
    {
        int32 Opponent=INDEX_NONE, Slot=INDEX_NONE;
        int64 At=-1;
        double Seconds=0.;
        uint32 CarStops=0, OppStops=0;
    };
    FRadioGap RadioGaps[MaxCars][2];
    // Mixer resets flush the current clip, but not the facts this crew has told us.
    FHeardRadioGap HeardRadioGaps[MaxCars][2];
    int64 LatestSpeechFrame=-1;
    void ResetRadioFactHistory();
    int64 BroadcastLastName[MaxCars]={}; // ResetBroadcastHistory sets the start value
    uint16 BroadcastTakeUse[static_cast<int32>(ECall::Count)][1+MaxWordings]={};
    TArray<FString,TInlineAllocator<6>> RecentBroadcastLines;
    int32 Alongside=INDEX_NONE, Clearing=INDEX_NONE, ClosingOn=INDEX_NONE;
    int64 AlongsideSince=0, ClearanceSince=0, ClosingSince=0;
    int32 TrackedLeader=INDEX_NONE, TrackedSecond=INDEX_NONE;
    double TrackedGap=0., PreviousTrackedGap=0.;
    int64 GapSince=0;
    bool bGridPreviewPlayed=false;
    bool bCalledAlongside=false, bMentionedFormat=false, bMentionedPitWindow=false, bMentionedFinal=false, bRadioFinished=false;
    int64 RadioSamples=0, CommentarySamples=0;
    float SpeechDuck=0.f, BroadcastBedPower=0.f;
    bool bRadioEnabled=true, bCommentaryEnabled=true;
    bool bEnglishSubtitles=false, bJapaneseSubtitles=false;
    static constexpr int32 ReflectionSize=8192;
    TArray<float> RefL, RefR; // delay buffers stay off the game-mode inline property layout
    int32 RefAt=0, Solo=-1, StyleCounts[SoundCapacity]={}, StyleBlocks[SoundCapacity]={}, StyleShifts[SoundCapacity]={};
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
    int32 CaptureSeconds=135;
    bool bCapturePlayingOnly=false, bCaptureStems=false;
    struct FCaptureTap
    {
        int32 Sample, Car, Style, Gear, Cabin;
        float Rpm, TargetRpm, RecordedRpm, Load, Speed, Range, Dop, TargetDop, Rear;
    };
    struct FCaptureTiming
    {
        int32 Sample, Frames;
        double Milliseconds;
    };
    TArray<FCaptureTap> CaptureTaps;
    TArray<FCaptureTiming> CaptureTimings;
    TArray<int16> CaptureEngine, CaptureRoad, CaptureOther;
    float CaptureRecordedRpm[MaxCars]={};
    bool bCaptureSoloValid=false;
    FVector Stands[2]={}, LastListener=FVector::ZeroVector;
    // Points along the crest of the grass spectator banks (VenueSpectatorBanks.h): a thinner crowd than the stands.
    TArray<FVector> BankCrowd;
    // The circuit PA announcer (RaceVenuePA.h): its own voice through the venue loudspeakers, at 1x only.
    FRaceVenuePA VenuePA;
    bool bVenuePAOneX=false, bVenuePACabin=false;
    // The PA stays audible over the cars (-SimAppNoVenuePALift: its plain level): the speech-band level of the rest
    // of the sound, how far that is turned down now, and the PA gain now.
    bool bVenuePALift=true, bReplayHoldPA=true;
    float PABandLow=0.f, PABandHigh=0.f, PABandPower=0.f, PABed=1.f, PAGain=0.f;
    // The announcement comes from the loudspeakers nearest the camera, each as late as it is further away, and rings
    // on over the venue (2026-12-25; -SimAppNoVenuePAEcho: one loudspeaker, dry).
    struct FPASpeaker { int32 Delay=0, WantDelay=0; float Gain=0.f, WantGain=0.f, X=.7f, Y=.7f, WantX=.7f, WantY=.7f; };
    static constexpr int32 PASpeakerCount=4, PALineSize=65536, PACombSize=4096, PACombCount=8;
    bool bVenuePAEcho=true;
    FPASpeaker PASpeakers[PASpeakerCount];
    TArray<float> PALine, PACombs;   // what the loudspeakers were sent; the ringing, four combs a side
    float PACombLow[PACombCount]={}, PAOpen=0.f;
    int32 PALineAt=0, PATail=0;
    void AimVenueSpeakers(const FVector& Eye,const FVector& Right);
    void ClearVenueSpeakers();
    FVoice Voice[MaxCars];
    uint32 Random=0x1c0773bdu;
    bool bSingleSeater=false, bFormulaExterior=false, bRoadSport=false; // the class of the race, the faster of two
    float FormulaPackL=0.f, FormulaPackR=0.f, FormulaPackTargetL=0.f, FormulaPackTargetR=0.f;
    float FormulaPackRpm=4800.f, FormulaPackRpmTarget=4800.f, FormulaPackPhase=0.f;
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

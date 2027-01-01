// The recorded lines: which cue has which voices, loading them, their subtitles and the lines heard in earlier races.
#include "RaceAudio.h"
#include "RaceFiles.h"
#include "SimAppOptions.h"
#include "RaceAudioCues.h"
#include "RaceSpectator.h"
#include "RaceRoster.h"
#include "FormulaRoster.h"
#include "DriverBios.h"

#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Dom/JsonObject.h"

using namespace RaceCues;

namespace
{
    // In cue enum/asset filename order. Roles that speak (bit 0 presenter or engineer, bit 1 analyst or
    // driver; never request an alternative for a voice that does not speak in that cue), whether the cue
    // is team radio, and the plain cue a situational one (December 2026, idea 3) falls back to.
    struct FCueInfo { uint8 Roles; bool bRadio; int16 Fallback; };
    constexpr FCueInfo CueTable[]={
        {3,true,-1},{1,true,-1},{1,true,-1},{3,true,-1},{1,false,-1},{1,false,-1},{1,false,-1},              // 0-6
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},     // 7-14
        {3,false,-1},{3,false,-1},{2,false,-1},{3,false,-1},{3,false,-1},{2,false,-1},{3,false,-1},
        {2,false,-1},{3,false,-1},{3,false,-1},{2,false,-1},                                                 // 15-25
        {1,true,-1},{2,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},                                     // 26-30
        {3,true,14},{1,true,14},{1,true,14},{1,true,14},{3,false,19},{3,false,23},
        {1,false,6},{3,true,3},{1,true,7},{1,false,4},{1,false,29},{2,false,30},                             // 31-42
        {3,false,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                             // 43-54
        {1,true,-1},{1,true,-1},{1,true,-1},{2,false,30},                                                    // 55-58
        {3,false,-1},{3,false,-1},{3,false,-1},{3,false,-1},                                                 // 59-62
        {3,false,-1},{3,false,-1},{3,false,-1},{3,false,-1},                                                 // 63-66
        {1,true,56},{1,true,56},{1,true,57},{1,true,57},{1,true,-1},                                         // 67-71
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                                         // 72-76
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                                         // 77-81
        {3,false,-1},{3,false,-1},{3,false,-1},{1,false,-1},{3,false,-1},{1,false,-1},{1,false,-1},          // 82-88
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},          // 89-95
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},{2,false,-1}, // 96-103
        {1,false,5},{3,false,35},{1,false,37},{3,false,36},                                                  // 104-107
        {1,false,-1},                                                                                        // 108
        // Common gaps (docs/commentary-common-gaps.md): contact, yellow, analyst after radio, asked-and-answered
        // exchanges, lap and stop times, background.
        {3,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                       // 109-114
        {3,false,-1},{3,false,-1},{3,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1}, // 115-122
        {1,false,-1},                                                                                        // 123 CastBio
        // 124-145 (docs/commentary-phase456.md)
        {1,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                                                 // 124-127
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                                    // 128-132
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},                                                 // 133-136
        {2,false,-1},{2,false,-1},{2,false,-1},                                                              // 137-139
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                       // 140-145
        // 146-160 (docs/commentary/design-contract.md). The pit reporter shares the analyst's bit.
        {2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},                                    // 146-150
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},                       // 151-156
        {2,false,-1},{1,false,-1},{1,false,136},{3,true,56},                                                 // 157-160
        // 161-168 (docs/commentary/design-contract-2.md): the analyst over a replay.
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},
        // 169-179: corner comparison, then strategy (the analyst on the stops, the presenter on tyres and pace).
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        {2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        // 180-189: calm and hot battle lines, then the time before the race.
        {1,false,108},{1,false,108},{2,false,20},{2,false,20},
        {1,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},
        // 190-201: the series.
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},
        {2,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        // 202-206: recorded stewards, neutral flag (no speculative winner).
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        // 207-210: strategy v2 factual choices.
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},       // 211-217 abilities
    };
}

void FRaceAudio::LoadMono(const FString& File,TArray<float>& Out)
{
    TArray<uint8> Bytes;
    if(!FFileHelper::LoadFileToArray(Bytes,*File)) return;
    // A file that is there but cannot be used is reported (it was dropped without a word before).
    if(Bytes.Num()>Rate*10*2+4096)
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP audio skipped %s: %d bytes, longer than 10 s of 48 kHz 16-bit mono"),*File,Bytes.Num());
        return;
    }
    FWaveModInfo W;
    if(!W.ReadWaveInfo(Bytes.GetData(),Bytes.Num()) || *W.pChannels!=1 ||
        *W.pBitsPerSample!=16 || *W.pSamplesPerSec!=Rate)
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP audio skipped %s: not a 48 kHz 16-bit mono WAV"),*File);
        return;
    }
    const auto* Data=reinterpret_cast<const int16*>(W.SampleDataStart);
    Out.Reserve(W.SampleDataSize/2);
    for(uint32 I=0;I<W.SampleDataSize/2;++I) Out.Add(Data[I]/32768.f);
}

uint8 FRaceAudio::RolesFor(int32 Cue)
{
    static_assert(UE_ARRAY_COUNT(CueTable)==CallCount);
    return CueTable[Cue].Roles;
}

bool FRaceAudio::IsRadioCue(int32 Cue) { return CueTable[Cue].bRadio; }

int32 FRaceAudio::CueFallback(int32 Cue) { return CueTable[Cue].Fallback; }

bool FRaceAudio::CombinesLines(int32 Cue)
{
    // Idea 5: presenter-and-analyst pairs whose takes all share one line order, so a lead from one take
    // can meet the reply from another. Keep in step with COMBINE in render_race_speech.py.
    switch(static_cast<ECall>(Cue))
    {
    case ECall::CastPitEntry: case ECall::CastPass: case ECall::CastPackBattle: case ECall::CastFinalLap:
    case ECall::CastLeadPit: case ECall::CastPassFront: case ECall::CastFinalLapClose: case ECall::CastFastestLap:
        return true;
    default:
        return false;
    }
}

// Nation codes of cast slots 170-185: DriverBios::NationOrder (the order of NATIONS in render_race_speech.py).

int32 FRaceAudio::CastNationSlot(int32 Car)
{
    const RaceRoster::FEntry* E=RaceRoster::Find(Car);
    if(!E || !E->Nation) return INDEX_NONE;
    for(int32 N=0;N<int32(UE_ARRAY_COUNT(DriverBios::NationOrder));++N)
        if(FCString::Strcmp(E->Nation->Code,DriverBios::NationOrder[N])==0) return CastFirstNation+N;
    return INDEX_NONE;
}

bool FRaceAudio::CastLapTimeSlots(double Seconds,int32& Minute,int32& Second,int32& Tenth)
{
    // "One thirty-two point four." for 1:32.4; read in tenths, as the timing screen rounds.
    Minute=Second=Tenth=INDEX_NONE;
    if(!FMath::IsFinite(Seconds) || Seconds<60. || Seconds>=239.95) return false;
    const int32 Tenths=FMath::RoundToInt(Seconds*10.);
    Minute=CastFirstLapMinute+Tenths/600-1;
    Second=CastFirstLapSecond+(Tenths%600)/10;
    Tenth=CastFirstLapTenth+Tenths%10;
    return Tenths/600>=1 && Tenths/600<=3;
}

int32 FRaceAudio::CastTeamSlot(int32 Car) const
{
    if(Car<0 || Car>=24) return INDEX_NONE;
    return RaceLineup::ClassOf(Car,bSingleSeater ? ERaceClass::Formula : ERaceClass::GT3)==ERaceClass::Formula && FormulaRoster::Find(Car) ? CastFirstRealTeam+Car/2 : CastFirstTeam+Car;
}

FString FRaceAudio::CastSlotName(int32 Slot)
{
    // File names mirror cast_pieces() in render_race_speech.py.
    if(Slot<24) return FString::Printf(TEXT("p%d"),Slot+1);
    if(Slot<53) return FString::Printf(TEXT("t%d"),Slot-23);
    if(Slot<60) return FString::Printf(TEXT("s%d"),Slot-50);
    if(Slot<66) return FString::Printf(TEXT("l%d"),Slot-58);
    if(Slot<CastFirstLapMinute) return FString::Printf(TEXT("s%d"),Slot-56);
    if(Slot<CastFirstLapSecond) return FString::Printf(TEXT("lm%d"),Slot-CastFirstLapMinute+1);
    if(Slot<CastFirstLapTenth) return FString::Printf(TEXT("ls%02d"),Slot-CastFirstLapSecond);
    if(Slot<CastFirstNation) return FString::Printf(TEXT("lt%d"),Slot-CastFirstLapTenth);
    if(Slot<CastFirstTeam) return FString(TEXT("n"))+FString(DriverBios::NationOrder[Slot-CastFirstNation]).ToLower();
    if(Slot<CastFirstTurnIn) return FString::Printf(TEXT("k%d"),Slot-CastFirstTeam+1);
    if(Slot<CastFirstTurnOut) return FString::Printf(TEXT("ti%d"),Slot-CastFirstTurnIn+1);
    if(Slot<CastSideInside) return FString::Printf(TEXT("to%d"),Slot-CastFirstTurnOut+1);
    if(Slot>=CastFirstRealTeam) return FString::Printf(TEXT("kf%d"),Slot-CastFirstRealTeam+1);
    if(Slot>=CastFirstCatchLaps) return FString::Printf(TEXT("lc%d"),Slot-CastFirstCatchLaps+2);
    return Slot==CastSideInside ? FString(TEXT("sin")) : Slot==CastSideOutside ? FString(TEXT("sout")) : FString(TEXT("sst"));
}

const FRaceAudio::FCastClip& FRaceAudio::BankClip(int32 Crew,int32 Cue,int32 K,uint8 Mask) const
{
    static const FCastClip None;
    const int32 At=BankAt(Crew,Cue,K,Mask);
    return Bank.IsValidIndex(At) ? Bank[At] : None;
}

uint8 FRaceAudio::RequestedMask(int32 Cue,ESpeech Mode,int32 Car) const
{
    const uint8 Cast=Mode==ESpeech::Broadcast ? BroadcastMask :
        Mode==ESpeech::Radio && Car>=0 && Car<MaxCars ? RadioMask[Car] : 0;
    return Cast & RolesFor(Cue);
}

uint8 FRaceAudio::ResolvedMask(int32 Cue,uint8 Requested) const
{
    return Requested && !BankClip(0,Cue,0,Requested).PCM.IsEmpty() ? Requested : 0;
}

bool FRaceAudio::HasCue(ECall Kind,uint8 Mask) const
{
    const int32 Cue=static_cast<int32>(Kind);
    return !BankClip(0,Cue,0,ResolvedMask(Cue,Mask & RolesFor(Cue))).PCM.IsEmpty();
}

FRaceAudio::ECall FRaceAudio::Situational(ECall Wanted) const
{
    int32 Cue=static_cast<int32>(Wanted);
    // A hot cue falls back to its situational cue, which may itself fall back to the plain one.
    while(BankClip(0,Cue,0,0).PCM.IsEmpty() && CueFallback(Cue)>=0) Cue=CueFallback(Cue);
    return static_cast<ECall>(Cue);
}

void FRaceAudio::LoadVoiceCast(const FString& Assets,uint64 RaceSeed,bool bPenalties)
{
    // Independent streams: the announcer draw cannot affect the engineer
    // permutation, the sim RNG or exhaust, and seeking does not draw again.
    const auto Draw=[](uint64& State)
    {
        uint64 X=(State+=0x9e3779b97f4a7c15ull);
        X=(X^(X>>30))*0xbf58476d1ce4e5b9ull;
        X=(X^(X>>27))*0x94d049bb133111ebull;
        return X^(X>>31);
    };
    VoiceSeed=RaceSeed;
    StrategyV2Lines=0; bStrategyGridHeard=bStrategyOldHeard=false; StrategyV2HeardEvents.Reset(); StrategyV2PitHeard.Reset(); StrategyV2Pending={};
    PenaltyTalk=RaceStewardSpeech::Ledger{};OfficialWinner={};StewardCamera={};OfficialShotFrame=-1;OfficialShotCar=INDEX_NONE;
    ResetBroadcastHistory();
    VoiceTrace.Reset();
    if(!VoiceReportPath.IsEmpty()||!CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_steward_config tick=0 enabled=%d hide=%d\n"),int32(bPenalties),int32(FSimAppOptions::Get().bNoPenalties));
    LoadHeardMemory();
    uint64 Presenter=RaceSeed^0x589965cc75374cc3ull;
    uint64 Analyst=RaceSeed^0x1d8e4e27c47d124full;
    uint64 Engineer=RaceSeed^0xeb44accab455d165ull;
    BroadcastMask=uint8(((Draw(Presenter)&3)==0?1:0) | ((Draw(Analyst)&3)==0?2:0));
    int32 Perm[MaxCars];
    for(int32 I=0;I<MaxCars;++I) {Perm[I]=I; RadioMask[I]=0; RadioCrew[I]=uint8(RaceRoster::RadioCrewOf(I));}
    static_assert(RaceRoster::RadioCrews==CrewSets);
    // Fictional roster metadata for numbered entrant slots (1-based car numbers 3, 8, 13, 19, 23,
    // kept in RaceRoster::DriverVoiceFemale); no driver names or visual attributes are inspected.
    for(int32 I=0;I<MaxCars;++I) if(RaceRoster::DriverVoiceFemale(I)) RadioMask[I]|=2;
    constexpr int32 WomenEngineers=4;
    for(int32 I=0;I<WomenEngineers;++I)
    {
        const int32 Pick=I+int32(Draw(Engineer)%uint64(MaxCars-I));
        Swap(Perm[Pick],Perm[I]);
        RadioMask[Perm[I]]|=1;
    }
    LoadExtraSpeech(Assets);
    LoadSubtitleTimings(Assets);
}

void FRaceAudio::LoadExtraSpeech(const FString& Assets)
{
    const auto Load=[this](const FString& File,FCastClip& V,bool bOptional)
    {
        V.PCM.Reset(); V.Lines.Reset(); V.RMS=0.f;
        if(bOptional && !FPaths::FileExists(File)) return;
        TArray<float> Float;
        LoadMono(File,Float);
        // 16-bit is what the bank holds on disk; keeping it halves the memory of the larger bank.
        V.PCM.SetNumUninitialized(Float.Num());
        double Sum=0.;
        for(int32 I=0;I<Float.Num();++I)
        {
            V.PCM[I]=int16(FMath::Clamp(FMath::RoundToInt(Float[I]*32767.f),-32767,32767));
            Sum+=double(Float[I])*Float[I];
        }
        V.RMS=float(FMath::Sqrt(Sum/FMath::Max(1,Float.Num())));
    };
    Bank.Reset(); Bank.SetNum(CrewSets*CallCount*(1+MaxWordings)*4);
    CalloutNumbers.Reset(); CalloutNumbers.SetNum(MaxCars*2);
    CalloutSurnames.Reset(); CalloutSurnames.SetNum(RaceRoster::PoolCount*2);
    Replies.Reset(); Replies.SetNum(CrewSets*CallCount*MaxReplies*2);
    Numbers.Reset(); Numbers.SetNum(CrewSets*NumberSlots*2);
    CastSlots.Reset(); CastSlots.SetNum(CastSlotCount*2);
    bool NeededRadio[CrewSets][4]={};
    for(int32 Car=0;Car<MaxCars;++Car) NeededRadio[RadioCrew[Car]][RadioMask[Car]]=true;
    int32 Base=0, Loaded=0, Crews=0, Called=0, Replied=0, Counted=0;
    for(int32 C=0;C<CallCount;++C)
    {
        const bool bRadio=IsRadioCue(C);
        for(int32 Crew=0;Crew<(bRadio ? CrewSets : 1);++Crew)
            for(int32 K=0;K<=MaxWordings;++K)
                for(uint8 Mask=0;Mask<4;++Mask)
                {
                    // Only what this race can request: the masks of that crew's cars, or the broadcast cast.
                    const uint8 Roles=RolesFor(C);
                    bool bNeeded=Mask==0;
                    if(!bNeeded && !(Mask & ~Roles))
                    {
                        if(!bRadio) bNeeded=(BroadcastMask & Roles)==Mask;
                        else for(uint8 Full=0;Full<4;++Full) bNeeded|=NeededRadio[Crew][Full] && (Full & Roles)==Mask;
                    }
                    if(!bNeeded) continue;
                    FString Relative=FString::Printf(TEXT("Audio/voice-%d"),C);
                    if(K) Relative+=FString::Printf(TEXT("-v%d"),K);
                    if(Crew) Relative+=FString::Printf(TEXT("-c%d"),Crew);
                    if(Mask) Relative+=FString::Printf(TEXT("-m%d"),Mask);
                    Relative+=TEXT(".wav");
                    FCastClip& V=Bank[BankAt(Crew,C,K,Mask)];
                    // Cues 0-29 at crew 0 are the original bank and always present; everything else is optional.
                    Load(Assets/Relative,V,C>=static_cast<int32>(ECall::CastQuiet) || K || Crew);
                    if(V.PCM.IsEmpty()) continue;
                    if(!K && !Crew) ++Base; else if(!Crew) ++Loaded; else ++Crews;
                }
    }
    const int32 PresenterFemale=(BroadcastMask&1)!=0 ? 1 : 0;
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        FCastClip& V=CalloutNumbers[CalloutNumberAt(Car,PresenterFemale)];
        Load(Assets/FString::Printf(TEXT("Audio/calloutnum-%d%s.wav"),Car+1,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    for(int32 Pool=0;Pool<RaceRoster::PoolCount;++Pool)
    {
        FCastClip& V=CalloutSurnames[CalloutSurnameAt(Pool,PresenterFemale)];
        Load(Assets/FString::Printf(TEXT("Audio/calloutsur-%d%s.wav"),Pool+1,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    for(int32 Slot=0;Slot<CastSlotCount;++Slot)
    {
        const FString Name=CastSlotName(Slot);
        FCastClip& V=CastSlots[Slot*2+PresenterFemale];
        Load(Assets/FString::Printf(TEXT("Audio/castnum-%s%s.wav"),*Name,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    // Driver backstories (docs/driver-backstories.md): this race's 24 drivers in the presenter's voice, and the analyst's
    // notes those stories need. All optional; a part longer than 5.4 s (presenter) or 4.4 s (analyst) is dropped.
    BioPresenter.Reset(); BioPresenter.SetNum(MaxCars);
    BioNote.Reset(); BioNote.SetNum(DriverBios::Kinds*DriverBios::Options*2);
    BioKindOf.Init(int8(INDEX_NONE),MaxCars); BioOptionOf.Init(int8(INDEX_NONE),MaxCars);
    bBioReady=false;
    int32 BioParts=0, BioNotes=0, BioLong=0;
    {
        static const bool bBiosOk=DriverBios::SelfTest();
        ensureMsgf(bBiosOk,TEXT("DriverBios self-test failed: driver backstories are off"));
        if(bBiosOk && RaceRoster::Enabled())
        {
            const int32 AnalystFemale=(BroadcastMask&2)!=0 ? 1 : 0;
            bool bNeed[DriverBios::Kinds][DriverBios::Options]={};
            for(int32 Car=0;Car<MaxCars;++Car)
            {
                const int32 Pool=RaceRoster::PoolIndexOf(Car);
                const int32 Kind=Pool>=0 ? DriverBios::Kind(VoiceSeed,Pool) : INDEX_NONE;
                const int32 Option=Pool>=0 ? DriverBios::Option(Pool,Kind) : INDEX_NONE;
                if(Option==INDEX_NONE) continue;
                FCastClip& V=BioPresenter[Car];
                Load(Assets/FString::Printf(TEXT("Audio/bio-%d-%d%s.wav"),Pool+1,Kind,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
                if(V.PCM.Num()>Rate*54/10) { V.PCM.Reset(); V.Lines.Reset(); ++BioLong; }
                if(V.PCM.IsEmpty()) continue;
                BioKindOf[Car]=int8(Kind); BioOptionOf[Car]=int8(Option); bNeed[Kind][Option]=true; ++BioParts;
            }
            for(int32 Kind=0;Kind<DriverBios::Kinds;++Kind)
                for(int32 Option=0;Option<DriverBios::Options;++Option)
                    for(int32 W=1;W<=2;++W)
                    {
                        if(!bNeed[Kind][Option]) continue;
                        FCastClip& V=BioNote[BioNoteAt(Kind,Option,W)];
                        Load(Assets/FString::Printf(TEXT("Audio/bioa-%d-%d-%d%s.wav"),Kind,Option,W,AnalystFemale ? TEXT("-f") : TEXT("")),V,true);
                        if(V.PCM.Num()>Rate*44/10) { V.PCM.Reset(); V.Lines.Reset(); ++BioLong; }
                        BioNotes+=!V.PCM.IsEmpty();
                    }
            bBioReady=BioParts>0 && BioNotes>0;
        }
    }
    // Driver replies (idea 9) need the driver's voice, numbers (idea 6) the engineer's: load what this race's cars use.
    bool DriverFemale[CrewSets][2]={}, EngineerFemale[CrewSets][2]={};
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        DriverFemale[RadioCrew[Car]][(RadioMask[Car]&2)!=0]=true;
        EngineerFemale[RadioCrew[Car]][(RadioMask[Car]&1)!=0]=true;
    }
    for(int32 Crew=0;Crew<CrewSets;++Crew)
    {
        const FString CrewTag=Crew ? FString::Printf(TEXT("-c%d"),Crew) : FString();
        for(int32 C=0;C<CallCount;++C)
        {
            if(!IsRadioCue(C) || RolesFor(C)!=1) continue;
            for(int32 K=0;K<MaxReplies;++K)
                for(int32 Female=0;Female<2;++Female)
                {
                    if(!DriverFemale[Crew][Female]) continue;
                    FCastClip& V=Replies[ReplyAt(Crew,C,K,Female)];
                    Load(Assets/FString::Printf(TEXT("Audio/reply-%d-%d%s%s.wav"),C,K+1,*CrewTag,Female ? TEXT("-f") : TEXT("")),V,true);
                    Replied+=!V.PCM.IsEmpty();
                }
        }
        for(int32 Slot=0;Slot<NumberSlots;++Slot)
            for(int32 Female=0;Female<2;++Female)
            {
                if(!EngineerFemale[Crew][Female]) continue;
                TCHAR Name[8];
                FCastClip& V=Numbers[NumberAt(Crew,Slot,Female)];
                Load(Assets/FString::Printf(TEXT("Audio/num-%s%s%s.wav"),NumberName(Slot,Name,int32(UE_ARRAY_COUNT(Name))),*CrewTag,
                    Female ? TEXT("-f") : TEXT("")),V,true);
                Counted+=!V.PCM.IsEmpty();
            }
    }
    int64 Bytes=0;
    for(const TArray<FCastClip>* Set:{&Bank,&CalloutNumbers,&CalloutSurnames,&Replies,&Numbers,&CastSlots,&BioPresenter,&BioNote})
        for(const FCastClip& V:*Set) Bytes+=V.PCM.Num()*int64(sizeof(int16));
    for(const RaceCorners::FCorner& C:Corners)
        VoiceTrace+=FString::Printf(TEXT("voice_corner id=%d s0=%.1f s1=%.1f apex=%.1f dir=%d turn_deg=%.1f min_r=%.0f kind=%d\n"),
            C.Id,C.S0,C.S1,C.Apex,C.Dir,C.TurnDeg,C.MinR,int32(C.Kind));
    VoiceTrace+=FString::Printf(TEXT("voice_extra base=%d wordings=%d crew_clips=%d callouts=%d replies=%d numbers=%d bio=%d/%d bio_long=%d bytes=%lld\n"),
        Base,Loaded,Crews,Called,Replied,Counted,BioParts,BioNotes,BioLong,Bytes);
}

bool FRaceAudio::NamesCar(ECall Kind)
{
    switch(Kind)
    {
    case ECall::LeadChange: case ECall::CastPitEntry: case ECall::CastPass: case ECall::CastLeadPressure:
    case ECall::CastPackBattle: case ECall::CastLeadClear: case ECall::CastFinalLap: case ECall::CastLeadPit:
    case ECall::CastClosing: case ECall::CastPitCompareRejoin: case ECall::CastPitCompareResult:
    case ECall::CastPassFront: case ECall::CastFinalLapClose: case ECall::CastFastestLap: case ECall::CastLaunchGain:
    case ECall::CastSpin: case ECall::CastMoment: case ECall::CastOffTrack: case ECall::CastOffTrackMinor:
    case ECall::CastSlowCar: case ECall::CastRetiredGravel: case ECall::CastRetired: case ECall::CastBackUnderway:
    case ECall::CastDownTo: case ECall::CastUpInto: case ECall::CastLeadingBy: case ECall::CastGapChasing:
    case ECall::CastBigMover: case ECall::CastFastestRecap: case ECall::CastWinner: case ECall::LeadChangeHot:
    case ECall::CastPassFrontHot: case ECall::CastFinalLapHot: case ECall::CastOnAirBattle:
    case ECall::CastContact: case ECall::CastAskBattle: case ECall::CastAskLate: case ECall::CastRecapTime: case ECall::CastStopTime: case ECall::CastFromNation: case ECall::CastTeam:
    case ECall::CastStartedFrom: case ECall::CastBio: case ECall::CastPassWhere: case ECall::CastRecallPass:
    case ECall::CastGapDown: case ECall::CastGapUp:
    case ECall::CastStoryPayoff: case ECall::CastProjectCatch: case ECall::CastStillToStop: case ECall::CastGapDownHot:
    case ECall::CastCornerGain: case ECall::CastCornerLose: case ECall::CastStraightBehind: case ECall::CastStraightAhead:
    case ECall::CastBrakeLater: case ECall::CastUndercut: case ECall::CastOvercut: case ECall::CastPitSame:
    case ECall::CastFresherTyres: case ECall::CastPacePush: case ECall::CastPaceSave:
    case ECall::CastBattleCalm: case ECall::CastBattleHot: case ECall::CastPressureCalm: case ECall::CastPressureHot:
    case ECall::CastGridBio:
    case ECall::CastAbilityRainStrong: case ECall::CastAbilityRainWeak: case ECall::CastAbilityStartStrong:
    case ECall::CastAbilityStartWeak: case ECall::CastAbilityPole: case ECall::CastAbilityFrontThree: case ECall::CastAbilityStint:
    case ECall::CastSeriesRivals: case ECall::CastSeriesTraded: case ECall::CastSeriesProvisional:
    case ECall::CastStewardReview: case ECall::CastStewardWarning: case ECall::CastStewardFive: case ECall::CastStewardTen:
    case ECall::CastStrategySecondCompound: case ECall::CastStrategyOldTyres: case ECall::CastStrategyUndercutFailed:
        return true;
    default:
        return false;
    }
}

bool FRaceAudio::IsUrgentClass(ECall Kind)
{
    return Kind==ECall::CastSpin || Kind==ECall::CastMoment || Kind==ECall::CastOffTrack ||
        Kind==ECall::CastSlowCar || Kind==ECall::CastRetired || Kind==ECall::CastRetiredGravel ||
        Kind==ECall::CastContact || Kind==ECall::CastYellow;
}

int32 FRaceAudio::CastGapSlot(double Seconds)
{
    if(!FMath::IsFinite(Seconds) || Seconds<.05 || Seconds>=9.5) return INDEX_NONE;
    const int32 Tenths=FMath::RoundToInt(Seconds*10.);
    if(Tenths<30) return 24+FMath::Max(Tenths,1)-1;
    return 53+FMath::Clamp(FMath::RoundToInt(Seconds),3,9)-3;
}

bool FRaceAudio::CalloutClips(int32 Car,const FCastClip*& Number,const FCastClip*& Surname) const
{
    if(!RaceRoster::Find(Car)) return false;
    const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
    const int32 Pool=RaceRoster::PoolIndexOf(Car);
    if(!CalloutNumbers.IsValidIndex(CalloutNumberAt(Car,Female)) || Pool<0 ||
        !CalloutSurnames.IsValidIndex(CalloutSurnameAt(Pool,Female))) return false;
    Number=&CalloutNumbers[CalloutNumberAt(Car,Female)];
    Surname=&CalloutSurnames[CalloutSurnameAt(Pool,Female)];
    return !Number->PCM.IsEmpty() && !Surname->PCM.IsEmpty();
}

void FRaceAudio::LoadSubtitleTimings(const FString& Assets)
{
    FString Json;
    if(!FFileHelper::LoadFileToString(Json,*(Assets/TEXT("Audio/speech-manifest.json")))) return;
    TArray<TSharedPtr<FJsonValue>> Entries;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Entries)) return;
    for(const auto& Entry:Entries)
    {
        const TSharedPtr<FJsonObject>* Object=nullptr;
        if(!Entry || !Entry->TryGetObject(Object) || !Object || !Object->IsValid()) continue;
        int32 Cue=-1, Mask=0, Frames=0, SampleRate=0, Wording=0, CalloutNumber=0, CalloutSurname=0, Crew=0, Reply=0, Slot=-1;
        int32 BioPool=0, BioNoteKind=0, BioNoteOption=0, BioNoteWording=0;
        bool bFemale=false;
        const TArray<TSharedPtr<FJsonValue>>* Lines=nullptr;
        (*Object)->TryGetBoolField(TEXT("female"),bFemale);
        (*Object)->TryGetNumberField(TEXT("crew"),Crew);
        if(Crew<0 || Crew>=CrewSets) continue;
        FCastClip* Choice=nullptr;
        if((*Object)->TryGetNumberField(TEXT("callout_number"),CalloutNumber))
        {
            // Spoken car-number piece of the callout ("Car fourteen,"): no cue, one line.
            // (Banks rendered before the per-race name draw carry a single "callout" entry
            // per car instead; those no longer match any clip and are skipped.)
            if(CalloutNumber<1 || CalloutNumber>MaxCars) continue;
            Choice=&CalloutNumbers[CalloutNumberAt(CalloutNumber-1,bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("callout_surname"),CalloutSurname))
        {
            // Spoken surname piece of the callout (pool index from RaceRoster): one line.
            if(CalloutSurname<1 || CalloutSurname>RaceRoster::PoolCount) continue;
            Choice=&CalloutSurnames[CalloutSurnameAt(CalloutSurname-1,bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("cast_slot"),Slot))
        {
            if(Slot<0 || Slot>=CastSlotCount) continue;
            Choice=&CastSlots[Slot*2+(bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("bio_pool"),BioPool))
        {
            // A driver's story (presenter), held per car for this race: only the presenter's own gender is loaded.
            int32 BioKind=-1;
            if(!(*Object)->TryGetNumberField(TEXT("bio_kind"),BioKind) || BioPool<1 || BioPool>RaceRoster::PoolCount ||
                (bFemale ? 1 : 0)!=((BroadcastMask&1)!=0 ? 1 : 0)) continue;
            for(int32 Car=0;Car<MaxCars && !Choice;++Car)
                if(RaceRoster::PoolIndexOf(Car)==BioPool-1 && BioKindOf.IsValidIndex(Car) && BioKindOf[Car]==BioKind) Choice=&BioPresenter[Car];
            if(!Choice) continue;
        }
        else if((*Object)->TryGetNumberField(TEXT("bio_note_kind"),BioNoteKind))
        {
            // The analyst's note on a story (shared by every driver with that option).
            if(!(*Object)->TryGetNumberField(TEXT("bio_note_option"),BioNoteOption) ||
                !(*Object)->TryGetNumberField(TEXT("bio_note_wording"),BioNoteWording) ||
                BioNoteKind<0 || BioNoteKind>=DriverBios::Kinds || BioNoteOption<0 || BioNoteOption>=DriverBios::Options ||
                BioNoteWording<1 || BioNoteWording>2 || (bFemale ? 1 : 0)!=((BroadcastMask&2)!=0 ? 1 : 0)) continue;
            Choice=&BioNote[BioNoteAt(BioNoteKind,BioNoteOption,BioNoteWording)];
        }
        else if((*Object)->TryGetNumberField(TEXT("slot"),Slot))
        {
            // Number piece (idea 6).
            if(Slot<0 || Slot>=NumberSlots) continue;
            Choice=&Numbers[NumberAt(Crew,Slot,bFemale ? 1 : 0)];
        }
        else if(!(*Object)->TryGetNumberField(TEXT("cue"),Cue) || Cue<0 || Cue>=CallCount) continue;
        else if((*Object)->TryGetNumberField(TEXT("reply"),Reply))
        {
            // Driver reply (idea 9).
            if(Reply<1 || Reply>MaxReplies) continue;
            Choice=&Replies[ReplyAt(Crew,Cue,Reply-1,bFemale ? 1 : 0)];
        }
        else
        {
            (*Object)->TryGetNumberField(TEXT("variant"),Wording);
            if(!(*Object)->TryGetNumberField(TEXT("mask"),Mask) || Mask<0 || Mask>=4 || Wording<0 || Wording>MaxWordings) continue;
            Choice=&Bank[BankAt(Crew,Cue,Wording,uint8(Mask))];
        }
        if(!(*Object)->TryGetNumberField(TEXT("frames"),Frames) || Frames<=0 ||
            !(*Object)->TryGetNumberField(TEXT("rate"),SampleRate) || SampleRate!=Rate ||
            !(*Object)->TryGetArrayField(TEXT("lines"),Lines)) continue;
        if(Lines->ContainsByPredicate([](const TSharedPtr<FJsonValue>& Line)
        {
            const TSharedPtr<FJsonObject>* O=nullptr; FString En,Ja;
            if(!Line || !Line->TryGetObject(O)) return false;
            (*O)->TryGetStringField(TEXT("text"),En); (*O)->TryGetStringField(TEXT("ja"),Ja);
            return RaceFiles::NamesAnotherCircuit(En,Ja);
        })) { Choice->PCM.Reset(); continue; } // an empty clip is never chosen
        if(Frames!=Choice->PCM.Num()) continue; // a different take must never receive mismatched timing
        TArray<FSubtitleLine> Validated;
        int32 Previous=0;
        for(const auto& Line:*Lines)
        {
            const TSharedPtr<FJsonObject>* O=nullptr;
            FSubtitleLine Caption;
            if(!Line || !Line->TryGetObject(O) || !O || !O->IsValid() || !(*O)->TryGetNumberField(TEXT("start"),Caption.Start) ||
                !(*O)->TryGetNumberField(TEXT("end"),Caption.End) || Caption.Start<Previous ||
                Caption.End<=Caption.Start || Caption.End>Frames || !(*O)->TryGetStringField(TEXT("text"),Caption.English) ||
                !(*O)->TryGetStringField(TEXT("ja"),Caption.Japanese) || Caption.English.IsEmpty() || Caption.Japanese.IsEmpty()) break;
            Previous=Caption.End;
            Validated.Add(MoveTemp(Caption));
        }
        if(Validated.Num()==Lines->Num()) Choice->Lines=MoveTemp(Validated);
    }
}

int32 FRaceAudio::ReplyChance(int32 Cue)
{
    // Percent of calls the driver answers. Never on safety, traffic, pit-procedure or number calls.
    switch(static_cast<ECall>(Cue))
    {
    case ECall::RadioTyresIn: return 25;
    case ECall::RadioClosing: case ECall::RadioTyresCold: case ECall::RadioTwoToGo: case ECall::RadioThreeToGo:
    case ECall::RadioLapImproved: case ECall::RadioLapConsistent: case ECall::RadioBehindLostTime: return 30;
    case ECall::RadioLost: case ECall::RadioPersonalBest: case ECall::RadioTyresGood:
    case ECall::RadioAheadQuicker: case ECall::RadioBehindQuicker: return 35;
    case ECall::RadioPassed: case ECall::RadioLastLap: case ECall::RadioGoodStart: case ECall::RadioBadStart:
    case ECall::RadioTyresHot: case ECall::RadioQuickerThanAhead: case ECall::RadioEncourage: return 40;
    case ECall::RadioPush: case ECall::RadioSave: return 45;
    case ECall::RadioFastestLap: return 50;
    case ECall::RadioFlag: case ECall::RadioFlagPodium: case ECall::RadioFlagGained: case ECall::RadioFlagLost: return 60;
    default: return 0;
    }
}

bool FRaceAudio::SameClass(int32 Car,int32 Other) const
{
    return Car<0 || Other<0 || RaceLineup::ClassOf(Car,ERaceClass::GT3)==RaceLineup::ClassOf(Other,ERaceClass::GT3);
}

/** The last gate; the callers leave such pairs out before. A contact is a contact. */
bool FRaceAudio::RefusePair(ECall Kind,int32 Car,int32 Other)
{
    if(!IsPairCue(Kind) || Kind==ECall::CastContact || SameClass(Car,Other)) return false;
    LastDropReason=1;
    return true;
}

bool FRaceAudio::IsPairCue(ECall Kind)
{
    switch(Kind)
    {
    case ECall::CastPass: case ECall::CastPassFront: case ECall::CastPassFrontHot: case ECall::CastLeadPressure:
    case ECall::CastPackBattle: case ECall::CastClosing: case ECall::CastGapChasing:
    case ECall::CastFinalLapClose: case ECall::CastFinalLapHot: case ECall::CastOnAirBattle:
    case ECall::CastContact: case ECall::CastAskBattle: case ECall::CastGapDown: case ECall::CastGapUp:
    case ECall::CastProjectCatch: case ECall::CastGapDownHot:
    case ECall::CastCornerGain: case ECall::CastCornerLose: case ECall::CastStraightBehind: case ECall::CastStraightAhead:
    case ECall::CastBrakeLater: case ECall::CastFresherTyres:
    case ECall::CastBattleCalm: case ECall::CastBattleHot: case ECall::CastPressureCalm: case ECall::CastPressureHot:
    case ECall::CastSeriesRivals: case ECall::CastSeriesTraded: return true;
    default: return false;
    }
}

bool FRaceAudio::HasCastSlots() const
{
    const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
    return CastSlots.IsValidIndex(Female) && !CastSlots[Female].PCM.IsEmpty();
}

void FRaceAudio::LoadHeardMemory()
{
    // Stage 1 C: the lines heard in earlier races. One hex digit per cue and wording, under a key that names the cue
    // count, so a bank with other cues starts afresh instead of reading the wrong rows.
    HeardBefore.Reset(); HeardThisRace.Reset(); bHeardSaved=false;
    if(!bHeardMemory || !GConfig) return;
    if(FSimAppOptions::Get().bResetHeardMemory)
    {
        GConfig->RemoveKey(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),GGameUserSettingsIni);
        return;
    }
    FString Text;
    if(GConfig->GetString(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),Text,GGameUserSettingsIni))
        HeardBefore.Decode(TCHAR_TO_ANSI(*Text),CallCount);
}

void FRaceAudio::SaveHeardMemory()
{
    // Once per race, after the flag. Older races count half as much each time a new race is saved.
    if(bHeardSaved || !bHeardMemory || !GConfig) return;
    bHeardSaved=true;
    RaceCommentary::FHeardMemory Out=HeardBefore;
    Out.Age();
    for(int32 C=0;C<CallCount && C<RaceCommentary::FHeardMemory::MaxCues;++C)
        for(int32 W=0;W<RaceCommentary::FHeardMemory::Wordings;++W)
            for(int32 K=0;K<HeardThisRace.Get(C,W);++K) Out.Add(C,W);
    const std::string Text=Out.Encode(CallCount);
    GConfig->SetString(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),ANSI_TO_TCHAR(Text.c_str()),GGameUserSettingsIni);
    GConfig->Flush(false,GGameUserSettingsIni);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
    {
        int32 Lines=0;
        for(int32 C=0;C<CallCount && C<RaceCommentary::FHeardMemory::MaxCues;++C)
            for(int32 W=0;W<RaceCommentary::FHeardMemory::Wordings;++W) Lines+=HeardThisRace.Get(C,W);
        VoiceTrace+=FString::Printf(TEXT("voice_heard_saved lines=%d\n"),Lines);
    }
}

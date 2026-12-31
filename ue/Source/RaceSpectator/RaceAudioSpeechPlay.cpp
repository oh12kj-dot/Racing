// Saying a line: the wording, the pieces, the queue, what must be on the picture, and what is forgotten at a seek.
#include "RaceAudio.h"
#include "RaceAudioCues.h"
#include "RaceRoster.h"
#include "SimRecording.h"
#include "RaceOutputWave.h"

#include "Misc/ConfigCacheIni.h"

using namespace RaceCues;

int32 FRaceAudio::CrewFor(int32 Cue) const
{
    if(IsRadioCue(Cue) && Speech==ESpeech::Broadcast && InsertCar>=0 && InsertCar<MaxCars) return RadioCrew[InsertCar];
    return IsRadioCue(Cue) && Speech==ESpeech::Radio && SpeechCar>=0 && SpeechCar<MaxCars ? RadioCrew[SpeechCar] : 0;
}

int64 FRaceAudio::FillSpacing() const { return int64(RacePhase==EPhase::Closing ? 16 : RacePhase==EPhase::Early ? 28 : 24)*SimFrameHz; }

int64 FRaceAudio::HotSpacing() const { return int64(RacePhase==EPhase::Closing ? 12 : 20)*SimFrameHz; }

bool FRaceAudio::PlayComposed(ECall Kind,int32 Priority,int64 Frame,int32 Car,const FParts& Parts,int32 RepeatSec)
{
    PendingParts=Parts;
    const bool bPlayed=PlaySpeech(Kind,Priority,Frame,Car,RepeatSec);
    PendingParts={};
    return bPlayed;
}

bool FRaceAudio::HasRestedSentence(int32 Crew,int32 Cue,uint8 Mask,int64 Frame) const
{
    for(int32 K=0;K<=MaxWordings;++K)
        if(!BankClip(Crew,Cue,K,Mask).PCM.IsEmpty() && SentenceRested(Cue,K,Frame)) return true;
    return false;
}

const FRaceAudio::FCastClip& FRaceAudio::PickWording(int32 Crew,int32 Cue,uint8 Mask,int64 Frame,int32& Wording)
{
    // A moment picks from the takes that are loaded by a hash of the frame, so a replay from the same
    // point says the same thing. Idea 2: never the take this cue used last time, when there is another.
    int32 Index[1+MaxWordings];
    int32 N=0;
    for(int32 K=0;K<=MaxWordings;++K)
        if(!BankClip(Crew,Cue,K,Mask).PCM.IsEmpty()) Index[N++]=K;
    if(!N) { Wording=0; return BankClip(Crew,Cue,0,Mask); }
    const uint64 X=SpeechHash(Frame,Cue,VoiceSeed);
    if(Speech==ESpeech::Broadcast)
    {
        // Readings at a different speed can have identical wording. Prefer an unheard
        // line over another take of the same recent sentence, then rotate through takes.
        bool bFresh=false;
        for(int32 I=0;I<N;++I)
        {
            const auto& Lines=BankClip(Crew,Cue,Index[I],Mask).Lines;
            bFresh |= Lines.Num()>0 && !RecentBroadcastLines.Contains(Lines[0].English);
        }
        // A line that has to be said (a pass, a contact) also takes a sentence not said for five minutes when there is
        // one, and otherwise the one said longest ago.
        bool bAnyRested=false;
        int64 Oldest=TNumericLimits<int64>::Max();
        if(bTopicScore)
            for(int32 I=0;I<N;++I)
            {
                bAnyRested|=SentenceRested(Cue,Index[I],Frame);
                Oldest=FMath::Min(Oldest,Variety->WordingAt[Cue][Index[I]]);
            }
        int32 Best[1+MaxWordings], Count=0;
        uint32 Least=MAX_uint32;
        for(int32 I=0;I<N;++I)
        {
            const int32 K=Index[I];
            const auto& Lines=BankClip(Crew,Cue,K,Mask).Lines;
            if(bTopicScore ? (bAnyRested ? !SentenceRested(Cue,K,Frame) : Variety->WordingAt[Cue][K]!=Oldest) : bFresh && (Lines.IsEmpty() || RecentBroadcastLines.Contains(Lines[0].English))) continue;
            // Least used in this race first; among those, the one heard least in earlier races (stage 1 C).
            const uint32 Used=uint32(BroadcastTakeUse[Cue][K])*16u+(bHeardMemory ? uint32(HeardBefore.Get(Cue,K)) : 0u);
            if(Used<Least) { Least=Used; Count=0; }
            if(Used==Least) Best[Count++]=K;
        }
        if(Count)
        {
            Wording=Best[X%uint64(Count)];
            auto& Used=BroadcastTakeUse[Cue][Wording];
            if(Used<MAX_uint16) ++Used;
            return BankClip(Crew,Cue,Wording,Mask);
        }
    }
    if(bTopicScore)
    {
        // Radio: a wording not used for five minutes when there is one, otherwise the one used longest ago.
        int64 Oldest=TNumericLimits<int64>::Max();
        bool bAnyRested=false;
        for(int32 I=0;I<N;++I)
        {
            bAnyRested|=SentenceRested(Cue,Index[I],Frame);
            Oldest=FMath::Min(Oldest,Variety->WordingAt[Cue][Index[I]]);
        }
        int32 Kept=0;
        for(int32 I=0;I<N;++I)
            if(bAnyRested ? SentenceRested(Cue,Index[I],Frame) : Variety->WordingAt[Cue][Index[I]]==Oldest) Index[Kept++]=Index[I];
        N=Kept;
    }
    int32 Pick=int32(X%uint64(N));
    if(N>1 && Index[Pick]==LastWording[Cue]) Pick=(Pick+1+int32((X>>20)%uint64(N-1)))%N;
    Wording=Index[Pick];
    LastWording[Cue]=int8(Wording);
    return BankClip(Crew,Cue,Wording,Mask);
}

const FRaceAudio::FCastClip* FRaceAudio::Compose(TConstArrayView<FPiece> Pieces,int32 FirstCaption,const FSubtitleLine* Lead)
{
    // Three buffers: the one playing and the one whose squelch tail is fading are never overwritten.
    FCastClip* Out=nullptr;
    constexpr int32 Buffers=int32(UE_ARRAY_COUNT(Composed));
    for(int32 Tries=0;Tries<Buffers && !Out;++Tries)
    {
        ComposedAt=(ComposedAt+1)%Buffers;
        if(&Composed[ComposedAt]!=ActiveVoice && &Composed[ComposedAt]!=TailVoice && &Composed[ComposedAt]!=QueuedVoice) Out=&Composed[ComposedAt];
    }
    check(Out);
    Out->PCM.Reset(); Out->Lines.Reset();
    bool bCaptions=true;
    TArray<FSubtitleLine> Lines;
    double Sum=0.;
    for(int32 P=0;P<Pieces.Num();++P)
    {
        const FPiece& Piece=Pieces[P];
        const int32 Offset=Out->PCM.Num();
        const int32 Start=FMath::Clamp(Piece.Start,0,Piece.Source->PCM.Num());
        const int32 End=FMath::Clamp(Piece.End,Start,Piece.Source->PCM.Num());
        Out->PCM.Append(Piece.Source->PCM.GetData()+Start,End-Start);
        for(int32 I=Start;I<End;++I) Sum+=FMath::Square(Piece.Source->PCM[I]/32767.);
        if(Piece.GapAfter>0) Out->PCM.AddZeroed(Piece.GapAfter);
        if(P==FirstCaption && Lead)
        {
            FSubtitleLine Name=*Lead;
            Name.Start=Offset; Name.End=Out->PCM.Num();
            Lines.Add(MoveTemp(Name));
            continue;
        }
        if(Piece.Source->Lines.IsEmpty()) { bCaptions=false; continue; }
        for(FSubtitleLine Line:Piece.Source->Lines)
        {
            if(Line.End<=Start || Line.Start>=End) continue;
            Line.Start=Offset+FMath::Max(Line.Start,Start)-Start;
            Line.End=Offset+FMath::Min(Line.End,End)-Start;
            Lines.Add(MoveTemp(Line));
        }
    }
    if(bCaptions) Out->Lines=MoveTemp(Lines);
    Out->RMS=float(FMath::Sqrt(Sum/FMath::Max(1,Out->PCM.Num())));
    return Out;
}

FRaceSubtitleText FRaceAudio::CurrentSubtitle() const
{
    if(!HasSubtitles()) return {};
    if(!ActiveVoice || Clip<0)
    {
        // The commentary has the caption line; the venue PA uses it only while no commentary clip is playing, and
        // not from inside a car, where the loudspeakers are not heard.
        FString En,Ja;
        if(bVenuePACabin || !VenuePA.Subtitle(En,Ja)) return {};
        return {bEnglishSubtitles && !En.IsEmpty() ? TEXT("[PA] ")+En : FString(),
            bJapaneseSubtitles && !Ja.IsEmpty() ? TEXT("\u3010\u5834\u5185\u3011")+Ja : FString()};
    }
    // The mixer cursor runs ahead of what's audible by the queued audio.
    auto* Audio=Stream.Get();
    const int32 At=FMath::Max(0, ClipIndex-(Audio ? Audio->GetAvailableAudioByteCount()/OutputFrameBytes() : 0));
    for(int32 I=0;I<ActiveVoice->Lines.Num();++I)
    {
        const auto& Line=ActiveVoice->Lines[I];
        if(At>=Line.Start && At<Line.End)
        {
            // Car tag (immersion ideas 6 and 7) when no callout was spoken: "#14 Nakamura | ..." / "14号車 ナカムラ｜...".
            const bool bTag=!SpeechTagEn.IsEmpty() && (bTagEveryLine || I<TagLines);
            const FString En=bTag ? SpeechTagEn+TEXT("  |  ")+Line.English : Line.English;
            const FString Ja=bTag ? SpeechTagJa+TEXT("｜")+Line.Japanese : Line.Japanese;
            return {bEnglishSubtitles ? En : FString(), bJapaneseSubtitles ? Ja : FString()};
        }
    }
    return {};
}

void FRaceAudio::AdvanceSilentSpeech(int32 Frames)
{
    // Muted with captions on: the venue PA keeps its pace too.
    if(VenuePA.Speaking() && (!VenuePA.Waiting() || Clip<0 || bVenuePACabin))
        for(int32 I=0;I<Frames && VenuePA.Speaking();++I) VenuePA.Next(float(Rate));
    if(TailVoice)
    {
        const int32 TailFrames=FMath::Min(Frames,TailVoice->PCM.Num()-SquelchTailIndex);
        SquelchTailIndex+=TailFrames;
        if(SquelchTailIndex>=TailVoice->PCM.Num()) TailVoice=nullptr;
        Frames-=TailFrames;
    }
    if(ActiveVoice)
    {
        ClipIndex+=Frames;
        if(ClipIndex>=ActiveVoice->PCM.Num()) { Clip=INDEX_NONE; ActiveVoice=nullptr; ClipPriority=0; StartQueued(); }
    }
}

void FRaceAudio::StartQueued()
{
    if(!QueuedVoice) return;
    Clip=QueuedClip; ActiveVoice=QueuedVoice; ClipPriority=QueuedPriority; ClipIndex=0; QueuedVoice=nullptr;
}

void FRaceAudio::ResetSpeech()
{
    StrategyV2Pending={};
    FadeOut.Reset(); FadeIndex=0;
    Clip=INDEX_NONE; ClipIndex=0; ClipPriority=0; SpeechDuck=0.f; BroadcastBedPower=0.f;
    ActiveVoice=nullptr; TailVoice=nullptr; SquelchTailIndex=0; ClipGain=1.f; PendingParts={};
    StableLeader=CandidateLeader=Hazard=AnnouncedHazard=INDEX_NONE;
    LeaderSince=HazardSince=0; LastCall=-3600;
    for(auto& N:LastKind) N=-600*SimFrameHz;
    Alongside=Clearing=ClosingOn=INDEX_NONE;
    AlongsideSince=ClearanceSince=ClosingSince=0;
    TrackedLeader=TrackedSecond=INDEX_NONE; TrackedGap=PreviousTrackedGap=0.; GapSince=0;
    bCalledAlongside=bRadioFinished=false;
    for(int32 C=0;C<CallCount;++C) LastWording[C]=LastReply[C]=LastLead[C]=-1;
    bHistoryKnown=false; HistoryTo=-1;
    bTyresIn=bTyresCold=bMentionedTwoToGo=bMentionedLastLap=bMentionedStart=false;
    PaceShown=PaceCandidate=MAX_uint32; PaceSince=0; StintSince=-1;
    HeardPosition=CandidatePosition=0; PositionSince=0;
    PendingLapFact={};
    LastFillerAt=LastReplyAt=CabinCrossAt=-3600; HotSince=-1;
    bMentionedThreeToGo=bMentionedHalfway=bTyresGood=false; EncourageCount=0;
    PendingNumber=INDEX_NONE;
    DropPendingPass(-1,TEXT("reset"));
    ClipEndedAt=LastPassClassAt=-3600; bClipSeen=false;
    PendingIncident={};
    ClipEndFrame=CastFrom=CastPrevEnd=-1; QueuedVoice=nullptr;
    Wants.Reset(); Asks.Reset(); Lock={}; Speaking={}; bLastOffAir=false; PitCar=INDEX_NONE; PitAt=ThirdTick=0;
    for(int32 C=0;C<MaxCars;++C) { IncidentSpokenAt[C]=BackAt[C]=-36000; SpokenPosition[C]=0; }
    bFinishHeard=false; WrapStage=0;   // what the broadcast said, and when, is kept by ResetBroadcastHistory
    WrapWinner=WrapSecond=WrapThird=INDEX_NONE; FinishTick=SecondTick=0;
    // Common gaps (docs/commentary-common-gaps.md).
    InsertCar=INDEX_NONE; RacePhase=EPhase::Early; PendingRadio={}; LastInsertAt=-36000;
    FMemory::Memzero(InsertPace); FMemory::Memzero(InsertLapsSaid);
    PendingContact=PendingYellow=PendingStop={}; StopSeconds=0.;
    for(auto& T:StationarySince) T=-1;
}

FRaceAudio::FSpeechMemory FRaceAudio::SpeechMemory() const
{
    FSpeechMemory M;
    FMemory::Memcpy(M.Kind,LastKind,sizeof(M.Kind));
    FMemory::Memcpy(M.Spoken,IncidentSpokenAt,sizeof(M.Spoken)); FMemory::Memcpy(M.Back,BackAt,sizeof(M.Back));
    FMemory::Memcpy(M.Position,SpokenPosition,sizeof(M.Position)); FMemory::Memcpy(M.LapsSaid,InsertLapsSaid,sizeof(M.LapsSaid));
    M.Call=LastCall; M.Pass=LastPassClassAt; M.Ended=ClipEndedAt; M.Insert=LastInsertAt;
    M.bFinish=bFinishHeard; M.Stage=WrapStage; M.Winner=WrapWinner; M.Second=WrapSecond; M.Third=WrapThird;
    M.FinishAt=FinishTick; M.SecondAt=SecondTick; M.ThirdAt=ThirdTick;
    M.Clip=Clip; M.ClipIndex=ClipIndex; M.ClipPriority=ClipPriority; M.Voice=ActiveVoice; M.ClipGain=ClipGain;
    M.Duck=SpeechDuck; M.Bed=BroadcastBedPower; M.Master=Master; M.From=CastFrom; M.End=ClipEndFrame;
    return M;
}

void FRaceAudio::RestoreSpeechMemory(const FSpeechMemory& M)
{
    FMemory::Memcpy(LastKind,M.Kind,sizeof(M.Kind));
    FMemory::Memcpy(IncidentSpokenAt,M.Spoken,sizeof(M.Spoken)); FMemory::Memcpy(BackAt,M.Back,sizeof(M.Back));
    FMemory::Memcpy(SpokenPosition,M.Position,sizeof(M.Position)); FMemory::Memcpy(InsertLapsSaid,M.LapsSaid,sizeof(M.LapsSaid));
    LastCall=M.Call; LastPassClassAt=M.Pass; ClipEndedAt=M.Ended; LastInsertAt=M.Insert;
    bFinishHeard=M.bFinish; WrapStage=M.Stage; WrapWinner=M.Winner; WrapSecond=M.Second; WrapThird=M.Third;
    FinishTick=M.FinishAt; SecondTick=M.SecondAt; ThirdTick=M.ThirdAt;
    if(!bCarryLine || !M.Voice) return;
    Clip=M.Clip; ClipIndex=M.ClipIndex; ClipPriority=M.ClipPriority; ActiveVoice=M.Voice; ClipGain=M.ClipGain;
    SpeechDuck=M.Duck; BroadcastBedPower=M.Bed; Master=M.Master; CastFrom=M.From; ClipEndFrame=M.End;
}

bool FRaceAudio::HoldsReplay(int64 Frame) const
{
    if(bReplayHoldPA && VenuePA.HoldsReplay(Frame)) return true;
    if(Speech!=ESpeech::Broadcast) return false;
    if(PendingPass.bValid) return true;
    // A third of a second lets the queued sound run out; after a stall the mixer may still be behind the clock.
    return ClipEndFrame>=0 && (Frame<ClipEndFrame+SimFrameHz/3 || (Clip>=0 && Frame<ClipEndFrame+2*SimFrameHz));
}

void FRaceAudio::ResetSpeechAtReplay(int64 Live)
{
    FSpeechMemory Keep=SpeechMemory();
    // A line cut here ends here. A replay line ran on the clock of its older pictures, so it counts as ending now.
    if(Speech==ESpeech::Broadcast)
    {
        if(ReplayVoice.bActive) { if(ReplayVoice.bPlayed) Keep.Ended=Live; }
        else if(ClipEndFrame>=0) Keep.Ended=FMath::Max(Keep.Ended,FMath::Min(ClipEndFrame,Live));
    }
    ResetSpeech();
    RestoreSpeechMemory(Keep);
}

bool FRaceAudio::RadioCalm(int64 Frame) const
{
    // A clearance that could not be said within its three-second window is stale, not pending.
    if(Alongside!=INDEX_NONE || Hazard!=INDEX_NONE ||
        (Clearing!=INDEX_NONE && Frame-ClearanceSince<3*SimFrameHz)) return false;
    for(const ECall Safety:{ECall::StoppedAhead,ECall::RadioAlongside,ECall::RadioClear})
        if(Frame-LastKind[static_cast<int32>(Safety)]<6*SimFrameHz) return false;
    return true;
}

FRaceAudioOnAir FRaceAudio::ShotAt(int64 Frame) const
{
    if(Frame<0 || Ring.IsEmpty()) return {};
    const FRaceAudioOnAir& S=Ring[Frame%Ring.Num()];
    return S.Frame==Frame ? S : FRaceAudioOnAir();
}

bool FRaceAudio::Settled(int64 Frame,int32 Car) const
{
    if(Car==INDEX_NONE) return true;
    // On air for the last 0.4 s, and not cut away from in frames the director has already stepped.
    for(int64 F=Frame-SettleFrames+1;F<=FMath::Max(Frame,NewestShot);++F)
        if(!ShotAt(F).Shows(Car)) return false;
    return true;
}

void FRaceAudio::Want(EWant Source,int32 Car,int32 Car2,int32 Score,bool bUrgent,int64 Frame,int32 Hold,int64 Deadline)
{
    if(Car==INDEX_NONE) return;
    FWant* W=Wants.FindByPredicate([&](const FWant& X){ return X.Source==Source && X.Car==Car && X.Car2==Car2 && Frame<=X.Expiry+SimFrameHz; });
    // Deadline<0 (battle facts): 13 s from when first wanted, one director shot and the request delay.
    // Still true 20 s after that lapsed, the fact is asked about afresh.
    if(W && Deadline<0 && Frame>=W->Deadline+20*SimFrameHz) { W->First=Frame; W->Deadline=Frame+13*SimFrameHz; }
    if(!W)
    {
        W=&Wants.AddDefaulted_GetRef();
        *W={Source,Car,Car2,Score,bUrgent,Frame,Frame,Deadline>=0 ? Deadline : Frame+13*SimFrameHz};
    }
    W->Expiry=Frame+Hold;
}

void FRaceAudio::ResolveRequest(int64 Frame)
{
    Wants.RemoveAll([Frame](const FWant& W){ return Frame>W.Expiry+SimFrameHz; });
    const FWant* Top=nullptr;
    for(const FWant& W:Wants)
        if(Frame<=W.Expiry && Frame<=W.Deadline && (!Top || W.Score>Top->Score || (W.Score==Top->Score && W.First<Top->First))) Top=&W;
    FAsk* Open=Asks.Num() && Asks.Last().End==MAX_int64 ? &Asks.Last() : nullptr;
    // A posted request stays while it is still wanted, so the director holds the car until it is said.
    const bool bSameCars=Open && Top && Open->Call.Car==Top->Car && Open->Call.Car2==Top->Car2;
    if(bSameCars && Open->Call.Score==double(Top->Score) && Open->Call.bUrgent==Top->bUrgent) return;
    // Same cars with another weight: same id, so the director keeps the one story.
    const int32 KeptId=bSameCars ? Open->Call.Id : 0;
    if(Open)
    {
        Open->End=Frame;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_request_end tick=%lld id=%d\n"),Frame,Open->Call.Id);
    }
    const FRaceAudioOnAir Now=ShotAt(Frame);
    if(Top && (KeptId || !(Now.Shows(Top->Car) && (Top->Car2==INDEX_NONE || Now.Shows(Top->Car2)))))
    {
        const int32 Id=KeptId ? KeptId : ++NextAsk;
        Asks.Add({Frame,MAX_int64,{Top->Car,Top->Car2,INDEX_NONE,double(Top->Score),Top->bUrgent,Id}});
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_request tick=%lld car=%d car2=%d score=%d id=%d\n"),Frame,Top->Car+1,Top->Car2+1,Top->Score,Id);
    }
    while(Asks.Num() && Asks[0].End!=MAX_int64 && Frame-Asks[0].End>2*SimFrameHz) Asks.RemoveAt(0);
}

void FRaceAudio::DirectorAsks(int64 Frame,FDirectorCall& Request,FDirectorLock& OutLock) const
{
    if(Speech!=ESpeech::Broadcast) return;
    // The recording clock has stopped. Only a sealed, live, exact-frame
    // result request made after the mixer drained may bypass the tick delay.
    if(OfficialShotFrame==Frame && OfficialShotCar!=INDEX_NONE && !ReplayVoice.bActive && !OfficialWinner.Said){
        Request={OfficialShotCar,INDEX_NONE,INDEX_NONE,80.,false,0,true};return;
    }
    // Delayed both ways, so it does not matter whether audio or director ran first within a tick.
    for(int32 N=Asks.Num()-1;N>=0;--N)
        if(Frame>=Asks[N].Post+AskDelay && (Asks[N].End==MAX_int64 || Frame<Asks[N].End+AskDelay)) { Request=Asks[N].Call; break; }
    // After a stall the mixer runs behind the recording clock: hold on while the line is still audible.
    const bool bAudible=Clip>=0 && !QueuedVoice && Speaking.Start==Lock.Start && Frame<Lock.Start+8*SimFrameHz;
    if(Lock.Car!=INDEX_NONE && Frame>Lock.Start && (Frame<Lock.Until || bAudible))
        OutLock={Lock.Car,Lock.Car2,INDEX_NONE,double(FMath::Max(Lock.Until,Frame+1))/SimFrameHz};
}

void FRaceAudio::DropPendingPass(int64 Frame,const TCHAR* Why)
{
    if(!PendingPass.bValid) return;
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_defer_drop reason=%s tick=%lld car=%d opponent=%d age_s=%.2f\n"),
            Why,Frame,PendingPass.Car+1,PendingPass.Opp+1,Frame>=0 ? double(Frame-PendingPass.EventFrame)/SimFrameHz : -1.);
    PendingPass.bValid=false;
}

void FRaceAudio::ResetRadioFactHistory()
{
    for(auto& Seat:HeardRadioGaps)
        for(auto& Gap:Seat) Gap={};
    for(auto& Seat:RadioGaps)
        for(auto& Gap:Seat) Gap={};
    for(auto& Stories:RadioStories) Stories.Reset();
}

void FRaceAudio::ResetBroadcastHistory()
{
    BroadcastStories.Reset();
    bQuietAnalysis=bMentionedFormat=bMentionedPitWindow=bMentionedFinal=bLaunchNews=false;
    LaunchNewsCar=INDEX_NONE; LaunchNewsPosition=0; LaunchNewsSince=0;
    PendingFastest=INDEX_NONE; PendingFastestAt=-1;
    LastMinorAt=LastRecapAt=LastLeadingByAt=-36000; LapsSaid=0; QuietFills=0; bBigMoverSaid=false;
    for(auto& T:BroadcastLastName) T=-600*SimFrameHz;
    bLastCallNamed=false; CallsSaid=CallsNamed=0;
    for(auto& T:BroadcastLastFull) T=-600*SimFrameHz;
    ContactSaid.Reset(); YellowSaid=BackgroundSaid=0; BackgroundCount=AskBattleCount=0;
    AbilitySaid={};
    BioSaid=0; BioCount=0; LastBioAt=LastWhoAt=-36000; BioNoteUsed=0; bLastWhoBio=false; WhoSaidAt.Init(-36000,MaxCars);
    bAskLateSaid=bAskTyresSaid=false; LastAskBattleAt=-36000;
    FMemory::Memzero(BroadcastTakeUse);
    RecentBroadcastLines.Reset();
    LastIncidentAt=LastHotAt=LastFillAt=-3600;
    RecentReplay.Reset(); ReplayBackAt=-1;
    PassNotes.Reset(); bTallySaid=false; bYieldable=false; FMemory::Memzero(ReplayUsed); EvidenceCar=EvidenceOpp=INDEX_NONE; EvidenceCache={};
    LastOnAirBattleAt=-36000; OnAirBattleSaid.Reset();   // the pacing of battle lines survives a replay (it is not a rewind)
    for(auto& T:TopicAt) T=-36000;
    for(auto& T:CornerKindAt) T=-36000;
    FMemory::Memzero(TopicUses); FMemory::Memzero(CornerUses);
    // Commentary variety: facts, stories and predictions belong to one speech session, like the rest of this history.
    for(auto& T:CandidateAt) T=-36000;
    for(auto& Row:Variety->WordingAt) for(auto& T:Row) T=-36000;
    bFreshOnly=false;
    LastScoredAt=-36000; HushFrames=0;
    Facts.Reset(); StoryLedger.Reset(); Prediction.Reset(); Variety->Intensity.Reset();
    bSeriesLeadSaid=false; SeriesPairs=0; SeriesLeads=INDEX_NONE; SeriesSeen=-1;
    PredictionCount=AsideCount=0; PredictionSaid=0; PredictionSaidUntil=-1; bDriverOfDaySaid=false;
    CompareCount=0; PaceNews={};
}

FRaceAudio::ECall FRaceAudio::RaceOpeningCue(uint32 Laps) const
{
    if(Laps!=5 && Laps!=8) return ECall::Count;
    // Every opening speaks of one class only; the general grid and green calls are true for two.
    if(RaceLineup::IsMixed()) return ECall::Count;
    // Road 8 has no dedicated recording: use the dry/wet grid preview and green call,
    // followed by the existing accurate eight-lap/one-stop format cue. Never play Road 5.
    if(bRoadSport) return Laps==5 ? ECall::CastOpenRoad5 : ECall::Count;
    if(bSingleSeater)
        return Wetness>.5f ? ECall::Count : Laps==5 ? ECall::CastOpenFormula5 : ECall::CastOpenFormula8;
    if(Wetness>.5f) return Laps==5 ? ECall::CastOpenGT3Wet5 : ECall::CastOpenGT3Wet8;
    return Laps==5 ? ECall::CastOpenGT3Dry5 : ECall::CastOpenGT3Dry8;
}

bool FRaceAudio::HasOpeningDeck(ECall Kind) const
{
    if(Kind==ECall::Count) return false;
    const int32 Cue=int32(Kind);
    const uint8 Mask=ResolvedMask(Cue,RequestedMask(Cue,ESpeech::Broadcast,INDEX_NONE));
    const auto& A=BankClip(0,Cue,0,Mask);
    const auto& B=BankClip(0,Cue,1,Mask);
    return !A.PCM.IsEmpty() && !B.PCM.IsEmpty() && !A.Lines.IsEmpty() && !B.Lines.IsEmpty() &&
        A.Lines[0].English!=B.Lines[0].English;
}

bool FRaceAudio::PlayRaceOpening(ECall Kind,int64 Frame)
{
    if(!HasOpeningDeck(Kind)) return false;
    static const TCHAR* Section=TEXT("RaceSpectator.SpeechOpenings");
    const FString Key=FString::Printf(TEXT("Deck%d"),int32(Kind));
    if(RaceOpeningWording==INDEX_NONE)
    {
        int32 Previous=INDEX_NONE;
        if(GConfig) GConfig->GetInt(Section,*Key,Previous,GGameUserSettingsIni);
        RaceOpeningWording=(Previous==0 || Previous==1) ? 1-Previous :
            int32(SpeechHash(0,int32(Kind),VoiceSeed)&1);
    }
    ForcedOpeningWording=RaceOpeningWording;
    const bool bPlayed=PlaySpeech(Kind,4,Frame,INDEX_NONE);
    ForcedOpeningWording=INDEX_NONE;
    if(!bPlayed) return false;
    bMentionedFormat=true;
    if(!bRaceOpeningCommitted)
    {
        bRaceOpeningCommitted=true;
        if(GConfig)
        {
            GConfig->SetInt(Section,*Key,RaceOpeningWording,GGameUserSettingsIni);
            GConfig->Flush(false,GGameUserSettingsIni);
        }
    }
    return true;
}

void FRaceAudio::RequiredCars(ECall Kind,int32 Car,int32 Car2,int32 TailCar,bool bSlotOnly,int32& R1,int32& R2)
{
    R1=R2=INDEX_NONE;
    // The flag lines are about the leader, who arrives as Car2.
    if(Kind==ECall::RaceFinish || Kind==ECall::RaceFinishClose || Kind==ECall::RaceFinishHot) { R1=Car2; return; }
    if(TailCar!=INDEX_NONE) { R1=TailCar; return; }
    if(bSlotOnly || Car==INDEX_NONE || !NamesCar(Kind)) return;
    R1=Car;
    if(IsPairCue(Kind)) R2=Car2;
}

bool FRaceAudio::SpeakingSubject(FSpeakingSubject& Out) const
{
    if(Speech!=ESpeech::Broadcast || Clip<0 || !ActiveVoice || Speaking.Car==INDEX_NONE) return false;
    Out=Speaking;
    return true;
}

bool FRaceAudio::PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec,int32 Car2)
{
    if(RefusePair(Kind,Car,PendingParts.Car2!=INDEX_NONE ? PendingParts.Car2 : Car2)) return false;
    const bool bCast=Speech==ESpeech::Broadcast; const int32 Next=static_cast<int32>(Kind);
    const bool bPassClass=bCast && IsPassClass(Kind);
    const bool bUrgent=bCast && IsUrgentClass(Kind);
    // The liveliness calls never cut a clip off; the hot replacements keep the rules of the call they replace.
    const bool bNoCut=bPassClass || (bCast && Kind>=ECall::CastSpin && Kind<ECall::LeadChangeHot) ||
        (bCast && Kind>=ECall::CastContact) || (bCast && IsRadioCue(Next));
    // Pass-class broadcast calls (pass, lead change) use a shorter cooldown but never cut a clip off.
    // A topic fill gives way to a pass, an incident or a contact (never to another fill).
    const bool bMayCut=bCast && bYieldable && !PendingParts.bYield &&
        (bPassClass || bUrgent || (Kind>=ECall::CastSpin && Kind<ECall::LeadChangeHot) || Kind==ECall::CastContact);
    // A topic fill is exempt from the 9 s cooldown (docs/commentary-phase456.md 3.1), and the call that cuts one does not wait either.
    const bool bSkipCooldown=bCast && (PendingParts.bYield || (bMayCut && Busy(Frame)));
    const int32 Cooldown=Speech==ESpeech::Broadcast ? (bPassClass || bUrgent ? 4 : 9) : 6;
    // Common gaps item 4: team radio heard in the broadcast, in that car's own radio crew and voices.
    const bool bInsert=bCast && IsRadioCue(Next) && InsertCar>=0 && InsertCar<MaxCars;
    const int32 CastCar=Speech==ESpeech::Radio?SpeechCar:bInsert?InsertCar:INDEX_NONE;
    const uint8 Requested=RequestedMask(Next,bInsert ? ESpeech::Radio : Speech,CastCar);
    // Idea 7: the cabin car's own radio crew, or the original pair where an older bank has no crew takes.
    int32 Crew=CrewFor(Next);
    if(BankClip(Crew,Next,0,0).PCM.IsEmpty()) Crew=0;
    const uint8 Loaded=Requested && !BankClip(Crew,Next,0,Requested).PCM.IsEmpty() ? Requested : 0;
    const auto& Choice=BankClip(Crew,Next,0,Loaded);
    // DIAGNOSTIC (speech-drop log): why a call that the dispatcher asked for was not spoken. Logging only.
    // reason: 1 no clip, 2 busy, 3 cooldown, 4 repeat guard, 5 held for a waiting pass, 6 <0.8 s after a clip, 7 pass-class spacing, 8 car not on air, 9 no sentence rested
    const FCastClip* Slot=nullptr;
    const FCastClip* TailNumber=nullptr;
    const FCastClip* TailSurname=nullptr;
    bool bMissingPart=false;
    auto CastPiece=[this,&bMissingPart](int32 S)->const FCastClip*
    {
        if(S==INDEX_NONE) return nullptr;
        const int32 At=S*2+((BroadcastMask&1)!=0 ? 1 : 0);
        const FCastClip* Found=CastSlots.IsValidIndex(At) && !CastSlots[At].PCM.IsEmpty() ? &CastSlots[At] : nullptr;
        bMissingPart|=!Found;
        return Found;
    };
    Slot=CastPiece(PendingParts.Slot);
    const FCastClip* Slot2=CastPiece(PendingParts.Slot2);
    const FCastClip* Slot3=CastPiece(PendingParts.Slot3);
    if(PendingParts.TailCar!=INDEX_NONE) bMissingPart|=!CalloutClips(PendingParts.TailCar,TailNumber,TailSurname);
    // A driver's story: the car's own part and the analyst's note must both be there.
    const FCastClip* BioLine=nullptr;
    const FCastClip* BioNoteClip=nullptr;
    if(PendingParts.BioWording>0)
    {
        const bool bCar=Car>=0 && BioKindOf.IsValidIndex(Car) && BioKindOf[Car]>=0 && BioOptionOf[Car]>=0;
        const int32 At=bCar ? BioNoteAt(BioKindOf[Car],BioOptionOf[Car],PendingParts.BioWording) : INDEX_NONE;
        BioLine=bCar && BioPresenter.IsValidIndex(Car) && !BioPresenter[Car].PCM.IsEmpty() ? &BioPresenter[Car] : nullptr;
        BioNoteClip=BioNote.IsValidIndex(At) && !BioNote[At].PCM.IsEmpty() ? &BioNote[At] : nullptr;
        bMissingPart|=!BioLine || !BioNoteClip;
    }
    else if(PendingParts.bGridBio)
    {
        BioLine=BioPresenter.IsValidIndex(Car) && !BioPresenter[Car].PCM.IsEmpty() ? &BioPresenter[Car] : nullptr;
        bMissingPart|=!BioLine;
    }
    int32 R1=INDEX_NONE, R2=INDEX_NONE;
    if(bCast) RequiredCars(Kind,Car,PendingParts.Car2!=INDEX_NONE ? PendingParts.Car2 : Car2,PendingParts.TailCar,PendingParts.bSlotOnly,R1,R2);
    if(bInsert) R1=InsertCar;
    bLastOffAir=SpeechOffAir(Kind,Frame,Car,R1,R2);
    const int32 Drop=Choice.PCM.IsEmpty() || bMissingPart ? 1
        : (bNoCut ? (Busy(Frame) && !bMayCut) : (Busy(Frame) && Priority<=ClipPriority)) ? 2
        : (bCast && Priority<=1 && !PendingParts.bYield && PendingPass.bValid) ? 5
        : (Priority<=2 && !bSkipCooldown && Frame-LastCall<Cooldown*SimFrameHz) ? 3
        : ((bPassClass || bUrgent) && Frame-ClipEndedAt<SimFrameHz*4/5) ? 6
        : (bPassClass && Frame-LastPassClassAt<6*SimFrameHz) ? 7
        : Frame-LastKind[Next]<RepeatSec*SimFrameHz ? 4
        : bLastOffAir ? 8
        : (bCast && bFreshOnly && !PendingParts.bSlotOnly && !HasRestedSentence(Crew,Next,Loaded,Frame)) ? 9 : 0;
    LastDropReason=Drop;
    if(Drop)
    {
        if((!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) && Frame-DropLogAt[Next]>=SimFrameHz/2)
        {
            DropLogAt[Next]=Frame;
            VoiceTrace+=FString::Printf(TEXT("voice_drop mode=%d kind=%d tick=%lld car=%d priority=%d reason=%d busy_kind=%d busy_priority=%d since_last_call_s=%.2f since_same_kind_s=%.2f\n"),
                int32(Speech),Next,Frame,Car+1,Priority,Drop,Clip,ClipPriority,
                double(Frame-LastCall)/SimFrameHz,double(Frame-LastKind[Next])/SimFrameHz);
        }
        return false;
    }
    // Idea 6: a number cue ("Gap to the car ahead.") only ever plays with its number piece.
    const bool bOpen=Kind==ECall::RadioNumPosition || Kind==ECall::RadioNumGapAhead || Kind==ECall::RadioNumGapBehind ||
        (Kind>=ECall::RadioNumGapAheadDown && Kind<=ECall::RadioNumGapBehindUp) || Kind==ECall::RadioAskGapAhead;
    const FCastClip* Number=nullptr;
    if(bOpen)
    {
        const int32 Female=CastCar>=0 && (RadioMask[CastCar]&1)!=0 ? 1 : 0;
        Number=PendingNumber>=0 && Numbers.IsValidIndex(NumberAt(Crew,PendingNumber,Female)) ? &Numbers[NumberAt(Crew,PendingNumber,Female)] : nullptr;
        if(!Number || Number->PCM.IsEmpty()) return false;
    }
    if(Speech==ESpeech::Radio && ActiveVoice && !TailVoice)
    {
        TailVoice=ActiveVoice;
        // Voice assets close with 62-80 ms of squelch. Preserve the final
        // 55 ms on preemption, never a fragment of the outgoing speech.
        constexpr int32 SquelchTailFrames=Rate*55/1000;
        SquelchTailIndex=FMath::Max(ClipIndex,TailVoice->PCM.Num()-SquelchTailFrames);
    }
    int32 Wording=0, Joined=-1, Reply=0;
    const FCastClip& Picked=ForcedOpeningWording==INDEX_NONE ?
        PickWording(Crew,Next,Loaded,Frame,Wording) : BankClip(Crew,Next,Wording=ForcedOpeningWording,Loaded);
    const uint64 Hash=SpeechHash(Frame,Next+101,VoiceSeed);
    TArray<FPiece,TInlineAllocator<8>> Pieces;
    bool bCallout=false;
    int32 Named=0; // common gaps item 6: 1 surname only, 2 "Car seven, Smith."
    SpeechTagEn.Reset(); SpeechTagJa.Reset(); bTagEveryLine=false; TagLines=1;
    if(Speech==ESpeech::Broadcast && NamesCar(Kind) && RaceRoster::Find(Car) && !PendingParts.bSlotOnly)
    {
        // "Car fourteen, Smith." before the cue, in the presenter's voice for this race. The
        // number and surname are separate clips (names rotate per race), each carrying its own
        // caption line, so the composed callout needs no lead caption.
        const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
        const int32 Pool=RaceRoster::PoolIndexOf(Car);
        const FCastClip* CallNum=CalloutNumbers.IsValidIndex(CalloutNumberAt(Car,Female)) ? &CalloutNumbers[CalloutNumberAt(Car,Female)] : nullptr;
        const FCastClip* CallSur=Pool>=0 && CalloutSurnames.IsValidIndex(CalloutSurnameAt(Pool,Female)) ? &CalloutSurnames[CalloutSurnameAt(Pool,Female)] : nullptr;
        // Lines that describe the pair on screen do not open with a name right after a line that did.
        const bool bPairLine=PendingParts.bNameInTurn || (bTopicScore && (Kind==ECall::CastPackBattle ||
            Kind==ECall::CastLeadPressure || Kind==ECall::CastPressureCalm || Kind==ECall::CastPressureHot ||
            Kind==ECall::CastClosing || Kind==ECall::CastLeadClear));
        // Named events alone can carry a race over half; then the lines that work without a name give way.
        const bool bManyNames=CallsSaid>=8 && CallsNamed*100>=CallsSaid*45;
        if(!PendingParts.bNoCallout && !(bPairLine && bTopicScore && (bLastCallNamed || bManyNames)) && CallNum && CallSur && !CallNum->PCM.IsEmpty() && !CallSur->PCM.IsEmpty() &&
            Frame-BroadcastLastName[Car]>=(PendingParts.bForceCallout ? (IsUrgentClass(Kind) || !bTopicScore ? 25 : 45) : 75)*SimFrameHz)
        {
            // Broadcasters say the name, not "Car seven": the surname alone, never the number (it stays in the
            // caption tag of the lines that carry no callout). A forced callout still waits 25 s after the last name.
            Named=1;
            Pieces.Add({CallSur,0,CallSur->PCM.Num(),Rate*14/100});
            bCallout=true;
            BroadcastLastName[Car]=Frame;
        }
        else { SpeechTagEn=RaceRoster::SubtitleEn(Car); SpeechTagJa=RaceRoster::SubtitleJa(Car); }
    }
    else if(bInsert && RaceRoster::Find(InsertCar))
    {
        // The radio lines carry the car's radio tag; the analyst's word after them carries none.
        SpeechTagEn=RaceRoster::SubtitleEn(InsertCar)+TEXT(" radio");
        SpeechTagJa=RaceRoster::SubtitleJa(InsertCar)+TEXT(" 無線");
        TagLines=FMath::Max(1,Picked.Lines.Num());
    }
    else if(Speech==ESpeech::Radio && RaceRoster::Find(Car))
    {
        // Team radio carries the car and driver on every line (immersion idea 6).
        SpeechTagEn=RaceRoster::SubtitleEn(Car)+TEXT(" radio");
        SpeechTagJa=RaceRoster::SubtitleJa(Car)+TEXT(" 無線");
        bTagEveryLine=true;
    }
    // Idea 5: the presenter's line from one take, the analyst's reply from another, some of the time.
    const FCastClip* Other=nullptr;
    if(Speech==ESpeech::Broadcast && !bInsert && CombinesLines(Next) && Picked.Lines.Num()==2 && (Hash&3)!=0)
    {
        int32 Takes[1+MaxWordings], N=0;
        for(int32 K=0;K<=MaxWordings;++K)
        {
            const FCastClip& T=BankClip(Crew,Next,K,Loaded);
            if(K!=Wording && K!=LastLead[Next] && T.Lines.Num()==2) Takes[N++]=K;
        }
        if(N)
        {
            Joined=Takes[int32((Hash>>8)%uint64(N))];
            Other=&BankClip(Crew,Next,Joined,Loaded);
            LastLead[Next]=int8(Joined);
        }
    }
    if(Other)
    {
        const int32 Pause=FMath::Clamp(Other->Lines[1].Start-Other->Lines[0].End,Rate/10,Rate*6/10);
        Pieces.Add({&Picked,0,Picked.Lines[0].End,Pause});
        Pieces.Add({Other,Other->Lines[1].Start,Other->PCM.Num(),0});
    }
    else if(BioLine && BioNoteClip)
    {
        // [lead-in] [the driver's story] [the analyst's note]; the lead-in goes when the whole would pass 10 s.
        const int32 LeadGap=Rate*12/100, NoteGap=Rate*35/100;
        const int32 Whole=Picked.PCM.Num()+LeadGap+BioLine->PCM.Num()+NoteGap+BioNoteClip->PCM.Num();
        bLastBioLead=Whole<=Rate*10;
        if(bLastBioLead) Pieces.Add({&Picked,0,Picked.PCM.Num(),LeadGap});
        Pieces.Add({BioLine,0,BioLine->PCM.Num(),NoteGap});
        Pieces.Add({BioNoteClip,0,BioNoteClip->PCM.Num(),0});
    }
    else if(BioLine)
    {
        if(PendingParts.bGridLead) Pieces.Add({&Picked,0,Picked.PCM.Num(),Rate*12/100});
        Pieces.Add({BioLine,0,BioLine->PCM.Num(),0});
    }
    else if(PendingParts.bSlotOnly && Slot) Pieces.Add({Slot,0,Slot->PCM.Num(),0});
    else Pieces.Add({&Picked,0,Picked.PCM.Num(),0});
    if(Slot && !PendingParts.bSlotOnly)
    {
        Pieces.Last().GapAfter=Rate*8/100;
        Pieces.Add({Slot,0,Slot->PCM.Num(),0});
    }
    for(const FCastClip* Extra:{Slot2,Slot3})
        if(Extra)
        {
            // A lap time is three pieces: "One" "thirty-two" "point four."
            Pieces.Last().GapAfter=Rate*4/100;
            Pieces.Add({Extra,0,Extra->PCM.Num(),0});
        }
    if(TailNumber && TailSurname)
    {
        Pieces.Last().GapAfter=Rate*10/100;
        if(Frame-BroadcastLastFull[PendingParts.TailCar]>=240*SimFrameHz)
        {
            Pieces.Add({TailNumber,0,TailNumber->PCM.Num(),Rate*10/100});
            BroadcastLastFull[PendingParts.TailCar]=Frame;
        }
        Pieces.Add({TailSurname,0,TailSurname->PCM.Num(),0});
        BroadcastLastName[PendingParts.TailCar]=Frame;
    }
    int32 FollowWording=-1;
    if(PendingParts.Follow!=ECall::Count)
    {
        // The analyst says what the radio means (or, after a pass, why it happened), 0.45 s after it, in the broadcast voices.
        const int32 F=static_cast<int32>(PendingParts.Follow);
        const uint8 M=RequestedMask(F,ESpeech::Broadcast,INDEX_NONE);
        if(!BankClip(0,F,0,M).PCM.IsEmpty())
        {
            const FCastClip& Said=PickWording(0,F,M,Frame,FollowWording);
            Pieces.Last().GapAfter=Rate*45/100;
            Pieces.Add({&Said,0,Said.PCM.Num(),0});
            LastKind[F]=Frame;
            Variety->WordingAt[F][FollowWording]=Frame;
        }
    }
    if(Number)
    {
        Pieces.Last().GapAfter=Rate*12/100;
        Pieces.Add({Number,0,Number->PCM.Num(),0});
    }
    // The longer the driver has been silent, the likelier the answer (never on the calls whose chance is 0).
    else if(Speech==ESpeech::Radio && CastCar>=0 &&
        int32(Hash%100)<ReplyChance(Next)*(bTopicScore && Frame-LastReplyAt>=75*SimFrameHz ? 5 : 2)/2 &&
        Frame-LastReplyAt>=20*SimFrameHz && RadioCalm(Frame))
    {
        // The driver acknowledges some calls (never safety or number calls, and never while traffic is close).
        const int32 Female=(RadioMask[CastCar]&2)!=0 ? 1 : 0;
        int32 Options[MaxReplies], N=0;
        for(int32 K=0;K<MaxReplies;++K)
            if(Replies.IsValidIndex(ReplyAt(Crew,Next,K,Female)) && !Replies[ReplyAt(Crew,Next,K,Female)].PCM.IsEmpty()) Options[N++]=K;
        if(N)
        {
            int32 Pick=int32((Hash>>12)%uint64(N));
            if(N>1 && Options[Pick]==LastReply[Next]) Pick=(Pick+1)%N;
            LastReply[Next]=int8(Options[Pick]);
            Reply=Options[Pick]+1;
            LastReplyAt=Frame;
            const FCastClip& Answer=Replies[ReplyAt(Crew,Next,Options[Pick],Female)];
            Pieces.Last().GapAfter=Rate*22/100;
            Pieces.Add({&Answer,0,Answer.PCM.Num(),0});
        }
    }
    const FCastClip* Play=Pieces.Num()==1 && Pieces[0].Source==&Picked ? &Picked : Compose(Pieces,0,nullptr);
    if((Slot || TailNumber) && Play!=&Picked)
    {
        // A sentence built from parts reads as one caption.
        FCastClip& Built=Composed[ComposedAt];
        if(Built.Lines.Num()>1)
        {
            FSubtitleLine Whole=Built.Lines[0];
            for(int32 N=1;N<Built.Lines.Num();++N)
            {
                Whole.End=Built.Lines[N].End;
                Whole.English+=TEXT(" ")+Built.Lines[N].English;
                Whole.Japanese+=Built.Lines[N].Japanese;
            }
            Built.Lines.Reset(); Built.Lines.Add(MoveTemp(Whole));
        }
    }
    ClipGain=bCast && IsHot(Kind) ? 1.12f : 1.f;
    if(bCast && IsHot(Kind)) LastHotAt=Frame;
    // The previous line has ended on the recording's clock but not yet in the mixer: follow it, do not cut it.
    if(bCast && Clip>=0 && Frame>=ClipEndFrame) { QueuedVoice=Play; QueuedClip=Next; QueuedPriority=Priority; }
    else
    {
        // A call that replaces a clip still playing: let the old one die away over ~80 ms instead of a hard cut.
        if(Clip>=0 && bYieldable && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_yield tick=%lld cut_cue=%d by_cue=%d cut_after_s=%.2f\n"),Frame,Clip,Next,double(Frame-LastCall)/SimFrameHz);
        FadeIndex=0; FadeOut.Reset();
        if(Clip>=0 && ActiveVoice && ClipIndex<ActiveVoice->PCM.Num())
        {
            const int32 N=FMath::Min(Rate/12,ActiveVoice->PCM.Num()-ClipIndex);
            FadeOut.Append(ActiveVoice->PCM.GetData()+ClipIndex,N);
            FadeBase=Speech==ESpeech::Radio ? .50f : .72f*ClipGain;
        }
        Clip=Next; ActiveVoice=Play; ClipIndex=0; ClipPriority=Priority; QueuedVoice=nullptr;
    }
    if(bCast) { CastPrevEnd=ClipEndFrame; CastFrom=Frame; ClipEndFrame=Frame+(Play->PCM.Num()+Rate/SimFrameHz-1)/(Rate/SimFrameHz); ClipPriority=Priority; }
    LastCall=LastKind[Next]=Frame;
    bYieldable=PendingParts.bYield;
    if(bCast) { bLastCallNamed=bCallout || Named!=0; ++CallsSaid; CallsNamed+=bLastCallNamed; }
    if(BioLine) BroadcastLastName[Car]=Frame;   // the story names the driver: no callout for a while
    Speaking=FSpeakingSubject();
    if(bCast)
    {
        Speaking={Next,R1,R2,INDEX_NONE,Frame};
        // The director keeps these cars for the sentence and 0.3 s after it, at most 8 s.
        Lock={Frame,Frame+FMath::Min<int64>(Play->PCM.Num()/(Rate/SimFrameHz)+18,8*SimFrameHz),R1,R2};
        if(R1!=INDEX_NONE) Wants.RemoveAll([R1](const FWant& W){ return W.Car==R1; });
    }
    if(bPassClass) LastPassClassAt=Frame;
    if(bCast)
    {
        if(!Picked.Lines.IsEmpty())
        {
            if(RecentBroadcastLines.Num()==6) RecentBroadcastLines.RemoveAt(0);
            RecentBroadcastLines.Add(Picked.Lines[0].English);
        }
        HeardThisRace.Add(Next,Wording);
    }
    if(!PendingParts.bSlotOnly)
    {
        Variety->WordingAt[Next][Wording]=Frame;
        // Another reading of the same sentence counts as said too.
        if(!Picked.Lines.IsEmpty())
            for(int32 K=0;K<=MaxWordings;++K)
            {
                const auto& Lines=BankClip(Crew,Next,K,Loaded).Lines;
                if(!Lines.IsEmpty() && Lines[0].English==Picked.Lines[0].English) Variety->WordingAt[Next][K]=Frame;
            }
    }
    if(!CapturePath.IsEmpty())
        Trace+=FString::Printf(TEXT("speech kind=%d tick=%lld car=%d audio_s=%.4f wording=%d callout=%d crew=%d joined=%d reply=%d number=%d\n"),
            Next,Frame,Car+1,Capture.Num()/2./Rate,Wording,bCallout,Crew,Joined,Reply,Number ? PendingNumber : -1);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_cast cue=%d mode=%d tick=%lld car=%d requested=%d loaded=%d samples=%d rms=%.6f wording=%d callout=%d crew=%d joined=%d reply=%d air_car=%d air_car2=%d air_story=%s slot=%d tail=%d phase=%d slot2=%d slot3=%d named=%d insert=%d follow=%d follow_wording=%d yield=%d topic=%d replay=%d scored=%d\n"),
            Next,static_cast<int32>(Speech),Frame,Car+1,Requested,Loaded,Play->PCM.Num(),Play->RMS,Wording,bCallout,Crew,Joined,Reply,
            OnAir.Car+1,OnAir.Car2+1,OnAir.Story.IsEmpty() ? TEXT("-") : *OnAir.Story.Replace(TEXT(" "),TEXT("_")),
            PendingParts.Slot,PendingParts.TailCar+1,static_cast<int32>(RacePhase),PendingParts.Slot2,PendingParts.Slot3,Named,
            bInsert ? InsertCar+1 : 0,FollowWording>=0 ? static_cast<int32>(PendingParts.Follow) : -1,FollowWording,PendingParts.bYield,PendingParts.Topic,ReplayVoice.bActive,bTopicScore);
    return true;
}

bool FRaceAudio::PlayNumber(ECall Prefix,int32 Slot,int64 Frame,int32 Car,int32 RepeatSec)
{
    if(Slot<0 || Slot>=NumberSlots) return false;
    PendingNumber=Slot;
    const bool bPlayed=PlaySpeech(Prefix,1,Frame,Car,RepeatSec);
    PendingNumber=INDEX_NONE;
    return bPlayed;
}

bool FRaceAudio::SpeechOffAir(ECall Kind,int64 Frame,int32 Car,int32 R1,int32 R2) const
{
    // The flag is on its cut already; other named lines require the car
    // to be on the director's picture for 0.4 seconds.
    const bool bFlag=Kind==ECall::RaceFinish || Kind==ECall::RaceFinishClose || Kind==ECall::RaceFinishHot;
    const bool bTerminalSettled=PendingParts.bTerminalOfficial && Kind==ECall::CastWinner && Frame==LastFrame &&
        !ReplayVoice.bActive && R1==Car && R2==INDEX_NONE &&
        OfficialWinner.PresentationReady(true,Speech==ESpeech::Broadcast,OnAir.Shows(R1),Clip<0 && !QueuedVoice);
    return R1!=INDEX_NONE && !bFlag && !(Frame<0 ? R1==GridCar && R2==INDEX_NONE :
        bTerminalSettled || (Settled(Frame,R1) && Settled(Frame,R2)));
}

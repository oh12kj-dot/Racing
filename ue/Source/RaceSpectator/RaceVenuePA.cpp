#include "RaceVenuePA.h"
#include "RaceFiles.h"
#include "SimAppOptions.h"
#include "RaceSpectator.h"
#include "RaceRoster.h"
#include "FieldFinish.h"
#include "Dom/JsonObject.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
    // Manifest keys in ECue order (tools/ue_build/render_venue_pa.py CUES).
    const TCHAR* const CueKeys[FRaceVenuePA::CueCount] = {
        TEXT("start"), TEXT("laps_to_go"), TEXT("final_lap"), TEXT("lead_change"), TEXT("fastest_lap"),
        TEXT("leader_pits"), TEXT("retired"), TEXT("winner"), TEXT("second"), TEXT("third"), TEXT("thanks"),
        TEXT("notice"), TEXT("grid_open"), TEXT("grid_close") };

    // Minimum seconds between two announcements of the same moment.
    int32 CueSpacingSeconds(FRaceVenuePA::ECue Cue)
    {
        switch (Cue)
        {
        case FRaceVenuePA::ECue::LapsToGo: case FRaceVenuePA::ECue::FinalLap: case FRaceVenuePA::ECue::Start:
        case FRaceVenuePA::ECue::Winner: case FRaceVenuePA::ECue::Second: case FRaceVenuePA::ECue::Third:
        case FRaceVenuePA::ECue::Thanks: case FRaceVenuePA::ECue::GridOpen: case FRaceVenuePA::ECue::GridClose:
            return 0;
        case FRaceVenuePA::ECue::Notice:
            return 25;
        case FRaceVenuePA::ECue::LeadChange: case FRaceVenuePA::ECue::Retired:
            return 20;
        default:
            return 60;
        }
    }

    uint64 Mix(uint64 X)
    {
        X ^= X >> 33; X *= 0xff51afd7ed558ccdull;
        X ^= X >> 33; X *= 0xc4ceb9fe1a85ec53ull;
        return X ^ (X >> 33);
    }

    constexpr float ChimeLength = 0.62f, PieceGap = 0.06f;
    constexpr int32 StartWaitSeconds = 10, StartLateSeconds = 3; // after the green
    constexpr int32 ThanksSeconds = 40, NoticeSeconds = 70;      // after the flag

    // How long a moment may wait for the commentary. The laps left stay true for the whole lap; the rest is news.
    int32 WaitSeconds(FRaceVenuePA::ECue Cue)
    {
        return Cue == FRaceVenuePA::ECue::LapsToGo || Cue == FRaceVenuePA::ECue::FinalLap ? 20 : 8;
    }
}

bool FRaceVenuePA::Load(const FString& Folder, TFunctionRef<void(const FString&, TArray<float>&)> LoadMono)
{
    bLoaded = false;
    Clips.Reset();
    for (TArray<FLine>& L : Lines) { L.Reset(); }
    for (TArray<int32>* T : {&CarClip, &SurnameClip, &NumberClip, &MinuteClip, &SecondClip, &TenthClip}) { T->Reset(); }
    ResetHistory();
    if (FSimAppOptions::Get().bNoVenuePA) { return false; }
    FString Text;
    if (!FFileHelper::LoadFileToString(Text, *(Folder / TEXT("pa-manifest.json")))) { return false; }
    TSharedPtr<FJsonObject> Root;
    if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid()) { return false; }
    TMap<FString, int32> Loaded;
    const auto Clip = [&](const FString& File)
    {
        if (File.IsEmpty()) { return int32(INDEX_NONE); }
        if (const int32* Found = Loaded.Find(File)) { return *Found; }
        TArray<float> PCM;
        LoadMono(Folder / File, PCM);
        const int32 Index = PCM.IsEmpty() ? int32(INDEX_NONE) : Clips.Add(MoveTemp(PCM));
        Loaded.Add(File, Index);
        return Index;
    };
    const TSharedPtr<FJsonObject>* Cues = nullptr;
    if (!Root->TryGetObjectField(TEXT("cues"), Cues)) { return false; }
    int32 Wordings = 0;
    for (int32 C = 0; C < CueCount; ++C)
    {
        const TArray<TSharedPtr<FJsonValue>>* Rows = nullptr;
        if (!(*Cues)->TryGetArrayField(CueKeys[C], Rows)) { continue; }
        for (const TSharedPtr<FJsonValue>& Row : *Rows)
        {
            const TSharedPtr<FJsonObject> Object = Row->AsObject();
            if (!Object.IsValid()) { continue; }
            FLine Line;
            TArray<FString> Parts;
            if (!Object->TryGetStringArrayField(TEXT("parts"), Parts))
            {
                // A bank from before 2026-12-24: one slot between two clips.
                const FString Slot = Object->GetStringField(TEXT("slot"));
                Parts = { Object->GetStringField(TEXT("pre")),
                    Slot == TEXT("car") ? TEXT("{car}") : Slot == TEXT("laps") ? TEXT("{n}") : TEXT(""),
                    Object->GetStringField(TEXT("post")) };
            }
            bool bWhole = true;
            for (const FString& Part : Parts)
            {
                if (Part.IsEmpty()) { continue; }
                const int32 Id = Part == TEXT("{car}") ? int32(SlotCar) : Part == TEXT("{n}") ? int32(SlotLaps)
                    : Part == TEXT("{time}") ? int32(SlotTime) : Clip(Part);
                bWhole &= Id != INDEX_NONE;
                Line.Parts.Add(Id);
            }
            if (!bWhole || Line.Parts.IsEmpty()) { continue; }
            Object->TryGetStringField(TEXT("en"), Line.En);
            Object->TryGetStringField(TEXT("ja"), Line.Ja);
            Object->TryGetBoolField(TEXT("late"), Line.bLate);
            if (RaceFiles::NamesAnotherCircuit(Line.En, Line.Ja)) { continue; }
            Lines[C].Add(Line);
            ++Wordings;
        }
    }
    const auto Table = [&](const TCHAR* Key, TArray<int32>& Out, int32 Count)
    {
        Out.Init(INDEX_NONE, Count + 1);
        const TSharedPtr<FJsonObject>* Object = nullptr;
        if (!Root->TryGetObjectField(Key, Object)) { return; }
        for (const auto& Pair : (*Object)->Values)
        {
            const int32 N = FCString::Atoi(*Pair.Key);
            if (N >= 0 && N <= Count) { Out[N] = Clip(Pair.Value->AsString()); }
        }
    };
    Table(TEXT("cars"), CarClip, SimMaxCars);
    Table(TEXT("surnames"), SurnameClip, RaceRoster::PoolCount);
    Table(TEXT("numbers"), NumberClip, 99);
    Table(TEXT("minutes"), MinuteClip, 9);
    Table(TEXT("seconds"), SecondClip, 59);
    Table(TEXT("tenths"), TenthClip, 9);
    bLoaded = Wordings > 0;
    if (FSimAppOptions::Get().bVenuePATest)
    {
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue PA selftest ok=%d"), RunSelfTest() ? 1 : 0);
    }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue PA loaded=%d wordings=%d clips=%d"), bLoaded ? 1 : 0, Wordings, Clips.Num());
    return bLoaded;
}

void FRaceVenuePA::ResetHistory()
{
    StopSpeaking();
    for (int32 C = 0; C < CueCount; ++C) { UsedMask[C] = 0; LastCueFrame[C] = TNumericLimits<int64>::Min() / 2; }
    QuietFrom = TNumericLimits<int64>::Min() / 2; // the grid show runs before frame 0
    StableLeader = CandidateLeader = INDEX_NONE;
    LeaderSince = 0;
    BestLap = TNumericLimits<double>::Max();
    ClearPending();
    GridSaid = 0;
    ThanksFrame = -1;
    FMemory::Memzero(AtFlag, sizeof(AtFlag));
    Podium[0] = Podium[1] = Podium[2] = INDEX_NONE;
    PodiumSaid = 0;
    FinishFrame = -1;
    bThanksSaid = bStartSaid = false;
}

void FRaceVenuePA::StopSpeaking()
{
    if (Speaking()) { Trace += FString::Printf(TEXT("venue_pa_cut said=%lld piece=%d of=%d\n"), Queue[0].Frame, Piece, Queue[0].Parts.Num()); }
    Queue.Reset();
    SoundEnd = -1;
    Piece = Sample = 0;
    ChimeSeconds = GapSeconds = 0.f;
}

int32 FRaceVenuePA::PickWording(int64 Frame, uint64 InSeed, int32 Cue, uint32 Used, int32 Count)
{
    if (Count <= 0) { return INDEX_NONE; }
    const uint32 All = Count >= 32 ? ~0u : ((1u << Count) - 1u);
    if ((Used & All) == All) { Used = 0; }
    int32 Free = 0;
    for (int32 I = 0; I < Count; ++I) { Free += (Used & (1u << I)) ? 0 : 1; }
    int32 Skip = static_cast<int32>(Mix(uint64(Frame) * 0x9e3779b97f4a7c15ull ^ InSeed ^ (uint64(Cue + 1) << 40)) % uint64(Free));
    for (int32 I = 0; I < Count; ++I)
    {
        if (Used & (1u << I)) { continue; }
        if (Skip-- == 0) { return I; }
    }
    return INDEX_NONE;
}

bool FRaceVenuePA::Say(ECue Cue, int64 Frame, int32 Car, int32 Number, bool bLate)
{
    const int32 C = static_cast<int32>(Cue);
    if (!bLoaded || Lines[C].IsEmpty() || Frame < QuietFrom) { return false; }
    if (Frame - LastCueFrame[C] < int64(CueSpacingSeconds(Cue)) * SimFrameHz) { return false; }
    const int32 Count = FMath::Min(Lines[C].Num(), 32);
    const uint32 All = Count >= 32 ? ~0u : (1u << Count) - 1u;
    if ((UsedMask[C] & All) == All) { UsedMask[C] = 0; }
    // Late in its moment only the wordings that are still true may be used, and on time only the others.
    uint32 NotNow = 0;
    for (int32 L = 0; L < Count; ++L) { NotNow |= Lines[C][L].bLate == bLate ? 0u : 1u << L; }
    if (NotNow == All) { NotNow = 0; } // a bank without the late marks
    if (((UsedMask[C] | NotNow) & All) == All) { UsedMask[C] = 0; }
    const int32 Wording = PickWording(Frame, Seed, C, UsedMask[C] | NotNow, Count);
    if (Wording == INDEX_NONE) { return false; }
    const FLine& Line = Lines[C][Wording];
    FSentence Out;
    Out.En = Line.En; Out.Ja = Line.Ja; Out.Frame = Frame;
    const auto Add = [&Out](const TArray<int32>& Table, int32 At)
    {
        if (!Table.IsValidIndex(At) || Table[At] == INDEX_NONE) { return false; }
        Out.Parts.Add(Table[At]);
        return true;
    };
    for (const int32 Part : Line.Parts)
    {
        if (Part == SlotCar)
        {
            const int32 Pool = RaceRoster::Find(Car) ? RaceRoster::PoolIndexOf(Car) : INDEX_NONE;
            if (Pool == INDEX_NONE || !Add(CarClip, Car + 1) || !Add(SurnameClip, Pool + 1)) { return false; }
            Out.En.ReplaceInline(TEXT("{car}"), *RaceRoster::SubtitleEn(Car));
            Out.Ja.ReplaceInline(TEXT("{car}"), *RaceRoster::SubtitleJa(Car));
        }
        else if (Part == SlotLaps)
        {
            if (!Add(NumberClip, Number)) { return false; }
            Out.En.ReplaceInline(TEXT("{n}"), *FString::FromInt(Number));
            Out.Ja.ReplaceInline(TEXT("{n}"), *FString::FromInt(Number));
        }
        else if (Part == SlotTime)
        {
            // Minutes, seconds and the tenth of a lap time given in tenths.
            const int32 Minutes = Number / 600, Seconds = Number / 10 % 60, Tenth = Number % 10;
            if ((Minutes > 0 && !Add(MinuteClip, Minutes)) || !Add(SecondClip, Seconds) || !Add(TenthClip, Tenth)) { return false; }
            Out.En.ReplaceInline(TEXT("{time}"), *(Minutes > 0 ? FString::Printf(TEXT("%d:%02d.%d"), Minutes, Seconds, Tenth)
                : FString::Printf(TEXT("%d.%d"), Seconds, Tenth)));
            Out.Ja.ReplaceInline(TEXT("{time}"), *(Minutes > 0 ? FString::Printf(TEXT("%d\u5206%02d\u79D2%d"), Minutes, Seconds, Tenth)
                : FString::Printf(TEXT("%d\u79D2%d"), Seconds, Tenth)));
        }
        else { Out.Parts.Add(Part); }
    }
    double Seconds = ChimeLength;
    for (const int32 P : Out.Parts) { Seconds += Clips[P].Num() / 48000.0 + PieceGap; }
    UsedMask[C] |= 1u << Wording;
    LastCueFrame[C] = Frame;
    QuietFrom = Frame + int64((Seconds + 1.0) * SimFrameHz);
    SoundEnd = Frame + int64(Seconds * SimFrameHz);
    ++Spoken;
    Trace += FString::Printf(TEXT("venue_pa tick=%lld cue=%s wording=%d car=%d number=%d late=%d seconds=%.2f clips=%d en=\"%s\" ja=\"%s\"\n"),
        Frame, CueKeys[C], Wording, Car == INDEX_NONE ? 0 : Car + 1, Number, bLate ? 1 : 0, Seconds, Out.Parts.Num(), *Out.En, *Out.Ja);
    // Only a mixer far behind the picture leaves sentences unsaid; they would be old news by the time they sound.
    const int32 Started = Speaking() && !Waiting() ? 1 : 0;
    while (Queue.Num() > Started && Frame - Queue[Started].Frame > 12 * SimFrameHz)
    {
        Trace += FString::Printf(TEXT("venue_pa_unheard tick=%lld said=%lld\n"), Frame, Queue[Started].Frame);
        Queue.RemoveAt(Started);
    }
    Queue.Add(MoveTemp(Out));
    return true;
}

void FRaceVenuePA::Hold(ECue Cue, int64 Frame, int32 Car, int32 Number)
{
    const int32 C = static_cast<int32>(Cue);
    Pending[C] = FPending{ Car, Number, Frame, 0 };
    Trace += FString::Printf(TEXT("venue_pa_pending tick=%lld cue=%s car=%d number=%d\n"), Frame, CueKeys[C], Car == INDEX_NONE ? 0 : Car + 1, Number);
}

bool FRaceVenuePA::Release(ECue Cue, int64 Frame, bool bLive, bool bCommentary)
{
    const int32 C = static_cast<int32>(Cue);
    FPending& P = Pending[C];
    if (P.From < 0) { return false; }
    if (Frame - P.From > int64(WaitSeconds(Cue)) * SimFrameHz)
    {
        Trace += FString::Printf(TEXT("venue_pa_drop tick=%lld cue=%s since=%lld waited=%d\n"), Frame, CueKeys[C], P.From, P.Told);
        P = FPending();
        return false;
    }
    const uint8 Why = !bLive ? 1 : bCommentary ? 2 : Frame < QuietFrom ? 4
        : Frame - LastCueFrame[C] < int64(CueSpacingSeconds(Cue)) * SimFrameHz ? 8 : 0;
    if (Why == 0 && Say(Cue, Frame, P.Car, P.Number)) { P = FPending(); return true; }
    if (Why && !(P.Told & Why))
    {
        P.Told |= Why;
        Trace += FString::Printf(TEXT("venue_pa_wait tick=%lld cue=%s reason=%s\n"), Frame, CueKeys[C],
            Why == 1 ? TEXT("not_live") : Why == 2 ? TEXT("commentary") : Why == 4 ? TEXT("announcer") : TEXT("spacing"));
    }
    return false;
}

void FRaceVenuePA::DispatchGrid(int64 Frame, int64 ShowFrames, const FSimFrame& Grid)
{
    if (!bLoaded || GridSaid >= 2) { return; }
    const int64 At = Frame + ShowFrames;
    // Skipping ahead leaves out what was missed; nothing starts in the last 6 s.
    if (Frame > -6 * SimFrameHz) { GridSaid = 2; return; }
    if (GridSaid == 0 && At >= 3 * SimFrameHz)
    {
        Say(ECue::GridOpen, Frame, INDEX_NONE, int32(RaceLaps));
        GridSaid = 1;
    }
    else if (GridSaid == 1 && At >= 13 * SimFrameHz && Frame >= QuietFrom)
    {
        // The wording decides which of the first two cars is named, so the line is picked first.
        const int32 C = static_cast<int32>(ECue::GridClose);
        const int32 Wording = PickWording(Frame, Seed, C, UsedMask[C], FMath::Min(Lines[C].Num(), 32));
        const int32 Place = Wording == 1 ? 2 : 1;
        int32 Car = INDEX_NONE;
        for (int32 I = 0; I < FMath::Min(int32(Grid.CarCount), SimMaxCars); ++I)
            if (Grid.Status[I].run_state == SIM_RUN_RUNNING && int32(Grid.Status[I].position) == Place) { Car = I; }
        Say(ECue::GridClose, Frame, Car, 0);
        GridSaid = 2;
    }
}

void FRaceVenuePA::Dispatch(int64 Frame, const FSimFrame& A, const FSimFrame& B, int64 Finish, bool bLive, bool bCommentary, bool bStewards)
{
    if (!bLoaded || B.SimTick < B.GreenTick) { return; }
    const int32 Cars = FMath::Min3(int32(A.CarCount), int32(B.CarCount), SimMaxCars);
    const uint32 Grid = FFieldFinish::GridLineCrossings;
    const auto Lap = [Grid](const SimCarStatus& S) { return S.laps > Grid ? S.laps - Grid + 1 : 1u; };
    const int64 SinceGreen = int64(B.SimTick - B.GreenTick);
    const bool bFinished = Finish >= 0 && Frame >= Finish;
    const bool bCanSpeak = bLive && !bCommentary;

    // The start: said once, as soon as the opening commentary allows. After 3 s only the wordings that are still
    // true ("the race is on", not "away they go").
    if (!bStartSaid)
    {
        if (SinceGreen > StartWaitSeconds * SimFrameHz)
        {
            bStartSaid = true;
            Trace += FString::Printf(TEXT("venue_pa_drop tick=%lld cue=start since=%lld waited=0\n"), Frame, Frame - SinceGreen);
        }
        else if (bCanSpeak && Say(ECue::Start, Frame, INDEX_NONE, 0, SinceGreen > StartLateSeconds * SimFrameHz)) { bStartSaid = true; }
    }

    int32 Lead = INDEX_NONE;
    for (int32 C = 0; C < Cars; ++C)
        if (B.Status[C].run_state == SIM_RUN_RUNNING && B.Status[C].position == 1) { Lead = C; }

    if (!bFinished)
    {
        for (int32 C = 0; C < Cars; ++C)
        {
            const SimCarStatus& Was = A.Status[C];
            const SimCarStatus& Now = B.Status[C];
            // Retirement: the recording's own state change; no cause is given.
            if (Was.run_state == SIM_RUN_RUNNING && Now.run_state == SIM_RUN_RETIRED) { Hold(ECue::Retired, Frame, C, 0); }
            if (Now.run_state != SIM_RUN_RUNNING) { continue; }
            // A leading car (top three) entering the pit lane.
            if (Was.pit_phase == SIM_PIT_BOXING && Now.pit_phase == SIM_PIT_IN_LANE && Now.position <= 3) { Hold(ECue::LeaderPits, Frame, C, 0); }
            // Fastest lap: a completed lap from the second lap on (the first includes the standing start).
            if (Now.laps > Was.laps && Lap(Now) >= 3 && FMath::IsFinite(Now.last_lap_s) && Now.last_lap_s > 1.0)
            {
                if (Now.last_lap_s < BestLap - 0.0005)
                {
                    if (BestLap < TNumericLimits<double>::Max()) { Hold(ECue::FastestLap, Frame, C, FMath::RoundToInt32(Now.last_lap_s * 10.0)); }
                    BestLap = Now.last_lap_s;
                }
            }
        }
        // Laps to go: when the leader crosses the line. Early, the half way mark, three and two to go, the last.
        if (Lead != INDEX_NONE && B.Status[Lead].laps > A.Status[Lead].laps && RaceLaps > 1)
        {
            const int32 ToGo = int32(RaceLaps) - int32(Lap(B.Status[Lead])) + 1;
            Pending[static_cast<int32>(ECue::LapsToGo)] = FPending(); // the leader is on the next lap now
            if (ToGo == 1) { Hold(ECue::FinalLap, Frame, INDEX_NONE, 1); }
            else if (ToGo >= 2 && (ToGo <= 3 || ToGo == int32(RaceLaps) / 2 || ToGo == int32(RaceLaps) - 1)) { Hold(ECue::LapsToGo, Frame, INDEX_NONE, ToGo); }
        }
        // A lead change, once the new leader has held the place for 3 s, from 15 s after the green.
        if (Lead != CandidateLeader) { CandidateLeader = Lead; LeaderSince = Frame; }
        if (Lead != INDEX_NONE && Frame - LeaderSince >= 3 * SimFrameHz && StableLeader != Lead)
        {
            if (StableLeader != INDEX_NONE && SinceGreen >= 15 * SimFrameHz)
            {
                if (bCanSpeak && Say(ECue::LeadChange, Frame, Lead, 0)) { StableLeader = Lead; }
                else if (Frame - LeaderSince > 10 * SimFrameHz) { StableLeader = Lead; }
            }
            else { StableLeader = Lead; }
        }
        // Held moments, most important first, each with its own time limit.
        for (const ECue Cue : { ECue::FinalLap, ECue::LapsToGo, ECue::Retired, ECue::LeaderPits, ECue::FastestLap })
        {
            Release(Cue, Frame, bLive, bCommentary);
        }
        return;
    }

    // The provisional raw podium is not an official result in steward races. The broadcast announces the sealed winner.
    if(bStewards){ ClearPending(); return; }
    // The finish: the leader at the flag wins; second and third are named as they cross the line.
    if (FinishFrame < 0)
    {
        FinishFrame = Frame;
        Podium[0] = Lead;
        for (int32 C = 0; C < Cars; ++C) { AtFlag[C] = B.Status[C].laps; }
        ClearPending();
    }
    for (int32 C = 0; C < Cars; ++C)
    {
        const SimCarStatus& Now = B.Status[C];
        if (C == Podium[0] || Now.run_state != SIM_RUN_RUNNING || Now.laps <= AtFlag[C] || A.Status[C].laps >= Now.laps) { continue; }
        if (Now.position == 2 && Podium[1] == INDEX_NONE) { Podium[1] = C; }
        if (Now.position == 3 && Podium[2] == INDEX_NONE) { Podium[2] = C; }
    }
    // Results wait for the commentary to finish its sentence, without a time limit.
    if (!bCanSpeak) { return; }
    if (PodiumSaid == 0 && Podium[0] != INDEX_NONE) { if (Say(ECue::Winner, Frame, Podium[0], 0)) { PodiumSaid = 1; } }
    else if (PodiumSaid == 0 && Podium[0] == INDEX_NONE) { PodiumSaid = 1; }
    else if (PodiumSaid == 1 && Podium[1] != INDEX_NONE) { if (Say(ECue::Second, Frame, Podium[1], 0)) { PodiumSaid = 2; } }
    else if (PodiumSaid == 2 && Podium[2] != INDEX_NONE) { if (Say(ECue::Third, Frame, Podium[2], 0)) { PodiumSaid = 3; } }
    const int64 SinceFlag = Frame - FinishFrame;
    if (!bThanksSaid && SinceFlag >= ThanksSeconds * SimFrameHz)
    {
        if (Say(ECue::Thanks, Frame, INDEX_NONE, 0)) { bThanksSaid = true; }
    }
    // The venue's closing notices, each once.
    const int32 NoticeAt = static_cast<int32>(ECue::Notice);
    if (bThanksSaid && SinceFlag >= NoticeSeconds * SimFrameHz && FMath::CountBits64(uint64(UsedMask[NoticeAt])) < Lines[NoticeAt].Num())
    {
        Say(ECue::Notice, Frame, INDEX_NONE, 0);
    }
}

float FRaceVenuePA::Next(float Rate)
{
    if (Queue.IsEmpty() || Rate <= 0.f) { return 0.f; }
    const float Dt = 1.f / Rate;
    // A two-note chime (high then low), as circuit PA systems use before an announcement.
    if (ChimeSeconds < ChimeLength)
    {
        const float T = ChimeSeconds;
        ChimeSeconds += Dt;
        const bool bSecond = T >= 0.27f;
        const float Local = bSecond ? T - 0.27f : T;
        const float Freq = bSecond ? 659.25f : 830.6f;
        const float Env = FMath::Min(1.f, Local * 120.f) * FMath::Exp(-Local * 6.5f);
        return 0.17f * Env * (FMath::Sin(2.f * PI * Freq * Local) + 0.35f * FMath::Sin(4.f * PI * Freq * Local));
    }
    if (GapSeconds > 0.f) { GapSeconds -= Dt; return 0.f; }
    const TArray<int32>& Parts = Queue[0].Parts;
    if (Parts.IsValidIndex(Piece))
    {
        const TArray<float>& PCM = Clips[Parts[Piece]];
        if (PCM.IsValidIndex(Sample)) { return PCM[Sample++]; }
        ++Piece; Sample = 0; GapSeconds = PieceGap;
        return 0.f;
    }
    Queue.RemoveAt(0);
    Piece = Sample = 0;
    ChimeSeconds = GapSeconds = 0.f;
    return 0.f;
}

bool FRaceVenuePA::Subtitle(FString& En, FString& Ja) const
{
    if (Queue.IsEmpty() || ChimeSeconds < ChimeLength) { return false; }
    En = Queue[0].En;
    Ja = Queue[0].Ja;
    return true;
}

bool FRaceVenuePA::RunSelfTest()
{
    // Every wording is used once before any repeats, and the choice is the same for the same inputs.
    bool bOk = true;
    for (int32 Count = 1; Count <= 6; ++Count)
    {
        uint32 Used = 0;
        for (int32 Round = 0; Round < Count; ++Round)
        {
            const int32 W = PickWording(1000 + Round * 977, 1812594824ull, 3, Used, Count);
            bOk &= W >= 0 && W < Count && !(Used & (1u << W));
            bOk &= W == PickWording(1000 + Round * 977, 1812594824ull, 3, Used, Count);
            Used |= 1u << W;
        }
        bOk &= Used == (1u << Count) - 1u;
        // Exhausted: the next pick starts a new round.
        bOk &= PickWording(5, 7, 1, Used, Count) >= 0;
    }
    // A replay waits for the end of a sentence, a little longer for a late mixer, and not at all once it is stopped.
    FRaceVenuePA Hold;
    bOk &= !Hold.HoldsReplay(1000);
    Hold.SoundEnd = 1000;
    bOk &= Hold.HoldsReplay(999) && !Hold.HoldsReplay(1000 + SimFrameHz);
    Hold.Queue.Add(FSentence());
    bOk &= Hold.HoldsReplay(1000 + SimFrameHz) && !Hold.HoldsReplay(1000 + 3 * SimFrameHz);
    Hold.StopSpeaking();
    bOk &= !Hold.HoldsReplay(999);
    return bOk;
}

#include "RaceVenuePA.h"
#include "RaceSpectator.h"
#include "RaceRoster.h"
#include "FieldFinish.h"
#include "Dom/JsonObject.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
    // Manifest keys in ECue order (tools/ue_build/render_venue_pa.py CUES).
    const TCHAR* const CueKeys[FRaceVenuePA::CueCount] = {
        TEXT("start"), TEXT("laps_to_go"), TEXT("final_lap"), TEXT("lead_change"), TEXT("fastest_lap"),
        TEXT("leader_pits"), TEXT("retired"), TEXT("winner"), TEXT("second"), TEXT("third"), TEXT("thanks") };

    // Minimum seconds between two announcements of the same moment.
    int32 CueSpacingSeconds(FRaceVenuePA::ECue Cue)
    {
        switch (Cue)
        {
        case FRaceVenuePA::ECue::LapsToGo: case FRaceVenuePA::ECue::FinalLap: case FRaceVenuePA::ECue::Start:
        case FRaceVenuePA::ECue::Winner: case FRaceVenuePA::ECue::Second: case FRaceVenuePA::ECue::Third:
        case FRaceVenuePA::ECue::Thanks:
            return 0;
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
    constexpr int32 PendingWaitSeconds = 8;
}

bool FRaceVenuePA::Load(const FString& Folder, TFunctionRef<void(const FString&, TArray<float>&)> LoadMono)
{
    bLoaded = false;
    Clips.Reset();
    for (TArray<FLine>& L : Lines) { L.Reset(); }
    CarClip.Reset(); SurnameClip.Reset(); NumberClip.Reset();
    ResetHistory();
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppNoVenuePA"))) { return false; }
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
            Line.Pre = Clip(Object->GetStringField(TEXT("pre")));
            Line.Post = Clip(Object->GetStringField(TEXT("post")));
            const FString Slot = Object->GetStringField(TEXT("slot"));
            Line.Slot = Slot == TEXT("car") ? 1 : Slot == TEXT("laps") ? 2 : 0;
            if (Line.Pre == INDEX_NONE && Line.Post == INDEX_NONE) { continue; }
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
    bLoaded = Wordings > 0;
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppVenuePATest")))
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
    QuietFrom = -1;
    StableLeader = CandidateLeader = INDEX_NONE;
    LeaderSince = 0;
    BestLap = TNumericLimits<double>::Max();
    PendingFastest = PendingPit = PendingRetired = INDEX_NONE;
    PendingAt = -1;
    PendingLaps = 0;
    FMemory::Memzero(AtFlag, sizeof(AtFlag));
    Podium[0] = Podium[1] = Podium[2] = INDEX_NONE;
    PodiumSaid = 0;
    FinishFrame = -1;
    bThanksSaid = bStartSaid = false;
}

void FRaceVenuePA::StopSpeaking()
{
    Sequence.Reset();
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

bool FRaceVenuePA::Say(ECue Cue, int64 Frame, int32 Car, int32 Number)
{
    const int32 C = static_cast<int32>(Cue);
    if (!bLoaded || Lines[C].IsEmpty() || Speaking() || Frame < QuietFrom) { return false; }
    if (Frame - LastCueFrame[C] < int64(CueSpacingSeconds(Cue)) * SimFrameHz) { return false; }
    const int32 Count = FMath::Min(Lines[C].Num(), 32);
    if ((UsedMask[C] & ((Count >= 32 ? ~0u : (1u << Count) - 1u))) == (Count >= 32 ? ~0u : (1u << Count) - 1u)) { UsedMask[C] = 0; }
    const int32 Wording = PickWording(Frame, Seed, C, UsedMask[C], Count);
    if (Wording == INDEX_NONE) { return false; }
    const FLine& Line = Lines[C][Wording];
    TArray<int32> Parts;
    if (Line.Pre != INDEX_NONE) { Parts.Add(Line.Pre); }
    if (Line.Slot == 1)
    {
        const int32 Pool = RaceRoster::Find(Car) ? RaceRoster::PoolIndexOf(Car) : INDEX_NONE;
        if (!CarClip.IsValidIndex(Car + 1) || !SurnameClip.IsValidIndex(Pool + 1)
            || CarClip[Car + 1] == INDEX_NONE || SurnameClip[Pool + 1] == INDEX_NONE) { return false; }
        Parts.Add(CarClip[Car + 1]);
        Parts.Add(SurnameClip[Pool + 1]);
    }
    else if (Line.Slot == 2)
    {
        if (!NumberClip.IsValidIndex(Number) || NumberClip[Number] == INDEX_NONE) { return false; }
        Parts.Add(NumberClip[Number]);
    }
    if (Line.Post != INDEX_NONE) { Parts.Add(Line.Post); }
    double Seconds = ChimeLength;
    for (const int32 P : Parts) { Seconds += Clips[P].Num() / 48000.0 + PieceGap; }
    Sequence = MoveTemp(Parts);
    Piece = Sample = 0;
    ChimeSeconds = 0.f;
    GapSeconds = 0.f;
    UsedMask[C] |= 1u << Wording;
    LastCueFrame[C] = Frame;
    QuietFrom = Frame + int64((Seconds + 1.0) * SimFrameHz);
    ++Spoken;
    Trace += FString::Printf(TEXT("venue_pa tick=%lld cue=%s wording=%d car=%d number=%d seconds=%.2f\n"),
        Frame, CueKeys[C], Wording, Car == INDEX_NONE ? 0 : Car + 1, Number, Seconds);
    return true;
}

void FRaceVenuePA::Dispatch(int64 Frame, const FSimFrame& A, const FSimFrame& B, int64 Finish, bool bLive, bool bCommentary)
{
    if (!bLoaded || B.SimTick < B.GreenTick) { return; }
    const int32 Cars = FMath::Min3(int32(A.CarCount), int32(B.CarCount), SimMaxCars);
    const uint32 Grid = FFieldFinish::GridLineCrossings;
    const auto Lap = [Grid](const SimCarStatus& S) { return S.laps > Grid ? S.laps - Grid + 1 : 1u; };
    const int64 SinceGreen = int64(B.SimTick - B.GreenTick);
    const bool bFinished = Finish >= 0 && Frame >= Finish;
    const bool bCanSpeak = bLive && !bCommentary;

    // The start: said once, at the green (or as soon as the commentary allows, within 6 s).
    if (!bStartSaid && SinceGreen <= 6 * SimFrameHz && bCanSpeak && Say(ECue::Start, Frame, INDEX_NONE, 0)) { bStartSaid = true; }
    if (SinceGreen > 6 * SimFrameHz) { bStartSaid = true; }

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
            if (Was.run_state == SIM_RUN_RUNNING && Now.run_state == SIM_RUN_RETIRED) { PendingRetired = C; PendingAt = Frame; }
            if (Now.run_state != SIM_RUN_RUNNING) { continue; }
            // A leading car (top three) entering the pit lane.
            if (Was.pit_phase == SIM_PIT_BOXING && Now.pit_phase == SIM_PIT_IN_LANE && Now.position <= 3) { PendingPit = C; PendingAt = Frame; }
            // Fastest lap: a completed lap from the second lap on (the first includes the standing start).
            if (Now.laps > Was.laps && Lap(Now) >= 3 && FMath::IsFinite(Now.last_lap_s) && Now.last_lap_s > 1.0)
            {
                if (Now.last_lap_s < BestLap - 0.0005)
                {
                    if (BestLap < TNumericLimits<double>::Max()) { PendingFastest = C; PendingAt = Frame; }
                    BestLap = Now.last_lap_s;
                }
            }
        }
        // Laps to go: when the leader crosses the line. Early, the half way mark, three and two to go, the last.
        if (Lead != INDEX_NONE && B.Status[Lead].laps > A.Status[Lead].laps && RaceLaps > 1)
        {
            const int32 ToGo = int32(RaceLaps) - int32(Lap(B.Status[Lead])) + 1;
            if (ToGo == 1 || (ToGo >= 2 && (ToGo <= 3 || ToGo == int32(RaceLaps) / 2 || ToGo == int32(RaceLaps) - 1)))
            { PendingLaps = ToGo; PendingAt = Frame; }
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
        // Pending moments, most important first; each waits at most PendingWaitSeconds.
        if (PendingAt >= 0 && Frame - PendingAt > PendingWaitSeconds * SimFrameHz)
        { PendingLaps = 0; PendingFastest = PendingPit = PendingRetired = INDEX_NONE; PendingAt = -1; }
        if (bCanSpeak)
        {
            if (PendingLaps == 1) { if (Say(ECue::FinalLap, Frame, INDEX_NONE, 1)) { PendingLaps = 0; } }
            else if (PendingLaps >= 2) { if (Say(ECue::LapsToGo, Frame, INDEX_NONE, PendingLaps)) { PendingLaps = 0; } }
            else if (PendingRetired != INDEX_NONE) { if (Say(ECue::Retired, Frame, PendingRetired, 0)) { PendingRetired = INDEX_NONE; } }
            else if (PendingPit != INDEX_NONE) { if (Say(ECue::LeaderPits, Frame, PendingPit, 0)) { PendingPit = INDEX_NONE; } }
            else if (PendingFastest != INDEX_NONE) { if (Say(ECue::FastestLap, Frame, PendingFastest, 0)) { PendingFastest = INDEX_NONE; } }
        }
        return;
    }

    // The finish: the leader at the flag wins; second and third are named as they cross the line.
    if (FinishFrame < 0)
    {
        FinishFrame = Frame;
        Podium[0] = Lead;
        for (int32 C = 0; C < Cars; ++C) { AtFlag[C] = B.Status[C].laps; }
        PendingLaps = 0; PendingFastest = PendingPit = PendingRetired = INDEX_NONE;
    }
    for (int32 C = 0; C < Cars; ++C)
    {
        const SimCarStatus& Now = B.Status[C];
        if (C == Podium[0] || Now.run_state != SIM_RUN_RUNNING || Now.laps <= AtFlag[C] || A.Status[C].laps >= Now.laps) { continue; }
        if (Now.position == 2 && Podium[1] == INDEX_NONE) { Podium[1] = C; }
        if (Now.position == 3 && Podium[2] == INDEX_NONE) { Podium[2] = C; }
    }
    if (!bLive) { return; }
    // Results wait for the commentary to finish its sentence, without a time limit.
    if (bCommentary) { return; }
    if (PodiumSaid == 0 && Podium[0] != INDEX_NONE) { if (Say(ECue::Winner, Frame, Podium[0], 0)) { PodiumSaid = 1; } }
    else if (PodiumSaid == 0 && Podium[0] == INDEX_NONE) { PodiumSaid = 1; }
    else if (PodiumSaid == 1 && Podium[1] != INDEX_NONE) { if (Say(ECue::Second, Frame, Podium[1], 0)) { PodiumSaid = 2; } }
    else if (PodiumSaid == 2 && Podium[2] != INDEX_NONE) { if (Say(ECue::Third, Frame, Podium[2], 0)) { PodiumSaid = 3; } }
    if (!bThanksSaid && Frame - FinishFrame >= 40 * SimFrameHz && !Speaking())
    {
        if (Say(ECue::Thanks, Frame, INDEX_NONE, 0)) { bThanksSaid = true; }
    }
}

float FRaceVenuePA::Next(float Rate)
{
    if (Sequence.IsEmpty() || Rate <= 0.f) { return 0.f; }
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
    while (Sequence.IsValidIndex(Piece))
    {
        const TArray<float>& PCM = Clips[Sequence[Piece]];
        if (PCM.IsValidIndex(Sample)) { return PCM[Sample++]; }
        ++Piece; Sample = 0; GapSeconds = PieceGap;
        return 0.f;
    }
    StopSpeaking();
    return 0.f;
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
    return bOk;
}

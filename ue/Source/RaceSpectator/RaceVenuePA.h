#pragma once

#include "CoreMinimal.h"
#include "SimRecording.h"

// The circuit's public-address announcer (venue-liveliness stage 3, 2026-12-21). A voice of its own, separate
// from the broadcast commentary, heard through the venue loudspeakers (FRaceAudio mixes it into the venue
// ambience, so the commentary already ducks it). It only says what the recording shows: the start, laps to go,
// the final lap, a lead change, the fastest lap so far, a leading car entering the pit lane, a retirement (no
// cause), the first three at the finish and the closing thanks.
//
// Variety (KJ, 2026-12-21: "the same thing over and over"): every moment has four or more wordings; one is
// picked by a hash of the frame and the race seed, and none repeats in a race until that moment's wordings are
// used up. Named lines are built from a car-number piece and a surname piece of the race's own roster, and the
// laps-to-go line from a number piece, so they change from race to race. The same moment waits at least
// 60 s (lead changes and retirements 20 s), and no announcement starts within 1 s of the last one ending.
//
// Determinism: the choice is a pure function of the frame, the seed and what the PA said earlier in this pass
// of the race; a rewind forgets the history (ResetHistory), and only frames within 1 s of the newest are
// allowed to speak, so a seek never backfills. FRaceAudio calls Dispatch only at 1x.
//
// Bank: Audio/PA/pa-manifest.json and its WAVs from tools/ue_build/render_venue_pa.py. Without the bank the
// PA is silent and FRaceAudio keeps its older two-line PA. -SimAppNoVenuePA turns it off.
class FRaceVenuePA
{
public:
    FRaceVenuePA() { ResetHistory(); }
    enum class ECue : uint8 { Start, LapsToGo, FinalLap, LeadChange, FastestLap, LeaderPits, Retired, Winner, Second, Third, Thanks, Count };
    static constexpr int32 CueCount = static_cast<int32>(ECue::Count);

    bool Load(const FString& Folder, TFunctionRef<void(const FString&, TArray<float>&)> LoadMono);
    bool IsLoaded() const { return bLoaded; }
    void Configure(uint64 InSeed, uint32 InRaceLaps) { Seed = InSeed; RaceLaps = InRaceLaps; }
    void ResetHistory();
    void StopSpeaking();

    // One recorded frame (A = previous, B = this). bLive: this frame is within a second of the newest, so the
    // PA may start speaking. bCommentary: a commentary clip is playing (the PA waits, except a pending result).
    void Dispatch(int64 Frame, const FSimFrame& A, const FSimFrame& B, int64 Finish, bool bLive, bool bCommentary);

    // The next mono sample (-1..1) of the current announcement, chime included; 0 when quiet.
    float Next(float Rate);
    bool Speaking() const { return !Sequence.IsEmpty(); }
    int32 SpokenCount() const { return Spoken; }
    FString TakeTrace() { FString Out = MoveTemp(Trace); Trace.Reset(); return Out; }

    // Pure selection rule, exposed for the self-test: index into the unused wordings.
    static int32 PickWording(int64 Frame, uint64 Seed, int32 Cue, uint32 UsedMask, int32 Count);
    static bool RunSelfTest();

private:
    struct FLine { int32 Pre = INDEX_NONE, Post = INDEX_NONE; uint8 Slot = 0; }; // Slot 0 none, 1 car, 2 laps
    bool Say(ECue Cue, int64 Frame, int32 Car, int32 Number);

    TArray<TArray<float>> Clips;
    TArray<FLine> Lines[CueCount];
    TArray<int32> CarClip, SurnameClip, NumberClip;
    bool bLoaded = false;
    uint64 Seed = 0;
    uint32 RaceLaps = 0;

    // Playback: the clips of the sentence, the chime, the gap between pieces.
    TArray<int32> Sequence;
    int32 Piece = 0, Sample = 0;
    float ChimeSeconds = 0.f, GapSeconds = 0.f;

    // History of this pass of the race.
    uint32 UsedMask[CueCount] = {};
    int64 LastCueFrame[CueCount];
    int64 QuietFrom = -1;
    int32 Spoken = 0;

    // Race state followed frame by frame.
    int32 StableLeader = INDEX_NONE, CandidateLeader = INDEX_NONE;
    int64 LeaderSince = 0;
    double BestLap = TNumericLimits<double>::Max();
    int32 PendingFastest = INDEX_NONE, PendingPit = INDEX_NONE, PendingRetired = INDEX_NONE;
    int64 PendingAt = -1;
    int32 PendingLaps = 0; // laps to go to announce (1 = final lap)
    uint32 AtFlag[SimMaxCars] = {};
    int32 Podium[3] = {INDEX_NONE, INDEX_NONE, INDEX_NONE};
    int32 PodiumSaid = 0;
    int64 FinishFrame = -1;
    bool bThanksSaid = false, bStartSaid = false;
    FString Trace;
};

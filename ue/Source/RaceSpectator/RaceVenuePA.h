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
// allowed to speak, so a seek never backfills. FRaceAudio calls Dispatch only at 1x. What is said and when is
// decided on the recording's clock only (2026-12-24); the mixer, which can lag behind on a slow picture, only
// delays the moment a decided sentence starts to sound (Queue), it never changes the decision.
//
// Before the race (docs/venue/design-contract-2.md 7) DispatchGrid says at most two lines on the grid show's own
// clock, and after the thanks the venue gives its closing notices.
//
// Bank: Audio/PA/pa-manifest.json and its WAVs from tools/ue_build/render_venue_pa.py. Without the bank the
// PA is silent and FRaceAudio keeps its older two-line PA. -SimAppNoVenuePA turns it off.
class FRaceVenuePA
{
public:
    FRaceVenuePA() { ResetHistory(); }
    enum class ECue : uint8 { Start, LapsToGo, FinalLap, LeadChange, FastestLap, LeaderPits, Retired, Winner, Second, Third, Thanks,
        Notice, GridOpen, GridClose, Count };
    static constexpr int32 CueCount = static_cast<int32>(ECue::Count);

    bool Load(const FString& Folder, TFunctionRef<void(const FString&, TArray<float>&)> LoadMono);
    bool IsLoaded() const { return bLoaded; }
    void Configure(uint64 InSeed, uint32 InRaceLaps) { Seed = InSeed; RaceLaps = InRaceLaps; }
    void ResetHistory();
    void StopSpeaking();

    // One recorded frame (A = previous, B = this). bLive: this frame is within a second of the newest, so the
    // PA may start speaking. bCommentary: a commentary line covers this frame on the recording's clock.
    void Dispatch(int64 Frame, const FSimFrame& A, const FSimFrame& B, int64 Finish, bool bLive, bool bCommentary, bool bStewards=false);

    // The grid show before the race: Frame runs from -ShowFrames to 0, Grid is the recording's first frame.
    void DispatchGrid(int64 Frame, int64 ShowFrames, const FSimFrame& Grid);

    // A decided sentence that has not started to sound yet: the mixer holds it while a commentary clip plays.
    bool Waiting() const { return !Queue.IsEmpty() && ChimeSeconds <= 0.f; }
    // The sentence being spoken (after its chime); empty when quiet.
    bool Subtitle(FString& En, FString& Ja) const;

    // The next mono sample (-1..1) of the current announcement, chime included; 0 when quiet.
    float Next(float Rate);
    bool Speaking() const { return !Queue.IsEmpty(); }
    // A replay must not cut an announcement (2026-12-24): true until the last sentence ends on the recording's clock,
    // and up to 3 s longer while a late mixer is still saying it.
    bool HoldsReplay(int64 Frame) const
    {
        return SoundEnd >= 0 && (Frame < SoundEnd + SimFrameHz / 3 || (Speaking() && Frame < SoundEnd + 3 * SimFrameHz));
    }
    int32 SpokenCount() const { return Spoken; }
    // The frame at which the last decided sentence ends (the commentary before the race waits for it).
    int64 SpeakingUntil() const { return QuietFrom - SimFrameHz; }
    FString TakeTrace() { FString Out = MoveTemp(Trace); Trace.Reset(); return Out; }

    // Pure selection rule, exposed for the self-test: index into the unused wordings.
    static int32 PickWording(int64 Frame, uint64 Seed, int32 Cue, uint32 UsedMask, int32 Count);
    static bool RunSelfTest();

private:
    // Parts: a clip index, or one of the slots below. bLate: still true some seconds after the start.
    enum : int32 { SlotCar = -10, SlotLaps = -11, SlotTime = -12 };
    struct FLine { TArray<int32> Parts; FString En, Ja; bool bLate = false; };
    struct FSentence { TArray<int32> Parts; FString En, Ja; int64 Frame = 0; };
    struct FPending { int32 Car = INDEX_NONE, Number = 0; int64 From = -1; uint8 Told = 0; };
    // Number: laps to go, or a lap time in tenths of a second.
    bool Say(ECue Cue, int64 Frame, int32 Car, int32 Number, bool bLate = false);
    void Hold(ECue Cue, int64 Frame, int32 Car, int32 Number);
    // Says a held moment, or notes why it waits, or drops it after its time limit. True when it spoke.
    bool Release(ECue Cue, int64 Frame, bool bLive, bool bCommentary);
    void ClearPending() { for (FPending& P : Pending) { P = FPending(); } }

    TArray<TArray<float>> Clips;
    TArray<FLine> Lines[CueCount];
    TArray<int32> CarClip, SurnameClip, NumberClip, MinuteClip, SecondClip, TenthClip;
    bool bLoaded = false;
    uint64 Seed = 0;
    uint32 RaceLaps = 0;

    // Playback: the decided sentences (the first one sounds), the chime, the gap between pieces.
    TArray<FSentence> Queue;
    int32 Piece = 0, Sample = 0;
    float ChimeSeconds = 0.f, GapSeconds = 0.f;
    int64 SoundEnd = -1; // recording frame at which the last decided sentence ends; -1 when stopped

    // History of this pass of the race.
    uint32 UsedMask[CueCount] = {};
    int64 LastCueFrame[CueCount];
    int64 QuietFrom = 0; // set by ResetHistory
    int32 Spoken = 0;

    // Race state followed frame by frame.
    int32 StableLeader = INDEX_NONE, CandidateLeader = INDEX_NONE;
    int64 LeaderSince = 0;
    double BestLap = TNumericLimits<double>::Max();
    FPending Pending[CueCount];
    uint32 AtFlag[SimMaxCars] = {};
    int32 Podium[3] = {INDEX_NONE, INDEX_NONE, INDEX_NONE};
    int32 PodiumSaid = 0;
    int64 FinishFrame = -1;
    bool bThanksSaid = false, bStartSaid = false;
    int32 GridSaid = 0;
    int64 ThanksFrame = -1;
    FString Trace;
};

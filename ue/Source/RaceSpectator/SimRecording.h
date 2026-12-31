#pragma once

#include "CoreMinimal.h"
#include <atomic>

THIRD_PARTY_INCLUDES_START
#include "sim_ffi.h"
THIRD_PARTY_INCLUDES_END

#include "RacePenaltyTimeline.h"

/** Upper bound on cars per frame (sim-race grid is 24). */
constexpr int32 SimMaxCars = 24;
/** Simulation tick rate: one recorded frame per `sim_race_step(race, 1)` (SIM_DT = 1/60 s). */
constexpr int32 SimFrameHz = 60;

// Render-only snapshots; fixed size, deterministic on replay seeks.
struct FSimGrime
{
    uint8 Nose=0, SoilLeft=0, SoilRight=0, BrakeDust=0, Scuff=0;
    int16 ContactX=0, ContactY=0, ContactZ=0; // body-local centimetres, actual solver point
};
struct FSimLockSmoke
{
    FVector3f Point,Velocity;
    float Level=0;
};
constexpr int32 SimLockCadence=3;
constexpr int32 SimLockEvents=4;

struct FSimSurfaceMark
{
    FVector3f Point, Normal, Direction; // UE centimetres / unit axes
    uint8 Kind=0, Strength=0;
    uint8 Wheel=0, Speed=0; // FL, FR, RL, RR; m/s. Drawing only: the width and length of the streak.
};
constexpr int32 SimMarksPerFrame=3;
constexpr int32 SimMarkCadence=6;
constexpr int32 SimMarkLimit=3600;

/** One recorded 60 Hz frame. Plain data, copied straight out of the sim-ffi buffers. */
struct FSimFrame
{
	uint64 SimTick = 0;
	uint64 GreenTick = TNumericLimits<uint64>::Max();
	uint32 CarCount = 0;
	uint32 ClassCount = 0;
	SimPose Body[SimMaxCars];
	SimPose Wheel[SimMaxCars * 4];
	SimCarStatus Status[SimMaxCars];
	SimPedals Pedals[SimMaxCars];
	// Optional display-only input; unavailable or failed reads leave bSteeringValid false.
	float Steering[SimMaxCars]{};
	bool bSteeringValid=false;
	double EngineRpm[SimMaxCars];
	int32 Gear[SimMaxCars];
	float AfterfirePower[SimMaxCars];
	uint8 AfterfireAge[SimMaxCars];
	uint32 Classification[SimMaxCars];
    FSimGrime Grime[SimMaxCars];
    uint8 SurfaceMarkCount=0;
    bool bWheelAudio=false;
    // 3 surface bits + 6 loaded-contact intensity bits + 7 slip bits. FL, FR, RL, RR.
    uint16 WheelAudio[SimMaxCars][4];
    // Negative longitudinal solver slip only, NOT lateral angle (1 unit = 1/255).
    uint8 BrakeSlip[SimMaxCars][4];
    FSimSurfaceMark SurfaceMarks[SimMarksPerFrame];
    uint8 LockCount=0;
    FSimLockSmoke LockSmoke[SimLockEvents];
    // Tyres, FL, FR, RL, RR, in the units the screen shows (car panel): whole degrees Celsius and percent left.
    int16 TyreTempC[SimMaxCars][4];
    uint8 TyreRemainPct[SimMaxCars][4];
};

/** Optional (strategy ON only), compact immutable render facts. */
struct FSimStrategyCar
{
    uint8 Compound=0, StintLaps=0, Stops=0, PaceMode=0, First=0, Last=0, WindowState=0, ExtraStopPossible=0;
};
struct FSimStrategyFrame
{
    FSimStrategyCar Cars[SimMaxCars]{};
    uint64 EventEnd=0;
    uint64 PassThroughTick=0;
    uint32 PassEnd=0;
    bool bIncidentCoverage=false; // only with complete incident capture in this published frame
};

/** Stored in TyreTempC / TyreRemainPct for a car without a tyre model. */
constexpr int16 SimNoTyreTemp = MIN_int16;
constexpr uint8 SimNoTyreRemain = MAX_uint8;

/**
 * Append-only frame store shared by exactly one writer (the sim worker) and readers on any
 * thread (the game thread). Frames live in fixed-size chunks that are never moved or freed
 * while the recording exists; the chunk table is sized once in the constructor and never
 * reallocated. The writer fills a frame completely and then publishes the new count with a
 * release store; a reader that acquire-loads the count may read every frame below it.
 */
class FSimRecording
{
public:
	static constexpr int64 FramesPerChunk = 256;

	explicit FSimRecording(int64 InMaxFrames);
	~FSimRecording();

	FSimRecording(const FSimRecording&) = delete;
	FSimRecording& operator=(const FSimRecording&) = delete;

	/** Temperature window of each car's compound. The writer sets it before the first Publish(); it does not change. */
	SimTyreWindow TyreWindow[SimMaxCars] = {};

	/** Writer only. Returns the slot for the next frame, or nullptr when full. Not visible to readers until Publish(). */
	FSimFrame* BeginAppend();
	/** Writer only. Makes the frame returned by the last BeginAppend() visible. */
	bool Publish();

    /** Strategy recording has no per-frame allocation or data in legacy mode. */
    bool EnableStrategyRecording();
    bool RecordStrategyEvent(const SimStrategyEvent& Event);
    bool RecordStrategyFrame(const FSimStrategyFrame& Frame);
    bool SetStrategyTyreWindow(uint32 Compound,const SimTyreWindow& Window);
    bool HasStrategyTyreWindow(uint32 Compound) const; // writer only
    uint64 StrategyEventCount() const; // writer-only committed prefix
    const FSimStrategyFrame* GetStrategyFrame(int64 Index) const;
    const SimStrategyEvent* GetStrategyEvent(uint64 Index,int64 FrameIndex) const;
    const SimTyreWindow& GetTyreWindow(int64 FrameIndex,uint32 Car) const;

    /** Writer setup only, before frame 0. OFF retains the original fixed path. */
    bool EnablePenaltyRecording(uint32 Cars);
    /** Writer preflight BEFORE sim_race_step (and before frame 0). No publication on failure. */
    bool ReservePenaltyFrame(RacePenalty::Reservation Bound);
    /** Cancel an unadvanced preflight, e.g. a failed sim step. */
    void CancelPenaltyFrame();
    /** After the step, reduce exactly the newly observed data into the pending frame. */
    bool RecordPenaltyFrame(FSimFrame& Frame,const SimIncidentView* Views,size_t NumViews,const SimPenaltyEvent* Penalties,size_t NumPenalties,const SimPenaltyStatus& Status,const SimOfficialRow* Official,size_t NumOfficial);
    /** Read only through an already acquired frame cursor; no query to the live simulation. */
    const RacePenalty::Timeline* PenaltyTimeline() const {return bPenaltyEnabled.load(std::memory_order_acquire)?PenaltyState:nullptr;}
    // Final frame release-published and normal field-end completed; no further writes.
    void SealOfficial() { bOfficialSealed.store(true,std::memory_order_release); }
    bool IsOfficialSealed() const { return bOfficialSealed.load(std::memory_order_acquire); }
    bool PenaltyRecordingFailed() const {return bPenaltyFailed.load(std::memory_order_acquire);}
    /** Cursor of that exact frame, available only after the matching frame release-store. */
    const RacePenalty::Cursor* GetPenaltyCursor(int64 Index) const;

	/** Any thread. Number of frames that are complete and safe to read. */
	int64 NumPublished() const { return Published.load(std::memory_order_acquire); }
	int64 MaxFrames() const { return FMath::Max(Capacity,ExtendedCapacity.load(std::memory_order_acquire)); }

	/** Any thread. Index must be < NumPublished(). */
	const FSimFrame& Get(int64 Index) const;

private:
	int64 Capacity;
	int64 Written = 0; // writer-private
	TArray<FSimFrame*> Chunks; // sized once; entries written by the writer before the count that covers them is published
	std::atomic<int64> Published{0};
    // Allocated only for opt-in new ABI races; pointer lifetimes equal Recording.
    RacePenalty::ChunkStore<FSimStrategyFrame,FramesPerChunk>* StrategyFrames=nullptr;
    RacePenalty::ChunkStore<SimStrategyEvent>* StrategyEvents=nullptr;
    SimTyreWindow StrategyWindows[9]{};
    bool StrategyWindowKnown[9]{};
    std::atomic<bool> bStrategyEnabled{false};
    RacePenalty::ChunkStore<FSimFrame,FramesPerChunk>* ExtendedFrames=nullptr;
    RacePenalty::ChunkStore<RacePenalty::Cursor,FramesPerChunk>* PenaltyCursors=nullptr;
    RacePenalty::Timeline* PenaltyState=nullptr;
    std::atomic<bool> bPenaltyEnabled{false}, bPenaltyFailed{false}, bOfficialSealed{false};
    std::atomic<int64> ExtendedCapacity{0};
    bool bPenaltyReserved=false;
    FSimFrame* PendingPenaltyFrame=nullptr;
    RacePenalty::Cursor PendingCursor{};
};

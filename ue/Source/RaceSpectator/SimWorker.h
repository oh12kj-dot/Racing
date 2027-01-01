#pragma once

#include "GT3Afterfire.h"

#include "CoreMinimal.h"
#include "HAL/CriticalSection.h"
#include "HAL/Runnable.h"
#include "HAL/PlatformProcess.h"
#include "SimRecording.h"
#include "FieldFinish.h"
#include "RacePersonaPolicy.h"
#include "RacePenaltyAbi.h"
#include "RaceStrategyAbi.h"
#include <atomic>
#include <string>

class FRunnableThread;

/** Optional ABI-8 personality exports. Resolve the whole group before choosing the simulation mode. */
struct FSimPersonaApi
{
    decltype(&sim_persona_count) Count = nullptr;
    decltype(&sim_persona_lineup) Lineup = nullptr;
    decltype(&sim_persona_lineup_from_setup) LineupFromSetup = nullptr;
    decltype(&sim_race_create_with_personas) Create = nullptr;
    decltype(&sim_race_create_from_setup_with_personas) CreateFromSetup = nullptr;

    static FSimPersonaApi Resolve(void* Handle)
    {
        if (!Handle || sim_ffi_abi_version() < 8 || !RacePersonaPolicy::AcceptAbi(sim_ffi_abi_version(),SIM_FFI_ABI_VERSION)) { return {}; }
        static const FSimPersonaApi Api = {
            reinterpret_cast<decltype(Count)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_persona_count"))),
            reinterpret_cast<decltype(Lineup)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_persona_lineup"))),
            reinterpret_cast<decltype(LineupFromSetup)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_persona_lineup_from_setup"))),
            reinterpret_cast<decltype(Create)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_race_create_with_personas"))),
            reinterpret_cast<decltype(CreateFromSetup)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_race_create_from_setup_with_personas")))
        };
        return Api;
    }
    bool Ready() const
    {
        return Count && RacePersonaPolicy::Available(sim_ffi_abi_version(), SIM_FFI_ABI_VERSION,
            Count != nullptr, Lineup != nullptr, LineupFromSetup != nullptr, Create != nullptr, CreateFromSetup != nullptr);
    }
};

/** Optional ABI-12 ability exports: the whole group or none. */
struct FSimAbilityApi
{
    decltype(&sim_ability_of) Of = nullptr;
    decltype(&sim_ability_lineup) Lineup = nullptr;
    decltype(&sim_race_create_with_abilities) Create = nullptr;

    static FSimAbilityApi Resolve(void* Handle)
    {
        if (!Handle || sim_ffi_abi_version() < 12) { return {}; }
        FSimAbilityApi Api;
        Api.Of = reinterpret_cast<decltype(Of)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_ability_of")));
        Api.Lineup = reinterpret_cast<decltype(Lineup)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_ability_lineup")));
        Api.Create = reinterpret_cast<decltype(Create)>(FPlatformProcess::GetDllExport(Handle, TEXT("sim_race_create_with_abilities")));
        return Api;
    }
    bool Ready() const { return Of && Lineup && Create; }
};

/** Race inputs, copied into the worker so it owns everything it touches. */
struct FSimRaceInputs
{
	std::string TrackJson;
	std::string VenueJson;
	std::string SpecJson;
	std::string PitJson;
	// A circuit other than the default one; all empty on the default.
	std::string CatalogJson;
	std::string TrackId;
	std::string RulesJson;
	SimRaceSetup Setup{};
	decltype(&sim_race_create_with_weather) CreateWetRace = nullptr;
	// A race made from a setup (RaceSetupDesk): Chosen and Conditions instead of Setup, except its total_laps.
	bool bFromSetup = false;
	SimRaceSetupV2 Chosen{};
	SimRaceConditions Conditions{};
	// Driver personalities: the drawn people drive with their own abilities (-SimAppPersona).
	bool bPersona = false;
	FSimPersonaApi PersonaApi;
	// Each person's strong and weak ability; only with personalities (Chosen.abilities carries it for a setup).
	bool bAbilities = false;
	FSimAbilityApi AbilityApi;
    RacePenalty::Api PenaltyApi;
    bool bPenaltyRecording=false;
    RaceStrategy::Api StrategyApi;
    bool bStrategy=false;
	uint64 RosterSeed = 0;
	bool bWet = false;
	double RecordSeconds = 0.0; // room for the whole race; 0: by the old rule
    int32 (*EnableContactDamage)(SimRace*,uint32)=nullptr;
    // Borrowed function pointers; the game thread keeps sim_ffi loaded for the process.
    decltype(&sim_race_surfaces) ReadSurfaces=nullptr;
    decltype(&sim_race_steering) ReadSteering=nullptr;
    decltype(&sim_race_wheel_brake_slip) ReadBrakeSlip=nullptr;
    bool bStopAtFieldFinish = false;
    // Test drive (garage): car `PlayerCar` is driven by the human, solo on the track, and the
    // worker steps in real time (60 Hz) reading the latest input before every tick.
    bool bPlayerDrive = false;
    uint32 PlayerCar = 0;
};

/**
 * The only thread that touches the SimRace handle (ADR-0007 addendum, APP1): it creates the
 * race with `sim_race_create_with_setup`, steps it one 60 Hz tick at a time as fast as it can,
 * appends every frame (frame 0 is the state right after creation) to the recording, copies new
 * completed passes into a mutex-guarded list and destroys the race before it returns. Nothing
 * flows back from the renderer into the sim.
 */
class FSimWorker : public FRunnable
{
public:
	FSimWorker(FSimRaceInputs InInputs, FSimRecording& InRecording);
	virtual ~FSimWorker() override;

	/** Starts the thread. */
	bool Start();
	/** Requests a stop and joins the thread (safe to call more than once). */
	void StopAndJoin();

	bool HasFailed() const { return bFailed.load(std::memory_order_acquire); }
	bool IsOfficialComplete() const { return Recording.IsOfficialSealed(); }
    bool IsPenaltyCapacityPending() const { return bPenaltyCapacityPending.load(std::memory_order_acquire); }
    bool IsFinished() const { return bFinished.load(std::memory_order_acquire); }
	/** Valid once HasFailed() or IsFinished() is true. */
	FString GetError() const;
	/** Wall seconds the worker spent from first step to the last frame (valid once finished). */
	double GetComputeSeconds() const { return ComputeSeconds; }
	uint32 GetAbi() const { return Abi; }

	/** Game thread. The human's latest raw input (test drive only); read by the worker before each tick. */
	void SetPlayerInput(const SimPlayerInput& Input);

	/** Any thread. Copies the completed passes recorded so far (oldest first) from index From on. */
	void CopyPasses(int32 From, TArray<SimPassEvent>& Out) const;
	int32 NumPasses() const;

	// FRunnable
	virtual uint32 Run() override;
	virtual void Stop() override { bStopRequested.store(true, std::memory_order_release); }

private:
	int32 CreateRace(SimRace*& Race);
	bool RecordFrame(SimRace* Race, RacePenalty::Readback* Penalty=nullptr);
    bool PreparePenaltyFrame(SimRace* Race,RacePenalty::Readback& Penalty);
	bool ReadPasses(SimRace* Race,uint64 ThroughTick=0);
    int32 PublishedPassCountLocked() const;
    uint32 StrategyPassEnd=0; // writer-private exact prefix for next frame
    bool RecordTyres(SimRace* Race, FSimFrame& F);
    bool RecordStrategy(SimRace* Race,const FSimFrame& F);
    void RecordGrime(SimRace* Race,FSimFrame& Frame);
    decltype(&sim_race_surfaces) ReadSurfaces=nullptr;
    decltype(&sim_race_wheel_brake_slip) ReadBrakeSlip=nullptr;
	void SetError(const FString& What, int32 Code);

	FSimRaceInputs Inputs;
	FSimRecording& Recording;
	RaceAfterfire::State Afterfire[SimMaxCars];
    struct FGrimeAccumulator
    {
        float Nose=0.f, Soil[2]={0.f,0.f}, Dust=0.f, PeakN=0.f;
        FSimGrime Sample;
    };
    FGrimeAccumulator Grime[SimMaxCars];
    TSet<FIntVector> MarkCells; // bounded replay-only cache, 1m cells
	FFieldFinish FieldFinish;
	mutable FCriticalSection PlayerLock;
	SimPlayerInput PlayerInput{};
	FRunnableThread* Thread = nullptr;
	std::atomic<bool> bStopRequested{false};
	std::atomic<bool> bFailed{false};
	std::atomic<bool> bFinished{false};
    std::atomic<bool> bPenaltyCapacityPending{false};
	FString Error; // written by the worker before bFailed/bFinished is released
	double ComputeSeconds = 0.0;
	uint32 Abi = 0;

	TArray<SimPassEvent> PassScratch; // worker-private read buffer
	mutable FCriticalSection PassLock;
	TArray<SimPassEvent> Passes; // guarded by PassLock
};

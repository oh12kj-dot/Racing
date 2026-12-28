#pragma once

#include "GT3Afterfire.h"

#include "CoreMinimal.h"
#include "HAL/CriticalSection.h"
#include "HAL/Runnable.h"
#include "SimRecording.h"
#include "FieldFinish.h"
#include <atomic>
#include <string>

class FRunnableThread;

/** Race inputs, copied into the worker so it owns everything it touches. */
struct FSimRaceInputs
{
	std::string TrackJson;
	std::string VenueJson;
	std::string SpecJson;
	std::string PitJson;
	SimRaceSetup Setup{};
	decltype(&sim_race_create_with_weather) CreateWetRace = nullptr;
	// A race made from a setup (RaceSetupDesk): Chosen and Conditions instead of Setup, except its total_laps.
	bool bFromSetup = false;
	SimRaceSetupV2 Chosen{};
	SimRaceConditions Conditions{};
	// Driver personalities: the drawn people drive with their own abilities (-SimAppPersona).
	bool bPersona = false;
	uint64 RosterSeed = 0;
	bool bWet = false;
	double RecordSeconds = 0.0; // room for the whole race; 0: by the old rule
    int32 (*EnableContactDamage)(SimRace*,uint32)=nullptr;
    // Borrowed function pointers; the game thread keeps sim_ffi loaded for the process.
    decltype(&sim_race_surfaces) ReadSurfaces=nullptr;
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
	bool RecordFrame(SimRace* Race);
	bool ReadPasses(SimRace* Race);
    bool RecordTyres(SimRace* Race, FSimFrame& F);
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
	FString Error; // written by the worker before bFailed/bFinished is released
	double ComputeSeconds = 0.0;
	uint32 Abi = 0;

	TArray<SimPassEvent> PassScratch; // worker-private read buffer
	mutable FCriticalSection PassLock;
	TArray<SimPassEvent> Passes; // guarded by PassLock
};

#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "RaceSpectatorGameMode.generated.h"

struct SimRace;

/**
 * APP1 G0 toolchain gate. Creates a 24-car race through sim-ffi, advances it for
 * 20 s of real time with a fixed-step accumulator on the game thread (threading is M1),
 * logs `SIMAPP` lines (abi, cars, sim_tick, nan, digest, step cost, classification)
 * and exits. Select with the URL option `?game=/Script/RaceSpectator.RaceSpectatorGameMode`.
 */
UCLASS()
class ARaceSpectatorGameMode : public AGameModeBase
{
	GENERATED_BODY()

public:
	ARaceSpectatorGameMode();

	virtual void BeginPlay() override;
	virtual void Tick(float DeltaSeconds) override;
	virtual void EndPlay(const EEndPlayReason::Type EndPlayReason) override;

private:
	void FinishRun();
	void Fail(const TCHAR* What, int32 Code);
	void DestroyRace();

	SimRace* Race = nullptr;
	void* FfiDllHandle = nullptr;
	double Accumulator = 0.0;
	uint64 TicksDone = 0;
	double StepSeconds = 0.0;
	bool bDone = false;
};

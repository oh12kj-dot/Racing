#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "RaceSpectatorGameMode.generated.h"

class ACineCameraActor;

/**
 * APP1 M1/M2: real-time drive of the app's race setup. A dedicated worker thread (FSimWorker) owns the race and records
 * 60 Hz frames ahead of time; this game mode plays the recording back with interpolation and
 * moves the L_Spike car actors (`SimCar_NN` tags). It never writes into the sim.
 *
 * Command line (all optional):
 *   -SimAppSeconds=N   play N seconds of race time, then log the SIMAPP summary and exit (0 = run forever)
 *   -SimAppPreroll=N   seconds recorded ahead before playback starts (default 10)
 *   -SimAppSeed=N      race seed (default 1)
 *   -SimAppPreset=N    SIM_PRESET_* (default 1 = pb2_current)
 *   -SimAppMixed=0|1   mixed field (default 1)
 *   -SimAppFollowGap=0|1  following-gap fix C-d1 + C-d2 (default 1)
 *   -SimAppLaps=N      race length, 0 = unlimited (default 5)
 * Select with `?game=/Script/RaceSpectator.RaceSpectatorGameMode`.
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
	enum class EPhase : uint8 { Preroll, Playing, Done };

	void FindCarActors();
	void ApplyPlayback(double PlaySeconds);
	void UpdateCamera(float DeltaSeconds);
	void LogCoordSample(int64 FrameIndex);
	void FinishRun();
	void Fail(const FString& What, int32 ExitCode);
	void ShutdownWorker();

	TUniquePtr<FSimRecording> Recording;
	TUniquePtr<FSimWorker> Worker;
	void* FfiDllHandle = nullptr;

	EPhase Phase = EPhase::Preroll;
	double PlaySeconds = 0.0;   // race time being shown, seconds since frame 0
	double RunSeconds = 0.0;    // -SimAppSeconds (0 = no auto exit)
	double PrerollSeconds = 10.0;
	uint64 Seed = 1;
	uint32 TotalLaps = 0;
	double CgHeightM = 0.42;    // read from the vehicle spec; body pose is the CG, the mesh origin is on the ground

	TArray<TArray<TWeakObjectPtr<AActor>>> CarActors; // level actors, owned by the level
	TArray<FTransform> CarTransforms; // last applied, per car
	int32 NumCarGroups = 0;
	UPROPERTY()
	TObjectPtr<ACineCameraActor> Camera;
	FRotator CameraRot;
	FRotator CameraHomeRot;
	float CameraHomeFocal = 50.f;
	bool bViewTargetSet = false;

	// Metrics over the playback phase.
	TArray<float> FrameMs, GameMs, RenderMs, GpuMs;
	double LastFrameWall = 0.0;
	double PlayWallStart = 0.0;
	int32 StarvedFrames = 0;
	int32 NextCoordSample = 0;
};

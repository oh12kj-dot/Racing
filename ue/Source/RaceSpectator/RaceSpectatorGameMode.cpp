#include "RaceSpectatorGameMode.h"

#include "RaceSpectator.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"

THIRD_PARTY_INCLUDES_START
#include "sim_ffi.h"
THIRD_PARTY_INCLUDES_END

namespace
{
	// Simulation tick rate (SIM_DT = 1/60 s, crates/sim-core/src/world.rs). One
	// `sim_race_step(race, 1)` advances exactly one such tick.
	constexpr int32 SimHz = 60;
	constexpr double RunRealSeconds = 20.0;
	constexpr uint64 TargetTicks = static_cast<uint64>(RunRealSeconds * SimHz);
	// Same seed as tools/sim_ffi_smoke/smoke_test.py; arm = all cars (accepted race wiring).
	constexpr uint64 RaceSeed = 1;
	constexpr uint32 RaceArm = SIM_ARM_ALL;

	FString LastSimError()
	{
		const char* Raw = sim_last_error();
		return Raw ? FString(UTF8_TO_TCHAR(Raw)) : FString();
	}

	bool LoadUtf8(const FString& Path, FTCHARToUTF8*& Out, FString& Storage)
	{
		if (!FFileHelper::LoadFileToString(Storage, *Path))
		{
			return false;
		}
		Out = new FTCHARToUTF8(*Storage);
		return true;
	}
}

ARaceSpectatorGameMode::ARaceSpectatorGameMode()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;
}

void ARaceSpectatorGameMode::BeginPlay()
{
	Super::BeginPlay();

	// The editor process's exe lives in the engine directory, so delay-load would not
	// find the DLL that RuntimeDependencies copied next to the module. Load it explicitly.
	const FString DllPath = FPaths::ConvertRelativePathToFull(
		FPaths::Combine(FPaths::ProjectDir(), TEXT("Binaries/Win64/sim_ffi.dll")));
	FfiDllHandle = FPlatformProcess::GetDllHandle(*DllPath);
	if (!FfiDllHandle)
	{
		Fail(*FString::Printf(TEXT("cannot load %s"), *DllPath), -100);
		return;
	}

	const FString Assets = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../assets")));
	FString TrackS, SpecS, PitS;
	FTCHARToUTF8* Track = nullptr;
	FTCHARToUTF8* Spec = nullptr;
	FTCHARToUTF8* Pit = nullptr;
	const bool bLoaded = LoadUtf8(Assets / TEXT("tracks/aoyama_ring.track.json"), Track, TrackS)
		&& LoadUtf8(Assets / TEXT("vehicles/gt_proto_a.spec.json"), Spec, SpecS)
		&& LoadUtf8(Assets / TEXT("tracks/aoyama_ring.pit.json"), Pit, PitS);
	int32 Rc = SIM_OK;
	if (bLoaded)
	{
		Rc = sim_race_create(Track->Get(), Spec->Get(), Pit->Get(), RaceSeed, RaceArm, &Race);
	}
	delete Track;
	delete Spec;
	delete Pit;
	if (!bLoaded)
	{
		Fail(*FString::Printf(TEXT("cannot read assets under %s"), *Assets), -101);
		return;
	}
	if (Rc != SIM_OK)
	{
		Fail(TEXT("sim_race_create"), Rc);
		return;
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start seed=%llu arm=%u target_ticks=%llu"),
		RaceSeed, RaceArm, TargetTicks);
}

void ARaceSpectatorGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	if (bDone || !Race)
	{
		return;
	}

	Accumulator += DeltaSeconds;
	const uint64 Wanted = FMath::Min<uint64>(TargetTicks, static_cast<uint64>(Accumulator * SimHz));
	if (Wanted > TicksDone)
	{
		const uint32 N = static_cast<uint32>(Wanted - TicksDone);
		const double T0 = FPlatformTime::Seconds();
		const int32 Rc = sim_race_step(Race, N);
		StepSeconds += FPlatformTime::Seconds() - T0;
		if (Rc != SIM_OK)
		{
			Fail(TEXT("sim_race_step"), Rc);
			return;
		}
		TicksDone = Wanted;
	}
	if (TicksDone >= TargetTicks)
	{
		FinishRun();
	}
}

void ARaceSpectatorGameMode::FinishRun()
{
	bDone = true;

	const uint32 Cars = sim_race_vehicle_count(Race);
	SimRaceClock Clock{};
	int32 Rc = sim_race_clock(Race, &Clock);
	if (Rc != SIM_OK)
	{
		Fail(TEXT("sim_race_clock"), Rc);
		return;
	}

	TArray<SimPose> Poses;
	Poses.SetNumZeroed(Cars);
	uint32 Written = 0;
	Rc = sim_race_body_poses(Race, Poses.GetData(), Cars, &Written);
	if (Rc != SIM_OK || Written != Cars)
	{
		Fail(TEXT("sim_race_body_poses"), Rc != SIM_OK ? Rc : -102);
		return;
	}

	int32 NonFinite = 0;
	for (const SimPose& P : Poses)
	{
		for (double V : P.position) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		for (double V : P.orientation) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
	}

	// FNV-1a 64 over the raw bytes of the SimPose array (same as tools/ue_build/ref_digest.py).
	uint64 Digest = 0xcbf29ce484222325ull;
	const uint8* Bytes = reinterpret_cast<const uint8*>(Poses.GetData());
	const int64 NumBytes = static_cast<int64>(Poses.Num()) * sizeof(SimPose);
	for (int64 i = 0; i < NumBytes; ++i)
	{
		Digest ^= Bytes[i];
		Digest *= 0x100000001b3ull;
	}

	TArray<uint32> Order;
	Order.SetNumZeroed(Cars);
	Rc = sim_race_classification(Race, Order.GetData(), Cars, &Written);
	if (Rc != SIM_OK)
	{
		Fail(TEXT("sim_race_classification"), Rc);
		return;
	}
	FString Top;
	for (uint32 i = 0; i < FMath::Min<uint32>(5, Written); ++i)
	{
		Top += FString::Printf(TEXT("%s%u"), i ? TEXT(",") : TEXT(""), Order[i]);
	}

	const double SimSeconds = static_cast<double>(TicksDone) / SimHz;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP abi=%u"), sim_ffi_abi_version());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cars=%u"), Cars);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP sim_tick=%llu"), Clock.sim_tick);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP nan=%d"), NonFinite);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest=0x%016llx"), Digest);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP step_ms_per_sim_s=%.3f"),
		SimSeconds > 0.0 ? StepSeconds * 1000.0 / SimSeconds : 0.0);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP class=%s"), *Top);

	DestroyRace();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP done exit=0"));
	FPlatformMisc::RequestExitWithStatus(false, 0);
}

void ARaceSpectatorGameMode::Fail(const TCHAR* What, int32 Code)
{
	bDone = true;
	const FString Err = FfiDllHandle ? LastSimError() : FString();
	UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP error what=%s code=%d last_error=%s"), What, Code, *Err);
	DestroyRace();
	FPlatformMisc::RequestExitWithStatus(false, 3);
}

void ARaceSpectatorGameMode::DestroyRace()
{
	if (Race)
	{
		sim_race_destroy(Race);
		Race = nullptr;
	}
}

void ARaceSpectatorGameMode::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
	DestroyRace();
	Super::EndPlay(EndPlayReason);
}

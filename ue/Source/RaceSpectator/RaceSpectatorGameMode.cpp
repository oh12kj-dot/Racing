#include "RaceSpectatorGameMode.h"

#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"

#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "UnrealClient.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/SpectatorPawn.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "RenderCore.h"
#include "RHI.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	constexpr uint32 RaceArm = SIM_ARM_ALL; // accepted race wiring (same as G0)
	// The app's race (PLAN APP1, user decision 2026-12-08): pb2_current + following-gap fix (both), 5 laps.
	constexpr uint32 DefaultPreset = SIM_PRESET_PB2_CURRENT;
	constexpr uint32 DefaultLaps = 5;
	// Recording cap when running without -SimAppSeconds: 15 min of race (~0.5 GB, PLAN APP1 §1-3).
	constexpr double MaxRaceSeconds = 15.0 * 60.0;
	// Fixed long-lens camera: frame about this many metres of track width at the target.
	constexpr double CameraFrameWidthM = 30.0;
	// Follow only cars within this range: from the 40 m rig, cars farther away put the view at a
	// grazing angle where the placeholder road renders washed out (M1 run, 2026-12-08).
	constexpr double CameraFollowRangeCm = 20000.0;

	bool LoadUtf8(const FString& Path, std::string& Out)
	{
		FString S;
		if (!FFileHelper::LoadFileToString(S, *Path))
		{
			return false;
		}
		FTCHARToUTF8 Conv(*S);
		Out.assign(Conv.Get(), Conv.Length());
		return true;
	}

	float Percentile(TArray<float> V, double P)
	{
		if (V.Num() == 0)
		{
			return 0.f;
		}
		V.Sort();
		const int32 Idx = FMath::Clamp(static_cast<int32>(FMath::CeilToDouble(P * V.Num())) - 1, 0, V.Num() - 1);
		return V[Idx];
	}

	FString Stats(const TCHAR* Name, const TArray<float>& V)
	{
		float Max = 0.f;
		for (float X : V) { Max = FMath::Max(Max, X); }
		return FString::Printf(TEXT("%s_ms p50=%.2f p95=%.2f max=%.2f n=%d"), Name,
			Percentile(V, 0.50), Percentile(V, 0.95), Max, V.Num());
	}

	FTransform CarTransform(const SimPose& P, double CgHeightM)
	{
		const FQuat Rot = SimCoords::ToUeRotation(P.orientation);
		const FVector Loc = SimCoords::ToUeLocation(P.position) + Rot.RotateVector(FVector(0.0, 0.0, -CgHeightM * 100.0));
		return FTransform(Rot, Loc);
	}
}

ARaceSpectatorGameMode::ARaceSpectatorGameMode()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;
	DefaultPawnClass = ASpectatorPawn::StaticClass();
}

void ARaceSpectatorGameMode::BeginPlay()
{
	Super::BeginPlay();

	FParse::Value(FCommandLine::Get(), TEXT("SimAppSeconds="), RunSeconds);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppPreroll="), PrerollSeconds);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppSeed="), Seed);
	uint32 Preset = DefaultPreset, Mixed = 1, FollowGap = 1, Laps = DefaultLaps;
	FParse::Value(FCommandLine::Get(), TEXT("SimAppPreset="), Preset);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppMixed="), Mixed);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppFollowGap="), FollowGap);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppLaps="), Laps);
	PrerollSeconds = FMath::Max(0.0, PrerollSeconds);

	// The editor exe lives in the engine directory, so delay-load would not find the DLL that
	// RuntimeDependencies copied next to the module. Load it explicitly by full path.
	const FString DllPath = FPaths::ConvertRelativePathToFull(
		FPaths::Combine(FPaths::ProjectDir(), TEXT("Binaries/Win64/sim_ffi.dll")));
	FfiDllHandle = FPlatformProcess::GetDllHandle(*DllPath);
	if (!FfiDllHandle)
	{
		Fail(FString::Printf(TEXT("cannot load %s"), *DllPath), 3);
		return;
	}

	const FString Assets = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../assets")));
	FSimRaceInputs Inputs;
	Inputs.Setup.preset = Preset;
	Inputs.Setup.mixed = Mixed;
	Inputs.Setup.follow_gap_dr = FollowGap;
	Inputs.Setup.follow_gap_geom = FollowGap;
	Inputs.Setup.seed = Seed;
	Inputs.Setup.arm = RaceArm;
	Inputs.Setup.total_laps = Laps;
	TotalLaps = Laps;
	if (!LoadUtf8(Assets / TEXT("tracks/aoyama_ring.track.json"), Inputs.TrackJson)
		|| !LoadUtf8(Assets / TEXT("vehicles/gt_proto_a.spec.json"), Inputs.SpecJson)
		|| !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.pit.json"), Inputs.PitJson))
	{
		Fail(FString::Printf(TEXT("cannot read assets under %s"), *Assets), 3);
		return;
	}

	{
		TSharedPtr<FJsonObject> Spec;
		const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(UTF8_TO_TCHAR(Inputs.SpecJson.c_str()));
		const TSharedPtr<FJsonObject>* Mass = nullptr;
		if (FJsonSerializer::Deserialize(Reader, Spec) && Spec.IsValid() && Spec->TryGetObjectField(TEXT("mass"), Mass))
		{
			(*Mass)->TryGetNumberField(TEXT("cg_height"), CgHeightM);
		}
	}

	FindCarActors();
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Camera = *It;
		break;
	}

	const double RecordSeconds = RunSeconds > 0.0 ? RunSeconds + PrerollSeconds + 5.0 : MaxRaceSeconds;
	Recording = MakeUnique<FSimRecording>(static_cast<int64>(RecordSeconds * SimFrameHz) + 1);
	Worker = MakeUnique<FSimWorker>(MoveTemp(Inputs), *Recording);
	if (!Worker->Start())
	{
		Fail(TEXT("cannot start the sim worker thread"), 3);
		return;
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP start preset=%u mixed=%u follow_gap=%u laps=%u seed=%llu arm=%u run_s=%.1f preroll_s=%.1f max_frames=%lld frame_bytes=%d cg_height_m=%.3f car_actor_groups=%d camera=%s"),
		Preset, Mixed, FollowGap, Laps, Seed, RaceArm, RunSeconds, PrerollSeconds, Recording->MaxFrames(), static_cast<int32>(sizeof(FSimFrame)),
		CgHeightM, NumCarGroups, Camera ? *Camera->GetName() : TEXT("none"));
}

void ARaceSpectatorGameMode::FindCarActors()
{
	CarActors.SetNum(SimMaxCars);
	CarTransforms.SetNum(SimMaxCars);
	for (TActorIterator<AActor> It(GetWorld()); It; ++It)
	{
		for (const FName& Tag : It->Tags)
		{
			const FString S = Tag.ToString();
			if (S.StartsWith(TEXT("SimCar_")))
			{
				const int32 Idx = FCString::Atoi(*S.Mid(7));
				if (Idx >= 0 && Idx < SimMaxCars)
				{
					CarActors[Idx].Add(*It);
				}
				break;
			}
		}
	}
	NumCarGroups = 0;
	for (const auto& G : CarActors) { NumCarGroups += G.Num() > 0 ? 1 : 0; }
}

void ARaceSpectatorGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	if (Phase == EPhase::Done || !Worker)
	{
		return;
	}
	if (Worker->HasFailed())
	{
		Fail(FString::Printf(TEXT("worker: %s"), *Worker->GetError()), 3);
		return;
	}

	if (!bViewTargetSet && Camera)
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			PC->SetViewTarget(Camera);
			CameraRot = CameraHomeRot = Camera->GetActorRotation();
			if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
			{
				CameraHomeFocal = Cine->CurrentFocalLength;
				Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
			}
			bViewTargetSet = true;
		}
	}

	const int64 Published = Recording->NumPublished();
	if (Phase == EPhase::Preroll)
	{
		const int64 Needed = static_cast<int64>(PrerollSeconds * SimFrameHz) + 1;
		if (Published >= FMath::Min(Needed, Recording->MaxFrames()) || (Worker->IsFinished() && Published > 0))
		{
			Phase = EPhase::Playing;
			PlaySeconds = 0.0;
			PlayWallStart = LastFrameWall = FPlatformTime::Seconds();
			FIntPoint Size(0, 0);
			if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
			{
				Size = GEngine->GameViewport->Viewport->GetSizeXY();
			}
			static const IConsoleVariable* ScreenPct = IConsoleManager::Get().FindConsoleVariable(TEXT("r.ScreenPercentage"));
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback start recorded_frames=%lld viewport=%dx%d screen_pct=%.1f"),
				Published, Size.X, Size.Y, ScreenPct ? ScreenPct->GetFloat() : -1.f);
			ApplyPlayback(0.0);
		}
		return;
	}

	// Playing: the shown time follows the frame delta and never passes the computed edge (LIVE).
	const double Now = FPlatformTime::Seconds();
	FrameMs.Add(static_cast<float>((Now - LastFrameWall) * 1000.0));
	LastFrameWall = Now;
	GameMs.Add(FPlatformTime::ToMilliseconds(GGameThreadTime));
	RenderMs.Add(FPlatformTime::ToMilliseconds(GRenderThreadTime));
	GpuMs.Add(FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles(0)));

	PlaySeconds += DeltaSeconds;
	const double LiveEdge = static_cast<double>(Published - 1) / SimFrameHz;
	if (PlaySeconds > LiveEdge)
	{
		PlaySeconds = LiveEdge;
		if (!Worker->IsFinished())
		{
			++StarvedFrames;
		}
	}
	ApplyPlayback(PlaySeconds);
	UpdateCamera(DeltaSeconds);

	if (RunSeconds > 0.0 && PlaySeconds >= RunSeconds - 1e-9)
	{
		FinishRun();
	}
}

void ARaceSpectatorGameMode::ApplyPlayback(double Seconds)
{
	const int64 Published = Recording->NumPublished();
	if (Published == 0)
	{
		return;
	}
	const double FramePos = Seconds * SimFrameHz;
	const int64 F0 = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(FramePos)), 0, Published - 1);
	const int64 F1 = FMath::Min<int64>(F0 + 1, Published - 1);
	const double Alpha = FMath::Clamp(FramePos - static_cast<double>(F0), 0.0, 1.0);
	const FSimFrame& A = Recording->Get(F0);
	const FSimFrame& B = Recording->Get(F1);

	const int32 Cars = FMath::Min<int32>(static_cast<int32>(A.CarCount), CarActors.Num());
	for (int32 C = 0; C < Cars; ++C)
	{
		const FTransform TA = CarTransform(A.Body[C], CgHeightM);
		const FTransform TB = CarTransform(B.Body[C], CgHeightM);
		const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha);
		const FQuat Rot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
		CarTransforms[C] = FTransform(Rot, Loc);
		const bool bWithdrawn = A.Status[C].run_state == SIM_RUN_WITHDRAWN;
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
		{
			if (AActor* Actor = Weak.Get())
			{
				Actor->SetActorLocationAndRotation(Loc, Rot, false, nullptr, ETeleportType::TeleportPhysics);
				Actor->SetActorHiddenInGame(bWithdrawn);
			}
		}
	}
}

void ARaceSpectatorGameMode::UpdateCamera(float DeltaSeconds)
{
	if (!Camera || CarActors.Num() == 0)
	{
		return;
	}
	// Fixed position, long lens: pan to the nearest car within range, zoom to hold the framing.
	const FVector CamLoc = Camera->GetActorLocation();
	int32 Best = INDEX_NONE;
	double BestDist = CameraFollowRangeCm;
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		const double D = FVector::Dist(CamLoc, CarTransforms[C].GetLocation());
		if (D < BestDist)
		{
			BestDist = D;
			Best = C;
		}
	}
	// No car in range: ease back to the level's framing (the grid / start-finish straight).
	const FRotator Desired = Best == INDEX_NONE
		? CameraHomeRot
		: (CarTransforms[Best].GetLocation() + FVector(0.0, 0.0, 80.0) - CamLoc).Rotation();
	CameraRot = FMath::RInterpTo(CameraRot, Desired, DeltaSeconds, 4.0f);
	Camera->SetActorRotation(CameraRot);
	if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
	{
		const float Want = Best == INDEX_NONE ? CameraHomeFocal
			: FMath::Clamp(static_cast<float>(Cine->Filmback.SensorWidth * (BestDist / 100.0) / CameraFrameWidthM), 24.f, 600.f);
		Cine->CurrentFocalLength = FMath::FInterpTo(Cine->CurrentFocalLength, Want, DeltaSeconds, 2.0f);
	}
}

void ARaceSpectatorGameMode::LogCoordSample(int64 FrameIndex)
{
	if (FrameIndex >= Recording->NumPublished())
	{
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIndex);
	const SimPose& P = F.Body[0];
	const FVector L = SimCoords::ToUeLocation(P.position);
	const FQuat Q = SimCoords::ToUeRotation(P.orientation);
	const FVector Fw = Q.GetForwardVector(), Rt = Q.GetRightVector(), Up = Q.GetUpVector();
	UE_LOG(LogRaceSpectator, Display,
		TEXT("SIMAPP coord frame=%lld sim_pos=%.9g,%.9g,%.9g sim_quat=%.9g,%.9g,%.9g,%.9g ue_loc=%.9g,%.9g,%.9g ue_fwd=%.9g,%.9g,%.9g ue_right=%.9g,%.9g,%.9g ue_up=%.9g,%.9g,%.9g"),
		FrameIndex, P.position[0], P.position[1], P.position[2],
		P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3],
		L.X, L.Y, L.Z, Fw.X, Fw.Y, Fw.Z, Rt.X, Rt.Y, Rt.Z, Up.X, Up.Y, Up.Z);
}

void ARaceSpectatorGameMode::FinishRun()
{
	Phase = EPhase::Done;
	const double PlayWall = FPlatformTime::Seconds() - PlayWallStart;

	// Determinism evidence: FNV-1a 64 over the recorded body-pose bytes of frames 0..N
	// (same as tools/ue_build/ref_digest.py --mode frames).
	const int64 HashFrames = FMath::Min<int64>(static_cast<int64>(FMath::RoundToDouble(RunSeconds * SimFrameHz)) + 1,
		Recording->NumPublished());
	uint64 Digest = 0xcbf29ce484222325ull;
	int64 NonFinite = 0;
	uint32 Cars = 0;
	for (int64 I = 0; I < HashFrames; ++I)
	{
		const FSimFrame& F = Recording->Get(I);
		Cars = F.CarCount;
		const uint8* Bytes = reinterpret_cast<const uint8*>(F.Body);
		const int64 N = static_cast<int64>(F.CarCount) * sizeof(SimPose);
		for (int64 B = 0; B < N; ++B)
		{
			Digest ^= Bytes[B];
			Digest *= 0x100000001b3ull;
		}
		for (uint32 C = 0; C < F.CarCount; ++C)
		{
			for (double V : F.Body[C].position) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Body[C].orientation) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
		for (uint32 W = 0; W < F.CarCount * 4; ++W)
		{
			for (double V : F.Wheel[W].position) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
			for (double V : F.Wheel[W].orientation) { NonFinite += FMath::IsFinite(V) ? 0 : 1; }
		}
	}
	const FSimFrame& Last = Recording->Get(HashFrames - 1);

	ShutdownWorker(); // joins: worker fields below are final
	const double SimSecondsComputed = static_cast<double>(Recording->NumPublished() - 1) / SimFrameHz;
	const double Compute = Worker ? Worker->GetComputeSeconds() : 0.0;

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP abi=%u"), Worker ? Worker->GetAbi() : 0u);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cars=%u"), Cars);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP frames_hashed=%lld last_sim_tick=%llu"), HashFrames, Last.SimTick);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP nan=%lld"), NonFinite);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP digest=0x%016llx"), Digest);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP worker sim_s=%.2f compute_s=%.2f realtime_factor=%.2f"),
		SimSecondsComputed, Compute, Compute > 0.0 ? SimSecondsComputed / Compute : 0.0);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP playback race_s=%.2f wall_s=%.2f starved_frames=%d"),
		PlaySeconds, PlayWall, StarvedFrames);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("frame"), FrameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("game"), GameMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("render"), RenderMs));
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP %s"), *Stats(TEXT("gpu"), GpuMs));
	FString Top;
	for (uint32 I = 0; I < FMath::Min<uint32>(5, Last.ClassCount); ++I)
	{
		Top += FString::Printf(TEXT("%s%u"), I ? TEXT(",") : TEXT(""), Last.Classification[I]);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP class=%s"), *Top);

	// Passes completed within the hashed range (the worker may have computed further).
	TArray<SimPassEvent> AllPasses;
	if (Worker)
	{
		Worker->CopyPasses(0, AllPasses);
	}
	int32 Shown = 0;
	for (const SimPassEvent& P : AllPasses)
	{
		if (P.tick <= Last.SimTick)
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass tick=%llu car=%u opp=%d"), P.tick, P.car, P.opponent);
			++Shown;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP passes=%d (worker total %d)"), Shown, AllPasses.Num());

	// Finish: the first recorded frame in which the leader has completed TotalLaps.
	int64 FinishFrame = -1;
	if (TotalLaps > 0)
	{
		for (int64 I = 0; I < Recording->NumPublished() && FinishFrame < 0; ++I)
		{
			const FSimFrame& F = Recording->Get(I);
			for (uint32 C = 0; C < F.CarCount; ++C)
			{
				if (F.Status[C].laps >= TotalLaps) { FinishFrame = I; break; }
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP finish_frame=%lld"), FinishFrame);
	for (int64 Frame : {int64(600), int64(3000), int64(9000)})
	{
		LogCoordSample(Frame);
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP done exit=0"));
	FPlatformMisc::RequestExitWithStatus(false, 0);
}

void ARaceSpectatorGameMode::Fail(const FString& What, int32 ExitCode)
{
	Phase = EPhase::Done;
	UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP error %s"), *What);
	ShutdownWorker();
	FPlatformMisc::RequestExitWithStatus(false, static_cast<uint8>(ExitCode));
}

void ARaceSpectatorGameMode::ShutdownWorker()
{
	if (Worker)
	{
		Worker->StopAndJoin();
	}
}

void ARaceSpectatorGameMode::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
	ShutdownWorker();
	Worker.Reset();
	Recording.Reset(); // after the join: nothing reads or writes it any more
	Super::EndPlay(EndPlayReason);
}

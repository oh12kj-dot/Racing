#include "RaceSpectatorGameMode.h"

#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "Misc/App.h"
#include "Misc/MessageDialog.h"

#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include <limits>
#include "Engine/GameViewportClient.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Framework/Application/SlateApplication.h"
#include "Components/InputComponent.h"
#include "Components/StaticMeshComponent.h"
#include "InputCoreTypes.h"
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
	// The app's race (PLAN APP1, user decisions 2026-12-08/09): Pb2Config::app — pb2_current + following-gap fix
	// (both), real 8 m grid, two-wide start lanes (S10b), incident flags; 5 laps.
	constexpr uint32 DefaultPreset = SIM_PRESET_APP;
	constexpr uint32 DefaultLaps = 5;
	// Recording cap when running without -SimAppSeconds: 15 min of race (~0.5 GB, PLAN APP1 §1-3).
	constexpr double MaxRaceSeconds = 15.0 * 60.0;
	// -SimAppLaps= is clamped to this (the recording grows with the race length).
	constexpr uint32 MaxLaps = 50;
	// The grid is behind the start/finish line, so the launch crosses it once and the sim's `laps`
	// counts that crossing (sim-session GRID_LINE_CROSSINGS). A race of N laps ends at N + 1
	// crossings; laps shown to the viewer are completed racing laps (`laps` - 1).
	constexpr uint32 GridLineCrossings = 1;
	uint32 RacingLaps(uint32 Laps) { return Laps > GridLineCrossings ? Laps - GridLineCrossings : 0; }
	// Fixed long-lens camera: frame about this many metres of track width at the target.
	constexpr double CameraFrameWidthM = 30.0;
	// Follow only cars within this range: from the 40 m rig, cars farther away put the view at a
	// grazing angle where the placeholder road renders washed out (M1 run, 2026-12-08).
	constexpr double CameraFollowRangeCm = 20000.0;
	// "Next pass" lands this long before the pass tick (PLAN APP1 §3 M3).
	constexpr double PassLeadSeconds = 4.0;
	constexpr float Speeds[] = {0.5f, 1.f, 2.f, 4.f, 8.f};

	FString Clock(double Seconds)
	{
		Seconds = FMath::Max(0.0, Seconds);
		const int32 Min = static_cast<int32>(Seconds / 60.0);
		return FString::Printf(TEXT("%02d:%04.1f"), Min, Seconds - Min * 60.0);
	}

	const SimCarStatus* FindStatus(const FSimFrame& F, uint32 Car)
	{
		if (Car < F.CarCount && F.Status[Car].car == Car)
		{
			return &F.Status[Car];
		}
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			if (F.Status[I].car == Car) { return &F.Status[I]; }
		}
		return nullptr;
	}

	// Whole laps a car is behind another: the (laps, s) distance divided by a lap, floored.
	int32 LapsDown(const SimCarStatus& Ahead, const SimCarStatus& Car)
	{
		return static_cast<int32>(Ahead.laps) - static_cast<int32>(Car.laps) - (Car.s > Ahead.s ? 1 : 0);
	}

	// (laps, s) lexicographic order: the same order the classification uses.
	bool AtOrPast(const SimCarStatus& A, const SimCarStatus& B)
	{
		return A.laps != B.laps ? A.laps > B.laps : A.s >= B.s;
	}

	FString GapText(double Seconds, int32 Down)
	{
		if (Down >= 1)
		{
			return FString::Printf(TEXT("+%d LAP%s"), Down, Down > 1 ? TEXT("S") : TEXT(""));
		}
		return FMath::IsFinite(Seconds) ? FString::Printf(TEXT("+%.3f"), Seconds) : FString(TEXT("-"));
	}

	// Sim inputs (track, vehicle, pit, frames, cameras). A packaged build carries them in
	// <project>/SimAssets (copied by package_app.ps1); a source checkout reads <repo>/assets.
	FString SimAssetsDir()
	{
		const FString Packaged = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("SimAssets")));
		if (FPaths::DirectoryExists(Packaged))
		{
			return Packaged;
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../assets")));
	}

	// Where script screenshots go: -SimAppOut=<dir>, else <repo>/target/app1.
	FString SimOutDir()
	{
		FString Dir;
		if (FParse::Value(FCommandLine::Get(), TEXT("SimAppOut="), Dir))
		{
			return FPaths::ConvertRelativePathToFull(Dir);
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../target/app1")));
	}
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

	constexpr int32 WheelsPerCar = 4;
	const TCHAR* const WheelSuffixes[WheelsPerCar] = {TEXT("fl"), TEXT("fr"), TEXT("rl"), TEXT("rr")};
	enum class EWheelPart : uint8 { Tyre, Rim, Disc, Caliper };
	const TCHAR* const WheelPrefixes[] = {TEXT("tyre"), TEXT("wheel"), TEXT("brake_disc"), TEXT("brake_caliper")};

	struct FWheelPartBinding
	{
		int32 Corner;
		EWheelPart Part;
		FVector Pivot;
		double TyreRadiusCm;
	};

	struct FWheelPlayback
	{
		TMap<TWeakObjectPtr<AActor>, FWheelPartBinding> Parts;
		double HubOffsetCm = 0.0;
	};

	// Keep each PIE world independent. All access is on the game thread.
	TMap<TWeakObjectPtr<ARaceSpectatorGameMode>, FWheelPlayback> WheelPlaybackByGameMode;

	void BindWheelParts(const TArray<TWeakObjectPtr<AActor>>& Actors, FWheelPlayback& Playback)
	{
		TOptional<FVector> Pivots[WheelsPerCar];
		double TyreRadiiCm[WheelsPerCar] = {};
		TMap<TWeakObjectPtr<AActor>, FWheelPartBinding> Parts;
		for (const TWeakObjectPtr<AActor>& Weak : Actors)
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			const UStaticMesh* Mesh = Actor ? Actor->GetStaticMeshComponent()->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const FString Name = Mesh->GetName();
			for (int32 Corner = 0; Corner < WheelsPerCar; ++Corner)
			{
				const FString Suffix = FString(TEXT("_")) + WheelSuffixes[Corner];
				if (!Name.EndsWith(Suffix))
				{
					continue;
				}
				const FString Prefix = Name.LeftChop(Suffix.Len());
				for (int32 Part = 0; Part < UE_ARRAY_COUNT(WheelPrefixes); ++Part)
				{
					if (Prefix.Equals(WheelPrefixes[Part]))
					{
						const EWheelPart Kind = static_cast<EWheelPart>(Part);
						Parts.Add(Weak, {Corner, Kind, FVector::ZeroVector, 0.0});
						if (Kind == EWheelPart::Tyre)
						{
							Pivots[Corner] = Mesh->GetBounds().Origin;
							TyreRadiiCm[Corner] = Mesh->GetBounds().BoxExtent.Z;
						}
						break;
					}
				}
				break;
			}
		}
		// All four meshes contain vertices in car space. The tyre bounds locate the common hub.
		for (const auto& Entry : Parts)
		{
			FWheelPartBinding Binding = Entry.Value;
			if (Pivots[Binding.Corner].IsSet())
			{
				Binding.Pivot = Pivots[Binding.Corner].GetValue();
				Binding.TyreRadiusCm = TyreRadiiCm[Binding.Corner];
				Playback.Parts.Add(Entry.Key, Binding);
			}
		}
	}

	FQuat CaliperRotation(const FQuat& Body, const FQuat& Wheel)
	{
		// Wheel = body * steer about up * spin about the axle. Spin leaves the axle invariant.
		const FVector AxleInBody = Body.UnrotateVector(Wheel.GetRightVector());
		const double Steer = FMath::Atan2(-AxleInBody.X, AxleInBody.Y);
		return Body * FQuat(FVector::UpVector, Steer);
	}

	FQuat WheelRotation(const FQuat& Caliper, const FQuat& SpinA, const FQuat& SpinB,
		double Alpha, double SpeedMps, double TyreRadiusCm)
	{
		const FQuat Delta = SpinA.Inverse() * SpinB;
		// The right axis is unchanged by spin. This formula gives the same angle for q and -q.
		double Angle = FMath::Atan2(2.0 * Delta.Y * Delta.W, FMath::Square(Delta.W) - FMath::Square(Delta.Y));
		if (TyreRadiusCm > 0.0 && FMath::IsFinite(SpeedMps))
		{
			// At 60 Hz an unloaded or fast wheel can turn more than half a revolution per sample.
			// Use rolling speed to resolve opposite signs. A stopped or slow wheel can skid at speed.
			const double Expected = SpeedMps * 100.0 / (TyreRadiusCm * SimFrameHz);
			if (!FMath::IsNearlyZero(Angle) && Angle * Expected < 0.0)
			{
				const double OtherArc = Angle + FMath::Sign(Expected) * UE_DOUBLE_TWO_PI;
				if (FMath::Abs(OtherArc - Expected) < FMath::Abs(Angle - Expected))
				{
					Angle = OtherArc;
				}
			}
		}
		return (Caliper * SpinA * FQuat(FVector::RightVector, Alpha * Angle)).GetNormalized();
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
	if (Seed == 0)
	{
		// Not given: a different race at every launch (wall clock mixed with the cycle counter;
		// the seed only picks the race, the sim itself stays deterministic for a given seed).
		Seed = static_cast<uint64>(FDateTime::UtcNow().GetTicks()) ^ (FPlatformTime::Cycles64() * 0x9E3779B97F4A7C15ull);
		Seed = (Seed & 0x7FFFFFFFFFFFFFFFull) | 1ull;
	}
	uint32 Preset = DefaultPreset, Mixed = 1, FollowGap = 1, Laps = DefaultLaps;
	FParse::Value(FCommandLine::Get(), TEXT("SimAppPreset="), Preset);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppMixed="), Mixed);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppFollowGap="), FollowGap);
	FParse::Value(FCommandLine::Get(), TEXT("SimAppLaps="), Laps);
	PrerollSeconds = FMath::Max(0.0, PrerollSeconds);
	bNoHud = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoHud"));
	FString ScriptText;
	if (FParse::Value(FCommandLine::Get(), TEXT("SimAppScript="), ScriptText, false))
	{
		ScriptText.ParseIntoArray(Script, TEXT(";"), true);
		bScripted = Script.Num() > 0;
	}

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

	const FString Assets = SimAssetsDir();
	FSimRaceInputs Inputs;
	Inputs.Setup.preset = Preset;
	Inputs.Setup.mixed = Mixed;
	Inputs.Setup.follow_gap_dr = FollowGap;
	Inputs.Setup.follow_gap_geom = FollowGap;
	Inputs.Setup.seed = Seed;
	Inputs.Setup.arm = RaceArm;
	Inputs.Setup.total_laps = Laps;
	if (Laps < 1 || Laps > MaxLaps)
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP setup laps=%u out of range, clamped to [1, %u]"), Laps, MaxLaps);
		Laps = FMath::Clamp<uint32>(Laps, 1, MaxLaps);
		Inputs.Setup.total_laps = Laps;
	}
	TotalLaps = Laps;
    if (FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueWalls")) &&
        !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.venue.json"), Inputs.VenueJson))
    {
        Fail(TEXT("Cannot read experimental venue wall data"), 2);
        return;
    }
	if (!LoadUtf8(Assets / TEXT("tracks/aoyama_ring.track.json"), Inputs.TrackJson)
		|| !LoadUtf8(Assets / TEXT("vehicles/gt_proto_a.spec.json"), Inputs.SpecJson)
		|| !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.pit.json"), Inputs.PitJson))
	{
		Fail(FString::Printf(TEXT("cannot read assets under %s"), *Assets), 3);
		return;
	}

	FWheelPlayback& WheelPlayback = WheelPlaybackByGameMode.FindOrAdd(this);
	{
		TSharedPtr<FJsonObject> Spec;
		const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(UTF8_TO_TCHAR(Inputs.SpecJson.c_str()));
		const TSharedPtr<FJsonObject>* Mass = nullptr;
		if (FJsonSerializer::Deserialize(Reader, Spec) && Spec.IsValid() && Spec->TryGetObjectField(TEXT("mass"), Mass))
		{
			(*Mass)->TryGetNumberField(TEXT("cg_height"), CgHeightM);
			const TSharedPtr<FJsonObject>* Dimensions = nullptr;
			double WheelbaseM = 0.0;
			double FrontDistribution = 0.5;
			if (Spec->TryGetObjectField(TEXT("dimensions"), Dimensions)
				&& (*Dimensions)->TryGetNumberField(TEXT("wheelbase"), WheelbaseM)
				&& (*Mass)->TryGetNumberField(TEXT("distribution_front"), FrontDistribution))
			{
				// Sim hubs are measured from the CG. The meshes put the axles at +/- half the wheelbase.
				WheelPlayback.HubOffsetCm = (FrontDistribution - 0.5) * WheelbaseM * 100.0;
			}
		}
	}

	FindCarActors();
	for (const auto& Group : CarActors)
	{
		BindWheelParts(Group, WheelPlayback);
	}
	ApplyLiveries();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wheel parts=%d hub_offset_cm=%.2f"),
		WheelPlayback.Parts.Num(), WheelPlayback.HubOffsetCm);
	FlagFrame.Init(-1, SimMaxCars);
	FlagLaps.Init(0, SimMaxCars);
	LapsAtFinish.Init(0, SimMaxCars);
	for (TActorIterator<ACineCameraActor> It(GetWorld()); It; ++It)
	{
		Camera = *It;
		break;
	}
	bUseDirector = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoDirector"));
	{
		FString Which;
		bDirectorV0 = FParse::Value(FCommandLine::Get(), TEXT("SimAppDirector="), Which) && Which == TEXT("v0");
		if (bDirectorV0) { Director = MakeUnique<FRaceDirector>(); }
		else { Director = MakeUnique<FRaceDirectorV1>(); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_version=%s"), bDirectorV0 ? TEXT("v0") : TEXT("v1"));
	}
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppDirectorTest")))
	{
		int32 Failed = 0;
		for (const TPair<FString, bool>& T : RunDirectorSelfTest())
		{
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test name=%s pass=%d"), *T.Key, T.Value ? 1 : 0);
			Failed += T.Value ? 0 : 1;
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_test failed=%d"), Failed);
		FPlatformMisc::RequestExitWithStatus(false, Failed == 0 ? 0 : 4);
		return;
	}
	OffRun.Init(0, SimMaxCars);
	LastIncident.Init(INDEX_NONE, SimMaxCars);
	IncidentOpen.Init(false, SimMaxCars);
	LastRunState.Init(SIM_RUN_RUNNING, SimMaxCars);
	SlowRun.Init(0, SimMaxCars);
	RefLastBin.Init(INDEX_NONE, SimMaxCars);
	AirByCar.Init(0.0, SimMaxCars);
	if (bUseDirector && !SetupTrackAndRigs())
	{
		return; // Fail() already called
	}

	// A whole race must fit: about 70-85 s a lap here, so 120 s a lap plus 5 minutes for the field
	// to finish. Chunks are allocated as they fill, so a large capacity costs nothing until used.
	const double RaceSeconds = FMath::Max(MaxRaceSeconds, 120.0 * (TotalLaps + GridLineCrossings) + 300.0);
	const double RecordSeconds = RunSeconds > 0.0 ? RunSeconds + PrerollSeconds + 5.0 : RaceSeconds;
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

namespace
{
	// Per-car liveries (Phase 10, user request 2026-12-09): every car its own body and accent colour, so
	// a viewer can tell the 24 cars apart (the three models each carried one paint for all 8 of theirs).
	// sRGB, body then accent; neighbouring ids differ in hue.
	struct FLivery { FColor Body; FColor Accent; };
	const FLivery Liveries[] = {
		{FColor(0x1F, 0x4E, 0xB4), FColor(0xF2, 0xC2, 0x1B)}, {FColor(0xC8, 0x10, 0x2E), FColor(0xF5, 0xF5, 0xF5)},
		{FColor(0x0E, 0x8A, 0x6E), FColor(0x10, 0x10, 0x10)}, {FColor(0xF5, 0x82, 0x0A), FColor(0x1A, 0x2A, 0x5A)},
		{FColor(0xEE, 0xEE, 0xEA), FColor(0xC8, 0x10, 0x2E)}, {FColor(0x14, 0x14, 0x16), FColor(0xE8, 0xD2, 0x2A)},
		{FColor(0x6A, 0x2C, 0x91), FColor(0xF0, 0xF0, 0xF0)}, {FColor(0x9B, 0xC5, 0x3D), FColor(0x12, 0x12, 0x12)},
		{FColor(0x8C, 0x0F, 0x1E), FColor(0xD4, 0xAF, 0x37)}, {FColor(0x26, 0xA6, 0xD9), FColor(0xF5, 0x5A, 0x0A)},
		{FColor(0xF2, 0xD0, 0x1B), FColor(0x14, 0x30, 0x80)}, {FColor(0x3B, 0x3F, 0x46), FColor(0x2E, 0xD1, 0xC4)},
		{FColor(0xE0, 0x4A, 0x8F), FColor(0x1C, 0x1C, 0x1C)}, {FColor(0x0B, 0x2A, 0x5B), FColor(0xE0, 0x1B, 0x24)},
		{FColor(0x2F, 0x6B, 0x2F), FColor(0xF0, 0xE6, 0xC8)}, {FColor(0xB8, 0xBC, 0xC2), FColor(0x0A, 0x5C, 0xC8)},
		{FColor(0xD9, 0x5D, 0x1F), FColor(0xF2, 0xF2, 0xF2)}, {FColor(0x16, 0x8F, 0xA8), FColor(0xF2, 0xC2, 0x1B)},
		{FColor(0x5C, 0x1A, 0x1A), FColor(0xE8, 0xE8, 0xE8)}, {FColor(0x7F, 0xD1, 0x3B), FColor(0x5A, 0x1E, 0x8C)},
		{FColor(0xF4, 0xF1, 0xE6), FColor(0x0E, 0x8A, 0x6E)}, {FColor(0x2A, 0x2A, 0x6E), FColor(0xF5, 0x82, 0x0A)},
		{FColor(0xC9, 0xA2, 0x27), FColor(0x14, 0x14, 0x16)}, {FColor(0xA3, 0x1F, 0x6B), FColor(0x26, 0xA6, 0xD9)},
	};
	constexpr TCHAR LiveryParam[] = TEXT("BaseColorFactor"); // glTF-imported material instances

	void CopyPaintScalar(UMaterialInterface& Base, UMaterialInstanceDynamic& MID, FName Name, float Default)
	{
		Base.GetScalarParameterValue(FMaterialParameterInfo(Name), Default);
		MID.SetScalarParameterValue(Name, Default);
	}
}

void ARaceSpectatorGameMode::ApplyLiveries()
{
	if (FParse::Param(FCommandLine::Get(), TEXT("SimAppNoLivery")))
	{
		return;
	}
	HudModel->CarColors.Init(FLinearColor::Transparent, SimMaxCars);
	UMaterialInterface* NumberPaint = LoadObject<UMaterialInterface>(nullptr,
		TEXT("/Game/Spike/Materials/M_RaceNumber.M_RaceNumber"), nullptr, LOAD_NoWarn);
	int32 Painted = 0;
	int32 Numbered = 0;
	for (int32 Car = 0; Car < CarActors.Num(); ++Car)
	{
		const FLivery& L = Liveries[Car % UE_ARRAY_COUNT(Liveries)];
		const FLinearColor Body = FLinearColor::FromSRGBColor(L.Body);
		const FLinearColor Accent = FLinearColor::FromSRGBColor(L.Accent);
		HudModel->CarColors[Car] = Body;
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[Car])
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
			const bool bNumberBody = NumberPaint && Mesh->GetFName() == TEXT("body")
				&& Slots.ContainsByPredicate([](const FStaticMaterial& Slot)
				{
					return Slot.MaterialSlotName == TEXT("M_GridAccent");
				});
			for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
			{
				const FName Name = Slots[Slot].MaterialSlotName;
				const bool bBody = Name == TEXT("M_Body");
				if (!bBody && Name != TEXT("M_GridAccent"))
				{
					continue;
				}
				UMaterialInterface* Base = Comp->GetMaterial(Slot);
				if (!Base)
				{
					continue;
				}
				UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(bNumberBody ? NumberPaint : Base, Comp);
				Mid->SetVectorParameterValue(LiveryParam, bBody ? Body : Accent);
				// Suppress the grazing-angle Fresnel term on paint too: the
				// long-lens trackside camera blew out to white at distance
				// (docs/vehicle-visual-upgrade.md 3.1). No-op if the parent
				// glTF material has no SpecularFactor parameter.
				Mid->SetScalarParameterValue(TEXT("SpecularFactor"), 0.05f);
				if (bNumberBody)
				{
					CopyPaintScalar(*Base, *Mid, TEXT("MetallicFactor"), bBody ? 0.30f : 0.0f);
					CopyPaintScalar(*Base, *Mid, TEXT("RoughnessFactor"), bBody ? 0.29f : 0.31f);
					CopyPaintScalar(*Base, *Mid, TEXT("ClearCoatFactor"), bBody ? 0.45f : 0.40f);
					CopyPaintScalar(*Base, *Mid, TEXT("ClearCoatRoughnessFactor"), 0.0f);
					Mid->SetScalarParameterValue(TEXT("LiveryNumber"), Car + 1);
					Mid->SetVectorParameterValue(TEXT("LiveryTrim"), Accent);
					Numbered += bBody ? 1 : 0;
				}
				Comp->SetMaterial(Slot, Mid);
				++Painted;
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP liveries slots=%d numbered=%d"), Painted, Numbered);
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
			PC->SetViewTarget(bUseDirector && AppCam ? AppCam.Get() : Camera.Get());
			CameraRot = CameraHomeRot = Camera->GetActorRotation();
			if (UCineCameraComponent* Cine = Camera->GetCineCameraComponent())
			{
				CameraHomeFocal = Cine->CurrentFocalLength;
				Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
			}
			bViewTargetSet = true;
		}
	}
	if (!Hud && !bNoHud)
	{
		CreateHud();
		BindKeys();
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

	bWaiting = false;
	if (!bPaused)
	{
		PlaySeconds += DeltaSeconds * Speed;
	}
	const double LiveEdge = LiveEdgeSeconds();
	if (PlaySeconds > LiveEdge)
	{
		PlaySeconds = LiveEdge;
		if (!Worker->IsFinished() && !bPaused)
		{
			++StarvedFrames;
			bWaiting = true;
		}
	}
	RefreshPasses();
	ScanFlags();
	if (bUseDirector)
	{
		ScanIncidents();
	}
	ApplyPlayback(PlaySeconds);
	if (bUseDirector)
	{
		UpdateDirector(DeltaSeconds);
	}
	else
	{
		UpdateCamera(DeltaSeconds);
	}
	UpdateHud();

	if (bScripted)
	{
		RunScript(DeltaSeconds);
	}
	else if (RunSeconds > 0.0 && PlaySeconds >= RunSeconds - 1e-9)
	{
		FinishRun();
	}
}

double ARaceSpectatorGameMode::LiveEdgeSeconds() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	return Published > 0 ? static_cast<double>(Published - 1) / SimFrameHz : 0.0;
}

int64 ARaceSpectatorGameMode::ShownFrame() const
{
	const int64 Published = Recording ? Recording->NumPublished() : 0;
	if (Published == 0)
	{
		return -1;
	}
	// The frame at or just before the shown time (the HUD shows recorded values, not interpolated ones).
	return FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(PlaySeconds * SimFrameHz + 1e-6)), 0, Published - 1);
}

void ARaceSpectatorGameMode::TogglePause()
{
	bPaused = !bPaused;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op %s play_s=%.3f"), bPaused ? TEXT("pause") : TEXT("play"), PlaySeconds);
}

void ARaceSpectatorGameMode::SetSpeed(float NewSpeed)
{
	Speed = FMath::Clamp(NewSpeed, 0.5f, 8.f);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op speed=%.1f play_s=%.3f"), Speed, PlaySeconds);
}

void ARaceSpectatorGameMode::StepSpeed(int32 Dir)
{
	int32 Idx = 1;
	for (int32 I = 0; I < static_cast<int32>(UE_ARRAY_COUNT(Speeds)); ++I)
	{
		if (FMath::IsNearlyEqual(Speeds[I], Speed)) { Idx = I; }
	}
	SetSpeed(Speeds[FMath::Clamp(Idx + Dir, 0, static_cast<int32>(UE_ARRAY_COUNT(Speeds)) - 1)]);
}

void ARaceSpectatorGameMode::SeekSeconds(double Seconds)
{
	if (Phase != EPhase::Playing)
	{
		return;
	}
	PlaySeconds = FMath::Clamp(Seconds, 0.0, LiveEdgeSeconds());
	bJumpedSinceDirector = true;
	ApplyPlayback(PlaySeconds);
	UpdateHud();
}

void ARaceSpectatorGameMode::SkipSeconds(double Delta)
{
	SeekSeconds(PlaySeconds + Delta);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op skip=%+.0f play_s=%.3f"), Delta, PlaySeconds);
}

void ARaceSpectatorGameMode::GoLive()
{
	SeekSeconds(LiveEdgeSeconds());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op live play_s=%.3f"), PlaySeconds);
}

void ARaceSpectatorGameMode::NextPass()
{
	if (Phase != EPhase::Playing || Recording->NumPublished() == 0)
	{
		return;
	}
	RefreshPasses();
	const uint64 Tick0 = Recording->Get(0).SimTick;
	for (const SimPassEvent& P : PassCache)
	{
		const double PassSeconds = static_cast<double>(P.tick - Tick0) / SimFrameHz;
		if (PassSeconds > LiveEdgeSeconds())
		{
			break;
		}
		const int64 SwapFrame = OvertakeFrame(P);
		const double Target = FMath::Max(0.0, static_cast<double>(SwapFrame) / SimFrameHz - PassLeadSeconds);
		// Strictly after the shown time, so pressing again moves on to the following pass.
		// A pass is only listed once the frame of its tick is published, so it is always reachable.
		if (Target > PlaySeconds + 0.5)
		{
			FocusCar = static_cast<int32>(P.car);
			if (Director->IsManual())
			{
				Director->SetManual(FocusCar, Director->Shot().Kind, Target);
			}
			BannerText = P.opponent >= 0
				? FString::Printf(TEXT("PASS   #%u  ON  #%d"), P.car + 1, P.opponent + 1)
				: FString::Printf(TEXT("PASS   #%u"), P.car + 1);
			BannerUntilTick = P.tick + 3 * SimFrameHz;
			SeekSeconds(Target);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass tick=%llu car=%u opp=%d swap_frame=%lld play_s=%.3f"), P.tick, P.car, P.opponent, SwapFrame, PlaySeconds);
			return;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass none play_s=%.3f passes=%d"), PlaySeconds, PassCache.Num());
}

int64 ARaceSpectatorGameMode::OvertakeFrame(const SimPassEvent& P) const
{
	// The event is logged when the engagement is resolved, after the cars have swapped places.
	// The overtake on screen is the first frame of the last stretch in which the passing car is
	// ahead of the opponent (by (laps, s), the classification order), looking back up to 60 s.
	const int64 PassFrame = FMath::Clamp<int64>(static_cast<int64>(P.tick - Recording->Get(0).SimTick), 0, Recording->NumPublished() - 1);
	if (P.opponent < 0)
	{
		return PassFrame;
	}
	auto Ahead = [this, &P](int64 I)
	{
		const FSimFrame& F = Recording->Get(I);
		const SimCarStatus* Car = FindStatus(F, P.car);
		const SimCarStatus* Opp = FindStatus(F, static_cast<uint32>(P.opponent));
		return Car && Opp && AtOrPast(*Car, *Opp);
	};
	if (!Ahead(PassFrame))
	{
		return PassFrame;
	}
	const int64 Floor = FMath::Max<int64>(0, PassFrame - 60 * SimFrameHz);
	int64 I = PassFrame;
	while (I > Floor && Ahead(I - 1))
	{
		--I;
	}
	return I;
}

void ARaceSpectatorGameMode::RefreshPasses()
{
	if (Worker)
	{
		TArray<SimPassEvent> New;
		Worker->CopyPasses(PassCache.Num(), New);
		PassCache.Append(New);
		// Director view of each new pass: actual swap and the sim's completion, in race seconds.
		const uint64 Tick0 = Recording->NumPublished() > 0 ? Recording->Get(0).SimTick : 0;
		for (const SimPassEvent& P : New)
		{
			FDirectorPass D;
			D.SwapT = static_cast<double>(OvertakeFrame(P)) / SimFrameHz;
			D.DoneT = static_cast<double>(P.tick - Tick0) / SimFrameHz;
			D.Car = static_cast<int32>(P.car);
			D.Opp = P.opponent;
			DirPasses.Add(D);
			PassSeen.Add(0);
		}
	}
}

void ARaceSpectatorGameMode::ScanFlags()
{
	// Incremental and from the recording only: the result is a fact about the race; the HUD then
	// shows the part of it that has happened by the shown frame, so rewinding shows the same thing.
	const int64 Published = Recording->NumPublished();
	if (TotalLaps == 0)
	{
		ScannedFrames = Published;
		return;
	}
	for (; ScannedFrames < Published; ++ScannedFrames)
	{
		const FSimFrame& F = Recording->Get(ScannedFrames);
		if (LeaderFinishFrame >= 0)
		{
			// After the leader's finish every running car takes the flag at its next line crossing.
			for (uint32 I = 0; I < F.CarCount; ++I)
			{
				const SimCarStatus& S = F.Status[I];
				if (S.car < static_cast<uint32>(SimMaxCars) && FlagFrame[S.car] < 0
					&& S.run_state == SIM_RUN_RUNNING && S.laps > LapsAtFinish[S.car])
				{
					FlagFrame[S.car] = ScannedFrames;
					FlagLaps[S.car] = S.laps;
				}
			}
			continue;
		}
		bool bFinished = false;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			bFinished |= F.Status[I].laps >= TotalLaps + GridLineCrossings;
		}
		if (!bFinished)
		{
			continue;
		}
		LeaderFinishFrame = ScannedFrames;
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars)) { continue; }
			LapsAtFinish[S.car] = S.laps;
			if (S.laps >= TotalLaps + GridLineCrossings)
			{
				FlagFrame[S.car] = ScannedFrames;
				FlagLaps[S.car] = S.laps;
			}
		}
	}
}

void ARaceSpectatorGameMode::CreateHud()
{
	if (!GEngine || !GEngine->GameViewport)
	{
		return;
	}
	HudActions->TogglePause = [this]() { TogglePause(); };
	HudActions->SetSpeed = [this](float S) { SetSpeed(S); };
	HudActions->Skip = [this](double D) { SkipSeconds(D); };
	HudActions->SeekFraction = [this](float V) { SeekSeconds(static_cast<double>(V) * LiveEdgeSeconds()); };
	HudActions->GoLive = [this]() { GoLive(); };
	HudActions->NextPass = [this]() { NextPass(); };
	HudActions->SelectCar = [this](int32 Car) { SelectCar(Car); };
	HudActions->ToggleHelp = [this]() { ToggleHelp(); };
	SAssignNew(Hud, SRaceHud, HudModel, HudActions);
	GEngine->GameViewport->AddViewportWidgetContent(Hud.ToSharedRef(), 10);
	UpdateHud();
}

void ARaceSpectatorGameMode::BindKeys()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC)
	{
		return;
	}
	EnableInput(PC);
	if (!InputComponent)
	{
		return;
	}
	InputComponent->BindKey(EKeys::SpaceBar, IE_Pressed, this, &ARaceSpectatorGameMode::TogglePause);
	InputComponent->BindKey(FInputChord(EKeys::Left, false, false, false, false), IE_Pressed, this, &ARaceSpectatorGameMode::KeyBack10);
	InputComponent->BindKey(FInputChord(EKeys::Left, true, false, false, false), IE_Pressed, this, &ARaceSpectatorGameMode::KeyBack60);
	InputComponent->BindKey(EKeys::Right, IE_Pressed, this, &ARaceSpectatorGameMode::KeyFwd10);
	InputComponent->BindKey(EKeys::Up, IE_Pressed, this, &ARaceSpectatorGameMode::KeyFaster);
	InputComponent->BindKey(EKeys::Down, IE_Pressed, this, &ARaceSpectatorGameMode::KeySlower);
	InputComponent->BindKey(EKeys::Home, IE_Pressed, this, &ARaceSpectatorGameMode::KeyStart);
	InputComponent->BindKey(EKeys::L, IE_Pressed, this, &ARaceSpectatorGameMode::GoLive);
	InputComponent->BindKey(EKeys::N, IE_Pressed, this, &ARaceSpectatorGameMode::NextPass);
	InputComponent->BindKey(EKeys::Escape, IE_Pressed, this, &ARaceSpectatorGameMode::Quit);
	InputComponent->BindKey(EKeys::C, IE_Pressed, this, &ARaceSpectatorGameMode::KeyCamera);
	InputComponent->BindKey(EKeys::V, IE_Pressed, this, &ARaceSpectatorGameMode::KeyInspect);
	InputComponent->BindKey(EKeys::A, IE_Pressed, this, &ARaceSpectatorGameMode::KeyAuto);
	InputComponent->BindKey(EKeys::H, IE_Pressed, this, &ARaceSpectatorGameMode::ToggleHelp);
	InputComponent->BindKey(EKeys::Zero, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD0);
	InputComponent->BindKey(EKeys::One, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD1);
	InputComponent->BindKey(EKeys::Two, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD2);
	InputComponent->BindKey(EKeys::Three, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD3);
	InputComponent->BindKey(EKeys::Four, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD4);
	InputComponent->BindKey(EKeys::Five, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD5);
	InputComponent->BindKey(EKeys::Six, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD6);
	InputComponent->BindKey(EKeys::Seven, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD7);
	InputComponent->BindKey(EKeys::Eight, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD8);
	InputComponent->BindKey(EKeys::Nine, IE_Pressed, this, &ARaceSpectatorGameMode::KeyD9);

	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
}

void ARaceSpectatorGameMode::UpdateHud()
{
	FHudModel& M = *HudModel;
	const double Edge = LiveEdgeSeconds();
	M.Speed = Speed;
	M.bPaused = bPaused;
	M.bAtLive = Phase == EPhase::Playing && PlaySeconds >= Edge - 0.5;
	M.SeekFraction = Edge > 0.0 ? static_cast<float>(PlaySeconds / Edge) : 0.f;
	M.TimeText = FString::Printf(TEXT("%s / %s"), *Clock(PlaySeconds), *Clock(Edge));
	M.StateText = Phase == EPhase::Preroll ? FString(TEXT("LOADING"))
		: bPaused ? FString(TEXT("PAUSED"))
		: bWaiting ? FString(TEXT("WAITING"))
		: M.bAtLive ? FString(TEXT("LIVE"))
		: FString::Printf(TEXT("x%g"), Speed);

	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0)
	{
		M.NumRows = 0;
		M.Header = TEXT("RACE");
		M.Banner.Reset();
		return;
	}
	const FSimFrame& F = Recording->Get(FrameIdx);
	M.Banner = F.SimTick <= BannerUntilTick ? BannerText : FString();

	const SimCarStatus* Leader = F.ClassCount > 0 ? FindStatus(F, F.Classification[0]) : nullptr;
	const bool bFinal = LeaderFinishFrame >= 0 && FrameIdx >= LeaderFinishFrame;
	int32 Row = 0;
	if (!bFinal)
	{
		// Running order is the recorded classification, shown as is.
		const uint32 LeaderLap = Leader ? RacingLaps(Leader->laps) + 1 : 1;
		M.Header = TotalLaps > 0
			? FString::Printf(TEXT("LAP %u / %u"), FMath::Min(LeaderLap, TotalLaps), TotalLaps)
			: FString::Printf(TEXT("LAP %u"), LeaderLap);
		for (uint32 I = 0; I < F.ClassCount && Row < FHudModel::MaxRows; ++I)
		{
			const SimCarStatus* S = FindStatus(F, F.Classification[I]);
			if (!S)
			{
				continue;
			}
			FTowerRow& R = M.Rows[Row++];
			const bool bOut = S->run_state != SIM_RUN_RUNNING;
			const SimCarStatus* Ahead = I > 0 ? FindStatus(F, F.Classification[I - 1]) : nullptr;
			R.Pos = FString::Printf(TEXT("%u"), I + 1);
			R.Num = FString::Printf(TEXT("#%u"), S->car + 1);
			R.Gap = I == 0 ? FString(TEXT("LEADER")) : bOut ? FString()
				: GapText(TimeBehind(FrameIdx, F.Classification[0], *S), Leader ? LapsDown(*Leader, *S) : 0);
			R.Interval = I == 0 || bOut ? FString()
				: GapText(TimeBehind(FrameIdx, F.Classification[I - 1], *S), Ahead ? LapsDown(*Ahead, *S) : 0);
			R.State = bOut ? FString(TEXT("DNF"))
				: (S->pit_phase == SIM_PIT_IN_LANE || S->pit_phase == SIM_PIT_STATIONARY || S->pit_phase == SIM_PIT_RELEASED) ? FString(TEXT("PIT"))
				: FString();
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(S->laps));
			R.Car = static_cast<int32>(S->car);
			R.bFocus = static_cast<int32>(S->car) == FocusCar;
		}
	}
	else
	{
		// Final result: cars that have taken the flag by the shown frame, by laps then flag time;
		// then the cars still on their last lap in running order; then the retirements.
		M.Header = TEXT("FINAL RESULT");
		if (M.Banner.IsEmpty() && FrameIdx < LeaderFinishFrame + 5 * SimFrameHz)
		{
			M.Banner = TEXT("CHEQUERED FLAG");
		}
		uint32 LeaderLaps = 0;
		TArray<uint32> Flagged, Running, Out;
		for (uint32 I = 0; I < F.ClassCount; ++I)
		{
			const uint32 Car = F.Classification[I];
			const SimCarStatus* S = FindStatus(F, Car);
			if (!S || Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (FlagFrame[Car] >= 0 && FlagFrame[Car] <= FrameIdx) { Flagged.Add(Car); LeaderLaps = FMath::Max(LeaderLaps, FlagLaps[Car]); }
			else if (S->run_state == SIM_RUN_RUNNING) { Running.Add(Car); }
			else { Out.Add(Car); }
		}
		Flagged.StableSort([this](uint32 A, uint32 B)
		{
			return FlagLaps[A] != FlagLaps[B] ? FlagLaps[A] > FlagLaps[B] : FlagFrame[A] < FlagFrame[B];
		});
		int32 Pos = 0;
		uint32 Prev = 0;
		for (uint32 Car : Flagged)
		{
			if (Row >= FHudModel::MaxRows) { break; }
			FTowerRow& R = M.Rows[Row++];
			const int32 Down = static_cast<int32>(LeaderLaps) - static_cast<int32>(FlagLaps[Car]);
			R.Pos = FString::Printf(TEXT("%d"), ++Pos);
			R.Num = FString::Printf(TEXT("#%u"), Car + 1);
			R.Gap = Pos == 1 ? FString(TEXT("WINNER")) : GapText(static_cast<double>(FlagFrame[Car] - LeaderFinishFrame) / SimFrameHz, Down);
			R.Interval = Pos == 1 ? FString()
				: GapText(static_cast<double>(FlagFrame[Car] - FlagFrame[Prev]) / SimFrameHz, static_cast<int32>(FlagLaps[Prev]) - static_cast<int32>(FlagLaps[Car]));
			R.State = TEXT("FIN");
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(FlagLaps[Car]));
			R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			Prev = Car;
		}
		for (const TArray<uint32>* List : {&Running, &Out})
		{
			for (uint32 Car : *List)
			{
				if (Row >= FHudModel::MaxRows) { break; }
				const SimCarStatus* S = FindStatus(F, Car);
				FTowerRow& R = M.Rows[Row++];
				R.Pos = FString::Printf(TEXT("%d"), ++Pos);
				R.Num = FString::Printf(TEXT("#%u"), Car + 1);
				R.Gap = FString();
				R.Interval = FString();
				R.State = List == &Out ? FString(TEXT("DNF")) : FString();
				R.Lap = FString::Printf(TEXT("%u"), S ? RacingLaps(S->laps) : 0u);
				R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == FocusCar;
			}
		}
	}
	M.NumRows = Row;
}

double ARaceSpectatorGameMode::TimeBehind(int64 FrameIdx, uint32 AheadCar, const SimCarStatus& Car) const
{
	// Timing-loop gap from the recording: how long ago the car ahead was where this car is now
	// (first recorded frame in which its (laps, s) reached this car's). Display only.
	auto Reached = [this, AheadCar, &Car](int64 I)
	{
		const SimCarStatus* A = FindStatus(Recording->Get(I), AheadCar);
		return A && AtOrPast(*A, Car);
	};
	if (!Reached(FrameIdx))
	{
		return std::numeric_limits<double>::quiet_NaN();
	}
	if (Reached(0))
	{
		// From the grid the car ahead started past this point: no crossing to time yet, so use
		// the distance between them over this car's speed (first lap only).
		const SimCarStatus* A = FindStatus(Recording->Get(FrameIdx), AheadCar);
		if (!A || Track.Length <= 0.0)
		{
			return std::numeric_limits<double>::quiet_NaN();
		}
		const double D = (static_cast<double>(A->laps) - static_cast<double>(Car.laps)) * Track.Length + (A->s - Car.s);
		return D / FMath::Max(Car.speed_mps, 5.0);
	}
	int64 Lo = 0, Hi = FrameIdx; // Reached(Lo) false, Reached(Hi) true
	while (Hi - Lo > 1)
	{
		const int64 Mid = Lo + (Hi - Lo) / 2;
		(Reached(Mid) ? Hi : Lo) = Mid;
	}
	return static_cast<double>(FrameIdx - Hi) / SimFrameHz;
}

uint64 ARaceSpectatorGameMode::PoseHash() const
{
	// FNV-1a 64 over the applied car transforms (location then rotation, as doubles).
	uint64 H = 0xcbf29ce484222325ull;
	auto Mix = [&H](double V)
	{
		const uint8* B = reinterpret_cast<const uint8*>(&V);
		for (int32 I = 0; I < 8; ++I) { H ^= B[I]; H *= 0x100000001b3ull; }
	};
	for (const FTransform& T : CarTransforms)
	{
		const FVector L = T.GetLocation();
		const FQuat Q = T.GetRotation();
		Mix(L.X); Mix(L.Y); Mix(L.Z); Mix(Q.X); Mix(Q.Y); Mix(Q.Z); Mix(Q.W);
	}
	return H;
}

void ARaceSpectatorGameMode::RunScript(float DeltaSeconds)
{
	// Operations, one per frame, separated by ';':
	//   wait:S (wall seconds)  waitframes:N (until N frames are computed)  pause  play  speed:X
	//   skip:S  seek:S  live  nextpass  shot:NAME  pose:LABEL  key:NAME[+shift]  quit
	const double Now = FPlatformTime::Seconds();
	if (Now < ScriptWaitUntil || Phase != EPhase::Playing)
	{
		return;
	}
	if (PendingRelease.IsValid())
	{
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			if (PendingRelease.IsValid()) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(PendingRelease, IE_Released, 0.f)); }
			if (bShiftHeld) { PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Released, 0.f)); }
		}
		PendingRelease = FKey();
		bShiftHeld = false;
		return;
	}
	if (ScriptPos >= Script.Num())
	{
		Quit();
		return;
	}
	FString Op, Arg;
	if (!Script[ScriptPos].Split(TEXT(":"), &Op, &Arg))
	{
		Op = Script[ScriptPos];
	}
	Op.TrimStartAndEndInline();
	Arg.TrimStartAndEndInline();
	if (Op == TEXT("waitframes"))
	{
		if (Recording->NumPublished() < FCString::Atoi64(*Arg) && !Worker->IsFinished())
		{
			return;
		}
	}
	else if (Op == TEXT("waitplay"))
	{
		if (PlaySeconds < FCString::Atod(*Arg) && !(Worker->IsFinished() && PlaySeconds >= LiveEdgeSeconds()))
		{
			return;
		}
	}
	else if (Op == TEXT("wait")) { ScriptWaitUntil = Now + FCString::Atod(*Arg); }
	else if (Op == TEXT("pause")) { if (!bPaused) { TogglePause(); } }
	else if (Op == TEXT("play")) { if (bPaused) { TogglePause(); } }
	else if (Op == TEXT("speed")) { SetSpeed(FCString::Atof(*Arg)); }
	else if (Op == TEXT("skip")) { SkipSeconds(FCString::Atod(*Arg)); }
	else if (Op == TEXT("seek")) { SeekSeconds(FCString::Atod(*Arg)); UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seek play_s=%.3f"), PlaySeconds); }
	else if (Op == TEXT("seekfinish"))
	{
		// Relative to the leader's chequered flag (needs the frames to be computed already).
		if (LeaderFinishFrame >= 0) { SeekSeconds(static_cast<double>(LeaderFinishFrame) / SimFrameHz + FCString::Atod(*Arg)); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op seekfinish play_s=%.3f finish_frame=%lld"), PlaySeconds, LeaderFinishFrame);
	}
	else if (Op == TEXT("live")) { GoLive(); }
	else if (Op == TEXT("select")) { SelectCar(FCString::Atoi(*Arg) - 1); }
	else if (Op == TEXT("nextpass")) { NextPass(); }
	else if (Op == TEXT("key"))
	{
		// Through the player controller's input stack, so the key bindings themselves are exercised.
		const bool bShift = Arg.EndsWith(TEXT("+shift"));
		const FKey Key(*Arg.Replace(TEXT("+shift"), TEXT("")));
		if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
		{
			// Shift goes down a frame before the key and everything is released at the next step,
			// as with a real keyboard (a chord reads the modifier state when the key is processed).
			if (bShift && !bShiftHeld)
			{
				PC->InputKey(FInputKeyEventArgs::CreateSimulated(EKeys::LeftShift, IE_Pressed, 1.f));
				bShiftHeld = true;
				return; // same step again next frame
			}
			PC->InputKey(FInputKeyEventArgs::CreateSimulated(Key, IE_Pressed, 1.f));
			PendingRelease = Key;
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op key=%s"), *Arg);
		ScriptWaitUntil = Now + 0.3; // let the player input run before the next operation
	}
	else if (Op == TEXT("shot"))
	{
		const FString Path = FPaths::ConvertRelativePathToFull(
			FPaths::Combine(SimOutDir(), FString::Printf(TEXT("m3_%s.png"), *Arg)));
		FScreenshotRequest::RequestScreenshot(Path, true, false);
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op shot=%s play_s=%.3f frame=%lld"), *Path, PlaySeconds, ShownFrame());
		ScriptWaitUntil = Now + 0.5; // the request is served at the end of a later frame
	}
	else if (Op == TEXT("pose"))
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pose label=%s play_s=%.6f frame=%lld hash=0x%016llx"), *Arg, PlaySeconds, ShownFrame(), PoseHash());
	}
	else if (Op == TEXT("quit")) { Quit(); return; }
	else
	{
		UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP script unknown op '%s'"), *Script[ScriptPos]);
	}
	++ScriptPos;
}

void ARaceSpectatorGameMode::Quit()
{
	if (Phase == EPhase::Playing)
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
	const FWheelPlayback* WheelPlayback = WheelPlaybackByGameMode.Find(this);

	const int32 Cars = FMath::Min<int32>(static_cast<int32>(A.CarCount), CarActors.Num());
	for (int32 C = 0; C < Cars; ++C)
	{
		const FTransform TA = CarTransform(A.Body[C], CgHeightM);
		const FTransform TB = CarTransform(B.Body[C], CgHeightM);
		const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha);
		const FQuat Rot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
		CarTransforms[C] = FTransform(Rot, Loc);
		const bool bWithdrawn = A.Status[C].run_state == SIM_RUN_WITHDRAWN;
		struct FWheelVisualPose
		{
			FVector Hub;
			FQuat Wheel;
			FQuat Caliper;
		};
		TOptional<FWheelVisualPose> WheelPoses[WheelsPerCar];
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
		{
			if (AActor* Actor = Weak.Get())
			{
				FVector PartLoc = Loc;
				FQuat PartRot = Rot;
				const FWheelPartBinding* Binding = WheelPlayback ? WheelPlayback->Parts.Find(Weak) : nullptr;
				if (Binding)
				{
					TOptional<FWheelVisualPose>& Pose = WheelPoses[Binding->Corner];
					if (!Pose.IsSet())
					{
						const int32 WheelIndex = C * WheelsPerCar + Binding->Corner;
						const SimPose& WA = A.Wheel[WheelIndex];
						const SimPose& WB = B.Wheel[WheelIndex];
						const FQuat WheelA = SimCoords::ToUeRotation(WA.orientation);
						const FQuat WheelB = SimCoords::ToUeRotation(WB.orientation);
						const FQuat BodyA = TA.GetRotation();
						const FQuat BodyB = TB.GetRotation();
						const FQuat CaliperA = CaliperRotation(BodyA, WheelA);
						const FQuat CaliperB = CaliperRotation(BodyB, WheelB);
						const FQuat Caliper = FQuat::Slerp(CaliperA, CaliperB, Alpha);
						const double SpeedMps = (A.Status[C].speed_mps + B.Status[C].speed_mps) * 0.5;
						const FVector HubA = SimCoords::ToUeLocation(WA.position) + BodyA.GetForwardVector() * WheelPlayback->HubOffsetCm;
						const FVector HubB = SimCoords::ToUeLocation(WB.position) + BodyB.GetForwardVector() * WheelPlayback->HubOffsetCm;
						Pose = FWheelVisualPose{
							FMath::Lerp(HubA, HubB, Alpha),
							WheelRotation(Caliper, CaliperA.Inverse() * WheelA, CaliperB.Inverse() * WheelB,
								Alpha, SpeedMps, Binding->TyreRadiusCm),
							Caliper};
					}
					const FWheelVisualPose& Visual = Pose.GetValue();
					PartRot = Binding->Part == EWheelPart::Caliper ? Visual.Caliper : Visual.Wheel;
					PartLoc = Visual.Hub - PartRot.RotateVector(Binding->Pivot * Actor->GetActorScale3D());
				}
				Actor->SetActorLocationAndRotation(PartLoc, PartRot, false, nullptr, ETeleportType::TeleportPhysics);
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
	const FVector RigPos = Camera->GetActorLocation();
	int32 Best = INDEX_NONE;
	double BestDist = CameraFollowRangeCm;
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		const double D = FVector::Dist(RigPos, CarTransforms[C].GetLocation());
		if (D < BestDist)
		{
			BestDist = D;
			Best = C;
		}
	}
	// No car in range: ease back to the level's framing (the grid / start-finish straight).
	const FRotator Desired = Best == INDEX_NONE
		? CameraHomeRot
		: (CarTransforms[Best].GetLocation() + FVector(0.0, 0.0, 80.0) - RigPos).Rotation();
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
	// Without -SimAppSeconds (scripted or interactive runs) every computed frame is hashed.
	const int64 HashFrames = RunSeconds > 0.0
		? FMath::Min<int64>(static_cast<int64>(FMath::RoundToDouble(RunSeconds * SimFrameHz)) + 1, Recording->NumPublished())
		: Recording->NumPublished();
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
				if (F.Status[C].laps >= TotalLaps + GridLineCrossings) { FinishFrame = I; break; }
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP finish_frame=%lld hud_finish_frame=%lld"), FinishFrame, LeaderFinishFrame);
	if (bUseDirector)
	{
		int32 SwapPlayed = 0, SwapSeen = 0, DonePlayed = 0, DoneSeen = 0;
		for (int32 I = 0; I < PassSeen.Num(); ++I)
		{
			const uint8 B = PassSeen[I];
			SwapPlayed += (B & 1) ? 1 : 0; SwapSeen += (B & 2) ? 1 : 0;
			DonePlayed += (B & 4) ? 1 : 0; DoneSeen += (B & 8) ? 1 : 0;
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP pass_cover car=%d opp=%d swap_t=%.2f done_t=%.2f swap_played=%d swap_seen=%d done_played=%d done_seen=%d"),
				DirPasses[I].Car, DirPasses[I].Opp, DirPasses[I].SwapT, DirPasses[I].DoneT, (B & 1) ? 1 : 0, (B & 2) ? 1 : 0, (B & 4) ? 1 : 0, (B & 8) ? 1 : 0);
		}
		{
			int32 DistinctCars = 0;
			for (double A : AirByCar) { DistinctCars += A >= 3.0 ? 1 : 0; }
			int32 Seen = 0;
			for (uint8 B : IncidentSeen) { Seen += B ? 1 : 0; }
			int32 ByKind[5] = {0, 0, 0, 0, 0};
			for (const FDirectorIncident& E : Incidents) { ++ByKind[E.bMinor ? 4 : FMath::Min<int32>(E.Kind, 3)]; }
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_kinds off=%d spin=%d slow=%d retired=%d minor_off=%d ref_ready_t=%.1f"),
				ByKind[0], ByKind[1], ByKind[2], ByKind[3], ByKind[4], RefReadyT);
			const double Race = FMath::Max(AirRace, 1e-9);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director_air version=%s race_s=%.1f battle_avail=%.3f air_battle=%.3f air_leader=%.3f air_onboard=%.3f distinct_cars=%d pingpong=%d mean_shot_s=%.2f wide_shots=%d wide_early=%d incidents=%d incident_seen=%d"),
				bDirectorV0 ? TEXT("v0") : TEXT("v1"), AirRace, AirBattleAvail / Race, AirBattle / Race, AirLeader / Race, AirOnboard / Race,
				DistinctCars, AirPingPong, AirShots > 0 ? AirShotSum / AirShots : 0.0, AirWide, AirWideEarly, Incidents.Num(), Seen);
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP director cuts=%d short_cuts=%d shortest_cut_shot_s=%.2f longest_shot_s=%.2f pass_swap_seen=%d/%d pass_done_seen=%d/%d"),
			CutsCounted, CutsShort, CutsCounted > 0 ? ShortestCutShot : 0.0, LongestShot, SwapSeen, SwapPlayed, DoneSeen, DonePlayed);
	}
	{
		FString Flags;
		for (int32 C = 0; C < SimMaxCars; ++C)
		{
			Flags += FString::Printf(TEXT("%s%lld"), C ? TEXT(",") : TEXT(""), FlagFrame[C]);
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP flag_frames=%s"), *Flags);
	}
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
	if (!FApp::IsUnattended())
	{
		// A double-clicked package has no console: say why it is closing and where the log is.
		FMessageDialog::Open(EAppMsgType::Ok, FText::FromString(FString::Printf(
			TEXT("Race Spectator cannot start:\n%s\n\nLog: %s"), *What,
			*FPaths::ConvertRelativePathToFull(FPaths::ProjectLogDir()))));
	}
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
	WheelPlaybackByGameMode.Remove(this);
	if (Hud && GEngine && GEngine->GameViewport)
	{
		GEngine->GameViewport->RemoveViewportWidgetContent(Hud.ToSharedRef());
	}
	Hud.Reset();
	ShutdownWorker();
	Worker.Reset();
	Recording.Reset(); // after the join: nothing reads or writes it any more
	Super::EndPlay(EndPlayReason);
}

// --- M4: track, camera rigs and the director --------------------------------------------

namespace
{
	constexpr float TracksideFrameWidthM = 16.f; // long lens: hold about this much road width on the car
	constexpr float ChaseFocal = 28.f;
	constexpr float OnboardFocal = 16.f;
	constexpr double MaxVisibleM = 600.0;
	constexpr double MinCarScreenShare = 0.02; // a 4.7 m car must span at least 2 % of the frame width
}

bool ARaceSpectatorGameMode::SetupTrackAndRigs()
{
	const FString Assets = SimAssetsDir();
	FString Error;
	if (!Track.Load(Assets / TEXT("tracks/aoyama_ring.frames.json"), Error) || !SpawnTrackMesh(GetWorld(), Track, Error))
	{
		Fail(FString::Printf(TEXT("track: %s"), *Error), 3);
		return false;
	}

	FString Text;
	TSharedPtr<FJsonObject> Root;
	const FString RigPath = Assets / TEXT("tracks/aoyama_ring.cameras.json");
	if (!FFileHelper::LoadFileToString(Text, *RigPath)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid())
	{
		Fail(FString::Printf(TEXT("cannot read %s"), *RigPath), 3);
		return false;
	}
	for (const TSharedPtr<FJsonValue>& V : Root->GetArrayField(TEXT("cameras")))
	{
		const TSharedPtr<FJsonObject>& C = V->AsObject();
		const double S = C->GetNumberField(TEXT("s"));
		RigS.Add(S);
		RigLoc.Add(Track.ToUe(S, C->GetNumberField(TEXT("t")), C->GetNumberField(TEXT("height"))));
	}
	Director->SetRigs(RigS, Track.Length);

	FActorSpawnParameters Params;
	Params.Name = TEXT("AppCam");
	AppCam = GetWorld()->SpawnActor<ACineCameraActor>(ACineCameraActor::StaticClass(), FTransform::Identity, Params);
	if (!AppCam)
	{
		Fail(TEXT("cannot spawn the app camera"), 3);
		return false;
	}
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
		Cine->Filmback.SensorWidth = 23.76f;  // 16:9 so the frame is the viewport, no letterbox
		Cine->Filmback.SensorHeight = 13.365f;
		Cine->LensSettings.MinFocalLength = 10.f;
		Cine->LensSettings.MaxFocalLength = 1200.f;
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP rigs=%d lap_m=%.1f"), RigS.Num(), Track.Length);
	return true;
}

void ARaceSpectatorGameMode::BuildDirectorInput(int64 FrameIdx, FDirectorInput& Out)
{
	const FSimFrame& F = Recording->Get(FrameIdx);
	Out.T = PlaySeconds;
	Out.CarS.Init(0.0, SimMaxCars);
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		if (F.Status[I].car < static_cast<uint32>(SimMaxCars)) { Out.CarS[F.Status[I].car] = F.Status[I].s; }
	}
	for (uint32 I = 0; I < F.ClassCount; ++I)
	{
		const uint32 Car = F.Classification[I];
		const SimCarStatus* S = FindStatus(F, Car);
		Out.Order.Add(static_cast<int32>(Car));
		Out.RunningByPos.Add(S && S->run_state == SIM_RUN_RUNNING);
		Out.IntervalByPos.Add(I > 0 && S ? TimeBehind(FrameIdx, F.Classification[I - 1], *S) : std::numeric_limits<double>::quiet_NaN());
		Out.PitPhaseByPos.Add(S ? static_cast<uint8>(S->pit_phase) : 0);
		Out.RunStateByPos.Add(S ? static_cast<uint8>(S->run_state) : 0);
		if (!bDirectorV0)
		{
			// The same pair 5 s earlier (v1 closing rate).
			const int64 Ago = FrameIdx - 5 * SimFrameHz;
			const SimCarStatus* SA = Ago >= 0 ? FindStatus(Recording->Get(Ago), Car) : nullptr;
			Out.IntervalAgoByPos.Add(I > 0 && SA ? TimeBehind(Ago, F.Classification[I - 1], *SA) : std::numeric_limits<double>::quiet_NaN());
		}
	}
	Out.Passes = DirPasses;
	Out.Incidents = Incidents;
	Out.GreenT = FMath::Max(GreenT, 0.0);
}

void ARaceSpectatorGameMode::ScanIncidents()
{
	// Director v1: incidents found in the recording, frame by frame as it is published (the same
	// for every playback, so seeking shows the same facts). Read-only.
	if (Track.Stations.Num() < 2)
	{
		return;
	}
	if (RefBins.Num() == 0)
	{
		RefBins.SetNum(FMath::Max(1, FMath::CeilToInt32(Track.Length / RefBinM)));
	}
	const int64 Published = Recording->NumPublished();
	for (; IncidentScanned < Published; ++IncidentScanned)
	{
		const FSimFrame& F = Recording->Get(IncidentScanned);
		const double T = static_cast<double>(IncidentScanned) / SimFrameHz;
		const int32 N = FMath::Min<int32>(static_cast<int32>(F.CarCount), SimMaxCars);
		if (GreenT < 0.0)
		{
			for (int32 C = 0; C < N; ++C)
			{
				if (F.Status[C].speed_mps > 1.0) { GreenT = T; break; }
			}
			if (GreenT < 0.0) { continue; }
		}
		for (int32 C = 0; C < N; ++C)
		{
			const SimCarStatus& S = F.Status[C];
			const uint32 Car = S.car;
			if (Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (S.run_state != SIM_RUN_RUNNING)
			{
				if (LastRunState[Car] == SIM_RUN_RUNNING)
				{
					Incidents.Add({T, T + 8.0, static_cast<int32>(Car), 3});
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=retired"), T, Car);
				}
				LastRunState[Car] = S.run_state;
				IncidentOpen[Car] = false;
				continue;
			}
			LastRunState[Car] = S.run_state;
			const FTrackStation St = Track.At(S.s);
			// The normal speed at this place: median of every car's entry speed into this 10 m bin
			// (64-sample ring, forward scan only, so the same recording gives the same answer).
			const int32 Bin = FMath::Clamp(static_cast<int32>(FMath::Fmod(FMath::Fmod(S.s, Track.Length) + Track.Length, Track.Length) / RefBinM), 0, RefBins.Num() - 1);
			const bool bRacing = S.pit_phase == SIM_PIT_RACING;
			if (bRacing && Bin != RefLastBin[Car])
			{
				FRefBin& RB = RefBins[Bin];
				if (RB.Samples.Num() < 64) { RB.Samples.Add(S.speed_mps); }
				else { RB.Samples[RB.Next] = S.speed_mps; }
				RB.Next = (RB.Next + 1) % 64;
				++RB.Count;
				TArray<double> Sorted = RB.Samples;
				Sorted.Sort();
				RB.Median = Sorted[Sorted.Num() / 2];
				if (RB.Count == 24) { ++RefBinsReady; }
				if (RefBinsReady == RefBins.Num() && RefReadyT < 0.0)
				{
					RefReadyT = T;
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident_ref ready_t=%.2f bins=%d"), T, RefBins.Num());
				}
			}
			RefLastBin[Car] = Bin;
			const FRefBin& Ref = RefBins[Bin];
			const bool bRef = Ref.Count >= 24 && Ref.Median > 1.0;
			const double Width = S.t > 0.0 ? St.WidthLeft : St.WidthRight;
			OffRun[Car] = FMath::Abs(S.t) > Width + 1.0 ? OffRun[Car] + 1 : 0;
			const bool bOff = OffRun[Car] >= SimFrameHz / 2;
			// Heading against the track direction (sim frame: body +X is forward).
			const FVector3d Tan = (Track.At(S.s + 0.5).Pos - Track.At(S.s - 0.5).Pos).GetSafeNormal();
			const SimPose& P = F.Body[Car];
			const FQuat4d Q(P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3]);
			const FVector3d Fwd = Q.RotateVector(FVector3d(1.0, 0.0, 0.0));
			const double Yaw = FMath::Atan2(FVector3d::DotProduct(Fwd, St.Lateral), FVector3d::DotProduct(Fwd, Tan));
			const bool bSpin = FMath::Abs(Yaw) > 0.8;
			const bool bSlowNow = T >= GreenT + 20.0 && bRacing && bRef && S.speed_mps < 0.6 * Ref.Median;
			SlowRun[Car] = bSlowNow ? SlowRun[Car] + 1 : 0;
			const bool bSlow = SlowRun[Car] >= SimFrameHz;
			const bool bOffSlow = bRef && S.speed_mps < 0.8 * Ref.Median;
			const bool bActive = bOff || bSpin || bSlow;
			if (bActive && !IncidentOpen[Car])
			{
				const uint8 Kind = bSpin ? 1 : bSlow ? 2 : 0;
				const bool bMinor = Kind == 0 && !bOffSlow;
				const int32 Last = LastIncident[Car];
				if (Last != INDEX_NONE && Incidents[Last].Kind != 3 && T - Incidents[Last].EndT <= 10.0)
				{
					Incidents[Last].EndT = T; // the same incident continues
					if (!bMinor && Incidents[Last].bMinor)
					{
						Incidents[Last].bMinor = false;
						Incidents[Last].Kind = Kind;
					}
				}
				else
				{
					const double Start = Kind == 0 ? T - 0.5 : Kind == 2 ? T - 1.0 : T;
					FDirectorIncident E{Start, T, static_cast<int32>(Car), Kind};
					E.bMinor = bMinor;
					LastIncident[Car] = Incidents.Add(E);
					static const TCHAR* Kinds[] = {TEXT("off"), TEXT("spin"), TEXT("slow")};
					UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP incident t=%.2f car=%u kind=%s minor=%d"), Start, Car, Kinds[Kind], bMinor ? 1 : 0);
				}
			}
			if (bActive && LastIncident[Car] != INDEX_NONE)
			{
				Incidents[LastIncident[Car]].EndT = T;
			}
			IncidentOpen[Car] = bActive;
		}
	}
	IncidentSeen.SetNumZeroed(Incidents.Num());
}

void ARaceSpectatorGameMode::AccumulateAir(const FDirectorInput& In, bool bNewShot, bool bCounted)
{
	// Evidence for docs/director-v1.md rows A5-A11, measured independently of the director's own
	// labels, from green to the leader's chequered flag, in race time while playing.
	const FShot& Shot = Director->Shot();
	if (bNewShot && bCounted && !Shot.Story.IsEmpty())
	{
		const double* SE = AirStoryEnd.Find(Shot.Story);
		const double* CE = AirCarEnd.Find(Shot.Car);
		const bool bBack = (SE && In.T - *SE < 10.0) || (CE && In.T - *CE < 10.0);
		AirPingPong += bBack && !Shot.bUrgent && Director->Previous().Story != Shot.Story ? 1 : 0;
	}
	if (bNewShot && bCounted)
	{
		const FShot& P = Director->Previous();
		if (P.Story != Shot.Story)
		{
			AirStoryEnd.Add(P.Story, In.T);
			AirCarEnd.Add(P.Car, In.T);
		}
		AirShotSum += Shot.StartT - P.StartT;
		++AirShots;
	}
	if (bNewShot && Shot.bWide)
	{
		++AirWide;
		AirWideEarly += GreenT >= 0.0 && In.T <= GreenT + 25.0 ? 1 : 0;
	}
	const double Dt = static_cast<double>(GetWorld()->GetDeltaSeconds()) * (bPaused ? 0.0 : Speed);
	const bool bRacing = GreenT >= 0.0 && In.T >= GreenT && (LeaderFinishFrame < 0 || In.T * SimFrameHz < LeaderFinishFrame);
	if (Dt <= 0.0 || !bRacing || Director->IsManual())
	{
		return;
	}
	AirRace += Dt;
	TArray<double> Ahead, Behind;
	Ahead.Init(NAN, SimMaxCars);
	Behind.Init(NAN, SimMaxCars);
	bool bAvail = false;
	for (int32 Pos = 1; Pos < In.Order.Num(); ++Pos)
	{
		const double G = In.IntervalByPos[Pos];
		if (!In.RunningByPos[Pos] || !In.RunningByPos[Pos - 1]) { continue; }
		Ahead[In.Order[Pos]] = G;
		Behind[In.Order[Pos - 1]] = G;
		bAvail |= FMath::IsFinite(G) && G < 1.0;
	}
	auto Close = [&](int32 Car)
	{
		return Car >= 0 && Car < SimMaxCars && ((FMath::IsFinite(Ahead[Car]) && Ahead[Car] < 1.0) || (FMath::IsFinite(Behind[Car]) && Behind[Car] < 1.0));
	};
	bool bPassWin = false;
	for (const FDirectorPass& P : DirPasses)
	{
		const bool bOpen = (In.T >= P.SwapT - 4.0 && In.T <= P.SwapT + 2.0) || FMath::Abs(In.T - P.DoneT) <= 2.0;
		bPassWin |= bOpen && (Shot.Car == P.Car || Shot.Car == P.Opp || Shot.Car2 == P.Car || Shot.Car2 == P.Opp);
	}
	const bool bBattle = Close(Shot.Car) || Close(Shot.Car2) || bPassWin;
	AirBattleAvail += bAvail ? Dt : 0.0;
	AirBattle += bBattle ? Dt : 0.0;
	AirLeader += In.Order.Num() > 0 && Shot.Car == In.Order[0] && !bBattle ? Dt : 0.0;
	AirOnboard += Shot.Kind == ECamKind::Onboard ? Dt : 0.0;
	if (AirByCar.IsValidIndex(Shot.Car)) { AirByCar[Shot.Car] += Dt; }
	for (int32 I = 0; I < Incidents.Num() && I < IncidentSeen.Num(); ++I)
	{
		IncidentSeen[I] |= Shot.Car == Incidents[I].Car && FMath::Abs(In.T - Incidents[I].StartT) <= 3.0 ? 1 : 0;
	}
}

void ARaceSpectatorGameMode::UpdateDirector(float DeltaSeconds)
{
	const int64 FrameIdx = ShownFrame();
	if (FrameIdx < 0 || !AppCam)
	{
		return;
	}
	if (!DigitBuffer.IsEmpty() && FPlatformTime::Seconds() > DigitDeadline)
	{
		const int32 Num = FCString::Atoi(*DigitBuffer);
		DigitBuffer.Reset();
		if (Num >= 1 && Num <= SimMaxCars) { SelectCar(Num - 1); }
	}

	FDirectorInput In;
	BuildDirectorInput(FrameIdx, In);
	In.bJumped = bJumpedSinceDirector;
	bJumpedSinceDirector = false;
	const FShot Before = Director->Shot();
	const bool bCut = Director->Update(In);
	const FShot& Now = Director->Shot();
	if (bCut && Director->LastCutCounted())
	{
		const double Len = Now.StartT - Director->Previous().StartT;
		++CutsCounted;
		CutsShort += Len < FRaceDirector::MinShotS - 1e-9 ? 1 : 0;
		ShortestCutShot = FMath::Min(ShortestCutShot, Len);
		LongestShot = FMath::Max(LongestShot, Len);
	}
	const bool bNewShot = !bHasAppliedShot || Now.StartT != AppliedShot.StartT || Now.Car != AppliedShot.Car
		|| Now.Kind != AppliedShot.Kind || Now.Cam != AppliedShot.Cam;
	if (bNewShot)
	{
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP cut t=%.2f kind=%s car=%d rig=%d reason=\"%s\" counted=%d prev_len=%.2f story=%s score=%.1f wide=%d car2=%d urgent=%d"),
			PlaySeconds, CamKindName(Now.Kind), Now.Car, Now.Cam, *Now.Reason, bCut && Director->LastCutCounted() ? 1 : 0,
			bHasAppliedShot ? Now.StartT - AppliedShot.StartT : 0.0, *Now.Story, Now.Score, Now.bWide ? 1 : 0, Now.Car2, Now.bUrgent ? 1 : 0);
	}
	AccumulateAir(In, bNewShot, bCut && Director->LastCutCounted());
	AimCamera(DeltaSeconds, bNewShot);
	AppliedShot = Now;
	bHasAppliedShot = true;
	FocusCar = Now.Car;
	TrackPassVisibility();
}

void ARaceSpectatorGameMode::AimCamera(float DeltaSeconds, bool bSnap)
{
	const FShot& Shot = Director->Shot();
	if (!CarTransforms.IsValidIndex(Shot.Car))
	{
		return;
	}
	const FTransform& Car = CarTransforms[Shot.Car];
	const FVector CarLoc = Car.GetLocation();
	// v1: a second car in frame (the centre between them, the frame wide enough for both).
	const bool bTwo = Shot.Kind == ECamKind::Trackside && CarTransforms.IsValidIndex(Shot.Car2);
	const FVector AimLoc = bTwo ? 0.5 * (CarLoc + CarTransforms[Shot.Car2].GetLocation()) : CarLoc;
	double FrameW = TracksideFrameWidthM * (Shot.bWide ? 3.5 : 1.0);
	if (bTwo)
	{
		FrameW = FMath::Max(FrameW, FVector::Dist(CarLoc, CarTransforms[Shot.Car2].GetLocation()) / 100.0 + 20.0);
	}
	const FQuat CarRot = Car.GetRotation();
	const FVector Fwd = CarRot.GetForwardVector();
	const FVector FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
	// Smoothing runs on race time so a fast-forward does not drag the camera behind.
	const float Dt = static_cast<float>(DeltaSeconds * (bPaused ? 0.0 : Speed));

	FVector WantLoc = CamLoc;
	FRotator WantRot = CamRot;
	float WantFocal = CamFocal;
	switch (Shot.Kind)
	{
	case ECamKind::Trackside:
	{
		const int32 Rig = RigLoc.IsValidIndex(Shot.Cam) ? Shot.Cam : 0;
		WantLoc = RigLoc.IsValidIndex(Rig) ? RigLoc[Rig] : CarLoc + FVector(0, 0, 2000);
		const FVector Aim = AimLoc + FVector(0.0, 0.0, 70.0);
		WantRot = (Aim - WantLoc).Rotation();
		const double DistM = FVector::Dist(Aim, WantLoc) / 100.0;
		WantFocal = FMath::Clamp(static_cast<float>(23.76 * DistM / FrameW), 18.f, 1000.f);
		CamLoc = WantLoc;
		CamRot = bSnap ? WantRot : FMath::RInterpTo(CamRot, WantRot, Dt, 10.f);
		CamFocal = bSnap ? WantFocal : FMath::FInterpTo(CamFocal, WantFocal, Dt, 4.f);
		break;
	}
	case ECamKind::Chase:
	{
		WantLoc = CarLoc - FlatFwd * 950.0 + FVector(0.0, 0.0, 300.0);
		CamLoc = bSnap ? WantLoc : FMath::VInterpTo(CamLoc, WantLoc, Dt, 8.f);
		CamRot = (CarLoc + FlatFwd * 800.0 + FVector(0.0, 0.0, 60.0) - CamLoc).Rotation();
		CamFocal = ChaseFocal;
		break;
	}
	case ECamKind::Onboard:
	{
		// Above and just behind the driver, looking down the car's own axis.
		// T-cam: above the roof line, ahead of the cockpit.
		CamLoc = Car.TransformPosition(FVector(30.0, 0.0, 145.0));
		FRotator R = CarRot.Rotator();
		R.Pitch -= 5.0;
		CamRot = R;
		CamFocal = OnboardFocal;
		break;
	}
	}
	if (bInspect)
	{
		// Close-up inspection: orbit the selected car at 10 m so bodywork details can be checked in the real app.
		InspectAngle += DeltaSeconds * 0.4;
		const FVector Target = CarLoc + FVector(0.0, 0.0, 60.0);
		CamLoc = Target + FVector(FMath::Cos(InspectAngle) * 1000.0, FMath::Sin(InspectAngle) * 1000.0, 180.0);
		CamRot = (Target - CamLoc).Rotation();
		CamFocal = 50.f;
	}
	AppCam->SetActorLocationAndRotation(CamLoc, CamRot);
	if (UCineCameraComponent* Cine = AppCam->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = CamFocal;
	}
}

bool ARaceSpectatorGameMode::IsOnScreen(int32 Car) const
{
	if (!AppCam || !CarTransforms.IsValidIndex(Car))
	{
		return false;
	}
	const UCineCameraComponent* Cine = AppCam->GetCineCameraComponent();
	if (!Cine)
	{
		return false;
	}
	const FVector Local = CamRot.UnrotateVector(CarTransforms[Car].GetLocation() + FVector(0.0, 0.0, 60.0) - CamLoc);
	if (Local.X <= 100.0 || Local.X > MaxVisibleM * 100.0)
	{
		return false; // behind the lens (the onboard car itself) or too far
	}
	const double HalfW = 0.5 * Cine->Filmback.SensorWidth / CamFocal;  // tan(hfov / 2)
	const double HalfH = 0.5 * Cine->Filmback.SensorHeight / CamFocal;
	const bool bInFrame = FMath::Abs(Local.Y) / Local.X <= HalfW && FMath::Abs(Local.Z) / Local.X <= HalfH;
	const double Share = (470.0 / Local.X) / (2.0 * HalfW);
	return bInFrame && Share >= MinCarScreenShare;
}

void ARaceSpectatorGameMode::TrackPassVisibility()
{
	for (int32 I = 0; I < DirPasses.Num(); ++I)
	{
		const FDirectorPass& P = DirPasses[I];
		const bool bInSwap = FMath::Abs(PlaySeconds - P.SwapT) <= 2.0;
		const bool bInDone = FMath::Abs(PlaySeconds - P.DoneT) <= 2.0;
		if (!bInSwap && !bInDone)
		{
			continue;
		}
		const bool bSeen = IsOnScreen(P.Car) || (P.Opp >= 0 && IsOnScreen(P.Opp));
		if (bInSwap) { PassSeen[I] |= 1 | (bSeen ? 2 : 0); }
		if (bInDone) { PassSeen[I] |= 4 | (bSeen ? 8 : 0); }
	}
}

void ARaceSpectatorGameMode::SelectCar(int32 Car)
{
	if (Car < 0 || Car >= SimMaxCars || !bUseDirector)
	{
		return;
	}
	Director->SetManual(Car, Director->IsManual() ? Director->Shot().Kind : ECamKind::Chase, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op select car=%d kind=%s"), Car, CamKindName(Director->Shot().Kind));
}

void ARaceSpectatorGameMode::KeyDigit(int32 Digit)
{
	DigitBuffer.AppendInt(Digit);
	DigitDeadline = FPlatformTime::Seconds() + 0.8;
	if (DigitBuffer.Len() >= 2)
	{
		DigitDeadline = 0.0; // two digits: commit on the next frame
	}
}

void ARaceSpectatorGameMode::KeyInspect()
{
	bInspect = !bInspect;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op inspect=%d"), bInspect ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyCamera()
{
	if (!bUseDirector)
	{
		return;
	}
	const ECamKind K = Director->Shot().Kind;
	const ECamKind Next = K == ECamKind::Trackside ? ECamKind::Chase : K == ECamKind::Chase ? ECamKind::Onboard : ECamKind::Trackside;
	Director->SetManual(INDEX_NONE, Next, PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op camera kind=%s car=%d"), CamKindName(Next), Director->Shot().Car);
}

void ARaceSpectatorGameMode::ToggleHelp()
{
	HudModel->bShowHelp = !HudModel->bShowHelp;
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), HudModel->bShowHelp ? 1 : 0);
}

void ARaceSpectatorGameMode::KeyAuto()
{
	if (!bUseDirector)
	{
		return;
	}
	Director->ClearManual(PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op auto"));
}

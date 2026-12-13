#include "RaceYellowFlags.h"

#include "RaceRoster.h"
#include "SimRecording.h"
#include "TrackMesh.h"

#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "HAL/FileManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"

namespace
{
	// A stopped car: slower than walking pace for at least this long. A retired car counts at once.
	constexpr double StoppedMps = 2.5;
	constexpr int64 StoppedFrames = SimFrameHz * 3 / 4;
	// No yellows in the first seconds after the green: the grid launch is not an incident.
	constexpr int64 GreenGraceFrames = SimFrameHz * 5;
	// The post must be this far before the car, so the flag warns the cars that are still coming.
	constexpr double PostLeadM = 15.0;

	bool Stopped(const SimCarStatus& S)
	{
		return S.pit_phase == SIM_PIT_RACING && S.run_state != SIM_RUN_WITHDRAWN && FMath::Abs(S.speed_mps) < StoppedMps;
	}

	struct FMesh
	{
		TArray<FVector> P, N;
		TArray<int32> Tri;
		void Quad(const FVector& A, const FVector& B, const FVector& C, const FVector& D, const FVector& Normal)
		{
			const int32 I = P.Num();
			P.Append({A, B, C, D});
			N.Append({Normal, Normal, Normal, Normal});
			Tri.Append({I, I + 1, I + 2, I, I + 2, I + 3, I, I + 2, I + 1, I, I + 3, I + 2}); // two-sided
		}
		void Box(const FVector& Lo, const FVector& Hi)
		{
			const FVector A(Lo.X, Lo.Y, Lo.Z), B(Hi.X, Lo.Y, Lo.Z), C(Hi.X, Hi.Y, Lo.Z), D(Lo.X, Hi.Y, Lo.Z);
			const FVector E(Lo.X, Lo.Y, Hi.Z), F(Hi.X, Lo.Y, Hi.Z), G(Hi.X, Hi.Y, Hi.Z), H(Lo.X, Hi.Y, Hi.Z);
			Quad(A, B, F, E, -FVector::YAxisVector); Quad(B, C, G, F, FVector::XAxisVector);
			Quad(C, D, H, G, FVector::YAxisVector);  Quad(D, A, E, H, -FVector::XAxisVector);
			Quad(E, F, G, H, FVector::ZAxisVector);
		}
	};
}

void FRaceYellowFlags::Bind(UWorld* World, const FTrackGeometry& Track)
{
	bDisabled = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoYellowFlags"));
	Geometry = &Track;
	Posts.Reset();
	int32 Number = 0;
	for (double S = FirstPostS; S < Track.Length - 120.0; S += PostSpacing)
	{
		++Number;
		if (S >= PitComplexS || S < 120.0) { continue; }
		FPost& Post = Posts.AddDefaulted_GetRef();
		Post.S = S;
		Post.Number = Number;
	}
	if (bDisabled || !World) { return; }

	UMaterialInterface* Master = LoadObject<UMaterialInterface>(nullptr,
		TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"), nullptr, LOAD_NoWarn);
	for (FPost& Post : Posts)
	{
		// The marshal stands 95 cm along from the flag pole, on the road side of the barrier
		// (VenueRoadDetail.cpp). The flag is held at shoulder height towards the road.
		const FTrackStation F = Track.At(Post.S);
		const double T = -(F.WidthRight + 15.2 + 1.5);
		const FVector Base = Track.ToUe(Post.S, T, 0.0);
		const FVector Along = (Track.ToUe(Post.S + 1, T) - Track.ToUe(Post.S - 1, T)).GetSafeNormal2D();
		const FVector Across = (Track.ToUe(Post.S, T + 1) - Base).GetSafeNormal2D();
		const FVector Hand = Base + Along * 95.0 + Across * 32.0 + FVector(0, 0, 148.0);

		FActorSpawnParameters Params;
		Params.SpawnCollisionHandlingOverride = ESpawnActorCollisionHandlingMethod::AlwaysSpawn;
		AActor* Actor = World->SpawnActor<AActor>(AActor::StaticClass(), FTransform::Identity, Params);
		if (!Actor) { continue; }
		auto* Root = NewObject<USceneComponent>(Actor, TEXT("YellowFlagRoot"));
		Actor->SetRootComponent(Root);
		Root->RegisterComponent();
		// Local frame: X towards the road, Y along the track, Z up.
		Root->SetWorldLocationAndRotation(Hand, FRotationMatrix::MakeFromXZ(Across, FVector::UpVector).Rotator());

		auto* Mesh = NewObject<UProceduralMeshComponent>(Actor, TEXT("YellowFlag"));
		Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Mesh->SetCastShadow(false);
		Mesh->SetupAttachment(Root);
		Mesh->RegisterComponent();
		FMesh Stick, Cloth;
		Stick.Box(FVector(-1.2, -1.2, -14.0), FVector(1.2, 1.2, 96.0));
		// 70 x 50 cm cloth on the stick, with a slight sag so it reads as fabric.
		const double W = 70.0, Top = 96.0, Bottom = 46.0;
		for (int32 I = 0; I < 4; ++I)
		{
			const double Y0 = W * I / 4.0, Y1 = W * (I + 1) / 4.0;
			const double Sag0 = 3.0 * I * I / 9.0, Sag1 = 3.0 * (I + 1) * (I + 1) / 9.0;
			const double X0 = 1.8 * FMath::Sin(I * 1.3), X1 = 1.8 * FMath::Sin((I + 1) * 1.3);
			Cloth.Quad(FVector(X0, Y0 + 1.2, Bottom - Sag0), FVector(X1, Y1 + 1.2, Bottom - Sag1),
				FVector(X1, Y1 + 1.2, Top - Sag1), FVector(X0, Y0 + 1.2, Top - Sag0), FVector::XAxisVector);
		}
		Mesh->CreateMeshSection_LinearColor(0, Stick.P, Stick.Tri, Stick.N, {}, {}, {}, false);
		Mesh->CreateMeshSection_LinearColor(1, Cloth.P, Cloth.Tri, Cloth.N, {}, {}, {}, false);
		if (Master)
		{
			auto* Wood = UMaterialInstanceDynamic::Create(Master, Mesh);
			Wood->SetVectorParameterValue(TEXT("BaseColor"), FLinearColor(0.10f, 0.09f, 0.08f));
			Wood->SetScalarParameterValue(TEXT("Roughness"), 0.8f);
			Wood->SetScalarParameterValue(TEXT("Metallic"), 0.0f);
			Mesh->SetMaterial(0, Wood);
			auto* Yellow = UMaterialInstanceDynamic::Create(Master, Mesh);
			Yellow->SetVectorParameterValue(TEXT("BaseColor"), FLinearColor(0.98f, 0.78f, 0.02f));
			Yellow->SetScalarParameterValue(TEXT("Roughness"), 0.72f);
			Yellow->SetScalarParameterValue(TEXT("Metallic"), 0.0f);
			Mesh->SetMaterial(1, Yellow);
		}
		Actor->SetActorHiddenInGame(true);
		Post.Actor = Actor;
		Post.Flag = Mesh;
	}
}

int32 FRaceYellowFlags::UpstreamPost(double S) const
{
	if (Posts.IsEmpty() || !Geometry) { return INDEX_NONE; }
	int32 Best = INDEX_NONE;
	for (int32 I = 0; I < Posts.Num(); ++I)
	{
		if (Posts[I].S <= S - PostLeadM) { Best = I; }
	}
	// Before the first post: the last post of the lap is the one before the car.
	return Best == INDEX_NONE ? Posts.Num() - 1 : Best;
}

void FRaceYellowFlags::Scan(const FSimRecording& Rec, int64 Frame, int64 FinishFrame, TArray<FHazard>& Out) const
{
	Out.Reset();
	if (bDisabled || !Geometry || Frame < StoppedFrames || Frame >= Rec.NumPublished()) { return; }
	if (FinishFrame >= 0 && Frame >= FinishFrame) { return; }
	const FSimFrame& B = Rec.Get(Frame);
	if (B.SimTick < B.GreenTick || B.SimTick - B.GreenTick < uint64(GreenGraceFrames + StoppedFrames)) { return; }
	const FSimFrame& A = Rec.Get(Frame - StoppedFrames);
	const int32 Cars = FMath::Min3(int32(B.CarCount), int32(A.CarCount), SimMaxCars);
	for (int32 I = 0; I < Cars; ++I)
	{
		const SimCarStatus& Now = B.Status[I];
		if (!Stopped(Now)) { continue; }
		bool bLong = Now.run_state == SIM_RUN_RETIRED;
		if (!bLong)
		{
			for (int32 J = 0; J < Cars; ++J)
			{
				const SimCarStatus& Then = A.Status[J];
				if (Then.car == Now.car) { bLong = Stopped(Then); break; }
			}
		}
		if (!bLong) { continue; }
		double S = FMath::Fmod(Now.s, Geometry->Length);
		if (S < 0.0) { S += Geometry->Length; }
		FHazard& H = Out.AddDefaulted_GetRef();
		H.Car = int32(Now.car);
		H.S = S;
		H.Post = UpstreamPost(S);
	}
	Out.Sort([](const FHazard& X, const FHazard& Y) { return X.Post != Y.Post ? X.Post < Y.Post : X.Car < Y.Car; });
}

void FRaceYellowFlags::Update(const FSimRecording& Rec, int64 Frame, int64 FinishFrame, double Seconds)
{
	if (bDisabled || Posts.IsEmpty()) { return; }
	TArray<FHazard> Hazards;
	Scan(Rec, Frame, FinishFrame, Hazards);
	TBitArray<> Waving(false, Posts.Num());
	for (const FHazard& H : Hazards)
	{
		if (Posts.IsValidIndex(H.Post)) { Waving[H.Post] = true; }
		if (!SeenHazards.Contains(H.Car)) { SeenHazards.Add(H.Car); ++HazardCars; }
	}
	int32 Count = 0;
	for (int32 I = 0; I < Posts.Num(); ++I)
	{
		AActor* Actor = Posts[I].Actor.Get();
		USceneComponent* Flag = Posts[I].Flag.Get();
		if (!Actor || !Flag) { continue; }
		Actor->SetActorHiddenInGame(!Waving[I]);
		if (!Waving[I]) { continue; }
		++Count;
		// Waved side to side across the line of approach, a little out of step between posts.
		const double Phase = Seconds * 2.0 * UE_PI / 0.85 + I * 1.7;
		const double Roll = 38.0 * FMath::Sin(Phase);
		const double Lean = 10.0 * FMath::Sin(2.0 * Phase);
		Flag->SetRelativeRotation(FRotator(Lean, 0.0, Roll));
	}
	WavingFrames += Count > 0;
	MaxWaving = FMath::Max(MaxWaving, Count);
}

FString FRaceYellowFlags::HudText(const FSimRecording& Rec, int64 Frame, int64 FinishFrame) const
{
	TArray<FHazard> Hazards;
	Scan(Rec, Frame, FinishFrame, Hazards);
	if (Hazards.IsEmpty()) { return FString(); }
	TArray<int32> Numbers;
	for (const FHazard& H : Hazards)
	{
		if (Posts.IsValidIndex(H.Post)) { Numbers.AddUnique(Posts[H.Post].Number); }
	}
	FString Where;
	for (int32 N : Numbers) { Where += Where.IsEmpty() ? FString::Printf(TEXT("%d"), N) : FString::Printf(TEXT(", %d"), N); }
	FString Text = FString::Printf(TEXT("YELLOW   %s %s"), Numbers.Num() > 1 ? TEXT("POSTS") : TEXT("POST"), *Where);
	Text += FString::Printf(TEXT("   |   %s"), *RaceRoster::Label(Hazards[0].Car));
	if (Hazards.Num() > 1) { Text += FString::Printf(TEXT(" +%d"), Hazards.Num() - 1); }
	return Text;
}

void FRaceYellowFlags::WriteReport(const FString& Path) const
{
	if (Path.IsEmpty()) { return; }
	FString Text = FString::Printf(TEXT("yellow_posts=%d\nyellow_disabled=%d\nyellow_waving_frames=%lld\nyellow_max_posts=%d\nyellow_cars=%d\n"),
		Posts.Num(), bDisabled ? 1 : 0, WavingFrames, MaxWaving, HazardCars);
	FFileHelper::SaveStringToFile(Text, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

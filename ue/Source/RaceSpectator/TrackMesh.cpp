#include "TrackMesh.h"

#include "RaceSpectator.h"

#include "Components/StaticMeshComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Misc/FileHelper.h"
#include "ProceduralMeshComponent.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	// Cross-section, metres from the road edge outward.
	constexpr double KerbWidthM = 1.2;
	constexpr double VergeWidthM = 14.0;
	constexpr double VergeDropM = 0.03;   // keep the verge just under the road plane
	constexpr double BarrierHeightM = 1.1;
	// On the inside of a tight corner an offset larger than the radius folds the strip; keep
	// every offset on the inner side under this share of the local radius.
	constexpr double InnerRadiusShare = 0.85;
	// Phase 10 trackside detail (user request 2026-12-09), all generated from the track frames:
	// kerbs only at corners (|curvature| above this, extended along the lap) in red/white stripes,
	// a painted white line at both road edges, and advertising hoardings on the barriers.
	constexpr double KerbCurvature = 1.0 / 300.0;
	constexpr double KerbExtendM = 25.0;
	constexpr double KerbStripeM = 1.5;
	constexpr double EdgeLineM = 0.15;
	constexpr double LineLiftM = 0.006;
	constexpr double BoardLengthM = 10.0;
	constexpr double BoardGapM = 2.0;
	constexpr double BoardBottomM = 1.0; // overlaps the barrier top (1.1 m): mounted on it
	constexpr double BoardTopM = 2.05;
	constexpr double BoardInsetM = 0.15; // towards the track from the barrier face

	FVector UeVec(const FVector3d& Sim) { return FVector(Sim.X, Sim.Z, Sim.Y); }
	FVector UePos(const FVector3d& Sim) { return FVector(Sim.X, Sim.Z, Sim.Y) * 100.0; }
}

bool FTrackGeometry::Load(const FString& Path, FString& Error)
{
	FString Text;
	if (!FFileHelper::LoadFileToString(Text, *Path))
	{
		Error = FString::Printf(TEXT("cannot read %s"), *Path);
		return false;
	}
	TSharedPtr<FJsonObject> Root;
	const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(Text);
	if (!FJsonSerializer::Deserialize(Reader, Root) || !Root.IsValid())
	{
		Error = FString::Printf(TEXT("bad json %s"), *Path);
		return false;
	}
	Length = Root->GetNumberField(TEXT("length"));
	const TArray<TSharedPtr<FJsonValue>>& Frames = Root->GetArrayField(TEXT("frames"));
	Stations.Reset(Frames.Num());
	for (const TSharedPtr<FJsonValue>& V : Frames)
	{
		const TArray<TSharedPtr<FJsonValue>>& A = V->AsArray();
		if (A.Num() < 13)
		{
			Error = TEXT("frame row too short");
			return false;
		}
		FTrackStation St;
		St.S = A[0]->AsNumber();
		St.Pos = FVector3d(A[1]->AsNumber(), A[2]->AsNumber(), A[3]->AsNumber());
		St.Lateral = FVector3d(A[4]->AsNumber(), A[5]->AsNumber(), A[6]->AsNumber());
		St.Normal = FVector3d(A[7]->AsNumber(), A[8]->AsNumber(), A[9]->AsNumber());
		St.WidthLeft = A[10]->AsNumber();
		St.WidthRight = A[11]->AsNumber();
		St.Curvature = A[12]->AsNumber();
		Stations.Add(St);
	}
	if (Stations.Num() < 2 || Length <= 0.0)
	{
		Error = TEXT("track frames empty");
		return false;
	}
	return true;
}

FTrackStation FTrackGeometry::At(double S) const
{
	S = FMath::Fmod(S, Length);
	if (S < 0.0) { S += Length; }
	int32 Lo = 0, Hi = Stations.Num() - 1;
	while (Lo < Hi)
	{
		const int32 Mid = (Lo + Hi + 1) / 2;
		if (Stations[Mid].S <= S) { Lo = Mid; } else { Hi = Mid - 1; }
	}
	const FTrackStation& A = Stations[Lo];
	const FTrackStation& B = Lo + 1 < Stations.Num() ? Stations[Lo + 1] : Stations[0];
	const double SpanEnd = Lo + 1 < Stations.Num() ? B.S : Length;
	const double F = SpanEnd > A.S ? (S - A.S) / (SpanEnd - A.S) : 0.0;
	FTrackStation R;
	R.S = S;
	R.Pos = FMath::Lerp(A.Pos, B.Pos, F);
	R.Lateral = FMath::Lerp(A.Lateral, B.Lateral, F).GetSafeNormal();
	R.Normal = FMath::Lerp(A.Normal, B.Normal, F).GetSafeNormal();
	R.WidthLeft = FMath::Lerp(A.WidthLeft, B.WidthLeft, F);
	R.WidthRight = FMath::Lerp(A.WidthRight, B.WidthRight, F);
	R.Curvature = FMath::Lerp(A.Curvature, B.Curvature, F);
	return R;
}

FVector FTrackGeometry::ToUe(double S, double T, double Up) const
{
	const FTrackStation St = At(S);
	return UePos(St.Pos + St.Lateral * T + St.Normal * Up);
}

double FTrackGeometry::Delta(double A, double B) const
{
	double D = FMath::Fmod(B - A, Length);
	if (D <= -0.5 * Length) { D += Length; }
	if (D > 0.5 * Length) { D -= Length; }
	return D;
}

namespace
{
	struct FStrip
	{
		TArray<FVector> Verts;
		TArray<int32> Tris;
		TArray<FVector> Normals;

		// Adds a quad strip between two polylines with the same number of points (one per
		// station). Both windings, so the strip is visible from either side whatever the
		// engine's front-face convention (the y/z swap of the sim->UE map mirrors handedness).
		void AddStrip(const TArray<FVector>& A, const TArray<FVector>& B, const TArray<FVector>& N)
		{
			const int32 Base = Verts.Num();
			const int32 Count = A.Num();
			for (int32 I = 0; I < Count; ++I)
			{
				Verts.Add(A[I]); Normals.Add(N[I]);
				Verts.Add(B[I]); Normals.Add(N[I]);
			}
			for (int32 I = 0; I < Count; ++I)
			{
				const int32 J = (I + 1) % Count; // closed lap
				const int32 A0 = Base + 2 * I, B0 = A0 + 1, A1 = Base + 2 * J, B1 = A1 + 1;
				Tris.Append({A0, B0, A1, A1, B0, B1});
				Tris.Append({A0, A1, B0, A1, B1, B0});
			}
		}

		// One quad between stations (A0, B0) and (A1, B1), both windings.
		void AddQuad(const FVector& A0v, const FVector& B0v, const FVector& A1v, const FVector& B1v, const FVector& N0, const FVector& N1)
		{
			const int32 A0 = Verts.Num(), B0 = A0 + 1, A1 = A0 + 2, B1 = A0 + 3;
			Verts.Append({A0v, B0v, A1v, B1v});
			Normals.Append({N0, N0, N1, N1});
			Tris.Append({A0, B0, A1, A1, B0, B1});
			Tris.Append({A0, A1, B0, A1, B1, B0});
		}
	};

	UMaterialInstanceDynamic* MakeMaterial(UObject* Outer, UMaterialInterface* Parent, const FLinearColor& Color, float Roughness)
	{
		UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(Parent, Outer);
		M->SetVectorParameterValue(TEXT("BaseColor"), Color);
		M->SetScalarParameterValue(TEXT("Roughness"), Roughness);
		M->SetScalarParameterValue(TEXT("Metallic"), 0.f);
		return M;
	}
}

AActor* SpawnTrackMesh(UWorld* World, const FTrackGeometry& Track, FString& Error)
{
	UMaterialInterface* Master = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
	if (!Master)
	{
		Error = TEXT("cannot load /Game/Spike/Materials/M_VehicleMaster");
		return nullptr;
	}

	// Hide the Phase 0.5 slice: its road and rails are engine Plane / Cube static mesh actors.
	int32 Hidden = 0;
	for (TActorIterator<AStaticMeshActor> It(World); It; ++It)
	{
		const UStaticMesh* Mesh = It->GetStaticMeshComponent() ? It->GetStaticMeshComponent()->GetStaticMesh() : nullptr;
		const FString Path = Mesh ? Mesh->GetPathName() : FString();
		if (Path.StartsWith(TEXT("/Engine/BasicShapes/Plane")) || Path.StartsWith(TEXT("/Engine/BasicShapes/Cube")))
		{
			It->SetActorHiddenInGame(true);
			It->SetActorEnableCollision(false);
			++Hidden;
		}
	}

	const int32 N = Track.Stations.Num();
	// Offsets along the lateral (+left) for each edge of each band.
	auto InnerClamp = [](const FTrackStation& St, double Offset, bool bLeft)
	{
		// The inside of a left-hand corner (curvature > 0) is the left side.
		const bool bInside = (St.Curvature > 0.0) == bLeft;
		if (bInside && FMath::Abs(St.Curvature) > 1e-6)
		{
			return FMath::Min(Offset, InnerRadiusShare / FMath::Abs(St.Curvature));
		}
		return Offset;
	};

	TArray<FVector> RoadL, RoadR, KerbLo, KerbRo, VergeLo, VergeRo, VergeLoIn, VergeRoIn, BarLtop, BarRtop, Up;
	for (TArray<FVector>* A : {&RoadL, &RoadR, &KerbLo, &KerbRo, &VergeLo, &VergeRo, &VergeLoIn, &VergeRoIn, &BarLtop, &BarRtop, &Up})
	{
		A->SetNum(N);
	}
	for (int32 I = 0; I < N; ++I)
	{
		const FTrackStation& St = Track.Stations[I];
		const double Wl = St.WidthLeft, Wr = St.WidthRight;
		const double Kl = InnerClamp(St, Wl + KerbWidthM, true), Kr = InnerClamp(St, Wr + KerbWidthM, false);
		const double Vl = InnerClamp(St, Wl + KerbWidthM + VergeWidthM, true), Vr = InnerClamp(St, Wr + KerbWidthM + VergeWidthM, false);
		auto P = [&St](double T, double H) { return UePos(St.Pos + St.Lateral * T + St.Normal * H); };
		RoadL[I] = P(Wl, 0.0);
		RoadR[I] = P(-Wr, 0.0);
		KerbLo[I] = P(Kl, 0.0);
		KerbRo[I] = P(-Kr, 0.0);
		VergeLoIn[I] = P(Kl, -VergeDropM);
		VergeRoIn[I] = P(-Kr, -VergeDropM);
		VergeLo[I] = P(Vl, -VergeDropM);
		VergeRo[I] = P(-Vr, -VergeDropM);
		BarLtop[I] = P(Vl, BarrierHeightM);
		BarRtop[I] = P(-Vr, BarrierHeightM);
		Up[I] = UeVec(St.Normal);
	}

	// Corner kerbs: stations within KerbExtendM of a corner station.
	TArray<bool> KerbAt;
	KerbAt.Init(false, N);
	{
		const double Step = N > 1 ? Track.Length / N : 1.0;
		const int32 Reach = FMath::CeilToInt(KerbExtendM / Step);
		for (int32 I = 0; I < N; ++I)
		{
			if (FMath::Abs(Track.Stations[I].Curvature) > KerbCurvature)
			{
				for (int32 J = -Reach; J <= Reach; ++J) { KerbAt[(I + J + N) % N] = true; }
			}
		}
	}
	TArray<FVector> LineLi(RoadL), LineRi(RoadR), LineLo(RoadL), LineRo(RoadR);
	for (int32 I = 0; I < N; ++I)
	{
		const FTrackStation& St = Track.Stations[I];
		auto P = [&St](double T, double H) { return UePos(St.Pos + St.Lateral * T + St.Normal * H); };
		LineLi[I] = P(St.WidthLeft - EdgeLineM, LineLiftM);
		LineLo[I] = P(St.WidthLeft, LineLiftM);
		LineRi[I] = P(-(St.WidthRight - EdgeLineM), LineLiftM);
		LineRo[I] = P(-St.WidthRight, LineLiftM);
	}

	FStrip Road, KerbRed, KerbWhite, Verge, Barrier, Lines;
	constexpr int32 NumBoardColors = 5;
	FStrip Boards[NumBoardColors];
	Road.AddStrip(RoadL, RoadR, Up);
	Lines.AddStrip(LineLi, LineLo, Up);
	Lines.AddStrip(LineRo, LineRi, Up);
	for (int32 I = 0; I < N; ++I)
	{
		const int32 J = (I + 1) % N;
		if (KerbAt[I])
		{
			const int32 Stripe = FMath::FloorToInt(Track.Stations[I].S / KerbStripeM);
			FStrip& K = (Stripe % 2 == 0) ? KerbRed : KerbWhite;
			K.AddQuad(KerbLo[I], RoadL[I], KerbLo[J], RoadL[J], Up[I], Up[J]);
			K.AddQuad(RoadR[I], KerbRo[I], RoadR[J], KerbRo[J], Up[I], Up[J]);
		}
		else
		{
			// No kerb: the grass runs up to the road edge.
			Verge.AddQuad(KerbLo[I], RoadL[I], KerbLo[J], RoadL[J], Up[I], Up[J]);
			Verge.AddQuad(RoadR[I], KerbRo[I], RoadR[J], KerbRo[J], Up[I], Up[J]);
		}
	}
	Verge.AddStrip(VergeLo, VergeLoIn, Up);
	Verge.AddStrip(VergeRoIn, VergeRo, Up);
	Barrier.AddStrip(VergeLo, BarLtop, Up);
	Barrier.AddStrip(VergeRo, BarRtop, Up);

	// Hoardings: BoardLengthM panels with BoardGapM gaps on both barriers, colours cycling.
	{
		const double Pitch = BoardLengthM + BoardGapM;
		for (int32 I = 0; I + 1 < N; ++I)
		{
			const int32 J = I + 1;
			const double S0 = Track.Stations[I].S;
			if (FMath::Fmod(S0, Pitch) >= BoardLengthM)
			{
				continue;
			}
			const int32 Panel = FMath::FloorToInt(S0 / Pitch);
			for (int32 Side = 0; Side < 2; ++Side)
			{
				const bool bLeft = Side == 0;
				FStrip& B = Boards[(Panel * 2 + Side) % NumBoardColors];
				auto Q = [&](int32 K, double H)
				{
					const FTrackStation& St = Track.Stations[K];
					const double Off = bLeft
						? InnerClamp(St, St.WidthLeft + KerbWidthM + VergeWidthM, true) - BoardInsetM
						: -(InnerClamp(St, St.WidthRight + KerbWidthM + VergeWidthM, false) - BoardInsetM);
					return UePos(St.Pos + St.Lateral * Off + St.Normal * H);
				};
				B.AddQuad(Q(I, BoardBottomM), Q(I, BoardTopM), Q(J, BoardBottomM), Q(J, BoardTopM), Up[I], Up[J]);
			}
		}
	}

	FActorSpawnParameters Params;
	Params.Name = TEXT("AppTrack");
	AActor* Actor = World->SpawnActor<AActor>(AActor::StaticClass(), FTransform::Identity, Params);
	UProceduralMeshComponent* Mesh = NewObject<UProceduralMeshComponent>(Actor, TEXT("TrackMesh"));
	Mesh->bUseAsyncCooking = true;
	Actor->SetRootComponent(Mesh);
	Mesh->RegisterComponent();
	const TArray<FVector2D> NoUv;
	const TArray<FLinearColor> NoColor;
	const TArray<FProcMeshTangent> NoTangent;
	int32 Section = 0;
	struct FBand { FStrip* Strip; FLinearColor Color; float Rough; };
	TArray<FBand> Bands = {
		FBand{&Road, FLinearColor(0.045f, 0.045f, 0.05f), 0.85f},
		FBand{&KerbRed, FLinearColor(0.55f, 0.03f, 0.03f), 0.7f},
		FBand{&KerbWhite, FLinearColor(0.75f, 0.75f, 0.74f), 0.7f},
		FBand{&Lines, FLinearColor(0.70f, 0.70f, 0.68f), 0.8f},
		FBand{&Verge, FLinearColor(0.09f, 0.20f, 0.06f), 0.95f},
		FBand{&Barrier, FLinearColor(0.55f, 0.56f, 0.58f), 0.6f}};
	// Hoarding colours (linear): fictional sponsors' panels.
	const FLinearColor BoardColors[NumBoardColors] = {
		FLinearColor(0.02f, 0.06f, 0.35f), FLinearColor(0.60f, 0.03f, 0.02f), FLinearColor(0.80f, 0.62f, 0.02f),
		FLinearColor(0.02f, 0.02f, 0.02f), FLinearColor(0.01f, 0.30f, 0.12f)};
	for (int32 C = 0; C < NumBoardColors; ++C)
	{
		Bands.Add(FBand{&Boards[C], BoardColors[C], 0.5f});
	}
	int32 BoardQuads = 0;
	for (const FStrip& B : Boards) { BoardQuads += B.Verts.Num() / 4; }
	for (const FBand& B : Bands)
	{
		if (B.Strip->Verts.Num() == 0)
		{
			continue;
		}
		Mesh->CreateMeshSection_LinearColor(Section, B.Strip->Verts, B.Strip->Tris, B.Strip->Normals, NoUv, NoColor, NoTangent, false);
		Mesh->SetMaterial(Section, MakeMaterial(Mesh, Master, B.Color, B.Rough));
		++Section;
	}
	int32 KerbStations = 0;
	for (bool K : KerbAt) { KerbStations += K ? 1 : 0; }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP track detail kerb_share=%.3f board_quads=%d"),
		N > 0 ? double(KerbStations) / N : 0.0, BoardQuads);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP track stations=%d length_m=%.1f road_verts=%d hidden_slice_actors=%d"),
		N, Track.Length, Road.Verts.Num(), Hidden);
	return Actor;
}

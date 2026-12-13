#include "RaceDust.h"
#include "TrackMesh.h"
#include "SimCoords.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "Misc/Parse.h"
#include "Misc/CommandLine.h"

namespace
{
	constexpr int32 HistoryStep = 3;      // frames between candidate puffs (20 per second)
	constexpr int32 HistoryCount = 30;    // 1.5 s of history
	constexpr double DustLifeS = 1.5;
	constexpr double SmokeLifeS = 1.3;
	constexpr double MinDustSpeed = 9.0;
	constexpr double MinSmokeSpeed = 14.0;
	
	// Immutable venue geometry for the currently bound race. The grid limits each
	// historical wheel query to nearby quads; Bind invalidates it between sessions.
	struct FDustSurfaceGrid
	{
		const FTrackGeometry* Source = nullptr;
		TMap<FIntPoint, TArray<const FVenueSurfaceQuad*>> Cells;

		static FIntPoint Cell(double X, double Z)
		{
			return {FMath::FloorToInt32(X / 8.0), FMath::FloorToInt32(Z / 8.0)};
		}

		void Prepare(const FTrackGeometry& Track)
		{
			if (Source == &Track) { return; }
			Cells.Reset();
			Source = &Track;
			if (!FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueWalls"))) { return; }
			for (const auto& Strip : Track.VenueSurfaces)
			{
				for (const auto& Quad : Strip.Quads)
				{
					FBox Bounds(ForceInit);
					for (const FVector& P : Quad.P) { Bounds += P; }
					const FIntPoint Min = Cell(Bounds.Min.X, Bounds.Min.Z);
					const FIntPoint Max = Cell(Bounds.Max.X, Bounds.Max.Z);
					for (int32 X = Min.X; X <= Max.X; ++X)
						for (int32 Z = Min.Y; Z <= Max.Y; ++Z)
							Cells.FindOrAdd(FIntPoint(X, Z)).Add(&Quad);
				}
			}
		}

		bool GravelContact(const FVector& Hub, double Radius, double CompressionM,
			const FVector& BodyUp, double FreeLengthM, FVector& Ground) const
		{
			// An airborne wheel is at full extension, regardless of the car's pose.
			// 1e-8 cm exceeds roundoff from transforming the recorded double positions.
			if (CompressionM <= 1.e-10) { return false; }
			// The physics probes vertically from the mount, whereas the visual wheel
			// hangs along body up. Project the actual spring travel onto that probe.
			const double TravelCm = (FreeLengthM - CompressionM) * 100.;
			const FVector Probe = Hub + (BodyUp - FVector::UpVector) * TravelCm;
			// Quad coordinates use the simulator's metres and Y-up axes.
			const FVector H(Probe.X * .01, Probe.Z * .01, Probe.Y * .01);
			const auto* Nearby = Cells.Find(Cell(H.X, H.Z));
			if (!Nearby) { return false; }
			double NearestDistance = TNumericLimits<double>::Max();
			bool bGravel = false;
			const auto Cross = [](const FVector& A, const FVector& B, const FVector& C)
			{
				return (B.X-A.X)*(C.Z-A.Z) - (B.Z-A.Z)*(C.X-A.X);
			};
			for (const FVenueSurfaceQuad* Q : *Nearby)
			{
				for (const FIntVector& I : {FIntVector(0,1,2), FIntVector(1,3,2)})
				{
					const FVector& A = Q->P[I.X];
					const FVector& B = Q->P[I.Y];
					const FVector& C = Q->P[I.Z];
					const double Area = Cross(A, B, C);
					if (FMath::Abs(Area) < 1.e-6) { continue; }
					const double U = Cross(B,C,H)/Area, V = Cross(C,A,H)/Area, W = 1.0-U-V;
					if (FMath::Min3(U,V,W) < -1.e-8) { continue; }
					const double Y = U*A.Y + V*B.Y + W*C.Y;
					// Compression records the solver's pre-integration contact. The recorded
					// body has already moved, so use height only to choose the nearest layer.
					const double Distance = FMath::Abs((H.Y - Radius) - Y);
					constexpr double LayerTieM = 1.e-8;
					if (Distance < NearestDistance - LayerTieM ||
						(FMath::Abs(Distance - NearestDistance) <= LayerTieM && Q->Material != 2))
					{
						NearestDistance = Distance;
						bGravel = Q->Material == 2;
						Ground = FVector(Probe.X, Probe.Y, Y * 100.);
					}
				}
			}
			return bGravel;
		}
	};

	FDustSurfaceGrid DustSurfaces;
	// Only the last displayed eye is needed to skip a stationary paused frame.
	// A different mesh always refreshes, including when two worlds interleave.
	TWeakObjectPtr<UProceduralMeshComponent> LastViewMesh;
	FVector LastViewEye;

	// wheel_world_transform puts the hub at mount_local - body_up * (rest - compression).
	// Frame zero is captured immediately after race creation, with every spring fully extended.
	double HubHeightCm(const FVector& Hub, const FVector& Body, const FVector& BodyUp)
	{
		return FVector::DotProduct(Hub - Body, BodyUp);
	}
	void AppendBillboard(const FVector& C, double Radius, const FVector& Eye,
		TArray<FVector>& V, TArray<FVector>& N)
	{
		FVector Face = (Eye - C).GetSafeNormal();
		if (Face.IsNearlyZero()) { Face = FVector::ForwardVector; }
		FVector Right = FVector::CrossProduct(FVector::UpVector, Face).GetSafeNormal();
		if (Right.IsNearlyZero()) { Right = FVector::RightVector; }
		const FVector Up = FVector::CrossProduct(Face, Right);
		V.Append({C - Right * Radius - Up * Radius, C + Right * Radius - Up * Radius,
			C - Right * Radius + Up * Radius, C + Right * Radius + Up * Radius});
		N.Append({Face, Face, Face, Face});
	}
	void ReorientBillboards(UProceduralMeshComponent* Component, const FVector& Eye)
	{
		const FProcMeshSection* Section = Component->GetProcMeshSection(0);
		if (!Section) { return; }
		const auto& Vertices = Section->ProcVertexBuffer;
		TArray<FVector> Positions, Normals;
		Positions.Reserve(Vertices.Num());
		Normals.Reserve(Vertices.Num());
		for (int32 I = 0; I + 3 < Vertices.Num(); I += 4)
		{
			const FVector C = (Vertices[I].Position + Vertices[I+3].Position) * .5;
			const double Radius = FVector::Distance(Vertices[I].Position, Vertices[I+1].Position) * .5;
			AppendBillboard(C, Radius, Eye, Positions, Normals);
		}
		Component->UpdateMeshSection_LinearColor(0, Positions, Normals, {}, {}, {});
	}

	double Hash01(uint32 N)
	{
		N ^= N >> 16; N *= 0x7feb352du; N ^= N >> 15; N *= 0x846ca68bu; N ^= N >> 16;
		return static_cast<double>(N & 0xffffu) / 65535.0;
	}

	FVector Position(const FSimFrame& F, int32 Car) { return SimCoords::ToUeLocation(F.Body[Car].position); }
}

void FRaceDust::Bind(UWorld* World)
{
	DustSurfaces.Source = nullptr;
	Material = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Spike/Materials/M_DustPuff.M_DustPuff"));
	if (!World || !Material || FParse::Param(FCommandLine::Get(), TEXT("SimAppNoDust"))) { return; }
	AActor* Owner = World->SpawnActor<AActor>();
	if (!Owner) { return; }
	auto* Root = NewObject<USceneComponent>(Owner, TEXT("DustRoot"));
	Owner->SetRootComponent(Root);
	Root->RegisterComponent();
	auto* Component = NewObject<UProceduralMeshComponent>(Owner, TEXT("RunoffDust"));
	Component->SetupAttachment(Root);
	Component->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Component->SetCastShadow(false);
	Component->bUseAsyncCooking = false;
	Component->SetVisibility(false);
	Component->RegisterComponent();
	Component->SetMaterial(0, Material);
	Mesh = Component;
}

void FRaceDust::Update(const FSimRecording& Recording, int64 Frame, const FTrackGeometry& Track, const FVector& Eye)
{
	if (!IsBound() || Frame < 0 || Frame >= Recording.NumPublished()) { return; }
	UProceduralMeshComponent* Component = Mesh.Get();
	const bool bSameView = LastViewMesh == Mesh && LastViewEye == Eye;
	LastViewMesh = Mesh;
	LastViewEye = Eye;
	if (Frame == LastFrame)
	{
		if (LastPuffs == 0 || bSameView) { return; }
		// Replay is paused: reorient the existing quads without scanning historical
		// wheel contacts, rebuilding indices or incrementing event counters.
		ReorientBillboards(Component, Eye);
		return;
	}
	LastFrame = Frame;
	TArray<FVector> V, N;
	TArray<int32> Tri;
	TArray<FVector2D> UV;
	TArray<FLinearColor> Col;
	auto Puff = [&](const FVector& C, double Radius, const FLinearColor& Tint)
	{
		const int32 B = V.Num();
		AppendBillboard(C, Radius, Eye, V, N);
		UV.Append({FVector2D(0, 0), FVector2D(1, 0), FVector2D(0, 1), FVector2D(1, 1)});
		Col.Append({Tint, Tint, Tint, Tint});
		Tri.Append({B, B + 2, B + 1, B + 1, B + 2, B + 3});
	};
	static const double SlipSmokeDeg = []{ double D=10.0; FParse::Value(FCommandLine::Get(), TEXT("SimAppSmokeDeg="), D); return D; }();
	DustSurfaces.Prepare(Track);
	int32 Dust = 0, Smoke = 0;
	const FSimFrame& Initial = Recording.Get(0);
	const FSimFrame& Now = Recording.Get(Frame);
	for (int32 Car = 0; Car < static_cast<int32>(Now.CarCount) && Car < SimMaxCars; ++Car)
	{
		const FVector InitialUp = SimCoords::ToUeRotation(Initial.Body[Car].orientation).GetUpVector();
		double DroopHeightCm[4];
		for (int32 Wheel = 0; Wheel < 4; ++Wheel)
		{
			DroopHeightCm[Wheel] = HubHeightCm(SimCoords::ToUeLocation(Initial.Wheel[Car * 4 + Wheel].position),
				Position(Initial, Car), InitialUp);
		}
		for (int32 K = 0; K < HistoryCount; ++K)
		{
			const int64 F = Frame - static_cast<int64>(K) * HistoryStep;
			if (F < 2) { break; }
			const FSimFrame& At = Recording.Get(F);
			const FSimFrame& Before = Recording.Get(F - 2);
			const SimCarStatus& St = At.Status[Car];
			if (St.run_state == SIM_RUN_WITHDRAWN) { continue; }
			const double Age = static_cast<double>(Frame - F) / SimFrameHz;
			const FVector P = Position(At, Car);
			const FVector Vel = (P - Position(Before, Car)) * (SimFrameHz / 2.0) / 100.0; // m/s
			const double Speed = Vel.Size();
			const FQuat Rot = SimCoords::ToUeRotation(At.Body[Car].orientation);
			const FVector Fwd = Rot.GetForwardVector();
			const FVector FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
			const uint32 Key = static_cast<uint32>(Car * 7919 + F * 31);
			const FTrackStation Sta = Track.At(St.s);
			const double Over = St.t > 0.0 ? St.t - Sta.WidthLeft : -St.t - Sta.WidthRight;
			if (Speed > MinDustSpeed && Age < DustLifeS)
			{
				const double L = Age / DustLifeS;
				const double Power = FMath::Clamp((Speed - MinDustSpeed) / 25.0, 0.15, 1.0);
				for (int32 Side = 0; Side < 2; ++Side)
				{
					// One plume per side. Prefer the trailing contact if both wheels hit gravel.
					FVector Contact;
					const auto TouchesGravel = [&](int32 Wheel)
					{
						const FVector Hub = SimCoords::ToUeLocation(At.Wheel[Car * 4 + Wheel].position);
						const FVector BodyUp = Rot.GetUpVector();
						const double CompressionM = (HubHeightCm(Hub, P, BodyUp) - DroopHeightCm[Wheel]) * .01;
						// All shipped GT3 and GT Proto specs use 55 mm bump + 70 mm droop;
						// VehicleParams::rest_length uses their sum in the absence of an override.
						constexpr double FreeLengthM = .055 + .070;
						return DustSurfaces.GravelContact(Hub, Wheel < 2 ? .345 : .355,
							CompressionM, BodyUp, FreeLengthM, Contact);
					};
					if (!TouchesGravel(2 + Side) && !TouchesGravel(Side)) { continue; }
					if (FirstDust < 0) { DustST = FVector2D(St.s, St.t); }
					const FVector Jit((Hash01(Key + Side * 5) - 0.5) * 60.0, (Hash01(Key + 9 + Side) - 0.5) * 60.0, 0.0);
					const FVector Pos = Contact + Jit - FlatFwd * (Speed * 100.0 * 0.12 * Age)
						+ FVector(0, 0, 40.0 + 190.0 * L);
					const double Radius = 90.0 + 260.0 * FMath::Sqrt(L) * (0.7 + 0.6 * Hash01(Key + 3));
					const double A = 0.46 * Power * FMath::Pow(1.0 - L, 1.6);
					Puff(Pos, Radius, FLinearColor(0.50f, 0.41f, 0.29f, static_cast<float>(A)));
					++Dust;
				}
			}
			// Tyre smoke: heading versus the direction of travel (sliding), on the asphalt.
			if (Over <= 0.0 && Speed > MinSmokeSpeed && Age < SmokeLifeS)
			{
				const FVector VelDir = FVector(Vel.X, Vel.Y, 0.0).GetSafeNormal();
				const double Slip = FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct(VelDir, FlatFwd), -1.0, 1.0)));
				if (Slip > SlipSmokeDeg)
				{
					const double L = Age / SmokeLifeS;
					const double Power = FMath::Clamp((Slip - SlipSmokeDeg) / 18.0 + 0.25, 0.25, 1.0);
					if (FirstSmoke < 0) { SmokeST = FVector2D(St.s, St.t); }
					for (int32 Side = -1; Side <= 1; Side += 2)
					{
						const FVector Right(-FlatFwd.Y, FlatFwd.X, 0.0);
						const FVector Pos = P - FlatFwd * 130.0 + Right * Side * 85.0
							+ FVector(0, 0, 25.0 + 120.0 * L) - VelDir * (Speed * 100.0 * 0.05 * Age);
						const double Radius = 55.0 + 150.0 * FMath::Sqrt(L);
						const double A = 0.42 * Power * FMath::Pow(1.0 - L, 1.3);
						Puff(Pos, Radius, FLinearColor(0.90f, 0.90f, 0.90f, static_cast<float>(A)));
						++Smoke;
					}
				}
			}
		}
	}
	LastPuffs = Dust + Smoke; PeakPuffs = FMath::Max(PeakPuffs, LastPuffs);
	DustSeen += Dust; SmokeSeen += Smoke;
	if (Dust > 0 && FirstDust < 0) { FirstDust = Frame; }
	if (Smoke > 0 && FirstSmoke < 0) { FirstSmoke = Frame; }
	if (V.IsEmpty()) { Component->SetVisibility(false); return; }
	Component->CreateMeshSection_LinearColor(0, V, Tri, N, UV, Col, {}, false);
	Component->SetMaterial(0, Material);
	Component->SetVisibility(true);
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FRaceDustContactAndViewTest, "RaceSpectator.Dust.ContactAndView",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FRaceDustContactAndViewTest::RunTest(const FString&)
{
	FVenueSurfaceQuad Quad{};
	Quad.Material = 2;
	Quad.P[0] = FVector(0, 0, 0);
	Quad.P[1] = FVector(2, 0, 0);
	Quad.P[2] = FVector(0, 0, 2);
	Quad.P[3] = FVector(2, 0, 2);
	FDustSurfaceGrid Grid;
	Grid.Cells.FindOrAdd(FIntPoint(0, 0)).Add(&Quad);
	FVector Hit = FVector::ZeroVector;
	TestTrue(TEXT("Rear tyre touching gravel"), Grid.GravelContact({50, 50, 35.5}, .355, .01, FVector::UpVector, .125, Hit));
	TestFalse(TEXT("Rear tyre five cm clear"), Grid.GravelContact({50, 50, 40.5}, .355, 0., FVector::UpVector, .125, Hit));
	TestFalse(TEXT("Rear tyre one mm clear"), Grid.GravelContact({50, 50, 35.6}, .355, 0., FVector::UpVector, .125, Hit));

	// Identical hub heights can represent different contacts. Here the loaded
	// body moves upwards by 0.24 m/s during the integrator's 1/240 s step.
	const FVector LiftCm(0., 0., 100. * .24 / 240.);
	const FVector RisingHub = FVector(50., 50., 35.5) + LiftCm;
	const FVector RisingBody = FVector(50., 50., 55.5) + LiftCm;
	const double LoadedM = (HubHeightCm(RisingHub, RisingBody, FVector::UpVector) - (-21.)) * .01;
	TestTrue(TEXT("Solver-grounded tyre after one mm body rise"), Grid.GravelContact(RisingHub, .355, LoadedM, FVector::UpVector, .21, Hit));

	FVenueSurfaceQuad Paved = Quad;
	Paved.Material = 3;
	for (FVector& P : Paved.P) { P.Y += 1.; }
	Grid.Cells.FindChecked(FIntPoint(0, 0)).Add(&Paved);
	TestTrue(TEXT("Gravel below a different paved level"), Grid.GravelContact(RisingHub, .355, LoadedM, FVector::UpVector, .21, Hit));
	TestFalse(TEXT("Pavement above gravel"), Grid.GravelContact(RisingHub + FVector(0.,0.,100.), .355, LoadedM, FVector::UpVector, .21, Hit));
	for (FVector& P : Paved.P) { P.Y -= 1.; }
	TestFalse(TEXT("Shared pavement boundary suppresses dust"), Grid.GravelContact(RisingHub, .355, LoadedM, FVector::UpVector, .21, Hit));
	Grid.Cells.FindChecked(FIntPoint(0, 0)).Pop();
	const FVector RolledUp(0., FMath::Sin(FMath::DegreesToRadians(5.)), FMath::Cos(FMath::DegreesToRadians(5.)));
	// 20 cm travel with 1 cm of compression leaves the tilted visual hub 0.761 mm high.
	const FVector Mount(50., 50., 35.5 + 20.);
	const FVector LoadedHub = Mount - RolledUp * 20.;
	const FVector FreeHub = Mount - RolledUp * 21.;
	const double DroopHeight = HubHeightCm(FreeHub, Mount, RolledUp);
	const double LoadedCompression = (HubHeightCm(LoadedHub, Mount, RolledUp) - DroopHeight) * .01;
	TestTrue(TEXT("Loaded tilted tyre touches gravel"), Grid.GravelContact(LoadedHub, .355, LoadedCompression, RolledUp, .21, Hit));
	const FVector AirborneMount = Mount + FVector(0., 0., 6.);
	const FVector AirborneHub = AirborneMount - RolledUp * 21.;
	const double AirborneCompression = (HubHeightCm(AirborneHub, AirborneMount, RolledUp) - DroopHeight) * .01;
	TestFalse(TEXT("Fully extended tilted tyre stays airborne"), Grid.GravelContact(AirborneHub, .355, AirborneCompression, RolledUp, .21, Hit));
	auto* Component = NewObject<UProceduralMeshComponent>();
	const FVector C(75., 100., 25.);
	TArray<FVector> V, N;
	AppendBillboard(C, 12., C + FVector(100, 0, 0), V, N);
	Component->CreateMeshSection_LinearColor(0, V, {0,2,1,1,2,3}, N, {}, {}, {}, false);
	ReorientBillboards(Component, C + FVector(0,100,0));
	const auto& Vertices = Component->GetProcMeshSection(0)->ProcVertexBuffer;
	TestTrue(TEXT("Paused quad faces the new eye"), Vertices[0].Normal.Equals(FVector::RightVector));
	TestTrue(TEXT("Paused puff centre fixed"), ((Vertices[0].Position + Vertices[3].Position)*.5).Equals(C));
	TestTrue(TEXT("Paused puff size fixed"), FMath::IsNearlyEqual(FVector::Distance(Vertices[0].Position, Vertices[1].Position), 24.));
	return true;
}
#endif

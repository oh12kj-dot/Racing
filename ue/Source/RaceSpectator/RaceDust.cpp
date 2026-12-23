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
	constexpr int32 TailStep = 6;         // older puffs are thinned to 10 per second
	constexpr double FineS = 1.5;         // age up to which every candidate is kept
	constexpr double DustLifeS = 3.0;
	constexpr double SmokeLifeS = 1.8;
	constexpr int32 MaxPuffs = 1024;      // bounds overdraw and vertex work in a pile-up
	constexpr double MinSmokeSlip = 0.20; // recorded rear tyre slip that makes visible smoke
	constexpr double MinDustSpeed = 9.0;
	constexpr double MinSmokeSpeed = 14.0;

	// Immutable venue geometry for the currently bound race. The grid limits each
	// historical wheel query to nearby quads; Bind invalidates it between sessions.
	struct FDustSurfaceGrid
	{
		const FTrackGeometry* Source = nullptr;
		bool bVenueSurfaces = false;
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
			if (!bVenueSurfaces) { return; }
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

	// A rear tyre on a hard surface (not grass or gravel) slipping hard enough.
	bool RearTyreSliding(const FSimFrame& F, int32 Car, double MinSlip)
	{
		if (!F.bWheelAudio) { return false; }
		for (int32 W = 2; W < 4; ++W)
		{
			const uint16 Code = F.WheelAudio[Car][W];
			const int32 Surface = Code & 7;
			if ((Surface == 1 || Surface == 2 || Surface == 5) && (Code >> 9) * .45 / 127. >= MinSlip) { return true; }
		}
		return false;
	}

	double Hash01(uint32 N)
	{
		N ^= N >> 16; N *= 0x7feb352du; N ^= N >> 15; N *= 0x846ca68bu; N ^= N >> 16;
		return static_cast<double>(N & 0xffffu) / 65535.0;
	}

	FVector Position(const FSimFrame& F, int32 Car) { return SimCoords::ToUeLocation(F.Body[Car].position); }
}

void FRaceDust::Bind(UWorld* World, bool bVenueSurfaces)
{
	DustSurfaces.Source = nullptr;
	DustSurfaces.bVenueSurfaces = bVenueSurfaces;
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
	DustSurfaces.Prepare(Track);
	FRaceDustPuffs Out;
	Build(Recording, Frame, [&Track](double S)
	{
		const FTrackStation Sta = Track.At(S);
		return FVector2D(Sta.WidthLeft, Sta.WidthRight);
	}, Eye, Out);
	LastPuffs = Out.Num(); PeakPuffs = FMath::Max(PeakPuffs, LastPuffs);
	DustSeen += Out.Dust; SmokeSeen += Out.Smoke;
	if (Out.Dust > 0 && FirstDust < 0) { FirstDust = Frame; }
	if (Out.Smoke > 0 && FirstSmoke < 0) { FirstSmoke = Frame; }
	if (Out.Positions.IsEmpty()) { Component->SetVisibility(false); return; }
	Component->CreateMeshSection_LinearColor(0, Out.Positions, Out.Triangles, Out.Normals, Out.UV, Out.Colours, {}, false);
	Component->SetMaterial(0, Material);
	Component->SetVisibility(true);
}

void FRaceDust::ResetCounters()
{
	LastFrame = INDEX_NONE;
	LastPuffs = PeakPuffs = SmokeSeen = DustSeen = 0;
	DustSamples = DustLogged = 0;
	FirstDust = FirstSmoke = INDEX_NONE;
	DustST = SmokeST = FVector2D::ZeroVector;
}

void FRaceDust::Build(const FSimRecording& Recording, int64 Frame, TFunctionRef<FVector2D(double)> Widths,
	const FVector& Eye, FRaceDustPuffs& Out)
{
	auto Puff = [&](const FVector& C, double Radius, const FLinearColor& Tint)
	{
		const int32 B = Out.Positions.Num();
		AppendBillboard(C, Radius, Eye, Out.Positions, Out.Normals);
		Out.UV.Append({FVector2D(0, 0), FVector2D(1, 0), FVector2D(0, 1), FVector2D(1, 1)});
		Out.Colours.Append({Tint, Tint, Tint, Tint});
		Out.Triangles.Append({B, B + 2, B + 1, B + 1, B + 2, B + 3});
	};
	bool bNewDustST = FirstDust < 0, bNewSmokeST = FirstSmoke < 0;
	static const double SlipSmokeDeg = []{ double D=10.0; FParse::Value(FCommandLine::Get(), TEXT("SimAppSmokeDeg="), D); return D; }();
	static const double TyreSlip = []{ double S=MinSmokeSlip; FParse::Value(FCommandLine::Get(), TEXT("SimAppSmokeSlip="), S); return S; }();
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
		// Samples sit on absolute frames so a puff keeps its place and shape as it ages.
		for (int64 F = Frame - Frame % HistoryStep; F >= 2 && Out.Num() < MaxPuffs; F -= HistoryStep)
		{
			const double Age = static_cast<double>(Frame - F) / SimFrameHz;
			if (Age >= DustLifeS) { break; }
			const bool bTail = F % TailStep == 0;
			if (Age >= FineS && !bTail) { continue; }
			// Puffs that the thinned tail drops fade away before it starts.
			const double Thinning = bTail ? 1.0 : 1.0 - FMath::SmoothStep(1.2, FineS, Age);
			const FSimFrame& At = Recording.Get(F);
			const FSimFrame& Before = Recording.Get(F - 2);
			const SimCarStatus& St = At.Status[Car];
			if (St.run_state == SIM_RUN_WITHDRAWN) { continue; }
			const FVector P = Position(At, Car);
			const FVector Vel = (P - Position(Before, Car)) * (SimFrameHz / 2.0) / 100.0; // m/s
			const double Speed = Vel.Size();
			const FQuat Rot = SimCoords::ToUeRotation(At.Body[Car].orientation);
			const FVector Fwd = Rot.GetForwardVector();
			const FVector FlatFwd = FVector(Fwd.X, Fwd.Y, 0.0).GetSafeNormal();
			const uint32 Key = static_cast<uint32>(Car * 7919 + F * 31);
			const FVector2D Width = Widths(St.s);
			const double Over = St.t > 0.0 ? St.t - Width.X : -St.t - Width.Y;
			// Well inside the asphalt no wheel can reach gravel.
			if (Speed > MinDustSpeed && Over >= -2.5)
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
					if (bNewDustST) { DustST = FVector2D(St.s, St.t); bNewDustST = false; }
					++DustSamples;
					DustLogged += At.bWheelAudio && ((At.WheelAudio[Car][Side] & 7) == 4 || (At.WheelAudio[Car][2 + Side] & 7) == 4);
					const FVector Jit((Hash01(Key + Side * 5) - 0.5) * 60.0, (Hash01(Key + 9 + Side) - 0.5) * 60.0, 0.0);
					const FVector Pos = Contact + Jit - FlatFwd * (Speed * 100.0 * 0.12 * 0.7 * (1.0 - FMath::Exp(-Age / 0.7)))
						+ FVector(0, 0, 40.0 + 190.0 * L);
					const double Radius = 90.0 + 260.0 * FMath::Sqrt(L) * (0.7 + 0.6 * Hash01(Key + 3));
					const double A = 0.46 * Power * (1.0 - FMath::SmoothStep(0.30, 1.0, L)) * Thinning;
					Puff(Pos, Radius, FLinearColor(0.50f, 0.41f, 0.29f, static_cast<float>(A)));
					++Out.Dust;
				}
			}
			// Tyre smoke: heading versus the direction of travel (sliding), on the asphalt.
			if (Over <= 0.0 && Speed > MinSmokeSpeed && Age < SmokeLifeS && RearTyreSliding(At, Car, TyreSlip))
			{
				const FVector VelDir = FVector(Vel.X, Vel.Y, 0.0).GetSafeNormal();
				const double Slip = FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct(VelDir, FlatFwd), -1.0, 1.0)));
				if (Slip > SlipSmokeDeg)
				{
					const double L = Age / SmokeLifeS;
					const double Power = FMath::Clamp((Slip - SlipSmokeDeg) / 18.0 + 0.25, 0.25, 1.0);
					if (bNewSmokeST) { SmokeST = FVector2D(St.s, St.t); bNewSmokeST = false; }
					for (int32 Side = -1; Side <= 1; Side += 2)
					{
						const FVector Right(-FlatFwd.Y, FlatFwd.X, 0.0);
						const FVector Pos = P - FlatFwd * 130.0 + Right * Side * 85.0
							+ FVector(0, 0, 25.0 + 120.0 * L) - VelDir * (Speed * 100.0 * 0.05 * 0.5 * (1.0 - FMath::Exp(-Age / 0.5)));
						const double Radius = 55.0 + 150.0 * FMath::Sqrt(L);
						const double A = 0.42 * Power * (1.0 - FMath::SmoothStep(0.2, 1.0, L)) * Thinning;
						Puff(Pos, Radius, FLinearColor(0.90f, 0.90f, 0.90f, static_cast<float>(A)));
						++Out.Smoke;
					}
				}
			}
		}
	}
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

namespace
{
	// Cars driving straight along +X at 30 m/s, 4 m right of the centre of a 7 m half-width road.
	void RecordStraight(FSimRecording& Tape, int32 Frames, int32 Cars, double YawDeg, bool bWheels, uint16 Surface, double Slip, int32 SlideUntil)
	{
		for (int32 F = 0; F < Frames; ++F)
		{
			FSimFrame* Out = Tape.BeginAppend();
			FMemory::Memzero(*Out);
			Out->CarCount = Cars;
			Out->bWheelAudio = bWheels;
			const double Yaw = F < SlideUntil ? FMath::DegreesToRadians(YawDeg) : 0.;
			for (int32 C = 0; C < Cars; ++C)
			{
				Out->Body[C].position[0] = 30. * F / SimFrameHz;
				Out->Body[C].position[2] = C * 0.01;
				// Heading is rotated about the sim's up axis; velocity stays along +X.
				Out->Body[C].orientation[1] = FMath::Sin(Yaw / 2);
				Out->Body[C].orientation[3] = FMath::Cos(Yaw / 2);
				Out->Status[C].t = -4.;
				const uint16 Code = uint16(Surface | (uint16(FMath::RoundToInt((F < SlideUntil ? Slip : 0.05) / .45 * 127.)) << 9));
				for (int32 W = 0; W < 4; ++W) { Out->WheelAudio[C][W] = Code; }
			}
			Tape.Publish();
		}
	}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FRaceDustPersistenceTest, "RaceSpectator.Dust.Smoke",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FRaceDustPersistenceTest::RunTest(const FString&)
{
	const auto Widths = [](double) { return FVector2D(7., 7.); };
	auto Count = [&](FSimRecording& Tape, int64 Frame)
	{
		FRaceDust Dust;
		FRaceDustPuffs Out;
		Dust.Build(Tape, Frame, Widths, FVector(0, 0, 5000), Out);
		return Out;
	};
	{
		FSimRecording Tape(600);
		RecordStraight(Tape, 360, 4, 2., true, 1, 0.08, 360);
		for (int64 F = 0; F < 360; F += 7) { TestEqual(TEXT("Normal driving makes no smoke"), Count(Tape, F).Num(), 0); }
	}
	{
		FSimRecording Tape(600);
		RecordStraight(Tape, 120, 1, 30., false, 1, 0.3, 120);
		TestEqual(TEXT("No smoke without wheel data (before green)"), Count(Tape, 100).Num(), 0);
	}
	{
		FSimRecording Tape(600);
		RecordStraight(Tape, 120, 1, 30., true, 3, 0.3, 120);
		TestEqual(TEXT("No tyre smoke from grass"), Count(Tape, 100).Num(), 0);
	}
	{
		FSimRecording Tape(600);
		RecordStraight(Tape, 400, 1, 25., true, 1, 0.3, 84);
		TestTrue(TEXT("Smoke hangs 1.5 s after the slide"), Count(Tape, 84 + 90).Smoke > 0);
		TestEqual(TEXT("Smoke is gone 1.9 s after the slide"), Count(Tape, 84 + 115).Smoke, 0);
		const FRaceDustPuffs A = Count(Tape, 90), Again = Count(Tape, 90);
		TestTrue(TEXT("Same frame, same puffs"), A.Positions == Again.Positions && A.Num() > 0);
		// One frame later the same puffs remain, only aged.
		const FRaceDustPuffs Next = Count(Tape, 91);
		int32 Kept = 0;
		for (int32 I = 0; I + 3 < A.Positions.Num(); I += 4)
		{
			const FVector Centre = (A.Positions[I] + A.Positions[I + 3]) * .5;
			for (int32 J = 0; J + 3 < Next.Positions.Num(); J += 4)
				if (FVector::Dist(Centre, (Next.Positions[J] + Next.Positions[J + 3]) * .5) < 30.) { ++Kept; break; }
		}
		TestTrue(TEXT("Puffs persist between frames"), Kept * 3 >= A.Num() * 2);
	}
	{
		// Gravel dust: a car crosses a ten metre gravel patch outside the road edge.
		FVenueSurfaceQuad Gravel{};
		Gravel.Material = 2;
		Gravel.P[0] = FVector(10, 0, -5);
		Gravel.P[1] = FVector(20, 0, -5);
		Gravel.P[2] = FVector(10, 0, 5);
		Gravel.P[3] = FVector(20, 0, 5);
		DustSurfaces.Source = nullptr;
		DustSurfaces.Cells.Reset();
		for (int32 X = 0; X <= 3; ++X)
			for (int32 Z = -1; Z <= 0; ++Z) { DustSurfaces.Cells.FindOrAdd(FIntPoint(X, Z)).Add(&Gravel); }
		FSimRecording Tape(600);
		for (int32 F = 0; F < 300; ++F)
		{
			FSimFrame* Out = Tape.BeginAppend();
			FMemory::Memzero(*Out);
			Out->CarCount = 1;
			Out->Body[0].position[0] = 30. * F / SimFrameHz;
			Out->Body[0].position[1] = .555;
			Out->Body[0].orientation[3] = 1.;
			Out->Status[0].t = -8.;
			for (int32 W = 0; W < 4; ++W)
			{
				Out->Wheel[W].position[0] = Out->Body[0].position[0];
				Out->Wheel[W].position[1] = F == 0 ? .345 : .355; // full droop, then 1 cm compressed
			}
			Tape.Publish();
		}
		auto Peak = [&](int64 Frame)
		{
			float Max = 0.f;
			for (const FLinearColor& C : Count(Tape, Frame).Colours) { Max = FMath::Max(Max, C.A); }
			return Max;
		};
		TestTrue(TEXT("Dust on gravel"), Peak(39) > 0.f);
		TestTrue(TEXT("Dust still dense 0.5 s after leaving"), Peak(69) >= .9f * Peak(39));
		TestTrue(TEXT("Dust hangs 2 s after leaving"), Peak(39 + 120) > 0.f);
		TestEqual(TEXT("Dust gone after 3 s"), Count(Tape, 39 + 183).Dust, 0);
		DustSurfaces.Cells.Reset();
	}
	{
		FSimRecording Tape(600);
		RecordStraight(Tape, 300, SimMaxCars, 30., true, 1, 0.4, 300);
		TestTrue(TEXT("Twenty four sliding cars stay within the cap"), Count(Tape, 290).Num() <= MaxPuffs + 4);
	}
	return true;
}
#endif

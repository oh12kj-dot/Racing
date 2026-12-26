#include "RaceImpactFx.h"

#include "CourseLook.h"
#include "RaceSpectator.h"
#include "RaceRoster.h"
#include "SimCoords.h"
#include "SimRecording.h"

#include "Components/LineBatchComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "HAL/FileManager.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Math/RandomStream.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "ProceduralMeshComponent.h"

namespace
{
	// ---- Brake heat -------------------------------------------------------------------------
	// Heat is the brake work of the last few seconds, faded with a 2.5 s cooling time. Samples sit
	// on fixed frames (multiples of HeatStep) so the glow does not flicker as the picture advances.
	constexpr int32 HeatStep = 4;
	constexpr int32 HeatWindow = SimFrameHz * 4;
	constexpr double CoolSeconds = 2.5;
	constexpr double GlowFrom = 25.0, GlowSpan = 85.0; // brake-pedal x m/s x s
	constexpr double RearShare = 0.7;                 // rear brakes do less of the work

	// ---- Sparks and debris ------------------------------------------------------------------
	constexpr int32 SparkWindow = 24;              // frames: the longest spark life of the former lines
	constexpr int32 LongSparkWindow = 42;
	constexpr int32 DebrisWindow = SimFrameHz * 3; // frames: the longest debris life
	constexpr double KerbSpeed = 35.0;             // m/s
	constexpr int32 KerbLoad = 54;                 // of 63 (about 4.5 kN on the tyre)
	constexpr double BottomSpeed = 50.0;           // m/s
	constexpr double BottomAccel = 1100.0;         // cm/s^2 upward body acceleration
	constexpr double Gravity = 980.0;              // cm/s^2
	constexpr double TyreRadiusCm = 33.0;
	constexpr double CullCm = 25000.0;             // draw sparks only for cars within 250 m of the camera
	constexpr int32 MaxLines = 2000;

	const TCHAR* const Corners[4] = {TEXT("fl"), TEXT("fr"), TEXT("rl"), TEXT("rr")};

	// How each class warms: steel GT3 discs glow at the end of a big stop; carbon Formula discs flare at once and
	// fade as fast; the discs of a road car only after the longest stops. In a recorded race the hottest front
	// disc reaches 46 (GT3), 34 (Formula) and 41 (road), and 97% of the warm moments stay under 40, 30 and 30.
	struct FBrakeClass { double Cool, From, Span, RearShare; float Hot, Gain; };
	const FBrakeClass& BrakesOf(ECourseCar Class)
	{
		static const FBrakeClass B[3] = {
			{2.2, 20.0, 27.0, 0.62, 1.0f, 5.5f},
			{1.1, 12.0, 20.0, 0.72, 1.35f, 8.0f},
			{2.8, 29.0, 16.0, 0.50, 0.8f, 5.0f}};
		return B[int32(Class)];
	}

	double Heat(const FSimRecording& Rec, int64 Frame, int32 Car, double Cool = CoolSeconds)
	{
		double H = 0.0;
		const int64 Last = Frame - Frame % HeatStep;
		for (int64 F = Last; F >= 0 && F > Frame - HeatWindow; F -= HeatStep)
		{
			const FSimFrame& K = Rec.Get(F);
			if (Car >= int32(K.CarCount)) { continue; }
			const double Brake = K.Pedals[Car].brake;
			const double Speed = FMath::Abs(K.Status[Car].speed_mps);
			if (!FMath::IsFinite(Brake) || !FMath::IsFinite(Speed) || Brake <= 0.0) { continue; }
			const double Age = double(Frame - F) / SimFrameHz;
			H += FMath::Min(Brake, 1.0) * Speed * FMath::Exp(-Age / Cool) * HeatStep / SimFrameHz;
		}
		return H;
	}

	float GlowOf(double H, double From = GlowFrom, double Span = GlowSpan)
	{
		return float(FMath::SmoothStep(0.0, 1.0, FMath::Clamp((H - From) / Span, 0.0, 1.0)));
	}

	bool Racing(const SimCarStatus& S)
	{
		return S.pit_phase == SIM_PIT_RACING && S.run_state == SIM_RUN_RUNNING;
	}

	FVector BodyAt(const FSimFrame& K, int32 C) { return SimCoords::ToUeLocation(K.Body[C].position); }
	FVector HubAt(const FSimFrame& K, int32 C, int32 W) { return SimCoords::ToUeLocation(K.Wheel[C * 4 + W].position); }

	// Kerb strike at frame E: the wheel index, or INDEX_NONE.
	int32 KerbStrike(const FSimFrame& K, int32 C)
	{
		if (!K.bWheelAudio || !Racing(K.Status[C]) || FMath::Abs(K.Status[C].speed_mps) < KerbSpeed) { return INDEX_NONE; }
		for (int32 W = 0; W < 4; ++W)
		{
			const uint16 A = K.WheelAudio[C][W];
			if ((A & 7) == 2 && ((A >> 3) & 63) >= KerbLoad) { return W; }
		}
		return INDEX_NONE;
	}

	// The floor touching the road over a compression: a sharp upward push on the body at speed.
	bool Bottoming(const FSimRecording& Rec, int64 E, int32 C)
	{
		if (E < 2) { return false; }
		const FSimFrame& K = Rec.Get(E);
		if (!K.bWheelAudio || !Racing(K.Status[C]) || FMath::Abs(K.Status[C].speed_mps) < BottomSpeed) { return false; }
		const double Z0 = BodyAt(K, C).Z, Z1 = BodyAt(Rec.Get(E - 1), C).Z, Z2 = BodyAt(Rec.Get(E - 2), C).Z;
		return (Z0 - 2.0 * Z1 + Z2) * SimFrameHz * SimFrameHz > BottomAccel;
	}

	// A new contact recorded at frame E (the solver keeps the strongest contact so far).
	bool Contact(const FSimRecording& Rec, int64 E, int32 C)
	{
		if (E < 1) { return false; }
		const FSimGrime& A = Rec.Get(E).Grime[C];
		const FSimGrime& B = Rec.Get(E - 1).Grime[C];
		return A.Scuff > 0 && (A.Scuff != B.Scuff || A.ContactX != B.ContactX || A.ContactY != B.ContactY || A.ContactZ != B.ContactZ);
	}

	FRandomStream Seed(int32 C, int64 E, uint32 Salt)
	{
		uint64 X = uint64(E) * 0x9E3779B97F4A7C15ull ^ (uint64(C) << 40) ^ (uint64(Salt) << 52);
		X ^= X >> 31; X *= 0xBF58476D1CE4E5B9ull; X ^= X >> 29;
		return FRandomStream(int32(X & 0x7fffffff));
	}

	FVector Ballistic(const FVector& P0, const FVector& V, double T, double GroundZ)
	{
		FVector P = P0 + V * T + FVector(0, 0, -0.5 * Gravity * T * T);
		P.Z = FMath::Max(P.Z, GroundZ);
		return P;
	}

	// Sparks by class: a Formula car drags its titanium skids, a GT3 car sometimes its floor, a road car only in a crash.
	struct FSparkClass
	{
		int32 Kerb, Floor, Crash;  // sparks per recorded frame; a crash is one burst
		double LifeFrom, LifeTo;   // s
		double KeepFrom, KeepTo;   // share of the car's speed
		double WidthCm;
		FLinearColor Hot, Cool;
		float Gain;                // times white
	};
	const FSparkClass& SparksOf(ECourseCar Class)
	{
		static const FSparkClass S[3] = {
			{3, 4, 34, .20, .50, .50, .85, 1.1, {1.f, .72f, .34f}, {1.f, .30f, .05f}, 9.f},
			{7, 9, 44, .25, .70, .45, .88, 1.3, {1.f, .90f, .70f}, {1.f, .45f, .10f}, 16.f},
			{0, 0, 24, .18, .42, .50, .85, 1.0, {1.f, .66f, .28f}, {1.f, .28f, .05f}, 8.f}};
		return S[int32(Class)];
	}

	// The skid plate under a Formula car reaching the road: the springs as far down as the dips push them.
	constexpr double SkidSpeed = 60.0;      // m/s
	constexpr double SkidTravelCm = 3.1;    // from the static height; 1.5 % of the fast driving gets there
	double SquatCm(const FSimFrame& K, int32 C)
	{
		double Hubs = 0.0;
		for (int32 W = 0; W < 4; ++W) { Hubs += SimCoords::ToUeLocation(K.Wheel[C * 4 + W].position).Z * 0.25; }
		return Hubs - SimCoords::ToUeLocation(K.Body[C].position).Z;
	}
	bool Skidding(const FSimRecording& Rec, int64 E, int32 C)
	{
		const FSimFrame& K = Rec.Get(E);
		if (!K.bWheelAudio || K.Status[C].run_state != SIM_RUN_RUNNING || K.Status[C].speed_mps < SkidSpeed) { return false; }
		return SquatCm(K, C) - SquatCm(Rec.Get(0), C) > SkidTravelCm;
	}

	struct FDraw
	{
		TArray<FBatchedLine> Lines;
		FCourseStreaks Streaks;
		const FSparkClass* Bright = nullptr; // null: the former lines
		FVector Eye = FVector::ZeroVector;
		bool Full() const { return Lines.Num() + Streaks.Num() >= MaxLines; }
		void Spark(const FVector& P0, const FVector& V, double T, double Life, double GroundZ)
		{
			if (T < 0.0 || T > Life || Full()) { return; }
			const FVector Head = Ballistic(P0, V, T, GroundZ);
			const FVector Tail = Ballistic(P0, V, FMath::Max(0.0, T - 0.022), GroundZ);
			const float A = float(1.0 - T / Life);
			if (Bright)
			{
				// The shutter draws the way of 1/60 s; a wide lens far away still gets a pixel or so.
				const FVector From = Ballistic(P0, V, FMath::Max(0.0, T - 1.0 / 60.0), GroundZ);
				const double Width = FMath::Max(Bright->WidthCm, FVector::Dist(Head, Eye) * 0.00016);
				Streaks.Add(Eye, From, Head, Width, FMath::Lerp(Bright->Cool, Bright->Hot, A * A), Bright->Gain * (0.15f + 0.85f * A));
				return;
			}
			const FLinearColor Color(1.f, 0.42f + 0.48f * A, 0.10f + 0.55f * A * A, 1.f);
			Lines.Emplace(Tail, Head, Color, -1.f, 1.1f, SDPG_World);
		}
	};

	void EmitSparks(FDraw& Out, const FVector& Origin, const FVector& CarV, const FVector& Fwd, const FVector& Right,
		double GroundZ, int32 Count, double Spread, double T, FRandomStream R)
	{
		if (const FSparkClass* S = Out.Bright)
		{
			for (int32 I = 0; I < Count; ++I)
			{
				const FVector V = CarV * R.FRandRange(float(S->KeepFrom), float(S->KeepTo)) + Right * R.FRandRange(-1.f, 1.f) * Spread
					+ Fwd * R.FRandRange(-0.4f, 0.4f) * Spread + FVector(0, 0, FMath::Square(R.FRandRange(0.2f, 1.f)) * 1.5 * FMath::Min(Spread, 260.0));
				Out.Spark(Origin + Right * R.FRandRange(-22.f, 22.f), V, T, R.FRandRange(float(S->LifeFrom), float(S->LifeTo)), GroundZ);
			}
			return;
		}
		for (int32 I = 0; I < Count; ++I)
		{
			const FVector V = CarV * R.FRandRange(0.45f, 0.72f) + Right * R.FRandRange(-1.f, 1.f) * Spread
				+ Fwd * R.FRandRange(-0.6f, 0.6f) * Spread + FVector(0, 0, R.FRandRange(60.f, 320.f) * Spread / 260.0);
			const double Life = R.FRandRange(0.18f, 0.40f);
			Out.Spark(Origin, V, T, Life, GroundZ);
		}
	}
}

float FRaceImpactFx::DiscGlow(const FSimRecording& Rec, int64 Frame, int32 Car, bool bFront)
{
	if (Frame < 0 || Frame >= Rec.NumPublished() || Car < 0 || Car >= SimMaxCars) { return 0.f; }
	const double H = Heat(Rec, Frame, Car);
	return GlowOf(bFront ? H : H * RearShare);
}

UProceduralMeshComponent* FRaceImpactFx::MakeRing(USceneComponent* On, const FVector& Centre, int32 Axle, TConstArrayView<double> Faces,
	double Inner, double Outer, UMaterialInterface* Look, FDisc& Disc, double Caliper, double Half)
{
	const int32 U = (Axle + 1) % 3, V = (Axle + 2) % 3;
	constexpr int32 Segments = 40;
	TArray<FVector> P, N;
	TArray<FVector2D> UV;
	TArray<int32> Tri;
	for (const double Face : Faces)
	{
		FVector Normal = FVector::ZeroVector;
		Normal[Axle] = Face < 0.0 ? -1.0 : 1.0;
		const int32 Base = P.Num();
		for (int32 S = 0; S <= Segments; ++S)
		{
			const double Ang = 2.0 * UE_DOUBLE_PI * S / Segments;
			for (int32 K = 0; K < 2; ++K)
			{
				FVector Q = Centre;
				Q[Axle] += Face;
				Q[U] += (K ? Outer : Inner) * FMath::Cos(Ang);
				Q[V] += (K ? Outer : Inner) * FMath::Sin(Ang);
				P.Add(Q);
				N.Add(Normal);
				UV.Add(FVector2D(K, double(S) / Segments));
			}
		}
		for (int32 S = 0; S < Segments; ++S)
		{
			const int32 I = Base + S * 2;
			Tri.Append({I, I + 1, I + 3, I, I + 3, I + 2});
		}
	}
	AActor* Actor = On->GetOwner();
	auto* Ring = NewObject<UProceduralMeshComponent>(Actor);
	Actor->AddInstanceComponent(Ring);
	Ring->SetupAttachment(On);
	Ring->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Ring->SetCastShadow(false);
	Ring->SetVisibleInRayTracing(false);
	Ring->SetVisibility(false);
	Ring->RegisterComponent();
	Ring->CreateMeshSection_LinearColor(0, P, Tri, N, UV, {}, {}, false);
	auto* Material = UMaterialInstanceDynamic::Create(Look, Ring);
	Material->SetScalarParameterValue(TEXT("Hot"), BrakesOf(Class).Hot);
	Material->SetScalarParameterValue(TEXT("Gain"), BrakesOf(Class).Gain);
	Material->SetScalarParameterValue(TEXT("Caliper"), Caliper);
	Material->SetScalarParameterValue(TEXT("Half"), Half);
	Ring->SetMaterial(0, Material);
	Disc.Ring = Ring;
	Disc.Material = Material;
	return Ring;
}

void FRaceImpactFx::Bind(AActor* Owner, const TArray<TArray<TWeakObjectPtr<AActor>>>& CarActors, TConstArrayView<FWheelDisc> WheelDiscs)
{
	if (!Owner || FParse::Param(FCommandLine::Get(), TEXT("SimAppNoImpactFx"))) { return; }
	bGlow = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoBrakeGlow"));
	bSparks = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoSparks"));

	UMaterialInterface* Lamp = bGlow ? LoadObject<UMaterialInterface>(nullptr,
		TEXT("/Game/Spike/CarEffects/M_GT3TailLens.M_GT3TailLens"), nullptr, LOAD_NoWarn) : nullptr;
	UMaterialInterface* Radial = bGlow && CourseLook::ClassBrakeGlow() ? LoadObject<UMaterialInterface>(nullptr,
		TEXT("/Game/Spike/Materials/M_CourseBrakeGlow.M_CourseBrakeGlow"), nullptr, LOAD_NoWarn) : nullptr;
	bRadial = Radial != nullptr;
	for (const FWheelDisc& D : WheelDiscs)
	{
		if (!Radial || !D.Wheel || D.Car < 0 || D.Car >= SimMaxCars) { continue; }
		FDisc& Disc = Discs.AddDefaulted_GetRef();
		Disc.Car = D.Car;
		Disc.bFront = D.bFront;
		const double Faces[] = {D.Face};
		MakeRing(D.Wheel, FVector::ZeroVector, 1, Faces, D.Inner, D.Outer, Radial, Disc, D.Caliper, D.Half);
	}
	// UpdateGlow keeps one heat per car in a SimMaxCars array indexed by Disc.Car.
	for (int32 C = 0; Lamp && C < CarActors.Num() && C < SimMaxCars; ++C)
	{
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
			if (!Mesh) { continue; }
			const FString Name = Mesh->GetName();
			if (!Name.StartsWith(TEXT("brake_disc_"))) { continue; }
			int32 Corner = INDEX_NONE;
			for (int32 W = 0; W < 4; ++W) { if (Name.EndsWith(Corners[W])) { Corner = W; } }
			const FBox Box = Mesh->GetBoundingBox();
			if (Corner == INDEX_NONE || !Box.IsValid) { continue; }

			// The disc mesh is in car space; its thinnest box axis is the axle. A ring on both faces,
			// just outside the metal, covers the swept braking band (not the hub or the hat).
			const FVector Centre = Box.GetCenter(), Ext = Box.GetExtent();
			int32 Axle = 0;
			for (int32 A = 1; A < 3; ++A) { if (Ext[A] < Ext[Axle]) { Axle = A; } }
			const int32 U = (Axle + 1) % 3, V = (Axle + 2) % 3;
			const double Radius = FMath::Min(Ext[U], Ext[V]);
			if (Radius < 5.0) { continue; }
			if (Radial)
			{
				FDisc& Disc = Discs.AddDefaulted_GetRef();
				Disc.Car = C;
				Disc.bFront = Corner < 2;
				const double Faces[] = {-(Ext[Axle] + 0.25), Ext[Axle] + 0.25};
				MakeRing(Comp, Centre, Axle, Faces, 0.58 * Radius, 0.97 * Radius, Radial, Disc, UE_DOUBLE_HALF_PI, 0.47); // build_vehicle.py: 12 o'clock
				continue;
			}
			TArray<FVector> P, N;
			TArray<int32> Tri;
			constexpr int32 Segments = 28;
			for (int32 Face = 0; Face < 2; ++Face)
			{
				const double Side = Face == 0 ? -1.0 : 1.0;
				FVector Normal = FVector::ZeroVector;
				Normal[Axle] = Side;
				const int32 Base = P.Num();
				for (int32 S = 0; S <= Segments; ++S)
				{
					const double Ang = 2.0 * UE_DOUBLE_PI * S / Segments;
					for (const double R : {0.58 * Radius, 0.97 * Radius})
					{
						FVector Q = Centre;
						Q[Axle] += Side * (Ext[Axle] + 0.25);
						Q[U] += R * FMath::Cos(Ang);
						Q[V] += R * FMath::Sin(Ang);
						P.Add(Q);
						N.Add(Normal);
					}
				}
				for (int32 S = 0; S < Segments; ++S)
				{
					const int32 I = Base + S * 2;
					// M_GT3TailLens is two-sided, so one winding is enough.
					Tri.Append({I, I + 1, I + 3, I, I + 3, I + 2});
				}
			}
			auto* Ring = NewObject<UProceduralMeshComponent>(Comp->GetOwner());
			Comp->GetOwner()->AddInstanceComponent(Ring);
			Ring->SetupAttachment(Comp);
			Ring->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			Ring->SetCastShadow(false);
			Ring->SetVisibility(false);
			Ring->RegisterComponent();
			Ring->CreateMeshSection_LinearColor(0, P, Tri, N, {}, {}, {}, false);
			auto* Material = UMaterialInstanceDynamic::Create(Lamp, Ring);
			Ring->SetMaterial(0, Material);
			FDisc& Disc = Discs.AddDefaulted_GetRef();
			Disc.Car = C;
			Disc.bFront = Corner < 2;
			Disc.Ring = Ring;
			Disc.Material = Material;
		}
	}

	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP course_vfx brake_glow=%d discs=%d"), bRadial ? 2 : 1, Discs.Num());
	if (bSparks)
	{
		// Not on Owner: a game mode is a hidden actor, and nothing attached to it is ever drawn.
		AActor* Shown = Owner->GetWorld()->SpawnActor<AActor>();
		auto* Root = NewObject<USceneComponent>(Shown);
		Shown->AddInstanceComponent(Root);
		Shown->SetRootComponent(Root);
		Root->RegisterComponent();
		auto* Batch = NewObject<ULineBatchComponent>(Shown, TEXT("ImpactSparks"));
		Shown->AddInstanceComponent(Batch);
		Batch->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Batch->SetCastShadow(false);
		Batch->bCalculateAccurateBounds = true;
		Batch->RegisterComponent();
		Lines = Batch;
		if (CourseLook::Sparks()) { Streaks = FCourseStreaks::Make(Shown, TEXT("BrightSparks")); }
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP course_vfx sparks=%d"), Streaks.IsValid() ? 2 : 1);
	}
	bBound = !Discs.IsEmpty() || Lines.IsValid();
}

void FRaceImpactFx::Update(const FSimRecording& Rec, int64 Frame, const FVector& Eye)
{
	if (!bBound || Frame < 0 || Frame >= Rec.NumPublished() || (Frame == LastFrame && Eye.Equals(LastEye, 0.2))) { return; }
	// A paused picture still needs its sparks when the camera arrives or moves.
	if (Frame != LastFrame) { UpdateGlow(Rec, Frame); }
	LastFrame = Frame;
	LastEye = Eye;
	DrawParticles(Rec, Frame, Eye);
}

void FRaceImpactFx::UpdateGlow(const FSimRecording& Rec, int64 Frame)
{
	if (Discs.IsEmpty()) { return; }
	double CarHeat[SimMaxCars];
	for (double& H : CarHeat) { H = -1.0; }
	int32 Lit = 0;
	const FBrakeClass& Brakes = BrakesOf(Class);
	for (FDisc& Disc : Discs)
	{
		if (CarHeat[Disc.Car] < 0.0) { CarHeat[Disc.Car] = Heat(Rec, Frame, Disc.Car, bRadial ? Brakes.Cool : CoolSeconds); }
		const double H = CarHeat[Disc.Car] * (Disc.bFront ? 1.0 : bRadial ? Brakes.RearShare : RearShare);
		const float G = bRadial ? GlowOf(H, Brakes.From, Brakes.Span) : GlowOf(H);
		UProceduralMeshComponent* Ring = Disc.Ring.Get();
		UMaterialInstanceDynamic* Material = Disc.Material.Get();
		if (!Ring || !Material) { continue; }
		const bool bShow = G >= 0.03f;
		Lit += bShow;
		if (Ring->IsVisible() != bShow) { Ring->SetVisibility(bShow); }
		if (!bShow || FMath::Abs(G - Disc.Shown) < 0.01f) { continue; }
		if (Disc.bFront && G >= 0.6f && Disc.Shown < 0.6f)
		{
			UE_LOG(LogTemp, Verbose, TEXT("SIMAPP course_glow car=%d t=%.2f heat=%.0f"), Disc.Car + 1, double(Frame) / SimFrameHz, H);
		}
		Disc.Shown = G;
		if (bRadial) { Material->SetScalarParameterValue(TEXT("Glow"), G); continue; }
		// Dull cherry red when warm, orange when very hot.
		const FLinearColor Cool(0.55f, 0.035f, 0.0f), Hot(1.0f, 0.36f, 0.04f);
		Material->SetVectorParameterValue(TEXT("LampColor"), FLinearColor::LerpUsingHSV(Cool, Hot, G * G));
		Material->SetScalarParameterValue(TEXT("LampEmission"), 0.6f + 13.f * FMath::Pow(G, 1.6f));
	}
	GlowFrames += Lit > 0;
	GlowFramesPeak = FMath::Max(GlowFramesPeak, Lit);
}

void FRaceImpactFx::DrawParticles(const FSimRecording& Rec, int64 Frame, const FVector& Eye)
{
	ULineBatchComponent* Batch = Lines.Get();
	if (!Batch) { return; }
	FDraw Out;
	Out.Eye = Eye;
	Out.Bright = Streaks.IsValid() ? &SparksOf(Class) : nullptr;
	const int32 SparkFor = Out.Bright ? LongSparkWindow : SparkWindow;
	const FSimFrame& Now = Rec.Get(Frame);
	for (int32 C = 0; C < int32(Now.CarCount) && C < SimMaxCars && !Out.Full(); ++C)
	{
		if (Now.Status[C].run_state == SIM_RUN_WITHDRAWN) { continue; }
		if (FVector::DistSquared(BodyAt(Now, C), Eye) > CullCm * CullCm) { continue; }

		// Debris lives longest, so one pass over its window finds every event that still shows.
		for (int64 E = FMath::Max<int64>(1, Frame - DebrisWindow); E <= Frame && !Out.Full(); ++E)
		{
			const double T = double(Frame - E) / SimFrameHz;
			const bool bSparkAge = Frame - E <= SparkFor;
			const bool bContact = Contact(Rec, E, C);
			int32 Kerb = INDEX_NONE;
			bool bBottom = false;
			if (bSparkAge)
			{
				Kerb = KerbStrike(Rec.Get(E), C);
				bBottom = Kerb == INDEX_NONE && (Out.Bright && Class == ECourseCar::Formula ? Skidding(Rec, E, C) : Bottoming(Rec, E, C));
				if (Out.Bright && Out.Bright->Kerb == 0) { Kerb = INDEX_NONE; bBottom = false; }
			}
			if (!bContact && Kerb == INDEX_NONE && !bBottom) { continue; }

			const FSimFrame& K = Rec.Get(E);
			const FSimFrame& Prev = Rec.Get(E - 1);
			const FQuat Rot = SimCoords::ToUeRotation(K.Body[C].orientation);
			const FVector Body = BodyAt(K, C);
			const FVector CarV = (Body - BodyAt(Prev, C)) * SimFrameHz;
			const FVector Fwd = Rot.GetAxisX(), Right = Rot.GetAxisY();
			double GroundZ = TNumericLimits<double>::Max();
			FVector HubMid = FVector::ZeroVector, RearMid = FVector::ZeroVector;
			for (int32 W = 0; W < 4; ++W)
			{
				const FVector Hub = HubAt(K, C, W);
				GroundZ = FMath::Min(GroundZ, Hub.Z - TyreRadiusCm);
				HubMid += Hub * 0.25;
				if (W >= 2) { RearMid += Hub * 0.5; }
			}

			if (Kerb != INDEX_NONE)
			{
				SeenKerbHits.Add(int64(C) << 40 | E);
				// Under the floor beside the wheel that struck the kerb.
				FVector At = FMath::Lerp(HubAt(K, C, Kerb), HubMid, 0.35);
				At.Z = GroundZ + 2.0;
				EmitSparks(Out, At, CarV, Fwd, Right, GroundZ, Out.Bright ? Out.Bright->Kerb : 3, 200.0, T, Seed(C, E, 1));
			}
			if (bBottom)
			{
				SeenBottoming.Add(int64(C) << 40 | E);
				// The plank under the middle of the car, a little to the rear.
				FVector At = FMath::Lerp(HubMid, RearMid, 0.4);
				At.Z = GroundZ + 2.0;
				EmitSparks(Out, At, CarV, Fwd, Right, GroundZ, Out.Bright ? Out.Bright->Floor : 4, 240.0, T, Seed(C, E, 2));
			}
			if (bContact)
			{
				SeenContacts.Add(int64(C) << 40 | E);
				const FSimGrime& G = K.Grime[C];
				const double Strength = G.Scuff / 255.0;
				const FVector Hit = Body + Rot.RotateVector(FVector(G.ContactX, G.ContactY, G.ContactZ));
				FVector Out2D = (Hit - Body);
				Out2D.Z = 0.0;
				Out2D = Out2D.GetSafeNormal(UE_SMALL_NUMBER, Right);
				if (bSparkAge)
				{
					// Struck metal keeps up with the car it left, or the burst streams back over its own windscreen.
					EmitSparks(Out, Hit, Out.Bright ? CarV * 1.22 : CarV, Out2D, Right, GroundZ, Out.Bright ? int32(Out.Bright->Crash * (0.5 + Strength)) : 8 + int32(14 * Strength), 300.0 + 500.0 * Strength, T, Seed(C, E, 3));
				}
				// Dark carbon pieces, every third one in the car's paint.
				FRandomStream R = Seed(C, E, 4);
				const FColor Paint = RaceRoster::LiveryOf(C).Body;
				const int32 Pieces = Out.Bright ? 6 + int32(14 * Strength) : 3 + int32(7 * Strength);
				for (int32 I = 0; I < Pieces && !Out.Full(); ++I)
				{
					const FVector V = CarV * R.FRandRange(0.3f, 0.6f) + Out2D * R.FRandRange(150.f, 500.f)
						+ Fwd * R.FRandRange(-120.f, 120.f) + FVector(0, 0, R.FRandRange(120.f, 420.f));
					const double Life = R.FRandRange(1.6f, 2.8f);
					const double Size = R.FRandRange(5.f, 13.f);
					const FVector Axis = R.GetUnitVector();
					const double Spin = R.FRandRange(8.f, 22.f);
					if (T > Life) { continue; }
					// Fall, land and slide a little.
					const double Drop = FMath::Max(0.0, Hit.Z - GroundZ);
					const double Land = (V.Z + FMath::Sqrt(V.Z * V.Z + 2.0 * Gravity * Drop)) / Gravity;
					FVector P;
					double Turn;
					if (T < Land)
					{
						P = Ballistic(Hit, V, T, GroundZ);
						Turn = Spin * T;
					}
					else
					{
						const FVector Flat(V.X, V.Y, 0.0);
						P = Ballistic(Hit, V, Land, GroundZ) + Flat * 0.06 * (1.0 - FMath::Exp(-(T - Land) / 0.25));
						P.Z = GroundZ + 0.6;
						Turn = Spin * Land;
					}
					const FQuat Q(Axis, Turn);
					const FVector A = Q.RotateVector(FVector(Size * 0.5, 0, 0));
					const FVector B = Q.RotateVector(FVector(0, Size * 0.28, 0));
					const FLinearColor Color = I % 3 == 2 ? FLinearColor(Paint) * 0.8f : FLinearColor(0.045f, 0.045f, 0.05f);
					Out.Lines.Emplace(P - A, P + A, Color, -1.f, 2.4f, SDPG_World);
					Out.Lines.Emplace(P - B, P + B, Color, -1.f, 2.0f, SDPG_World);
				}
			}
		}
	}
	Batch->Flush();
	if (!Out.Lines.IsEmpty()) { Batch->DrawLines(MakeArrayView(Out.Lines.GetData(), Out.Lines.Num())); }
	Out.Streaks.Show(Streaks.Get(), 0);
	SparkFrames += !Out.Lines.IsEmpty() || Out.Streaks.Num() > 0;
	LinePeak = FMath::Max(LinePeak, Out.Lines.Num() + Out.Streaks.Num());
}

FString FRaceImpactFx::Census(const FSimRecording& Rec)
{
	int64 Kerb = 0, Bottom = 0, Contacts = 0, HotSamples = 0, Samples = 0;
	float PeakGlow = 0.f;
	const int64 Total = Rec.NumPublished();
	for (int64 E = 1; E < Total; ++E)
	{
		const FSimFrame& K = Rec.Get(E);
		for (int32 C = 0; C < int32(K.CarCount) && C < SimMaxCars; ++C)
		{
			Kerb += KerbStrike(K, C) != INDEX_NONE;
			Bottom += Bottoming(Rec, E, C);
			Contacts += Contact(Rec, E, C);
			if (E % 60 == 0 && K.Status[C].run_state == SIM_RUN_RUNNING)
			{
				const float G = GlowOf(Heat(Rec, E, C));
				HotSamples += G >= 0.03f;
				++Samples;
				PeakGlow = FMath::Max(PeakGlow, G);
			}
		}
	}
	return FString::Printf(TEXT("census_kerb_strike_frames=%lld\ncensus_bottoming_frames=%lld\ncensus_contacts=%lld\n")
		TEXT("census_hot_brake_share=%.4f\ncensus_peak_front_glow=%.3f\n"),
		Kerb, Bottom, Contacts, Samples ? double(HotSamples) / Samples : 0.0, PeakGlow);
}

void FRaceImpactFx::WriteReport(const FString& Path) const
{
	if (Path.IsEmpty()) { return; }
	const FString Text = FString::Printf(
		TEXT("impact_bound=%d\nimpact_glow_discs=%d\nimpact_glow_frames=%lld\nimpact_glow_peak_discs=%d\n")
		TEXT("impact_particle_frames=%lld\nimpact_line_peak=%d\nimpact_kerb_hits=%d\nimpact_bottoming=%d\nimpact_contacts=%d\n"),
		bBound ? 1 : 0, Discs.Num(), GlowFrames, GlowFramesPeak, SparkFrames, LinePeak,
		SeenKerbHits.Num(), SeenBottoming.Num(), SeenContacts.Num());
	FFileHelper::SaveStringToFile(Text, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

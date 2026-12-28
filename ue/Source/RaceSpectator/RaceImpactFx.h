#pragma once

#include "CoreMinimal.h"
#include "CourseSmoke.h"

class AActor;
class FSimRecording;
class ULineBatchComponent;
class UMaterialInstanceDynamic;
class UProceduralMeshComponent;

/**
 * Brake glow, sparks and debris (immersion idea 12, 2026-12-13).
 *
 * - Brake discs glow dull red to orange after hard braking. The heat is rebuilt from the recorded
 *   brake pedal and speed over the last few seconds, so it is the same after a seek or a replay.
 * - Sparks: short bright streaks under the car where it hits a kerb hard at speed or bottoms out
 *   over a compression, and a burst at the point of a car-to-car or barrier contact.
 * - Debris: a few dark pieces thrown from the same contact point; they fall and lie on the road
 *   for a moment.
 *
 * Display only. Every effect is decided from the recorded frames (seeded by car and frame, nothing
 * carried between pictures), and nothing reaches the sim: no puncture, no damage, no change to any
 * lap time or result.
 *
 * -SimAppLegacySparks brings back the thin dim lines of before 2026-12-26.
 * -SimAppNoImpactFx turns all of it off; -SimAppNoBrakeGlow and -SimAppNoSparks turn off one part.
 */
class FRaceImpactFx
{
public:
	// A brake disc inside a wheel mesh: centimetres in the wheel's own space, the axle along Y.
	struct FWheelDisc
	{
		USceneComponent* Wheel = nullptr;
		int32 Car = INDEX_NONE;
		bool bFront = true;
		double Face = 0.0, Inner = 10.0, Outer = 18.0;
		// Where the caliper covers the disc, in the car's side view: radians from forward towards up, and half its length.
		double Caliper = UE_DOUBLE_HALF_PI, Half = 0.47;
	};
	void Bind(AActor* Owner, const TArray<TArray<TWeakObjectPtr<AActor>>>& CarActors, TConstArrayView<FWheelDisc> WheelDiscs = {});
	void Update(const FSimRecording& Rec, int64 Frame, const FVector& Eye);
	void WriteReport(const FString& Path) const;
	// Read-only count over the whole recording: kerb strikes, bottoming and contacts, and hot-brake frames.
	static FString Census(const FSimRecording& Rec);
	bool IsBound() const { return bBound; }
	// How many sparks, how hot and what makes them depend on the class. Before Bind or Update.
	void SetClass(ECourseCar InClass) { Class = InClass; }

	// 0..1 glow of one disc at Frame. Front discs run hotter than rear ones.
	static float DiscGlow(const FSimRecording& Rec, int64 Frame, int32 Car, bool bFront);

private:
	struct FDisc
	{
		int32 Car = INDEX_NONE;
		bool bFront = true;
		TWeakObjectPtr<UProceduralMeshComponent> Ring;
		TWeakObjectPtr<UMaterialInstanceDynamic> Material;
		float Shown = 0.f;
	};
	UProceduralMeshComponent* MakeRing(USceneComponent* On, const FVector& Centre, int32 Axle, TConstArrayView<double> Faces, double Inner, double Outer, UMaterialInterface* Look, FDisc& Disc, double Caliper, double Half);
	void UpdateGlow(const FSimRecording& Rec, int64 Frame);
	void DrawParticles(const FSimRecording& Rec, int64 Frame, const FVector& Eye);

	TArray<FDisc> Discs;
	TWeakObjectPtr<ULineBatchComponent> Lines;
	TWeakObjectPtr<UProceduralMeshComponent> Streaks; // daylight sparks; the line batch cannot be brighter than white
	ECourseCar Class = ECourseCar::GT3; // of the race
	ECourseCar ClassOf(int32 Car) const { return RaceLineup::ClassOf(Car, Class); }
	bool bRadial = false; // the shaded disc of 2026-12-26; false: the former flat ring
	bool bBound = false, bGlow = false, bSparks = false;
	int64 LastFrame = INDEX_NONE;
	FVector LastEye = FVector::ZeroVector;

	// Report counters.
	int32 GlowFramesPeak = 0;
	int64 GlowFrames = 0, SparkFrames = 0;
	int32 LinePeak = 0;
	TSet<int64> SeenKerbHits, SeenBottoming, SeenContacts;
};

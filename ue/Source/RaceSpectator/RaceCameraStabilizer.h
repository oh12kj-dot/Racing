#pragma once

#include "CoreMinimal.h"
#include "RaceDirector.h"

// Separate from editorial shot selection: a logical story refresh does not recut the
// camera if it stays on the same tripod. Grid, garage and moving rigs depend on the subject.
namespace RaceCameraStabilizer
{
	inline bool SameEye(const FShot& A, const FShot& B)
	{
		if (A.Kind != B.Kind || A.Cam != B.Cam || A.BroadcastRig != B.BroadcastRig) return false;
		if (A.Kind == ECamKind::Trackside &&
			(A.BroadcastRig == EBroadcastRig::LongLens || A.BroadcastRig == EBroadcastRig::LowFixed))
			// The same tripod keeps its eye for a new subject, unless the new subject needs it raised
			// higher than it stands (a wall between the eye and the new subject).
			return B.SightLiftCm <= A.SightLiftCm + 15.0;
		return A.Car == B.Car;
	}

	// Analytic critically damped spring (no hard pan deadband, no frame-rate
	// dependent Euler integration). A changing target cannot instantaneously
	// change the eye's angular velocity.
	inline double Spring(double Error, double& Velocity, double Dt, double Frequency)
	{
		const double Slope = Velocity + Frequency * Error;
		const double Decay = FMath::Exp(-Frequency * Dt);
		Velocity = (Velocity - Frequency * Slope * Dt) * Decay;
		return (Error + Slope * Dt) * Decay;
	}

	struct FOperator
	{
		double PitchRate = 0.;
		double YawRate = 0.;
		double FocalRate = 0.;

		void Reset() { PitchRate = YawRate = FocalRate = 0.; }

		FRotator Pan(const FRotator& From, const FRotator& To, double Dt, double Frequency)
		{
			Dt = FMath::Clamp(Dt, 0., .085);
			const FRotator E = (From - To).GetNormalized();
			return FRotator(To.Pitch + Spring(E.Pitch, PitchRate, Dt, Frequency),
				To.Yaw + Spring(E.Yaw, YawRate, Dt, Frequency), 0.).GetNormalized();
		}

		float Zoom(float From, float To, double Dt, double Frequency)
		{
			Dt = FMath::Clamp(Dt, 0., .085);
			// Damp proportionally to the focal length in log space: 100 -> 125 is
			// the same apparent scale change as 200 -> 250.
			const double FromLog = FMath::Loge(FMath::Max(1., double(From)));
			const double ToLog = FMath::Loge(FMath::Max(1., double(To)));
			return static_cast<float>(FMath::Exp(ToLog + Spring(FromLog - ToLog, FocalRate, Dt, Frequency)));
		}
	};

	inline bool SelfTest()
	{
		FShot A;
		A.Cam = 4;
		A.Car = 1;
		A.BroadcastRig = EBroadcastRig::LongLens;
		FShot B = A;
		B.Car = 3;
		B.StartT = 23.;
		if (!SameEye(A, B)) return false;
		++B.Cam;
		if (SameEye(A, B)) return false;
		FOperator One, Many;
		const FRotator Start(0., 179., 0.), Target(0., -168., 0.);
		const FRotator Single = One.Pan(Start, Target, .08, 19.);
		FRotator Multiple = Start;
		for (int32 I = 0; I < 8; ++I) Multiple = Many.Pan(Multiple, Target, .01, 19.);
		if (!Single.Equals(Multiple, .001) || FMath::Abs((Single - Start).GetNormalized().Yaw) > 10.) return false;
		FOperator Zoomer;
		const float Next = Zoomer.Zoom(75.f, 280.f, 1. / 60., 7.);
		return FMath::IsFinite(Next) && Next >= 75.f && Next < 85.f;
	}
}

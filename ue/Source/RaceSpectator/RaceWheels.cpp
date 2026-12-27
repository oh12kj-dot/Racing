#include "RaceWheels.h"

#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "SimCoords.h"

namespace RaceWheels
{
namespace
{
const TCHAR* const WheelSuffixes[WheelsPerCar] = {TEXT("fl"), TEXT("fr"), TEXT("rl"), TEXT("rr")};
const TCHAR* const WheelPrefixes[] = {TEXT("tyre"), TEXT("wheel"), TEXT("brake_disc"), TEXT("brake_caliper")};
}

FTransform CarTransform(const SimPose& P, double CgHeightM)
{
	const FQuat Rot = SimCoords::ToUeRotation(P.orientation);
	const FVector Loc = SimCoords::ToUeLocation(P.position) + Rot.RotateVector(FVector(0.0, 0.0, -CgHeightM * 100.0));
	return FTransform(Rot, Loc);
}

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

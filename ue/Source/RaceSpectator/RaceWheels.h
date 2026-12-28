#pragma once
#include "CoreMinimal.h"
#include "RoadSportRoster.h"
#include "SimRecording.h"

/** The car meshes of the level that follow the recorded body and hub poses. */
namespace RaceWheels
{
	constexpr int32 WheelsPerCar = 4;
	enum class EWheelPart : uint8 { Tyre, Rim, Disc, Caliper };

	struct FWheelPartBinding
	{
		int32 Corner;
		EWheelPart Part;
		FVector Pivot;
		double TyreRadiusCm;
	};

	struct FRenderPartBinding
	{
		TWeakObjectPtr<AActor> Actor;
		TWeakObjectPtr<UStaticMeshComponent> Visual;
		TOptional<FWheelPartBinding> Wheel;
	};

	struct FWheelPlayback
	{
		TMap<TWeakObjectPtr<AActor>, FWheelPartBinding> Parts;
		TArray<FRenderPartBinding> RenderParts[SimMaxCars];
		int64 LastFrame = -1, LastNext = -1;
		double LastAlpha = -1.0;
	    struct FModel
	    {
	        double Wheelbase=2.75, CgHeight=.42, Distribution=.45, Limiter=7600.;
	    };
	    static constexpr int32 GT3Style=RoadSportRoster::FamilyCount; // the GT3 bodies stand behind the road families
	    FModel Style[GT3Style+5];
	    int32 CarStyle[SimMaxCars]={};
	    bool bModelledGT3=false;
	    double HubOffsetCm = 0.0;
	};

	/** One car between two recorded frames: both poses at the mesh origin, and the shown one. */
	struct FCarPlacing
	{
		const FWheelPlayback::FModel* Model = nullptr; // null: no modelled proportions
		FTransform A, B;
		FVector Loc;
		FQuat Rot;
	};
	struct FWheelVisualPose { FVector Hub; FQuat Wheel, Caliper; };

	/** Finds the wheel parts among one car's actors by mesh name and adds them to Playback. */
	void BindWheelParts(const TArray<TWeakObjectPtr<AActor>>& Actors, FWheelPlayback& Playback);

	/** Body pose of the simulation (centre of gravity) as the mesh origin on the ground. */
	FTransform CarTransform(const SimPose& P, double CgHeightM);
	FQuat CaliperRotation(const FQuat& Body, const FQuat& Wheel);
	FQuat WheelRotation(const FQuat& Caliper, const FQuat& SpinA, const FQuat& SpinB, double Alpha, double SpeedMps, double TyreRadiusCm);
}

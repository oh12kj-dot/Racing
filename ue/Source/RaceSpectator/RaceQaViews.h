#pragma once
#include "CoreMinimal.h"

class FGT3Cockpit;
struct FTrackGeometry;

/** Fixed cameras of the scripted checks (`venueview:NAME` in -SimAppScript=). The product never calls them. */
namespace RaceQaViews
{
	struct FPose { FVector Loc; FRotator Rot; float Focal; };
	struct FScene
	{
		const FString& Name;
		const FTrackGeometry& Track;
		bool bVenueReady;
		bool bRoadRace, bFormulaRace;
		const TArray<FTransform>& Cars;
		int32 ShotCar;
		const FGT3Cockpit& Cockpit;
	};

	/** Places around the circuit. */
	void Venue(const FScene& S, FPose& P);
	/** Places on and around a car; they win over the cockpit view. */
	void Cars(const FScene& S, FPose& P);
}

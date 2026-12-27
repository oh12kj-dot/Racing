#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "TrackMesh.h"
#include "VenueFacilities.h"
#include "VenueMotion.h"
#include "VenueScene.h"
#include "VenueScreens.h"

/** The circuit, its surroundings, the wind and the big screens beside the track. */
class FRaceVenueStage : public FRacePart
{
public:
	explicit FRaceVenueStage(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	bool BuildCircuit();
	void MarkVenue(const TCHAR* Step) const;
	bool BuildVenue(FString& PitJson);
	bool BuildRoadDetail();

	FTrackGeometry Track;
	FVenueScene VenueScene;
	FVenueFacilities VenueFacilities;
	VenueMotion::FDriver VenueWind;
	FVenueScreens VenueScreens;
	bool bVenueSight = false;
};

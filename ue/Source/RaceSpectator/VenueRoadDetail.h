#pragma once

class UWorld;
struct FTrackGeometry;
struct FVenueScene;

bool SpawnVenueRoadDetail(UWorld* World,const FTrackGeometry& Track,const FVenueScene& Scene);
bool RunVenueRoadDetailTest();

#pragma once
#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Command-line options that more than one file needs, or that are needed every frame.
// Read once, on first use: the command line does not change while the app runs.
// An option used at a single place during start-up stays at that place. The full list is
// docs/simapp-options.md (tools/list_simapp_options.py writes it).
struct FSimAppOptions
{
	bool bFreezeCrowd = false;          // -SimAppFreezeCrowd
	bool bNoTracksideFurniture = false; // -SimAppNoTracksideFurniture
	bool bNoRidges = false;             // -SimAppNoRidges
	bool bNoSurfaceWear = false;        // -SimAppNoSurfaceWear
	bool bPip = false;                  // -SimAppPip
	bool bRenderOffscreen = false;      // -RenderOffscreen (engine option)
	TOptional<FString> Garage;          // -SimAppGarage=<class>
	TOptional<FString> GaragePhoto;     // -SimAppGaragePhoto=<camera>, commas included
	TOptional<FString> RoadMeshDump;    // -SimAppRoadMeshDump=<dir>

	static const FSimAppOptions& Get()
	{
		static const FSimAppOptions Options = Read(FCommandLine::Get());
		return Options;
	}

private:
	static FSimAppOptions Read(const TCHAR* Cmd)
	{
		FSimAppOptions O;
		O.bFreezeCrowd = FParse::Param(Cmd, TEXT("SimAppFreezeCrowd"));
		O.bNoTracksideFurniture = FParse::Param(Cmd, TEXT("SimAppNoTracksideFurniture"));
		O.bNoRidges = FParse::Param(Cmd, TEXT("SimAppNoRidges"));
		O.bNoSurfaceWear = FParse::Param(Cmd, TEXT("SimAppNoSurfaceWear"));
		O.bPip = FParse::Param(Cmd, TEXT("SimAppPip"));
		O.bRenderOffscreen = FParse::Param(Cmd, TEXT("RenderOffscreen"));
		FString Value;
		if (FParse::Value(Cmd, TEXT("SimAppGarage="), Value)) { O.Garage = Value; }
		if (FParse::Value(Cmd, TEXT("SimAppGaragePhoto="), Value, false)) { O.GaragePhoto = Value; }
		if (FParse::Value(Cmd, TEXT("SimAppRoadMeshDump="), Value)) { O.RoadMeshDump = Value; }
		return O;
	}
};

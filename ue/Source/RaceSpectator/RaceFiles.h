#pragma once
#include "CoreMinimal.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "SimAppOptions.h"
#include <string>

/** Where the app reads the simulation's inputs and writes its pictures. */
namespace RaceFiles
{
	/** The circuits the app can show, in the order of the setup screen. The ids and names are those of
	 *  assets/tracks/tracks.json; 0 is the default circuit. */
	struct FTrack { const TCHAR* Id; const TCHAR* Name; const TCHAR* Board; }; // Board: the start gantry, capitals and spaces
	inline constexpr FTrack Tracks[] = {
		{TEXT("aoyama_ring"), TEXT("Aoyama Ring"), TEXT("AOYAMA RING")},
		{TEXT("hayakaze_speedway"), TEXT("Hayakaze Speedway"), TEXT("HAYAKAZE")},
		{TEXT("tsuzura_park"), TEXT("Tsuzura Park"), TEXT("TSUZURA PARK")},
		{TEXT("akarimachi_street"), TEXT("Akarimachi Street Circuit"), TEXT("AKARIMACHI")},
		{TEXT("yamabiko_ridge"), TEXT("Yamabiko Ridge"), TEXT("YAMABIKO")},
	};
	/** The circuit of the race being started (game thread; set before its files are read). */
	inline uint32& SelectedTrack() { static uint32 Index = 0; return Index; }
	inline const FTrack& Selected() { return Tracks[SelectedTrack()]; }
	// Sim inputs (track, vehicle, pit, frames, cameras). A packaged build carries them in
	// <project>/SimAssets (copied by package_app.ps1); a source checkout reads <repo>/assets.
	inline FString SimAssetsDir()
	{
		const FString Packaged = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("SimAssets")));
		if (FPaths::DirectoryExists(Packaged))
		{
			return Packaged;
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../assets")));
	}

	// One file of the selected circuit: "track", "pit", "venue", "rules", "frames", "cameras".
	inline FString TrackFile(const TCHAR* Kind)
	{
		return SimAssetsDir() / FString::Printf(TEXT("tracks/%s.%s.json"), Selected().Id, Kind);
	}

	// Where script screenshots go: -SimAppOut=<dir>, else <repo>/target/app1.
	inline FString SimOutDir()
	{
		FString Dir;
		if (FSimAppOptions::Get().Out.Read(Dir))
		{
			return FPaths::ConvertRelativePathToFull(Dir);
		}
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../target/app1")));
	}
	/** Recorded speech that names the default circuit: it is not played on any other. */
	inline bool NamesAnotherCircuit(const FString& English, const FString& Japanese)
	{
		return SelectedTrack() != 0 && (English.Contains(TEXT("Aoyama")) || Japanese.Contains(TEXT("\u9752\u5c71")));
	}
	inline bool LoadUtf8(const FString& Path, std::string& Out)
	{
		FString S;
		if (!FFileHelper::LoadFileToString(S, *Path))
		{
			return false;
		}
		FTCHARToUTF8 Conv(*S);
		Out.assign(Conv.Get(), Conv.Length());
		return true;
	}
}

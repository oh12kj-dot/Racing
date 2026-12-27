#pragma once
#include "CoreMinimal.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "SimAppOptions.h"
#include <string>

/** Where the app reads the simulation's inputs and writes its pictures. */
namespace RaceFiles
{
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

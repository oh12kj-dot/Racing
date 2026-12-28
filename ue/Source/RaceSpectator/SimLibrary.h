#pragma once
#include "CoreMinimal.h"
#include "HAL/PlatformProcess.h"
#include "Misc/Paths.h"

/** The simulation's DLL. It lives next to the module: delay-load would look beside the editor's exe and not find it, so
 *  it is loaded by its full path before the first call. */
namespace SimLibrary
{
	inline FString Path()
	{
		return FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("Binaries/Win64/sim_ffi.dll")));
	}

	/** Null when it cannot be loaded. Kept for the life of the process: the import table and native thread cleanup can
	 *  still refer to it across world travel and after each worker returns. */
	inline void* Load()
	{
		static void* Handle = nullptr;
		if (!Handle) { Handle = FPlatformProcess::GetDllHandle(*Path()); }
		return Handle;
	}
}

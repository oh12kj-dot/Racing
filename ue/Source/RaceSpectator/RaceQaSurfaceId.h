#pragma once
#include "CoreMinimal.h"

/** -SimAppSurfaceIdView: every layer of the ground in one flat colour of its own, so that a picture tells which part drew a
 *  pixel (tools/diagnostics/course_ground/ground.py has the same table). Checks only; Shipping does not have it. */
namespace RaceQaSurfaceId
{
	/** Repaints the ground of this world once. Call when the race is playing: the venue is complete then. */
	void Paint(UWorld* World);
}

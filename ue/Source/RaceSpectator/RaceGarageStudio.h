#pragma once
#include "CoreMinimal.h"

struct FGaragePhotoCamera;

/** The closed, lamp-lit room of the garage's studio view. */
namespace RaceGarageStudio
{
	/** Origin on the floor under the car. With a photo camera: a plain room with even light. */
	AActor* BuildRoom(UWorld* World, const FGaragePhotoCamera& Photo);
}

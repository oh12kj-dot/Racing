#pragma once
#include "CoreMinimal.h"

class ARaceSpectatorGameMode;

/** One role of the race screen, held by value by the game mode. A part has no tick of its own: the order of
 *  a frame stands in the game mode's Tick. It may use the parts below it (docs/ue-architecture.md). */
class FRacePart
{
public:
	FRacePart(const FRacePart&) = delete;
	FRacePart& operator=(const FRacePart&) = delete;

protected:
	explicit FRacePart(ARaceSpectatorGameMode& InHost) : Host(InHost) {}
	UWorld* GetWorld() const;

	ARaceSpectatorGameMode& Host;
};

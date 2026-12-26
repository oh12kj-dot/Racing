#include "RacePart.h"
#include "RaceSpectatorGameMode.h"

UWorld* FRacePart::GetWorld() const { return Host.GetWorld(); }

#pragma once
#include "CoreMinimal.h"

/** The values, the file and its damage. Writes into Folder/race_setup_test. Returns what was wrong, empty when nothing was. */
FString RunRaceSetupSelfTest(const FString& Folder);

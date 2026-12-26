#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "SimWorker.h"

/** The viewer's own steering, throttle and brake in a test drive. */
class FRaceTestDrive : public FRacePart
{
public:
	explicit FRaceTestDrive(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void ShiftUp();
	void ShiftDown();
	void ToggleAutoShift();
	void TickDrive(float DeltaSeconds);

	bool bCmdDriveInput = false;
	FString CmdDriveInput;
	bool bCmdDriveLog = false;
	SimPlayerInput DriveInput{};
	bool bDriveAuto = true;
};

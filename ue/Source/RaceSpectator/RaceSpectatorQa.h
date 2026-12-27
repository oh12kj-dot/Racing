#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "InputCoreTypes.h"

/** Scripts and self-tests. Nothing here runs in an ordinary race. */
class FRaceSpectatorQa : public FRacePart
{
public:
	explicit FRaceSpectatorQa(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	/** Repeat: the same step runs again next frame (it waits, or the app is ending). */
	enum class EScriptStep : uint8 { Unknown, Done, Repeat };

	bool RunSelfTests();
	/** -SimAppCarPanel=old|a|b, until a proposal is chosen. */
	void ApplyHudCheckOptions();
	bool TickMenuTestReport();
	void BeginMenuTestReport();
	void TickMenuTests();
	bool RunSettingsSelfTests();
	bool ReadMenuTests();
	void TickSettingsTest(double MenuAge);
	FString SettingsReport() const;
	void ReportStartMenuTest();
	void RunScript(float DeltaSeconds);
	EScriptStep RunPlaybackStep(const FString& Op, const FString& Arg);
	EScriptStep RunGarageStep(const FString& Op, const FString& Arg);
	EScriptStep RunInputStep(const FString& Op, const FString& Arg);
	EScriptStep RunDisplayStep(const FString& Op, const FString& Arg);
	EScriptStep RunStateReportStep(const FString& Op, const FString& Arg);
	EScriptStep RunHudReportStep(const FString& Op, const FString& Arg);
	EScriptStep RunGt3Step(const FString& Op, const FString& Arg);
	EScriptStep RunCaptureStep(const FString& Op, const FString& Arg);
	bool WriteGaragePhotoProjection(const FString& Path);

	FString SettingsTestReport, SettingsTestCapture;
	double SettingsTestOpenedAt=0., SettingsTestFinishedAt=0.;
	int32 SettingsTestExit=0;
	bool bStartMenuTestMouse = false;
	bool bStartMenuTestRain = false;
	bool bStartMenuTestDamage = false;
	FString StartMenuReportPath;
	FString StartMenuCapturePath;
	FString StartMenuHudCapturePath;
	double StartMenuHudCaptureAt = 0.;
	bool bStartMenuTestFormula = false, bStartMenuTestRoad = false;
	bool bMenuRoundTripFirst=false;
	// Read per frame by TickStartMenu, TickDrive and Tick; cached here with the others.
	bool bCmdGarageMenuTest = false;
	// Verification script (M3).
	TArray<FString> Script;
	int32 ScriptPos = 0;
	double ScriptWaitUntil = 0.0;
	FKey PendingRelease;
	bool bShiftHeld = false;
};

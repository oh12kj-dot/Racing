#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"
#include "GenericPlatform/GenericWindow.h"
#include "RaceDisplayModes.h"

/** Resolution, window mode and HDR. */
class FRaceDisplayControl : public FRacePart
{
public:
	explicit FRaceDisplayControl(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	void SetDisplayResolution(FIntPoint Size, bool bUpscale4K = false);
	void SetDisplayWindowMode(EWindowMode::Type Mode);
	void ReadDisplayPreset();
	void RefreshDisplayRenderScale();
	void ToggleDisplayFullscreen();
	void ApplyDisplaySettings(EWindowMode::Type Mode);
	void CycleDisplayResolution();
	// HDR output. Off by default; toggled from the settings panel.
	// Policy (nit selection, paper-white steps) lives in RaceHdrOutput.h;
	// the HDR on/off state itself is persisted by UGameUserSettings.
	bool IsHdrAvailable() const;
	bool IsHdrEnabled() const;
	int32 HdrPeakNits() const;
	int32 HdrPaperWhiteIndex() const;
	void ToggleHdr();
	void SetHdrPaperWhite(int32 Index);

	FIntPoint DisplayPreset=FIntPoint::ZeroValue;
	FIntPoint LastDisplayViewport=FIntPoint::ZeroValue;
	FIntPoint DisplayRenderSize=FIntPoint::ZeroValue;
	bool bDisplayUpscaled=false;
	TSharedPtr<class FRaceDisplayProbe,ESPMode::ThreadSafe> DisplayProbe;
};

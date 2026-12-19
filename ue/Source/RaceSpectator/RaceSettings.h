#pragma once

#include "CoreMinimal.h"
#include "RaceDisplayPresets.h"
#include "Widgets/SCompoundWidget.h"

class SButton;
class SSlider;

struct FRaceSettingsActions
{
    TFunction<int32()> Resolution;
    TFunction<void(int32)> SetResolution;
    TFunction<int32()> Window;
    TFunction<void(int32)> SetWindow;
    TFunction<FText()> DisplayStatus;
    TFunction<bool(int32)> Enabled;
    TFunction<void(int32)> Toggle;
    TFunction<float(int32)> Volume;
    TFunction<void(int32,float)> SetVolume;
    TFunction<void()> Flush;
    TFunction<void()> Close;
    TFunction<bool()> HdrAvailable;
    TFunction<bool()> HdrEnabled;
    TFunction<void()> ToggleHdr;
    TFunction<int32()> HdrPaperWhite;
    TFunction<void(int32)> SetHdrPaperWhite;
};

class SRaceSettings : public SCompoundWidget
{
public:
    SLATE_BEGIN_ARGS(SRaceSettings) {}
    SLATE_END_ARGS()

    void Construct(const FArguments&, FRaceSettingsActions InActions);
    bool SupportsKeyboardFocus() const override { return true; }
    FReply OnKeyDown(const FGeometry&,const FKeyEvent&) override;
    bool RunWriteCheck();

private:
    FRaceSettingsActions Actions;
    TSharedPtr<SButton> Resolution[RaceDisplayPresets::Count],Window[3],Switch[8],HdrButton,PaperWhite[3],Back; // Switch 5 battle window, 6 5.1 surround, 7 playback bar auto-hide
    TSharedPtr<SSlider> Slider[5];
};

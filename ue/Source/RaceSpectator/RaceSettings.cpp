#include "RaceSettings.h"
#include "RaceAudio.h"
#include "RaceHdrOutput.h"

#include "Brushes/SlateColorBrush.h"
#include "Framework/Application/SlateApplication.h"
#include "Input/Events.h"
#include "InputCoreTypes.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SSlider.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
    const FLinearColor Paper(.94f,.96f,.98f), Muted(.65f,.73f,.80f), Lime(.68f,.97f,.43f);
    const FLinearColor Idle(.125f,.17f,.22f), Active(.22f,.38f,.19f);
    const FSlateColorBrush Shade(FLinearColor(.014f,.022f,.035f,.92f));
    const FSlateColorBrush Card(FLinearColor(.045f,.067f,.09f));

    TSharedRef<STextBlock> Label(const TCHAR* Text,int32 Size,FLinearColor Color,bool bBold=false)
    {
        return SNew(STextBlock).Text(FText::FromString(Text)).ColorAndOpacity(Color)
            .Font(FCoreStyle::GetDefaultFontStyle(bBold?"Bold":"Regular",Size));
    }
    TSharedRef<SButton> Button(const TCHAR* Name,TFunction<void()> Click,TFunction<bool()> Selected={})
    {
        const auto IsSelected=[Selected=MoveTemp(Selected)](){return Selected && Selected();};
        return SNew(SButton)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(12,7))
            .ButtonColorAndOpacity_Lambda([IsSelected](){return FSlateColor(IsSelected()?Active:Idle);})
            .OnClicked_Lambda([Click=MoveTemp(Click)](){Click(); return FReply::Handled();})
            [
                SNew(STextBlock)
                .Text_Lambda([Name,IsSelected](){return IsSelected()?FText::FromString(FString(TEXT("● ")) + Name):FText::FromString(Name);})
                .Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
            ];
    }
}

void SRaceSettings::Construct(const FArguments&,FRaceSettingsActions InActions)
{
    Actions=MoveTemp(InActions);
    const TCHAR* Windows[]={TEXT("ウィンドウ"),TEXT("ボーダーレス"),TEXT("フルスクリーン")};
    const TCHAR* Sw[]={TEXT("全体の音声  M"),TEXT("チーム無線  J"),TEXT("実況  K")};
    const TCHAR* Buses[]={TEXT("無線"),TEXT("実況"),TEXT("車内"),TEXT("ライブカメラ"),TEXT("同乗視点の揺れ")};
    auto ResRow=SNew(SHorizontalBox);
    auto WindowRow=SNew(SHorizontalBox);
    auto HdrRow=SNew(SHorizontalBox);
    auto HdrWhiteRow=SNew(SHorizontalBox);
    auto MixRow=SNew(SHorizontalBox);
    auto SubtitleRow=SNew(SHorizontalBox);
    auto Sliders=SNew(SVerticalBox);
    for(int32 I=0;I<RaceDisplayPresets::Count;++I)
    {
        Resolution[I]=Button(RaceDisplayPresets::Table[I].SettingsLabel,[this,I](){Actions.SetResolution(I);},[this,I](){return Actions.Resolution()==I;});
        ResRow->AddSlot().FillWidth(1.f).Padding(0,0,6,0)[Resolution[I].ToSharedRef()];
    }
    for(int32 I=0;I<3;++I)
    {
        Window[I]=Button(Windows[I],[this,I](){Actions.SetWindow(I);},[this,I](){return Actions.Window()==I;});
        WindowRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[Window[I].ToSharedRef()];
        SAssignNew(Switch[I],SButton)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7))
            .ButtonColorAndOpacity_Lambda([this,I](){return FSlateColor(Actions.Enabled(I)?Active:Idle);})
            .OnClicked_Lambda([this,I](){Actions.Toggle(I); return FReply::Handled();})
            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                .Text_Lambda([this,I,Name=Sw[I]](){
                    return FText::FromString(FString(Name)+(Actions.Enabled(I)?TEXT("   ON"):TEXT("   OFF")));})];
        MixRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[Switch[I].ToSharedRef()];
    }
    // HDR output row: the toggle is disabled with an explanation when the display
    // cannot do HDR (or r.AllowHDR=0). Paper-white steps only matter to HDR mode.
    SAssignNew(HdrButton,SButton)
        .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(12,7))
        .IsEnabled_Lambda([this](){return Actions.HdrAvailable();})
        .ButtonColorAndOpacity_Lambda([this](){return FSlateColor(Actions.HdrEnabled()?Active:Idle);})
        .OnClicked_Lambda([this](){Actions.ToggleHdr(); return FReply::Handled();})
        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
            .Text_Lambda([this](){
                if(!Actions.HdrAvailable()) return FText::FromString(TEXT("HDR 非対応"));
                return FText::FromString(Actions.HdrEnabled()?TEXT("HDR出力   ON"):TEXT("HDR出力   OFF"));})];
    HdrRow->AddSlot().AutoWidth().Padding(0,0,12,0)[HdrButton.ToSharedRef()];
    HdrRow->AddSlot().FillWidth(1).VAlign(VAlign_Center)[
        SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",12)).ColorAndOpacity(Muted)
        .Text_Lambda([this](){
            return FText::FromString(Actions.HdrAvailable()
                ? TEXT("BT.2020 / ST.2084 で出力します")
                : TEXT("このディスプレイではHDRを利用できません"));})];
    HdrWhiteRow->AddSlot().AutoWidth().VAlign(VAlign_Center).Padding(0,0,12,0)[Label(TEXT("HDR 白点"),13,Paper)];
    for(int32 I=0;I<3;++I)
    {
        SAssignNew(PaperWhite[I],SButton)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7))
            .IsEnabled_Lambda([this](){return Actions.HdrAvailable();})
            .ButtonColorAndOpacity_Lambda([this,I](){return FSlateColor(Actions.HdrPaperWhite()==I?Active:Idle);})
            .OnClicked_Lambda([this,I](){Actions.SetHdrPaperWhite(I); return FReply::Handled();})
            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                .Text_Lambda([I](){return FText::FromString(FString::Printf(TEXT("%d nit"),FMath::RoundToInt(RaceHdrOutput::PaperWhiteValue(I))));})];
        HdrWhiteRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[PaperWhite[I].ToSharedRef()];
    }
    const TCHAR* Languages[]={TEXT("英語字幕"),TEXT("日本語字幕")};
    for(int32 I=3;I<5;++I)
    {
        SAssignNew(Switch[I],SButton)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7))
            .ButtonColorAndOpacity_Lambda([this,I](){return FSlateColor(Actions.Enabled(I)?Active:Idle);})
            .OnClicked_Lambda([this,I](){Actions.Toggle(I); return FReply::Handled();})
            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                .Text_Lambda([this,I,Name=Languages[I-3]](){
                    return FText::FromString(FString(Name)+(Actions.Enabled(I)?TEXT("   ON"):TEXT("   OFF")));})];
        SubtitleRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[Switch[I].ToSharedRef()];
    }
    // Immersion ideas 15 and 17: the battle window and 5.1 output; plus the playback bar auto-hide.
    const TCHAR* Extras[]={TEXT("バトル小窓"),TEXT("5.1ch サラウンド"),TEXT("操作バー自動非表示")};
    auto ExtraRow=SNew(SHorizontalBox);
    for(int32 I=5;I<7;++I)
    {
        SAssignNew(Switch[I],SButton)
            .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7))
            .ButtonColorAndOpacity_Lambda([this,I](){return FSlateColor(Actions.Enabled(I)?Active:Idle);})
            .OnClicked_Lambda([this,I](){Actions.Toggle(I); return FReply::Handled();})
            [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
                .Text_Lambda([this,I,Name=Extras[I-5]](){
                    return FText::FromString(FString(Name)+(Actions.Enabled(I)?TEXT("   ON"):TEXT("   OFF")));})];
        ExtraRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[Switch[I].ToSharedRef()];
    }
    // Playback bar auto-hide: its own row, so the battle-window and 5.1 buttons keep their width.
    auto BarRow=SNew(SHorizontalBox);
    SAssignNew(Switch[7],SButton)
        .ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7))
        .ButtonColorAndOpacity_Lambda([this](){return FSlateColor(Actions.Enabled(7)?Active:Idle);})
        .OnClicked_Lambda([this](){Actions.Toggle(7); return FReply::Handled();})
        [SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).ColorAndOpacity(Paper)
            .Text_Lambda([this,Name=Extras[2]](){
                return FText::FromString(FString(Name)+(Actions.Enabled(7)?TEXT("   ON"):TEXT("   OFF")));})];
    BarRow->AddSlot().FillWidth(1).Padding(0,0,6,0)[Switch[7].ToSharedRef()];
    BarRow->AddSlot().FillWidth(1).VAlign(VAlign_Center)[Label(TEXT("約 4 秒操作しないと隠れます"),12,Muted)];
    for(int32 I=0;I<5;++I)
    {
        const float Max=I==4?1.f:FRaceAudio::MaxUserVolume;
        SAssignNew(Slider[I],SSlider).StepSize(.01f/Max).MouseUsesStep(true)
            .SliderBarColor(FLinearColor(.42f,.51f,.60f))
            .SliderHandleColor(Lime).Value_Lambda([this,I,Max](){return Actions.Volume(I)/Max;})
            .OnValueChanged_Lambda([this,I,Max](float V){Actions.SetVolume(I,FMath::RoundToFloat(V*Max*100.f)/100.f);})
            .OnMouseCaptureEnd_Lambda([this](){Actions.Flush();})
            .OnControllerCaptureEnd_Lambda([this](){Actions.Flush();});
        Sliders->AddSlot().AutoHeight().Padding(0,4)[
            SNew(SHorizontalBox)
            + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
                [SNew(SBox).WidthOverride(155)[Label(Buses[I],15,Paper)]]
            + SHorizontalBox::Slot().FillWidth(1).VAlign(VAlign_Center)[Slider[I].ToSharedRef()]
            + SHorizontalBox::Slot().AutoWidth().Padding(16,0,8,0).VAlign(VAlign_Center)
                [SNew(SBox).WidthOverride(49)[SNew(STextBlock)
                    .Font(FCoreStyle::GetDefaultFontStyle("Bold",14)).ColorAndOpacity(Lime)
                    .Text_Lambda([this,I](){return FText::FromString(FString::Printf(TEXT("%d%%"),FMath::RoundToInt(Actions.Volume(I)*100.f)));})]]
        ];
    }
    Back=Button(TEXT("閉じる  Esc"),[this](){Actions.Close();});
    ChildSlot
    [
        SNew(SBorder).BorderImage(&Shade).Padding(20).HAlign(HAlign_Center).VAlign(VAlign_Center)
        [
            SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
            [
                SNew(SBox).WidthOverride(665)
                [
                    SNew(SBorder).BorderImage(&Card).Padding(FMargin(22,17))
                    [
                        SNew(SVerticalBox)
                        + SVerticalBox::Slot().AutoHeight()[Label(TEXT("RACE SPECTATOR  /  SETTINGS"),12,Lime,true)]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,3,0,3)[Label(TEXT("設定"),32,Paper,true)]
                        + SVerticalBox::Slot().AutoHeight()[Label(TEXT("変更はすぐ適用され、次回の起動時も保持されます。"),13,Muted)]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,16,0,4)[Label(TEXT("画面"),17,Lime,true)]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,0,0,7)
                            [SNew(STextBlock).ColorAndOpacity(Muted).Font(FCoreStyle::GetDefaultFontStyle("Regular",12))
                                .Text_Lambda([this](){return Actions.DisplayStatus();})]
                        + SVerticalBox::Slot().AutoHeight()[ResRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,6,0,0)[WindowRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,4,0,0)[HdrRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,2,0,0)[HdrWhiteRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,14,0,6)[Label(TEXT("音声"),17,Lime,true)]
                        + SVerticalBox::Slot().AutoHeight()[MixRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,8,0,0)[Sliders]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,11,0,4)[Label(TEXT("字幕"),17,Lime,true)]
                        + SVerticalBox::Slot().AutoHeight()[SubtitleRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,11,0,4)[Label(TEXT("映像と音の演出"),17,Lime,true)]
                        + SVerticalBox::Slot().AutoHeight()[ExtraRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,6,0,0)[BarRow]
                        + SVerticalBox::Slot().AutoHeight().Padding(0,9,0,0)
                        [
                            SNew(SHorizontalBox)
                            + SHorizontalBox::Slot().FillWidth(1).VAlign(VAlign_Center)
                                [Label(TEXT("0% = 無音    100% = 標準"),12,Muted)]
                            + SHorizontalBox::Slot().AutoWidth().Padding(0,0,8,0)
                                [Button(TEXT("音量を初期値に戻す"),[this](){for(int32 I=0;I<4;++I) Actions.SetVolume(I,1.f); Actions.Flush();})]
                            + SHorizontalBox::Slot().AutoWidth()[Back.ToSharedRef()]
                        ]
                    ]
                ]
            ]
        ]
    ];
}

FReply SRaceSettings::OnKeyDown(const FGeometry&,const FKeyEvent& Event)
{
    const FKey Key=Event.GetKey();
    if(!Event.IsRepeat())
    {
        if(Key==EKeys::Escape || Key==EKeys::F8) { auto Hold=SharedThis(this); Actions.Close(); return FReply::Handled(); }
        if(Key==EKeys::M || Key==EKeys::J || Key==EKeys::K)
        {
            Actions.Toggle(Key==EKeys::M?0:Key==EKeys::J?1:2);
            return FReply::Handled();
        }
    }
    return FReply::Unhandled();
}

bool SRaceSettings::RunWriteCheck()
{
    auto Click=[](const TSharedRef<SWidget>& W,float X)
    {
        const FGeometry& G=W->GetCachedGeometry();
        const FVector2D Sz=G.GetLocalSize();
        if(Sz.X<2 || Sz.Y<2) return false;
        const FVector2D XY=G.LocalToAbsolute(FVector2D(Sz.X*X,Sz.Y*.5));
        const TSet<FKey> Buttons{EKeys::LeftMouseButton};
        const FPointerEvent Down(0,XY,XY,Buttons,EKeys::LeftMouseButton,0.f,FModifierKeysState());
        const FPointerEvent Up(0,XY,XY,TSet<FKey>{},EKeys::LeftMouseButton,0.f,FModifierKeysState());
        const bool bHandled=W->OnMouseButtonDown(G,Down).IsEventHandled();
        W->OnMouseButtonUp(G,Up);
        return bHandled;
    };
    bool bOK=Click(Resolution[2].ToSharedRef(),.5f) && Actions.Resolution()==2;
    bOK=Click(Resolution[3].ToSharedRef(),.5f) && Actions.Resolution()==3 && bOK;
    bOK=Click(Resolution[1].ToSharedRef(),.5f) && Actions.Resolution()==1 && Click(Window[0].ToSharedRef(),.5f) && Actions.Window()==0 && bOK;
    for(int32 I=0;I<3;++I) if(Actions.Enabled(I)) bOK=Click(Switch[I].ToSharedRef(),.5f) && bOK;
    for(int32 I=0;I<4;++I) bOK=Click(Slider[I].ToSharedRef(),I==3?1.f:.45f+float(I)*.15f) && bOK;
    // Exercise both independently, then leave the persisted profile in bilingual mode.
    for(int32 I=3;I<5;++I) if(Actions.Enabled(I)) bOK=Click(Switch[I].ToSharedRef(),.5f) && bOK;
    bOK=!Actions.Enabled(3) && !Actions.Enabled(4) && bOK;
    bOK=Click(Switch[3].ToSharedRef(),.5f) && Actions.Enabled(3) && !Actions.Enabled(4) && bOK;
    bOK=Click(Switch[4].ToSharedRef(),.5f) && Actions.Enabled(3) && Actions.Enabled(4) && bOK;
    bOK=Click(Switch[3].ToSharedRef(),.5f) && !Actions.Enabled(3) && Actions.Enabled(4) && bOK;
    bOK=Click(Switch[3].ToSharedRef(),.5f) && Actions.Enabled(3) && Actions.Enabled(4) && bOK;
    Actions.Flush();
    return bOK;
}

#pragma once

#include "RaceAudio.h"
#include "Brushes/SlateColorBrush.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

class SRaceSubtitleWidget : public SCompoundWidget
{
public:
    SLATE_BEGIN_ARGS(SRaceSubtitleWidget) {}
        SLATE_ATTRIBUTE(FRaceSubtitleText, TextState)
    SLATE_END_ARGS()

    void Construct(const FArguments& Args)
    {
        TextState=Args._TextState;
        static const FSlateColorBrush Backdrop(FLinearColor(.012f,.020f,.03f,.88f));
        const auto EnglishVisible=[this]{ return TextState.Get().English.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; };
        const auto JapaneseVisible=[this]{ return TextState.Get().Japanese.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; };
        SetVisibility(TAttribute<EVisibility>::CreateLambda([this]{
            const auto& Text=TextState.Get();
            return Text.English.IsEmpty() && Text.Japanese.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible;
        }));
        ChildSlot
        [
            SNew(SBorder).BorderImage(&Backdrop).Padding(FMargin(17.f,8.f))
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
                [
                    SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",24))
                    .ColorAndOpacity(FLinearColor(.99f,.99f,.99f)).Justification(ETextJustify::Center).WrapTextAt(720.f)
                    .Visibility_Lambda(EnglishVisible).Text_Lambda([this]{return FText::FromString(TextState.Get().English);})
                ]
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0.f,2.f,0.f,0.f)
                [
                    SNew(STextBlock).Justification(ETextJustify::Center).WrapTextAt(660.f)
                    .Font_Lambda([this]{return FCoreStyle::GetDefaultFontStyle("Regular",TextState.Get().English.IsEmpty()?24:18);})
                    .ColorAndOpacity(FLinearColor(.88f,.93f,.97f))
                    .Visibility_Lambda(JapaneseVisible).Text_Lambda([this]{return FText::FromString(TextState.Get().Japanese);})
                ]
            ]
        ];
    }
private:
    TAttribute<FRaceSubtitleText> TextState;
};

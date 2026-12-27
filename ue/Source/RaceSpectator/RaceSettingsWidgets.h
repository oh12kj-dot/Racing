#pragma once
#include "CoreMinimal.h"
#include "Brushes/SlateColorBrush.h"
#include "Styling/CoreStyle.h"
#include "Widgets/DeclarativeSyntaxSupport.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Text/STextBlock.h"

/** The look that the settings screen (F8) and the race setup screen share. */
namespace RaceSettingsWidgets
{
	inline const FLinearColor Paper(.94f, .96f, .98f), Muted(.65f, .73f, .80f), Lime(.68f, .97f, .43f);
	inline const FLinearColor Idle(.125f, .17f, .22f), Active(.22f, .38f, .19f);
	inline const FSlateColorBrush Shade(FLinearColor(.014f, .022f, .035f, .92f));
	inline const FSlateColorBrush Card(FLinearColor(.045f, .067f, .09f));

	inline TSharedRef<STextBlock> Label(const TCHAR* Text, int32 Size, FLinearColor Color, bool bBold = false)
	{
		return SNew(STextBlock).Text(FText::FromString(Text)).ColorAndOpacity(Color)
			.Font(FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size));
	}

	/** bFocusable: false leaves the keyboard with the screen after a click. OnText: the words while On. */
	inline TSharedRef<SButton> TextButton(float PadX, TFunction<FString()> Text, TFunction<bool()> On, TFunction<bool()> Usable, TFunction<void()> Click,
		bool bFocusable = true, FLinearColor OnText = Paper)
	{
		return SNew(SButton).IsFocusable(bFocusable)
			.ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(PadX, 7))
			.IsEnabled_Lambda([Usable = MoveTemp(Usable)]() { return Usable(); })
			.ButtonColorAndOpacity_Lambda([On]() { return FSlateColor(On() ? Active : Idle); })
			.OnClicked_Lambda([Click = MoveTemp(Click)]() { Click(); return FReply::Handled(); })
			[
				SNew(STextBlock).Text_Lambda([Text = MoveTemp(Text)]() { return FText::FromString(Text()); })
				.Font(FCoreStyle::GetDefaultFontStyle("Bold", 13)).ColorAndOpacity_Lambda([On, OnText]() { return FSlateColor(On() ? OnText : Paper); })
			];
	}
}

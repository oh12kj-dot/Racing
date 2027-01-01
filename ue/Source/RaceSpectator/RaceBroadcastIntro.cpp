#include "RaceBroadcastIntro.h"
#include "RaceFiles.h"
#include "RaceSetup.h"

#include "Brushes/SlateColorBrush.h"
#include "Fonts/FontMeasure.h"
#include "Framework/Application/SlateApplication.h"
#include "Rendering/SlateRenderer.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Notifications/SProgressBar.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	const FLinearColor White(.94f,.97f,.99f), Muted(.66f,.76f,.84f), Accent(.71f,1.f,.45f);
	const FSlateColorBrush Backdrop(FLinearColor(.016f,.029f,.043f));
	const FSlateColorBrush Panel(FLinearColor(.032f,.058f,.079f));
	const FSlateColorBrush Light(Accent);

	TSharedRef<STextBlock> Text(const FString& Value, int32 Size, const FLinearColor& Tint, bool bBold=false)
	{
		return SNew(STextBlock).Text(FText::FromString(Value)).ColorAndOpacity(Tint)
			.Font(FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size));
	}

	// With abilities on the lines: smaller letters until they are well inside the card's 720 units, because on a scaled
	// card letters draw up to 8% wider than they measure. Without them the card is as it always was.
	FSlateFontInfo GridFont(const FString& Line, bool bTight)
	{
		FSlateFontInfo Font = FCoreStyle::GetDefaultFontStyle("Bold", 16);
		if (bTight && FSlateApplication::IsInitialized())
		{
			const float Wide = FSlateApplication::Get().GetRenderer()->GetFontMeasureService()->Measure(Line, Font).X;
			if (Wide > 640.f) { Font.Size = 16.f * 640.f / Wide; }
		}
		return Font;
	}
}

void SRaceBroadcastIntro::Construct(const FArguments&, FString Format, FString Rules, bool bRain, FString Title, FString Tyres)
{
	const FString Conditions = (bRain ? TEXT("WET TRACK  /  ") : TEXT("DRY TRACK  /  ")) + Tyres;

	ChildSlot
	[
		SNew(SBorder).BorderImage(&Backdrop).HAlign(HAlign_Center).VAlign(VAlign_Center).Padding(32.f)
		[
			SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
			[
				SNew(SBox).WidthOverride(780.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f,0.f,0.f,12.f)
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().FillWidth(1.f)[Text(TEXT("RACE SPECTATOR   /   WORLD FEED"),16,Accent,true)]
						+ SHorizontalBox::Slot().AutoWidth()[Text(TEXT("PRE-RACE"),16,White,true)]
					]
					+ SVerticalBox::Slot().AutoHeight()[SNew(SBox).HeightOverride(3.f)[SNew(SBorder).BorderImage(&Light)]]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SBorder).BorderImage(&Panel).Padding(FMargin(30.f,23.f))
						[
							SNew(SVerticalBox)
							+ SVerticalBox::Slot().AutoHeight()[SNew(SScaleBox).Stretch(EStretch::ScaleToFitX).StretchDirection(EStretchDirection::DownOnly).HAlign(HAlign_Left)
								[Text(FString(RaceFiles::Selected().Name).ToUpper(),65,White,true)]]
							+ SVerticalBox::Slot().AutoHeight()[Text(RaceSetupRules::TrackNote(RaceFiles::SelectedTrack()),15,Muted)]
							+ SVerticalBox::Slot().AutoHeight().Padding(0.f,0.f,0.f,19.f)[Text(Title,32,Accent,true)]
							+ SVerticalBox::Slot().AutoHeight()[Text(Format,24,White,true)]
							+ SVerticalBox::Slot().AutoHeight().Padding(0.f,5.f,0.f,0.f)[Text(Rules,15,Muted)]
							+ SVerticalBox::Slot().AutoHeight().Padding(0.f,4.f,0.f,0.f)[Text(Conditions,15,Muted)]
							+ SVerticalBox::Slot().AutoHeight().Padding(0.f,14.f,0.f,0.f)
							[
								// A long team name beside a driver's type is wider than the card: shrunk to fit, never cut.
								SNew(SScaleBox).Stretch(EStretch::ScaleToFitX).StretchDirection(EStretchDirection::DownOnly).HAlign(HAlign_Left)
								[
									SNew(STextBlock).ColorAndOpacity(Accent)
										.Font_Lambda([this] { return GridFont(GridLine, bTightGrid); })
										.Text_Lambda([this] { return FText::FromString(GridLine); })
								]
							]
						]
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f,18.f,0.f,7.f)
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().FillWidth(1.f)
						[
							SNew(STextBlock).ColorAndOpacity(White)
								.Font(FCoreStyle::GetDefaultFontStyle("Bold", 16))
								.Text_Lambda([this] { return FText::FromString(PrerollProgress.IsSet()
									? TEXT("BUFFERING THE LIVE FEED") : TEXT("SETTING THE GRID")); })
						]
						+ SHorizontalBox::Slot().AutoWidth()
						[
							SNew(STextBlock).ColorAndOpacity(Accent)
								.Font(FCoreStyle::GetDefaultFontStyle("Bold", 16))
								.Text_Lambda([this] { return PrerollProgress.IsSet()
									? FText::AsPercent(PrerollProgress.GetValue()) : FText::GetEmpty(); })
						]
					]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SBox).HeightOverride(7.f)
						[SNew(SProgressBar).FillColorAndOpacity(Accent).Percent_Lambda([this] { return PrerollProgress; })]
					]
				]
			]
		]
	];
}

void SRaceBroadcastIntro::SetPrerollProgress(int64 Published, int64 Target)
{
	PrerollProgress = FMath::Clamp(float(Published) / float(FMath::Max<int64>(1,Target)), 0.f, 1.f);
}

int32 SRaceBroadcastIntro::OnPaint(const FPaintArgs& Args, const FGeometry& AllottedGeometry, const FSlateRect& CullingRect,
	FSlateWindowElementList& OutDrawElements, int32 LayerId, const FWidgetStyle& InWidgetStyle, bool bParentEnabled) const
{
	bPainted = true;
	return SCompoundWidget::OnPaint(Args, AllottedGeometry, CullingRect, OutDrawElements, LayerId, InWidgetStyle, bParentEnabled);
}

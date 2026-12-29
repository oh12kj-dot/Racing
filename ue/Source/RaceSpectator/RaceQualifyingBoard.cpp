#include "RaceQualifyingBoard.h"

#include "Brushes/SlateColorBrush.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	const FLinearColor White(.94f, .97f, .99f), Muted(.66f, .76f, .84f), Accent(.71f, 1.f, .45f);
	const FSlateColorBrush Backdrop(FLinearColor(.016f, .029f, .043f));
	const FSlateColorBrush Panel(FLinearColor(.032f, .058f, .079f));
	const FSlateColorBrush Plain(FLinearColor::White);
	constexpr float ColumnWidth = 680.f;
	constexpr int32 RowsOfOneColumn = 12;

	TSharedRef<SWidget> Cell(const FString& Value, float Width, int32 Size, const FLinearColor& Tint, bool bBold = false, bool bRight = false)
	{
		// Too long for its column: smaller, never cut.
		return SNew(SBox).WidthOverride(Width).VAlign(VAlign_Center)
			[SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
				.HAlign(bRight ? HAlign_Right : HAlign_Left).VAlign(VAlign_Center)
				[SNew(STextBlock).Text(FText::FromString(Value)).ColorAndOpacity(Tint)
					.Font(FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size))]];
	}

	TSharedRef<SWidget> Line(const FQualifyingBoardData::FRow& Row)
	{
		// The team's colour as it looks on the car (sRGB).
		return SNew(SBox).HeightOverride(34.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Cell(Row.Place, 34.f, 17, White, true, true)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(10.f, 5.f)
				[SNew(SBox).WidthOverride(6.f)[SNew(SBorder).BorderImage(&Plain).BorderBackgroundColor(FLinearColor(Row.Colour))]]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(Row.Name, 180.f, 16, White, true)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(6.f, 0.f)[Cell(Row.Model, 232.f, 12, Muted)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(Row.Time, 100.f, 16, White, false, true)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(8.f, 0.f, 0.f, 0.f)[Cell(Row.Gap, 80.f, 14, Muted, false, true)]
		];
	}
}

void SRaceQualifyingBoard::Construct(const FArguments&)
{
	ChildSlot
	[
		SNew(SBorder).BorderImage(&Backdrop).HAlign(HAlign_Center).VAlign(VAlign_Center).Padding(32.f)
		[
			SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()[SAssignNew(Content, SBox)]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 14.f, 0.f, 0.f).HAlign(HAlign_Center)
					[SAssignNew(Said[0], STextBlock).ColorAndOpacity(White).Font(FCoreStyle::GetDefaultFontStyle("Bold", 20))]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f).HAlign(HAlign_Center)
					[SAssignNew(Said[1], STextBlock).ColorAndOpacity(Muted).Font(FCoreStyle::GetDefaultFontStyle("Regular", 15))]
			]
		]
	];
}

void SRaceQualifyingBoard::Show(const FQualifyingBoardData& Data)
{
	const int32 Columns = Data.Rows.Num() > RowsOfOneColumn ? 2 : 1;
	const int32 Down = FMath::DivideAndRoundUp(Data.Rows.Num(), Columns);
	const TSharedRef<SHorizontalBox> Table = SNew(SHorizontalBox);
	for (int32 C = 0; C < Columns; ++C)
	{
		const TSharedRef<SVerticalBox> Column = SNew(SVerticalBox);
		for (int32 R = C * Down; R < FMath::Min((C + 1) * Down, Data.Rows.Num()); ++R) { Column->AddSlot().AutoHeight()[Line(Data.Rows[R])]; }
		Table->AddSlot().AutoWidth().VAlign(VAlign_Top).Padding(C ? 28.f : 0.f, 0.f, 0.f, 0.f)[SNew(SBox).WidthOverride(ColumnWidth)[Column]];
	}
	Content->SetContent(
		SNew(SBorder).BorderImage(&Panel).Padding(FMargin(30.f, 22.f))
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[Cell(Data.Title, Columns * ColumnWidth, 30, Accent, true)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f, 0.f, 12.f)[Cell(Data.Pole, Columns * ColumnWidth, 26, White, true)]
			+ SVerticalBox::Slot().AutoHeight()[Table]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 12.f, 0.f, 0.f)[Cell(Data.Footer, Columns * ColumnWidth, 13, Muted)]
		]);
}

void SRaceQualifyingBoard::Caption(const FString& English, const FString& Japanese)
{
	Said[0]->SetText(FText::FromString(English));
	Said[1]->SetText(FText::FromString(Japanese));
}

int32 SRaceQualifyingBoard::OnPaint(const FPaintArgs& Args, const FGeometry& AllottedGeometry, const FSlateRect& CullingRect,
	FSlateWindowElementList& OutDrawElements, int32 LayerId, const FWidgetStyle& InWidgetStyle, bool bParentEnabled) const
{
	bPainted = true;
	return SCompoundWidget::OnPaint(Args, AllottedGeometry, CullingRect, OutDrawElements, LayerId, InWidgetStyle, bParentEnabled);
}

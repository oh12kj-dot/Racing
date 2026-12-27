// The car panel: two proposals on the same data. Text is at least 14 pt at 1080p; the column is as wide as the tower
// (338 px compact), so nothing here may ask for more than that.
#include "RaceHudCarPanel.h"
#include "RaceHud.h"

#include "Brushes/SlateColorBrush.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SWidgetSwitcher.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SLeafWidget.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	constexpr float PanelWidth = 338.f; // the compact tower

	FLinearColor Srgb(uint8 R, uint8 G, uint8 B) { return FLinearColor::FromSRGBColor(FColor(R, G, B)); }
	const FLinearColor White = Srgb(245, 245, 245);
	const FLinearColor Dim = Srgb(185, 190, 196);
	const FLinearColor Yellow = Srgb(255, 232, 110);

	FSlateFontInfo Font(int32 Size, bool bBold = false)
	{
		return FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size);
	}
	const FSlateBrush* Plain() { return FCoreStyle::Get().GetBrush("WhiteBrush"); }
	const FSlateBrush* Back()
	{
		static const FSlateColorBrush Brush(FLinearColor(0.f, 0.f, 0.f, 0.8f));
		return &Brush;
	}

	/** A background bar with a filled part; the colour may depend on the fraction. */
	class SCarGauge : public SLeafWidget
	{
	public:
		SLATE_BEGIN_ARGS(SCarGauge) : _Height(8.f), _LimitMarks(false) {}
			SLATE_ARGUMENT(const float*, Value)
			SLATE_ARGUMENT(float, Height)
			SLATE_ARGUMENT(FLinearColor, Color)
			SLATE_ARGUMENT(bool, LimitMarks) // amber from 85 %, red from 93 % of the limiter
		SLATE_END_ARGS()

		void Construct(const FArguments& Args)
		{
			Value = Args._Value;
			Height = Args._Height;
			Color = Args._Color;
			bLimitMarks = Args._LimitMarks;
		}
		virtual FVector2D ComputeDesiredSize(float) const override { return FVector2D(20.f, Height); }
		virtual bool ComputeVolatility() const override { return true; }

	protected:
		virtual int32 OnPaint(const FPaintArgs&, const FGeometry& Geometry, const FSlateRect&, FSlateWindowElementList& Out,
			int32 Layer, const FWidgetStyle&, bool) const override
		{
			const FVector2f Size = FVector2f(Geometry.GetLocalSize());
			auto Box = [&](int32 At, float X, float W, const FLinearColor& C)
			{
				FSlateDrawElement::MakeBox(Out, At, Geometry.ToPaintGeometry(FVector2f(W, Size.Y), FSlateLayoutTransform(FVector2f(X, 0.f))),
					Plain(), ESlateDrawEffect::None, C);
			};
			const float Fraction = Value ? FMath::Clamp(*Value, 0.f, 1.f) : 0.f;
			Box(Layer, 0.f, Size.X, Srgb(58, 62, 68));
			const FLinearColor Fill = !bLimitMarks ? Color : Fraction >= .93f ? Srgb(255, 72, 56) : Fraction >= .85f ? Srgb(255, 176, 32) : Color;
			if (Fraction > 0.f) { Box(Layer + 1, 0.f, Size.X * Fraction, Fill); }
			if (bLimitMarks)
			{
				Box(Layer + 2, Size.X * .85f, 2.f, Srgb(255, 176, 32));
				Box(Layer + 2, Size.X * .93f, 2.f, Srgb(255, 72, 56));
			}
			return Layer + 3;
		}

	private:
		const float* Value = nullptr;
		float Height = 8.f;
		FLinearColor Color = FLinearColor::White;
		bool bLimitMarks = false;
	};

	/** Builds the rows of the panel. Model outlives the widgets: the widgets hold it. */
	struct FBuilder
	{
		TSharedRef<FHudModel> Model;
		FCarPanelData* D;

		explicit FBuilder(TSharedRef<FHudModel> InModel) : Model(InModel), D(&InModel->Car) {}

		TSharedRef<STextBlock> Text(const FCarPanelText& Line, int32 Size, bool bBold = false, FLinearColor Color = White) const
		{
			return SNew(STextBlock).Font(Font(Size, bBold)).ColorAndOpacity(Color)
				.Text_Lambda([Keep = Model, P = &Line]() { return P->Text; });
		}
		TSharedRef<STextBlock> Label(const TCHAR* Value) const
		{
			return SNew(STextBlock).Font(Font(14)).ColorAndOpacity(Dim).Text(FText::FromString(Value));
		}
		TAttribute<EVisibility> FullOnly() const
		{
			return TAttribute<EVisibility>::CreateLambda([M = Model]()
				{ return M->bTowerExpanded ? EVisibility::HitTestInvisible : EVisibility::Collapsed; });
		}

		/** Colour mark; the car's name over the full width; below it position, driver, number and lap. */
		TSharedRef<SWidget> Header(int32 NameSize, int32 PositionSize) const
		{
			// The longest names ("Lamborghini Huracan GT3 EVO2") only fit the column at the smallest size.
			TSharedRef<STextBlock> Name = Text(D->Model, NameSize, true);
			Name->SetFont(TAttribute<FSlateFontInfo>::CreateLambda([Keep = Model, P = &D->Model, NameSize]()
				{ return Font(P->Text.ToString().Len() > 24 ? 14 : NameSize, true); }));
			return SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 2.f, 8.f, 2.f)
				[
					SNew(SBox).WidthOverride(6.f)
					[SNew(SImage).Image(Plain()).ColorAndOpacity_Lambda([Keep = Model, P = D]() { return FSlateColor(P->Color); })]
				]
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()[Name]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 10.f, 0.f)
						[Text(D->Position, PositionSize, true, Yellow)]
						+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Text(D->Driver, 14, false, Dim)]
					]
				];
		}

		TSharedRef<SWidget> Pair(const TCHAR* Name, const FCarPanelText& Value, int32 Size) const
		{
			return SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom).Padding(0.f, 0.f, 6.f, 0.f)[Label(Name)]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom)[Text(Value, Size)];
		}

		/** Three equal columns: a small name above each lap time. */
		TSharedRef<SWidget> Laps() const
		{
			TSharedRef<SHorizontalBox> Row = SNew(SHorizontalBox);
			const TPair<const TCHAR*, const FCarPanelText*> Columns[] = {
				{TEXT("LAST"), &D->Last}, {TEXT("BEST"), &D->Best}, {TEXT("CURRENT"), &D->Current}};
			for (const auto& Column : Columns)
			{
				Row->AddSlot().FillWidth(1.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()[Label(Column.Key)]
					+ SVerticalBox::Slot().AutoHeight()[Text(*Column.Value, 15)]
				];
			}
			return Row;
		}

		TSharedRef<SWidget> Gauge(const float* Value, float Height, FLinearColor Color, bool bLimit = false) const
		{
			return SNew(SCarGauge).Value(Value).Height(Height).Color(Color).LimitMarks(bLimit);
		}

		TSharedRef<SWidget> Pedals(float Height) const
		{
			return SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 5.f, 0.f)[Label(TEXT("THR"))]
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Gauge(&D->Throttle, Height, Srgb(88, 214, 110))]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(10.f, 0.f, 5.f, 0.f)[Label(TEXT("BRK"))]
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Gauge(&D->Brake, Height, Srgb(255, 92, 74))];
		}

		/** A tyre: its temperature band as the colour, the numbers on it. */
		TSharedRef<SWidget> Tyre(int32 Wheel, TSharedRef<SWidget> Content) const
		{
			return SNew(SBorder).BorderImage(Plain()).HAlign(HAlign_Center).VAlign(VAlign_Center).Padding(FMargin(4.f, 0.f))
				.BorderBackgroundColor_Lambda([Keep = Model, P = &D->Tyres[Wheel]]()
				{
					switch (P->Band)
					{
					case ECarTyreBand::Cold: return FSlateColor(Srgb(30, 92, 190));
					case ECarTyreBand::Good: return FSlateColor(Srgb(30, 116, 52));
					case ECarTyreBand::Hot: return FSlateColor(Srgb(186, 38, 30));
					default: return FSlateColor(Srgb(74, 74, 74));
					}
				})
				[Content];
		}

		TSharedRef<SWidget> SectorsAndFuel() const
		{
			return SNew(SBox).Visibility(FullOnly())
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[Text(D->Sectors, 14)]
				+ SVerticalBox::Slot().AutoHeight()[Text(D->Fuel, 14)]
			];
		}
	};

	/** Proposal A: about today's size, in clear rows. */
	TSharedRef<SWidget> MakeA(const FBuilder& B)
	{
		FCarPanelData* D = B.D;
		auto Cell = [&B, D](int32 Wheel)
		{
			return SNew(SBox).HeightOverride(26.f)
			[
				B.Tyre(Wheel, B.Text(D->Tyres[Wheel].Both, 14, true))
			];
		};
		auto Axle = [&Cell](int32 Left, int32 Right)
		{
			return SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Cell(Left)]
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(2.f, 0.f, 0.f, 0.f)[Cell(Right)];
		};
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[B.Header(15, 18)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f, 0.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f)[B.Pair(TEXT("GAP"), D->Gap, 15)]
				+ SHorizontalBox::Slot().FillWidth(1.f)[B.Pair(TEXT("INT"), D->Interval, 15)]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[B.Laps()]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f, 0.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 10.f, 0.f)
				[
					SNew(SBox).WidthOverride(40.f).HeightOverride(42.f)
					[
						SNew(SBorder).BorderImage(Plain()).BorderBackgroundColor(Srgb(58, 62, 68))
						.HAlign(HAlign_Center).VAlign(VAlign_Center)[B.Text(D->Gear, 26, true, Yellow)]
					]
				]
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom)
						[SNew(SBox).WidthOverride(58.f).HAlign(HAlign_Right)[B.Text(D->Speed, 22, true)]]
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom).Padding(5.f, 0.f, 0.f, 3.f)[B.Label(TEXT("km/h"))]
						+ SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Right).VAlign(VAlign_Bottom).Padding(0.f, 0.f, 5.f, 2.f)
						[B.Text(D->Rpm, 16)]
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom).Padding(0.f, 0.f, 0.f, 3.f)[B.Label(TEXT("rpm"))]
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[B.Gauge(&D->RpmFraction, 8.f, White, true)]
				]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[B.Pedals(7.f)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f, 0.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 10.f, 0.f)
				[SNew(SBox).WidthOverride(100.f)[B.Text(D->Compound, 14, false, Dim)]]
				+ SHorizontalBox::Slot().FillWidth(1.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()[Axle(0, 1)]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[Axle(2, 3)]
				]
			]
			+ SVerticalBox::Slot().AutoHeight()[B.SectorsAndFuel()];
	}

	/** Proposal B: as on a broadcast, large numbers and a large tyre picture. */
	TSharedRef<SWidget> MakeB(const FBuilder& B)
	{
		FCarPanelData* D = B.D;
		// Compact: temperature above, percent below. All cars shown: one line, so the panel stays on the screen.
		auto Tile = [&B, D](int32 Wheel)
		{
			return SNew(SBox).WidthOverride(100.f)
			.HeightOverride_Lambda([M = B.Model]() { return FOptionalSize(M->bTowerExpanded ? 28.f : 50.f); })
			[
				B.Tyre(Wheel,
					SNew(SWidgetSwitcher)
					.WidgetIndex_Lambda([M = B.Model]() { return M->bTowerExpanded ? 1 : 0; })
					+ SWidgetSwitcher::Slot()
					[
						SNew(SVerticalBox)
						+ SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)[B.Text(D->Tyres[Wheel].Temp, 18, true)]
						+ SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)[B.Text(D->Tyres[Wheel].Remain, 14)]
					]
					+ SWidgetSwitcher::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)[B.Text(D->Tyres[Wheel].Both, 14, true)])
			];
		};
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[B.Header(16, 20)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
				[SNew(SBox).WidthOverride(48.f).HAlign(HAlign_Center)[B.Text(D->Gear, 40, true, Yellow)]]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
				[SNew(SBox).WidthOverride(100.f).HAlign(HAlign_Right)[B.Text(D->Speed, 38, true)]]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Bottom).Padding(5.f, 0.f, 0.f, 9.f)[B.Label(TEXT("km/h"))]
				+ SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Right).VAlign(VAlign_Center)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Right)[B.Pair(TEXT("GAP"), D->Gap, 15)]
					+ SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Right)[B.Pair(TEXT("INT"), D->Interval, 15)]
				]
			]
			+ SVerticalBox::Slot().AutoHeight()
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[B.Gauge(&D->RpmFraction, 18.f, White, true)]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(8.f, 0.f, 0.f, 0.f)
				[SNew(SBox).WidthOverride(64.f).HAlign(HAlign_Right)[B.Text(D->Rpm, 16, true)]]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(4.f, 0.f, 0.f, 0.f)[B.Label(TEXT("rpm"))]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[B.Pedals(6.f)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth()
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()[Tile(0)]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[Tile(2)]
				]
				+ SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
				[B.Text(D->Compound, 14, false, Dim)]
				+ SHorizontalBox::Slot().AutoWidth()
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()[Tile(1)]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[Tile(3)]
				]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)[B.Laps()]
			+ SVerticalBox::Slot().AutoHeight()[B.SectorsAndFuel()];
	}
}

TSharedRef<SWidget> RaceHudCarPanel::Make(TSharedRef<FHudModel> Model, TSharedRef<SWidget> Old)
{
	const FBuilder Builder(Model);
	// MaxDesiredWidth keeps the panel from widening the column; the column still stretches it to the tower's width.
	auto Framed = [](TSharedRef<SWidget> Content) -> TSharedRef<SWidget>
	{
		return SNew(SBox).MaxDesiredWidth(PanelWidth)
		[SNew(SBorder).BorderImage(Back()).Padding(FMargin(10.f, 8.f))[Content]];
	};
	return SNew(SWidgetSwitcher)
		.WidgetIndex_Lambda([Model]() { return static_cast<int32>(Model->CarPanelStyle); })
		+ SWidgetSwitcher::Slot()[Old]
		+ SWidgetSwitcher::Slot()[Framed(MakeA(Builder))]
		+ SWidgetSwitcher::Slot()[Framed(MakeB(Builder))];
}

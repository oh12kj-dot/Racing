// The car panel under the timing tower. It follows the playback bar: everything while the viewer is using the app, and
// only the name, speed and tyres once the bar has faded. Text is at least 14 pt at 1080p; the column is as wide as the
// tower (338 px compact), so nothing here may ask for more than that.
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
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().FillWidth(1.f)[Name]
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
						[
							SNew(STextBlock).Font(Font(14, true)).Text_Lambda([Keep = Model, P = D]() { return P->ClassPlace.Text; })
							.Visibility_Lambda([Keep = Model, P = D]() { return P->Class < 0 ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
							.ColorAndOpacity_Lambda([Keep = Model, P = D]() { return FSlateColor(RaceCarPanel::ClassColor(P->Class)); })
						]
					]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 10.f, 0.f)
						[Text(D->Position, PositionSize, true, Yellow)]
						+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[Text(D->Driver, 14, false, Dim)]
					]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SBox).Visibility_Lambda([Keep = Model, P = D]() { return P->Persona.Text.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
						[Text(D->Persona, 14, true, Yellow)]
					]
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SBox).Visibility_Lambda([Keep = Model, P = D]() { return P->Ability.Text.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
						[Text(D->Ability, 14, false, Yellow)]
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
			return SNew(SBorder).BorderImage(Plain()).HAlign(HAlign_Center).VAlign(VAlign_Center).Padding(FMargin(3.f, 0.f))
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
			return SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[Text(D->Sectors, 13)]
				+ SVerticalBox::Slot().AutoHeight()[Text(D->Fuel, 14)];
		}
	};

	/** A tyre with its place on the car, on one line. The same whatever the timing tower shows. */
	TSharedRef<SWidget> Wheel(const FBuilder& B, int32 Index)
	{
		static const TCHAR* const Places[4] = {TEXT("FL"), TEXT("FR"), TEXT("RL"), TEXT("RR")};
		return SNew(SBox).WidthOverride(120.f).HeightOverride(26.f)
			[
				B.Tyre(Index,
					SNew(SBox).HAlign(HAlign_Center).VAlign(VAlign_Center)
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 5.f, 0.f)
						[SNew(STextBlock).Font(Font(14)).ColorAndOpacity(White).Text(FText::FromString(Places[Index]))]
						+ SHorizontalBox::Slot().AutoWidth()[B.Text(B.D->Tyres[Index].Both, 14, true)]
					])
			];
	}

	/** A part that is there only while the playback bar is, and fades with it. */
	TSharedRef<SWidget> WithBar(const FBuilder& B, TSharedRef<SWidget> Content)
	{
		return SNew(SBorder).BorderImage(FCoreStyle::Get().GetBrush("NoBorder")).Padding(0.f)
			.Visibility_Lambda([M = B.Model]() { return M->bShowControls ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
			.ColorAndOpacity_Lambda([M = B.Model]() { return FLinearColor(1.f, 1.f, 1.f, M->ControlsOpacity); })
			[Content];
	}

	/** Gear and speed large, with the two gaps beside them. */
	TSharedRef<SWidget> SpeedRow(const FBuilder& B)
	{
		FCarPanelData* D = B.D;
		return SNew(SHorizontalBox)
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
			];
	}

	TSharedRef<SWidget> RpmAndPedals(const FBuilder& B)
	{
		FCarPanelData* D = B.D;
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[B.Gauge(&D->RpmFraction, 18.f, White, true)]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(8.f, 0.f, 0.f, 0.f)
				[SNew(SBox).WidthOverride(64.f).HAlign(HAlign_Right)[B.Text(D->Rpm, 16, true)]]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(4.f, 0.f, 0.f, 0.f)[B.Label(TEXT("rpm"))]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[B.Pedals(6.f)];
	}

	/** The four tyres where they are on the car, with the compound between them. */
	TSharedRef<SWidget> Tyres(const FBuilder& B)
	{
		auto Side = [&B](int32 Front, int32 Rear)
		{
			return SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()[Wheel(B, Front)]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[Wheel(B, Rear)];
		};
		return SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Side(0, 2)]
			+ SHorizontalBox::Slot().FillWidth(1.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
			[
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
                [B.Text(B.D->Compound, 14, false, Dim)]
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
                [
                    SNew(SBox).Visibility_Lambda([M=B.Model,P=B.D]() { return P->bStrategy && !P->Pace.Text.IsEmpty() ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
                    [B.Text(B.D->Pace, 14, true, Yellow)]
                ]
            ]
			+ SHorizontalBox::Slot().AutoWidth()[Side(1, 3)];
	}

	TSharedRef<SWidget> Rows(const FBuilder& B)
	{
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[B.Header(16, 20)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)[SpeedRow(B)]
			+ SVerticalBox::Slot().AutoHeight()[WithBar(B, RpmAndPedals(B))]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[Tyres(B)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)[WithBar(B, B.Laps())]
			+ SVerticalBox::Slot().AutoHeight()[WithBar(B, B.SectorsAndFuel())];
	}
}

TSharedRef<SWidget> RaceHudCarPanel::Make(TSharedRef<FHudModel> Model)
{
	const FBuilder Builder(Model);
	// MaxDesiredWidth keeps the panel from widening the column; the column still stretches it to the tower's width.
	return SNew(SBox).MaxDesiredWidth(PanelWidth)
		[SNew(SBorder).BorderImage(Back()).Padding(FMargin(10.f, 8.f))[Rows(Builder)]];
}

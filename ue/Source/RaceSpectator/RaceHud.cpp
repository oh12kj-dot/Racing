#include "RaceHud.h"
#include "RaceHudCarPanel.h"
#include "RaceSubtitleWidget.h"
#include "RaceDisplayPresets.h"
#include "RaceRoster.h"
#include "RaceHudAutoHide.h"

#include "Brushes/SlateColorBrush.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Brushes/SlateRoundedBoxBrush.h"
#include "Framework/Application/SlateApplication.h"
#include "InputCoreTypes.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SSlider.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScaleBox.h"
#include "Widgets/SLeafWidget.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SOverlay.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
	const FSlateColorBrush& PanelBrush()
	{
		static const FSlateColorBrush Brush(FLinearColor(0.f, 0.f, 0.f, 0.62f));
		return Brush;
	}

	const FSlateColorBrush& HeaderBrush()
	{
		static const FSlateColorBrush Brush(FLinearColor(0.55f, 0.02f, 0.02f, 0.85f));
		return Brush;
	}

	FSlateFontInfo Font(int32 Size, bool bBold = false)
	{
		return FCoreStyle::GetDefaultFontStyle(bBold ? "Bold" : "Regular", Size);
	}

	const FLinearColor TextColor(0.92f, 0.92f, 0.92f, 1.f);
	const FLinearColor FocusColor(1.f, 0.82f, 0.15f, 1.f);
	const FLinearColor DimColor(0.6f, 0.6f, 0.6f, 1.f);

	// Column widths (px at 1080p): pos, number, gap, interval, state, lap, last lap, km/h.
	constexpr float ColW[] = {30.f, 43.f, 78.f, 70.f, 40.f, 31.f, 72.f, 57.f};
	constexpr float LastLapGutter = 14.f;
    constexpr float PenaltyW=100.f;
    constexpr float StrategyTyreW=26.f, StrategyStopsW=26.f;
	constexpr float ClassW = 30.f; // the place in the class, only in a race of two classes
	constexpr float NameW = 122.f; // flag chip + surname (immersion idea 6); 0 with -SimAppNoRoster

	const FSlateColorBrush& YellowBrush()
	{
		static const FSlateColorBrush Brush(FLinearColor(0.98f, 0.80f, 0.04f, 0.92f));
		return Brush;
	}

	FLinearColor Lin(const FColor& C) { return FLinearColor::FromSRGBColor(C); }

	// A small simplified national flag for a tower row. Car = INDEX_NONE draws nothing.
	TSharedRef<SWidget> MakeFlagChip(TAttribute<int32> CarAttr)
	{
		constexpr float W = 18.f, H = 12.f;
		auto Nation = [CarAttr]() -> const RaceRoster::FNation*
		{
			const RaceRoster::FEntry* E = RaceRoster::Find(CarAttr.Get());
			return E ? E->Nation : nullptr;
		};
		auto Band = [Nation](int32 Which)
		{
			return TAttribute<FSlateColor>::CreateLambda([Nation, Which]()
			{
				const RaceRoster::FNation* N = Nation();
				if (!N) return FSlateColor(FLinearColor::Transparent);
				return FSlateColor(Lin(Which == 0 ? N->A : Which == 1 ? N->B : N->C));
			});
		};
		auto Is = [Nation](RaceRoster::EFlag Kind)
		{
			return TAttribute<EVisibility>::CreateLambda([Nation, Kind]()
			{
				const RaceRoster::FNation* N = Nation();
				return N && N->Kind == Kind ? EVisibility::HitTestInvisible : EVisibility::Collapsed;
			});
		};
		const FSlateBrush* White = FCoreStyle::Get().GetBrush("WhiteBrush");
		static const FSlateRoundedBoxBrush Disc(FLinearColor::White, H * 0.3f);
		auto Fill = [White](TAttribute<FSlateColor> C) { return SNew(SImage).Image(White).ColorAndOpacity(C); };
		static const FSlateRoundedBoxBrush DiscTop(FLinearColor::White, FVector4(H * 0.3f, H * 0.3f, 0.f, 0.f));
		static const FSlateRoundedBoxBrush DiscBottom(FLinearColor::White, FVector4(0.f, 0.f, H * 0.3f, H * 0.3f));
		return SNew(SBox).WidthOverride(W).HeightOverride(H)
		[
			SNew(SOverlay)
			+ SOverlay::Slot()
			[
				SNew(SHorizontalBox).Visibility(Is(RaceRoster::EFlag::Vertical3))
				+ SHorizontalBox::Slot().FillWidth(1.f)[Fill(Band(0))]
				+ SHorizontalBox::Slot().FillWidth(1.f)[Fill(Band(1))]
				+ SHorizontalBox::Slot().FillWidth(1.f)[Fill(Band(2))]
			]
			+ SOverlay::Slot()
			[
				SNew(SVerticalBox).Visibility(Is(RaceRoster::EFlag::Horizontal3))
				+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(0))]
				+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(1))]
				+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(2))]
			]
			+ SOverlay::Slot()
			[
				SNew(SOverlay).Visibility(Is(RaceRoster::EFlag::Disc))
				+ SOverlay::Slot()[Fill(Band(0))]
				+ SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)
				[
					SNew(SBox).WidthOverride(H * 0.6f).HeightOverride(H * 0.6f)
					[SNew(SImage).Image(&Disc).ColorAndOpacity(Band(1))]
				]
			]
			+ SOverlay::Slot()
			[
				SNew(SOverlay).Visibility(Is(RaceRoster::EFlag::Taegeuk))
				+ SOverlay::Slot()[Fill(Band(0))]
				+ SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()
					[SNew(SBox).WidthOverride(H * 0.6f).HeightOverride(H * 0.3f)[SNew(SImage).Image(&DiscTop).ColorAndOpacity(Band(1))]]
					+ SVerticalBox::Slot().AutoHeight()
					[SNew(SBox).WidthOverride(H * 0.6f).HeightOverride(H * 0.3f)[SNew(SImage).Image(&DiscBottom).ColorAndOpacity(Band(2))]]
				]
			]
			+ SOverlay::Slot()
			[
				SNew(SOverlay).Visibility(Is(RaceRoster::EFlag::StripesCanton))
				+ SOverlay::Slot()
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(0))]
					+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(1))]
					+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(0))]
					+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(1))]
					+ SVerticalBox::Slot().FillHeight(1.f)[Fill(Band(0))]
				]
				+ SOverlay::Slot().HAlign(HAlign_Left).VAlign(VAlign_Top)
				[SNew(SBox).WidthOverride(W * 0.45f).HeightOverride(H * 0.6f)[Fill(Band(2))]]
			]
			+ SOverlay::Slot()
			[
				SNew(SOverlay).Visibility(Is(RaceRoster::EFlag::NordicCross))
				+ SOverlay::Slot()[Fill(Band(0))]
				+ SOverlay::Slot().VAlign(VAlign_Center)[SNew(SBox).HeightOverride(H * 0.34f)[Fill(Band(1))]]
				+ SOverlay::Slot().HAlign(HAlign_Left).Padding(W * 0.28f, 0.f, 0.f, 0.f)[SNew(SBox).WidthOverride(H * 0.34f)[Fill(Band(1))]]
				+ SOverlay::Slot().VAlign(VAlign_Center)[SNew(SBox).HeightOverride(H * 0.14f)[Fill(Band(2))]]
				+ SOverlay::Slot().HAlign(HAlign_Left).Padding(W * 0.28f + H * 0.1f, 0.f, 0.f, 0.f)[SNew(SBox).WidthOverride(H * 0.14f)[Fill(Band(2))]]
			]
		];
	}

	// Keep keyboard input with the game after a click (the buttons are not focusable either).
	void ReturnFocus()
	{
		if (FSlateApplication::IsInitialized())
		{
			FSlateApplication::Get().SetAllUserFocusToGameViewport();
		}
	}

	// Track map: centreline polyline plus one dot per car, from normalized model points.
	class SMapCanvas : public SLeafWidget
	{
	public:
		explicit SMapCanvas(TSharedPtr<FHudModel> InModel) : Model(InModel) {}
		virtual FVector2D ComputeDesiredSize(float) const override { return FVector2D(280.f, 180.f); }
	protected:
		virtual int32 OnPaint(const FPaintArgs& PaintArgs, const FGeometry& AllottedGeometry, const FSlateRect& MyCullingRect,
			FSlateWindowElementList& OutDrawElements, int32 LayerId, const FWidgetStyle& InWidgetStyle, bool bParentEnabled) const override
		{
			const FVector2D Size = AllottedGeometry.GetLocalSize();
			auto Pt = [&Size](FVector2D N) { return FVector2D(N.X * Size.X, N.Y * Size.Y); };
			const FPaintGeometry Geom = AllottedGeometry.ToPaintGeometry();
			if (Model.IsValid() && Model->MapLine.Num() > 2)
			{
				TArray<FVector2D> Line;
				Line.Reserve(Model->MapLine.Num() + 1);
				for (const FVector2D& P : Model->MapLine) { Line.Add(Pt(P)); }
				const FVector2D First = Line[0];
				Line.Add(First);
				FSlateDrawElement::MakeLines(OutDrawElements, static_cast<uint32>(LayerId + 1), Geom, Line,
					ESlateDrawEffect::None, FLinearColor(0.55f, 0.62f, 0.68f, 0.95f), true, 1.5f);
			}
			if (Model.IsValid())
			{
				static const float Diamond[4][2] = {{0.f,-1.f},{1.f,0.f},{0.f,1.f},{-1.f,0.f}};
				for (int32 Car = 0; Car < Model->MapCars.Num(); ++Car)
				{
					const FVector2D N = Model->MapCars[Car];
					if (N.X < 0.f || N.Y < 0.f) { continue; }
					const bool bFocus = Car == Model->MapFocusCar;
					const float R = bFocus ? 5.f : 3.f;
					const FVector2D C = Pt(N);
					TArray<FVector2D> Dot;
					for (const float* D : Diamond) { Dot.Add(C + FVector2D(D[0] * R, D[1] * R)); }
					const FVector2D FirstDot = Dot[0];
					Dot.Add(FirstDot);
					FSlateDrawElement::MakeLines(OutDrawElements, static_cast<uint32>(LayerId + 2), Geom, Dot,
						ESlateDrawEffect::None,
						bFocus ? FLinearColor(1.f, 0.82f, 0.15f, 1.f) : FLinearColor(0.92f, 0.92f, 0.92f, 0.75f),
						true, bFocus ? 2.5f : 1.5f);
				}
			}
			return LayerId + 3;
		}
	private:
		TSharedPtr<FHudModel> Model;
	};
}

void SRaceHud::Construct(const FArguments& InArgs, TSharedRef<FHudModel> InModel, TSharedRef<FHudActions> InActions)
{
	Model = InModel;
	Actions = InActions;

	ChildSlot
	[
		SNew(SOverlay)
        .Visibility_Lambda([M=Model]() { return !M->bShowRaceHud && !M->bShowBoard ? EVisibility::Collapsed : M->bCockpitMouseCaptured ? EVisibility::HitTestInvisible : EVisibility::SelfHitTestInvisible; })
		+ SOverlay::Slot().HAlign(HAlign_Left).VAlign(VAlign_Top).Padding(24.f, 24.f)
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()
			[
				SNew(SBox)
				.Visibility_Lambda([M=Model]() { return M->bShowBoard ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; })
				[MakeTower()]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 8.f, 0.f, 0.f)
			[
				SNew(SBox)
				.Visibility_Lambda([M=Model]() { return M->bShowBoard && M->bPanelVisible ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; })
				[RaceHudCarPanel::Make(Model.ToSharedRef())]
			]
		]
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Top).Padding(0.f,55.f,24.f,0.f)
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(12.f,6.f))
            .Visibility_Lambda([M=Model](){return M->bShowRaceHud && M->bLightRain ? EVisibility::HitTestInvisible : EVisibility::Collapsed;})
            [SNew(STextBlock).Font(Font(13,true)).ColorAndOpacity(FLinearColor(.65f,.82f,.97f)).Text(FText::FromString(TEXT("LIGHT RAIN  /  WET TYRES")))]
        ]
        // The map and both sources of PiP share one layout; collapsed children reserve no space.
        // At small windows the rail scales down rather than covering the bottom controls.
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Fill).Padding(0.f, 95.f, 24.f, 78.f)
        [
            MakeRightRail()
        ]
        // Incident ticker: just above the playback bar, centred.
        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Bottom)
            .Padding(TAttribute<FMargin>::CreateLambda([M=Model]() { return FMargin(0.f, 0.f, 0.f, M->bShowControls ? 126.f : 34.f); }))
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(12.f, 5.f))
            .Visibility_Lambda([M=Model]() { return M->bShowRaceHud && !M->TickerText.IsEmpty() ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
            [
                SNew(STextBlock).Font(Font(13, true)).ColorAndOpacity(FLinearColor(1.f, 0.75f, 0.35f))
                .Text_Lambda([M=Model]() { return FText::FromString(M->TickerText); })
            ]
        ]
        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Top).Padding(0.f, 28.f)
		[
			SNew(SBorder)
			.BorderImage(&HeaderBrush())
			.Padding(FMargin(18.f, 6.f))
			.Visibility_Lambda([M = Model]() { return !M->bShowRaceHud || M->Banner.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
			[
				SNew(STextBlock)
				.Font(Font(20, true))
				.ColorAndOpacity(FLinearColor::White)
				.Text_Lambda([M = Model]() { return FText::FromString(M->Banner); })
			]
		]
        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Top).Padding(0.f, 83.f, 0.f, 0.f)
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(12.f,6.f))
            .Visibility_Lambda([M=Model]() { return !M->bShowRaceHud || M->RacePhase.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
                [
                    SNew(STextBlock).Font(Font(12,true)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->RacePhase); })
                ]
                + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center).Padding(0.f, 4.f, 0.f, 0.f)
                [
                    SNew(STextBlock).Font(Font(13,true)).ColorAndOpacity(FLinearColor(.95f,.11f,.075f))
                    .Visibility_Lambda([M=Model]() { return M->RedLights>0 ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
                    .Text_Lambda([M=Model]()
                    {
                        FString S;
                        for (int32 I=0; I<5; ++I) { S += I<M->RedLights ? TEXT("● ") : TEXT("○ "); }
                        return FText::FromString(S);
                    })
                ]
            ]
        ]
        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Top).Padding(0.f,136.f,0.f,0.f)
        [
            SNew(SRaceSubtitleWidget).TextState_Lambda([M=Model]{
                return M->bShowRaceHud ? M->PenaltyBanner : FRaceSubtitleText{};
            })
        ]
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Bottom).Padding(TAttribute<FMargin>::CreateLambda([M=Model](){return FMargin(0.f,0.f,28.f,M->bShowControls ? 119.f : 27.f);}))
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(14.f,8.f))
            .Visibility_Lambda([M=Model]() { return !M->bShowBoard || M->StoryLabel.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(STextBlock).Font(Font(11,true)).ColorAndOpacity(FocusColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryLabel); })
                ]
                + SVerticalBox::Slot().AutoHeight().Padding(0.f,3.f)
                [
                    SNew(STextBlock).Font(Font(17,true)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryDrivers); })
                ]
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(STextBlock).Font(Font(11)).ColorAndOpacity(TextColor)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->StoryMetric); })
                ]
            ]
        ]
        + SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Bottom).Padding(0.f,0.f,0.f,115.f)
        [
            SNew(SVerticalBox)
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
            [
                SNew(SRaceSubtitleWidget).TextState_Lambda([M=Model]{
                    return M->bShowRaceHud ? M->PenaltyReplaySubtitle : FRaceSubtitleText{};
                })
            ]
            + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
            [
                SNew(SRaceSubtitleWidget).TextState_Lambda([M=Model]{
                    return M->bShowRaceHud ? M->Subtitle : FRaceSubtitleText{};
                })
            ]
        ]
		+ SOverlay::Slot().HAlign(HAlign_Fill).VAlign(VAlign_Bottom).Padding(24.f, 0.f, 24.f, 20.f)
		[
            SNew(SBox)
            .Visibility_Lambda([M=Model]() { return M->bShowControls ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; })
			[MakeBar()]
		]
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Top).Padding(0.f,24.f,28.f,0.f)
        [
            SNew(SBorder)
            .BorderImage(&PanelBrush()).Padding(FMargin(10.f,4.f))
            .Visibility_Lambda([M=Model]() { return M->bShowRaceHud && (M->bCockpitLook || M->bFreeCam) ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
            [
                SNew(STextBlock).Font(Font(11)).ColorAndOpacity(TextColor)
                .Text_Lambda([M=Model]() { return FText::FromString(M->bFreeCam
                    ? TEXT("自由カメラ [X]  WASD/QE：移動  右ドラッグ：視点  ホイール：ズーム  Shift：加速  Esc/X：戻す")
                    : M->bCockpitMouseCaptured
                    ? TEXT("マウス：見回す  Tab：HUD  Esc：カーソル  R：視点リセット") : TEXT("Tab：HUD／マウス操作  R：視点リセット")); })
            ]
        ]
        + SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Bottom).Padding(0.f,0.f,28.f,97.f)
        [
            SNew(STextBlock).Font(Font(12,true)).ColorAndOpacity(FocusColor)
            .Visibility_Lambda([M=Model]() {return M->bShowRaceHud && M->bRaceMuted ? EVisibility::HitTestInvisible : EVisibility::Collapsed;})
            .Text(FText::FromString(TEXT("MUTED  [M]")))
        ]
		+ SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)
		[
			MakeHelp()
		]
	];
}

TSharedRef<SWidget> SRaceHud::MakeRightRail()
{
    return SNew(SScaleBox).Stretch(EStretch::ScaleToFit).StretchDirection(EStretchDirection::DownOnly)
    .HAlign(HAlign_Right).VAlign(VAlign_Top)
    [
        SNew(SVerticalBox)
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Right)
        [
            SAssignNew(MapCard, SBorder).BorderImage(&PanelBrush()).Padding(FMargin(8.f, 6.f))
            .Visibility_Lambda([M=Model]() { return M->bShowBoard && M->bMapVisible ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)
                [
                    SNew(STextBlock).Font(Font(11, true)).ColorAndOpacity(DimColor)
                    .Text(FText::FromString(TEXT("TRACK MAP")))
                ]
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(SBox).WidthOverride(280.f).HeightOverride(180.f)
                    [
                        MakeShared<SMapCanvas>(Model)
                    ]
                ]
            ]
        ]
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Right)
        .Padding(TAttribute<FMargin>::CreateLambda([M=Model]()
        { return FMargin(0.f, M->bShowBoard && M->bMapVisible && M->bPipVisible ? 12.f : 0.f, 0.f, 0.f); }))
        [
            SAssignNew(PipCard, SBorder).BorderImage(&PanelBrush()).Padding(FMargin(6.f, 6.f))
            .Visibility_Lambda([M=Model]() { return M->bPipVisible ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
            [
                SNew(SVerticalBox)
                + SVerticalBox::Slot().AutoHeight()
                [
                    SNew(SBox).WidthOverride(288.f).HeightOverride(162.f)
                    [
                        SNew(SImage)
                        .Image_Lambda([this, M=Model]() -> const FSlateBrush*
                        {
                            if (PipBrushTarget != M->PipTarget)
                            {
                                PipBrushTarget = M->PipTarget;
                                PipBrush.SetResourceObject(M->PipTarget.Get());
                                PipBrush.SetImageSize(FVector2D(288.f, 162.f));
                            }
                            return &PipBrush;
                        })
                    ]
                ]
                + SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f).HAlign(HAlign_Center)
                [
                    SNew(STextBlock).Font(Font(11, true)).ColorAndOpacity(TextColor).Justification(ETextJustify::Center)
                    .Text_Lambda([M=Model]() { return FText::FromString(M->PipLabel); })
                ]
            ]
        ]
        + SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Right).Padding(0.f, 12.f, 0.f, 0.f)
        [MakeStandings()]
    ];
}

TAttribute<EVisibility> SRaceHud::TwoClasses() const
{
	return TAttribute<EVisibility>::CreateLambda([M = Model]()
		{ return M->bTwoClasses ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; });
}

/** The place in the car's own class, on the colour of the class. */
TSharedRef<SWidget> SRaceHud::MakeClassChip(int32 I)
{
	return SNew(SBox).Visibility(TwoClasses()).WidthOverride(ClassW).Padding(FMargin(0.f, 0.f, 6.f, 0.f))
	[
		SNew(SBorder).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush")).Padding(0.f).HAlign(HAlign_Center)
		.BorderBackgroundColor_Lambda([M = Model, I]() { return FSlateColor(RaceCarPanel::ClassColor(M->Rows[I].Class)); })
		[
			SNew(STextBlock).Font(Font(12, true)).ColorAndOpacity(FLinearColor::Black)
			.Text_Lambda([M = Model, I]() { return FText::AsNumber(M->Rows[I].ClassPos); })
		]
	];
}

/** Which class the tower shows; a click takes the next. */
TSharedRef<SWidget> SRaceHud::MakeClassBar()
{
	return SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(8.f, 2.f)).HAlign(HAlign_Center)
		.Visibility_Lambda([M = Model]() { return M->bTwoClasses ? EVisibility::Visible : EVisibility::Collapsed; })
		.OnMouseButtonDown_Lambda([A = Actions](const FGeometry&, const FPointerEvent& Event)
		{
			if (Event.GetEffectingButton() != EKeys::LeftMouseButton) return FReply::Unhandled();
			if (A->NextClass) { A->NextClass(); }
			ReturnFocus();
			return FReply::Handled();
		})
		[
			SNew(STextBlock).Font(Font(12, true))
			.ColorAndOpacity_Lambda([M = Model]() { return FSlateColor(M->OnlyClass == INDEX_NONE ? TextColor : RaceCarPanel::ClassColor(M->OnlyClass)); })
			.Text_Lambda([M = Model]() { return FText::FromString(M->OnlyClass == INDEX_NONE ? FString(TEXT("BOTH CLASSES  [G]"))
				: FString::Printf(TEXT("%s ONLY  [G]"), RaceCarPanel::ClassName(M->OnlyClass))); })
		];
}

void SRaceHud::AddTowerHeading(TSharedRef<SVerticalBox> Box)
{
	Box->AddSlot().AutoHeight()
	[
		SNew(SBorder).BorderImage(&HeaderBrush()).Padding(FMargin(8.f, 4.f))
		[
			SNew(STextBlock).Font(Font(15, true)).ColorAndOpacity(FLinearColor::White)
			.Text_Lambda([M = Model]() { return FText::FromString(M->Header); })
		]
	];

	// Each class uses the leader's published window, never worker lookahead.
    for(int32 Class=0;Class<3;++Class)
    {
        Box->AddSlot().AutoHeight()
        [
            SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(8.f,2.f))
            .Visibility_Lambda([M=Model,Class]() { return M->bShowStrategy && !M->PitWindows[Class].IsEmpty() && (M->OnlyClass==INDEX_NONE || M->OnlyClass==Class) ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
            [
                SNew(STextBlock).Font(Font(14,true)).ColorAndOpacity(FocusColor)
                .Text_Lambda([M=Model,Class]() { return FText::FromString(M->PitWindows[Class]); })
            ]
        ];
    }

    // Local yellow (immersion idea 8): the marshal posts waving yellow for a car stopped off the road.
	// Display only, decided from the recording; there is no full-course yellow.
	Box->AddSlot().AutoHeight()
	[
		SNew(SBorder)
		.BorderImage(&YellowBrush())
		.Padding(FMargin(8.f, 2.f))
		.Visibility_Lambda([M = Model]() { return M->Yellow.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; })
		[
			SNew(STextBlock)
			.Font(Font(12, true))
			.ColorAndOpacity(FLinearColor(0.05f, 0.05f, 0.05f, 1.f))
			.Text_Lambda([M = Model]() { return FText::FromString(M->Yellow); })
		]
	];
}

TSharedRef<SWidget> SRaceHud::MakeTower()
{
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	AddTowerHeading(Box);

	// Columns only the full tower has room for.
	const TAttribute<EVisibility> FullOnly = TAttribute<EVisibility>::CreateLambda([M = Model]()
		{ return M->bTowerExpanded ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; });
	auto Cell = [](float Width, TAttribute<FText> Text, TAttribute<FSlateColor> Color, bool bRight, int32 Size)
	{
		return SNew(SBox)
			.WidthOverride(Width)
			.HAlign(bRight ? HAlign_Right : HAlign_Left)
			[
				SNew(STextBlock).Font(Font(Size)).Text(Text).ColorAndOpacity(Color)
			];
	};
	auto Titles = [&Cell, this](const TCHAR* A, const TCHAR* B, const TCHAR* C, const TCHAR* D, const TCHAR* E, const TCHAR* F, const TCHAR* G, const TCHAR* H)
	{
		const FSlateColor Dim(DimColor);
		return SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[0], FText::FromString(A), Dim, false, 11)]
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).Visibility(TwoClasses())[Cell(ClassW, FText::FromString(TEXT("CLS")), Dim, false, 11)]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(9.f, 0.f, 0.f, 0.f)[Cell(ColW[1], FText::FromString(B), Dim, false, 11)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(RaceRoster::Enabled() ? NameW : 0.f, FText::FromString(RaceRoster::Enabled() ? TEXT("DRIVER") : TEXT("")), Dim, false, 11)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[2], FText::FromString(C), Dim, true, 11)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[3], FText::FromString(D), Dim, true, 11)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(8.f, 0.f, 0.f, 0.f)[Cell(ColW[4], FText::FromString(E), Dim, false, 11)]
            + SHorizontalBox::Slot().AutoWidth()
            [
                SNew(SBox).WidthOverride(PenaltyW)
                .Visibility_Lambda([M=Model](){return M->bShowPenaltyColumn?EVisibility::HitTestInvisible:EVisibility::Collapsed;})
                [SNew(STextBlock).Font(Font(11)).ColorAndOpacity(Dim).Text_Lambda([M=Model](){return FText::FromString(M->PenaltyColumnTitle);})]
            ]
			+ SHorizontalBox::Slot().AutoWidth()
            [
                SNew(SBox).Visibility_Lambda([M=Model]() { return M->bShowStrategy ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
                [
                    SNew(SHorizontalBox)
                    + SHorizontalBox::Slot().AutoWidth()[Cell(StrategyTyreW,FText::FromString(TEXT("T")),Dim,true,14)]
                    + SHorizontalBox::Slot().AutoWidth()[Cell(StrategyStopsW,FText::FromString(TEXT("P")),Dim,true,14)]
                ]
            ]
            + SHorizontalBox::Slot().AutoWidth()[Cell(ColW[5], FText::FromString(F), Dim, true, 11)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(LastLapGutter, 0.f, 0.f, 0.f)[Cell(ColW[6], FText::FromString(G), Dim, true, 11)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[7], FText::FromString(H), Dim, true, 11)];
	};

	TSharedRef<SVerticalBox> Rows = SNew(SVerticalBox);
	Rows->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SBox).Visibility(FullOnly)
		[Titles(TEXT("POS"), TEXT("CAR"), TEXT("GAP"), TEXT("INT"), TEXT(""), TEXT("LAP"), TEXT("LAST"), TEXT("km/h"))]
	];
	for (int32 I = 0; I < FHudModel::MaxRows; ++I)
	{
		auto Field = [M = Model, I](FString FTowerRow::* Member)
		{
			return TAttribute<FText>::CreateLambda([M, I, Member]() { return FText::FromString(M->Rows[I].*Member); });
		};
		const TAttribute<FSlateColor> Color = TAttribute<FSlateColor>::CreateLambda([M = Model, I]()
		{
			return FSlateColor(M->Rows[I].bFocus ? FocusColor : TextColor);
		});
		Rows->AddSlot().AutoHeight()
		[
			SNew(SBox).HeightOverride(9.f)
			.Visibility_Lambda([M = Model, I]() { return M->GapAbove(I) ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
			[SNew(STextBlock).Font(Font(10, true)).ColorAndOpacity(DimColor).Text(FText::FromString(TEXT("\u00B7\u00B7\u00B7")))]
		];
		// The state column doubles as a chip: pit, retirement, flag, or places just won or lost.
		auto ChipText = [M = Model, I]()
		{
			const FTowerRow& R = M->Rows[I];
			if (!R.State.IsEmpty()) { return FText::FromString(R.State); }
			return R.PosDelta == 0 ? FText::GetEmpty()
				: FText::FromString(FString::Printf(TEXT("%s%d"), R.PosDelta > 0 ? TEXT("\u25B2") : TEXT("\u25BC"), FMath::Abs(R.PosDelta)));
		};
		auto ChipBack = [M = Model, I]()
		{
			const FTowerRow& R = M->Rows[I];
			if (R.State == TEXT("PIT")) { return FSlateColor(FLinearColor(.02f, .16f, .65f, 1.f)); }
			if (R.State == TEXT("DNF")) { return FSlateColor(FLinearColor(.30f, .01f, .01f, 1.f)); }
			if (R.State == TEXT("FIN")) { return FSlateColor(FLinearColor(.85f, .85f, .85f, 1.f)); }
			if (R.PosDelta > 0) { return FSlateColor(FLinearColor(.01f, .25f, .04f, 1.f)); }
			if (R.PosDelta < 0) { return FSlateColor(FLinearColor(.40f, .02f, .02f, 1.f)); }
			return FSlateColor(FLinearColor::Transparent);
		};
		const TAttribute<FSlateColor> IntervalColor = TAttribute<FSlateColor>::CreateLambda([M = Model, I]()
		{
			return FSlateColor(M->Rows[I].bClose ? FLinearColor(1.f, .33f, .03f, 1.f) : M->Rows[I].bFocus ? FocusColor : TextColor);
		});
		Rows->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SBorder)
			.BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush"))
			.BorderBackgroundColor_Lambda([M = Model, I]()
			{
				return FSlateColor(M->Rows[I].bFocus || I == M->ShownRow
					? FLinearColor(1.f, .65f, .02f, .18f) : FLinearColor::Transparent);
			})
			.Padding(0.f)
			.Visibility_Lambda([M = Model, I]() { return M->RowVisible(I) ? EVisibility::Visible : EVisibility::Collapsed; })
			.OnMouseButtonDown_Lambda([M = Model, A = Actions, I](const FGeometry&, const FPointerEvent& Event)
			{
                if (Event.GetEffectingButton()!=EKeys::LeftMouseButton) return FReply::Unhandled();
				if (A->SelectCar && M->Rows[I].Car != INDEX_NONE) { A->SelectCar(M->Rows[I].Car); }
				ReturnFocus();
				return FReply::Handled();
			})
			[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[0], Field(&FTowerRow::Pos), Color, false, 13)]
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[MakeClassChip(I)]
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 4.f, 0.f)
			[
				// The car's livery colour, as broadcast towers show a team colour beside the number.
				SNew(SBox).WidthOverride(5.f).HeightOverride(14.f)
				[
					SNew(SImage)
					.Image(FCoreStyle::Get().GetBrush("WhiteBrush"))
					.ColorAndOpacity_Lambda([M = Model, I]()
					{
						const int32 Car = M->Rows[I].Car;
						return FSlateColor(M->CarColors.IsValidIndex(Car) ? M->CarColors[Car] : FLinearColor::Transparent);
					})
				]
			]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[1], Field(&FTowerRow::Num), Color, false, 13)]
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
			[
				// Flag chip and surname from the made-up entry list (RaceRoster.h).
				SNew(SBox).WidthOverride(RaceRoster::Enabled() ? NameW : 0.f)
				.Visibility(RaceRoster::Enabled() ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 5.f, 0.f)
					[MakeFlagChip(TAttribute<int32>::CreateLambda([M = Model, I]() { return M->Rows[I].Car; }))]
					+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
					[
						SNew(STextBlock).Font(Font(13)).ColorAndOpacity(Color)
						.Text_Lambda([M = Model, I]() { return FText::FromString(RaceRoster::Surname(M->Rows[I].Car)); })
					]
				]
			]
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).Visibility(FullOnly)[Cell(ColW[2], Field(&FTowerRow::Gap), Color, true, 13)]]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(ColW[3], Field(&FTowerRow::Interval), IntervalColor, true, 13)]
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(8.f, 0.f, 0.f, 0.f)
			[
				SNew(SBox).WidthOverride(ColW[4])
				[
					SNew(SBorder).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush"))
					.BorderBackgroundColor_Lambda(ChipBack).Padding(FMargin(1.f, 0.f)).HAlign(HAlign_Center)
					[
						SNew(STextBlock).Font(Font(12, true)).Text_Lambda(ChipText)
						.ColorAndOpacity_Lambda([M = Model, I]()
						{ return FSlateColor(M->Rows[I].State == TEXT("FIN") ? FLinearColor::Black : FLinearColor::White); })
					]
				]
			]
            + SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
            [
                SNew(SBox).WidthOverride(PenaltyW)
                .Visibility_Lambda([M=Model](){return M->bShowPenaltyColumn?EVisibility::HitTestInvisible:EVisibility::Collapsed;})
                [
                    SNew(SVerticalBox)
                    + SVerticalBox::Slot().AutoHeight()
                    [SNew(STextBlock).Font(Font(11,true)).ColorAndOpacity(FLinearColor(1.f,.73f,.25f)).Text(Field(&FTowerRow::Penalty)).WrapTextAt(PenaltyW)]
                    + SVerticalBox::Slot().AutoHeight()
                    [SNew(STextBlock).Font(Font(10)).ColorAndOpacity(TextColor).Text(Field(&FTowerRow::OriginalResult))
                        .Visibility_Lambda([M=Model,I](){return M->Rows[I].OriginalResult.IsEmpty()?EVisibility::Collapsed:EVisibility::HitTestInvisible;})]
                ]
            ]
			+ SHorizontalBox::Slot().AutoWidth()
            [
                SNew(SBox).Visibility_Lambda([M=Model]() { return M->bShowStrategy ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
                [
                    SNew(SHorizontalBox)
                    + SHorizontalBox::Slot().AutoWidth()[Cell(StrategyTyreW,Field(&FTowerRow::CompoundMark),
                        TAttribute<FSlateColor>::CreateLambda([M=Model,I]() { return FSlateColor(M->Rows[I].CompoundColor); }),true,14)]
                    + SHorizontalBox::Slot().AutoWidth()[Cell(StrategyStopsW,Field(&FTowerRow::StopCount),Color,true,14)]
                ]
            ]
            + SHorizontalBox::Slot().AutoWidth()[SNew(SBox).Visibility(FullOnly)[Cell(ColW[5], Field(&FTowerRow::Lap), Color, true, 13)]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(LastLapGutter, 0.f, 0.f, 0.f)[SNew(SBox).Visibility(FullOnly)[Cell(ColW[6], Field(&FTowerRow::LapTime), Color, true, 13)]]
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).Visibility(FullOnly)[Cell(ColW[7], Field(&FTowerRow::SpeedKmh), Color, true, 13)]]
			]
		];
	}
	Box->AddSlot().AutoHeight()
	[
		SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(8.f, 4.f))[Rows]
	];
	Box->AddSlot().AutoHeight()[MakeClassBar()];
	Box->AddSlot().AutoHeight()
	[
		SNew(SBorder).BorderImage(&HeaderBrush()).Padding(FMargin(8.f, 2.f)).HAlign(HAlign_Center)
		.OnMouseButtonDown_Lambda([A = Actions](const FGeometry&, const FPointerEvent& Event)
		{
			if (Event.GetEffectingButton() != EKeys::LeftMouseButton) return FReply::Unhandled();
			if (A->ToggleTower) { A->ToggleTower(); }
			ReturnFocus();
			return FReply::Handled();
		})
		[
			SNew(STextBlock).Font(Font(12, true)).ColorAndOpacity(FLinearColor::White)
			.Text_Lambda([M = Model]() { return FText::FromString(M->bTowerExpanded
				? TEXT("TOP 10  \u25B2  [T]") : FString::Printf(TEXT("ALL %d  \u25BC  [T]"), M->NumListed())); })
		]
	];
	return Box;
}

TSharedRef<SWidget> SRaceHud::MakeStandings()
{
	const TSharedPtr<FHudModel> M = Model;
	TSharedRef<SVerticalBox> Lines = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)
		[
			SNew(STextBlock).Font(Font(13, true)).ColorAndOpacity(FocusColor)
			.Text_Lambda([M]() { return FText::FromString(M->SeriesTitle); })
		];
	for (int32 I = 0; I < 10; ++I)
	{
		const auto Cell = [M, I](FString FSeriesRow::* Member, float Width, FLinearColor Color, bool bBold, EHorizontalAlignment Align)
		{
			return SNew(SBox).WidthOverride(Width).HAlign(Align)
				[
					SNew(STextBlock).Font(Font(13, bBold)).ColorAndOpacity(Color)
					.Text_Lambda([M, I, Member]() { return M->SeriesRows.IsValidIndex(I) ? FText::FromString(M->SeriesRows[I].*Member) : FText::GetEmpty(); })
				];
		};
		Lines->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			.Visibility_Lambda([M, I]() { return M->SeriesRows.IsValidIndex(I) ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
			+ SHorizontalBox::Slot().AutoWidth()[Cell(&FSeriesRow::Pos, 28.f, DimColor, true, HAlign_Left)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(&FSeriesRow::Name, 172.f, TextColor, true, HAlign_Left)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(&FSeriesRow::Won, 36.f, FLinearColor(0.35f, 0.85f, 0.45f), false, HAlign_Right)]
			+ SHorizontalBox::Slot().AutoWidth()[Cell(&FSeriesRow::Points, 44.f, TextColor, true, HAlign_Right)]
		];
	}
	return SNew(SBorder).BorderImage(&PanelBrush()).Padding(FMargin(10.f, 7.f))
		.Visibility_Lambda([M]() { return M->bShowBoard && !M->SeriesTitle.IsEmpty() ? EVisibility::HitTestInvisible : EVisibility::Collapsed; })
		[Lines];
}

TSharedRef<SWidget> SRaceHud::MakeButton(const FString& Label, TFunction<void()> OnClick, TAttribute<FSlateColor> Color)
{
	return SNew(SButton)
		.IsFocusable(false)
		.ButtonColorAndOpacity(Color)
		.ContentPadding(FMargin(10.f, 3.f))
		.OnClicked_Lambda([OnClick]() { if (OnClick) { OnClick(); } ReturnFocus(); return FReply::Handled(); })
		[
			SNew(STextBlock).Font(Font(11, true)).Text(FText::FromString(Label))
		];
}

TSharedRef<SWidget> SRaceHud::MakeBar()
{
	const TSharedPtr<FHudActions> A = Actions;
	const TSharedPtr<FHudModel> M = Model;
	const FSlateColor Plain(FLinearColor(0.25f, 0.25f, 0.25f, 1.f));

	TSharedRef<SHorizontalBox> Buttons = SNew(SHorizontalBox);
	auto Add = [&Buttons](TSharedRef<SWidget> W) { Buttons->AddSlot().AutoWidth().Padding(3.f, 0.f)[W]; };
	Add(MakeButton(TEXT("-60s"), [A]() { A->Skip(-60.0); }, Plain));
	Add(MakeButton(TEXT("-10s"), [A]() { A->Skip(-10.0); }, Plain));
	Add(SNew(SButton)
		.IsFocusable(false)
		.ButtonColorAndOpacity(Plain)
		.ContentPadding(FMargin(10.f, 3.f))
		.OnClicked_Lambda([A]() { A->TogglePause(); ReturnFocus(); return FReply::Handled(); })
		[
			SNew(SBox).WidthOverride(56.f).HAlign(HAlign_Center)
			[
				SNew(STextBlock).Font(Font(11, true))
				.Text_Lambda([M]() { return FText::FromString(M->bPaused ? TEXT("PLAY") : TEXT("PAUSE")); })
			]
		]);
	Add(MakeButton(TEXT("+10s"), [A]() { A->Skip(10.0); }, Plain));
	for (float S : {0.5f, 1.f, 2.f, 4.f, 8.f})
	{
		const FString Label = S < 1.f ? TEXT("x0.5") : FString::Printf(TEXT("x%d"), static_cast<int32>(S));
		Add(MakeButton(Label, [A, S]() { A->SetSpeed(S); },
			TAttribute<FSlateColor>::CreateLambda([M, S]()
			{
				return FSlateColor(FMath::IsNearlyEqual(M->Speed, S) ? FLinearColor(0.7f, 0.08f, 0.08f, 1.f) : FLinearColor(0.25f, 0.25f, 0.25f, 1.f));
			})));
	}
	Add(MakeButton(TEXT("LIVE"), [A]() { A->GoLive(); },
		TAttribute<FSlateColor>::CreateLambda([M]()
		{
			return FSlateColor(M->bAtLive ? FLinearColor(0.7f, 0.08f, 0.08f, 1.f) : FLinearColor(0.25f, 0.25f, 0.25f, 1.f));
		})));
	Add(MakeButton(TEXT("NEXT PASS"), [A]() { A->NextPass(); }, Plain));
	Add(MakeButton(TEXT("INFO [B]"), [A]() { if (A->ToggleBoard) { A->ToggleBoard(); } },
		TAttribute<FSlateColor>::CreateLambda([M]()
		{
			return FSlateColor(M->bShowBoard ? FLinearColor(0.7f, 0.08f, 0.08f, 1.f) : FLinearColor(0.25f, 0.25f, 0.25f, 1.f));
		})));
    // The modal takes Slate keyboard focus. Do not call ReturnFocus() after opening it.
    Add(SNew(SButton)
        .IsFocusable(false)
        .ButtonColorAndOpacity(Plain)
        .ContentPadding(FMargin(10.f, 3.f))
        .OnClicked_Lambda([A]() { if (A->ToggleSettings) { A->ToggleSettings(); } return FReply::Handled(); })
        [
            SNew(STextBlock).Font(Font(11, true)).Text(FText::FromString(TEXT("Settings")))
        ]);
    Add(SNew(SButton)
        .IsFocusable(false)
        .ButtonColorAndOpacity(Plain)
        .ContentPadding(FMargin(10.f,3.f))
        .OnClicked_Lambda([A]() { if(A->OpenStartMenu) A->OpenStartMenu(); return FReply::Handled(); })
        [SNew(STextBlock).Font(Font(11,true)).Text(FText::FromString(TEXT("MENU")))]);
	Add(MakeButton(TEXT("HELP"), [A]() { if (A->ToggleHelp) { A->ToggleHelp(); } },
		TAttribute<FSlateColor>::CreateLambda([M]()
		{
			return FSlateColor(M->bShowHelp ? FLinearColor(0.7f, 0.08f, 0.08f, 1.f) : FLinearColor(0.25f, 0.25f, 0.25f, 1.f));
		})));

	// Auto-hide fades the whole bar: the panel tint and the content share one opacity.
	return SAssignNew(BarCard, SBorder)
		.BorderImage(&PanelBrush())
		.BorderBackgroundColor_Lambda([M]() { return FSlateColor(FLinearColor(1.f, 1.f, 1.f, M->ControlsOpacity)); })
		.ColorAndOpacity_Lambda([M]() { return FLinearColor(1.f, 1.f, 1.f, M->ControlsOpacity); })
		.Padding(FMargin(12.f, 8.f))
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 6.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 12.f, 0.f)
				[
					SNew(SBox).WidthOverride(170.f)
					[
						SNew(STextBlock).Font(Font(13, true)).ColorAndOpacity(TextColor)
						.Text_Lambda([M]() { return FText::FromString(M->TimeText); })
					]
				]
				+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
				[
					SNew(SSlider)
					.IsFocusable(false)
					.Value_Lambda([M]() { return M->SeekFraction; })
					.OnValueChanged_Lambda([A](float V) { A->SeekFraction(V); })
					.OnMouseCaptureEnd_Lambda([]() { ReturnFocus(); })
				]
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(12.f, 0.f, 0.f, 0.f)
				[
					SNew(SBox).WidthOverride(90.f)
					[
						SNew(STextBlock).Font(Font(13, true)).ColorAndOpacity(FocusColor)
						.Text_Lambda([M]() { return FText::FromString(M->StateText); })
					]
				]
			]
			+ SVerticalBox::Slot().AutoHeight().HAlign(HAlign_Center)
			[
				Buttons
			]
		];
}

TSharedRef<SWidget> SRaceHud::MakeHelp()
{
	// Same content as the package README (tools/ue_build/package_readme.txt), shown on request only.
	static const TCHAR* Lines[][2] = {
		{TEXT("カメラ"), nullptr},
		{TEXT("1 2 … 数字"), TEXT("その車番を映す（2 桁は続けて押す）")},
		{TEXT("タワーの行をクリック"), TEXT("その車を映す")},
		{TEXT("C"), TEXT("カメラ切り替え（コース脇 → チェイス → オンボード → 空撮（俯瞰））")},
		{TEXT("I"), TEXT("コクピット視点（もう一度で解除）")},
        {TEXT("右ドラッグ / R"), TEXT("コクピットで見回す / 視点を戻す")},
		{TEXT("V"), TEXT("近接観察（選択中の車を周回、もう一度で解除）")},
		{TEXT("X"), TEXT("自由カメラ（WASD/QE＋右ドラッグ＋ホイールズーム、もう一度で解除）")},
		{TEXT("P"), TEXT("子画面オンボードを表示 / 非表示")},
		{TEXT("A"), TEXT("自動の TV 中継に戻す")},
		{TEXT("再生"), nullptr},
		{TEXT("Space"), TEXT("一時停止 / 再開")},
		{TEXT("← / Shift+←"), TEXT("10 秒 / 60 秒戻る")},
		{TEXT("→"), TEXT("10 秒進む")},
		{TEXT("↑ / ↓"), TEXT("速度を上げる / 下げる（x0.5〜x8）")},
		{TEXT("Home"), TEXT("最初へ")},
		{TEXT("L"), TEXT("ライブ（最新）へ")},
		{TEXT("N"), TEXT("次の抜きへ")},
		{TEXT("その他"), nullptr},
		{TEXT("B"), TEXT("順位表と実況カードを表示 / 非表示")},
		{TEXT("T"), TEXT("順位表を上位 10 台 / 全車に切り替え")},
		{TEXT("G"), TEXT("2 クラスのレース：順位表を両方 / 片方のクラスだけに切り替え")},
		{TEXT("H"), TEXT("この説明を開く / 閉じる")},
		{TEXT("I / R"), TEXT("助手席視点 / 視線を戻す")},
        {TEXT("Tab"), TEXT("HUD全体を表示 / 非表示。車内ではカーソルも切り替え")},
        {TEXT("F8"), TEXT("設定を開く / 閉じる")},
        {TEXT("M"), TEXT("走行音のミュート切替")},
        {TEXT("操作バー"), TEXT("約 4 秒操作しないと自動で隠れる。マウス・キー操作で再表示（一時停止中・設定中は表示のまま。設定で ON/OFF）")},
        {TEXT("Esc"), TEXT("開始メニューへ戻る確認を開く。助手席視点では先にカーソルを放し、自由カメラでは中継に戻る")},
	};

	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 8.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
		[
			SNew(STextBlock).Font(Font(16, true)).ColorAndOpacity(FLinearColor::White)
			.Text(FText::FromString(TEXT("操作説明")))
		]
		+ SHorizontalBox::Slot().AutoWidth()
		[
			MakeButton(TEXT("CLOSE"), [A = Actions]() { if (A->ToggleHelp) { A->ToggleHelp(); } },
				FSlateColor(FLinearColor(0.25f, 0.25f, 0.25f, 1.f)))
		]
	];
	TSharedRef<SHorizontalBox> Display = SNew(SHorizontalBox);
	const auto Tone = [](bool bActive) { return FSlateColor(bActive
		? FLinearColor(.7f,.08f,.08f,1.f) : FLinearColor(.25f,.25f,.25f,1.f)); };
	for (const auto& Option : RaceDisplayPresets::Table)
	{
		const FIntPoint Size=Option.Output;
		const bool bUpscaled=Option.bUpscaled;
		Display->AddSlot().AutoWidth().Padding(0.f,0.f,5.f,0.f)
		[
			SNew(SBox)
			[
				MakeButton(Option.Label,[A=Actions,Size,bUpscaled] {
					if(A->DisplayResolution) A->DisplayResolution(Size,bUpscaled);
				}, TAttribute<FSlateColor>::CreateLambda([M=Model,Size,bUpscaled,Tone] {
					return Tone(M->DisplayPreset==Size && M->bUpscaled4K==bUpscaled);
				}))
			]
		];
	}
	Box->AddSlot().AutoHeight().Padding(0.f,2.f,0.f,4.f)
	[
		SNew(STextBlock).Font(Font(12,true)).ColorAndOpacity(FocusColor)
		.Text_Lambda([M=Model] { return FText::FromString(FString::Printf(TEXT("F9  Output %d x %d / 3D %d x %d"),M->DisplaySize.X,M->DisplaySize.Y,M->DisplayRenderSize.X,M->DisplayRenderSize.Y)); })
	];
	Box->AddSlot().AutoHeight().Padding(0.f,0.f,0.f,5.f)[Display];
	TSharedRef<SHorizontalBox> WindowMode = SNew(SHorizontalBox);
	const EWindowMode::Type Modes[]={EWindowMode::Windowed,EWindowMode::WindowedFullscreen,EWindowMode::Fullscreen};
	for (const EWindowMode::Type Mode : Modes)
	{
		WindowMode->AddSlot().AutoWidth().Padding(0.f,0.f,5.f,0.f)
		[
			MakeButton(Mode==EWindowMode::Windowed ? TEXT("Windowed") : Mode==EWindowMode::WindowedFullscreen ? TEXT("Borderless") : TEXT("Fullscreen"),[A=Actions,Mode] {
				if(A->DisplayWindowMode) A->DisplayWindowMode(Mode);
			},TAttribute<FSlateColor>::CreateLambda([M=Model,Mode,Tone] { return Tone(M->DisplayMode==Mode); }))
		];
	}
	Box->AddSlot().AutoHeight().Padding(0.f,1.f,0.f,4.f)
	[
		SNew(STextBlock).Font(Font(12,true)).ColorAndOpacity(FocusColor)
		.Text(FText::FromString(TEXT("表示モード / F10")))
	];
	Box->AddSlot().AutoHeight().Padding(0.f,0.f,0.f,4.f)[WindowMode];
	Box->AddSlot().AutoHeight().Padding(0.f,0.f,0.f,4.f)
	[
		SNew(STextBlock).Font(Font(12)).ColorAndOpacity(TextColor)
		.Text_Lambda([M=Model]() { return FText::FromString(FString::Printf(
		    TEXT("Esc: Menu    F8: Settings    J: Team radio %s    K: Commentary %s"), M->bRadioEnabled ? TEXT("ON") : TEXT("OFF"),
		    M->bCommentaryEnabled ? TEXT("ON") : TEXT("OFF"))); })
	];
	for (const auto& L : Lines)
	{
		if (L[1] == nullptr)
		{
			Box->AddSlot().AutoHeight().Padding(0.f, 8.f, 0.f, 2.f)
			[
				SNew(STextBlock).Font(Font(12, true)).ColorAndOpacity(FocusColor).Text(FText::FromString(L[0]))
			];
			continue;
		}
		Box->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()
			[
				SNew(SBox).WidthOverride(190.f)
				[
					SNew(STextBlock).Font(Font(12, true)).ColorAndOpacity(TextColor).Text(FText::FromString(L[0]))
				]
			]
			+ SHorizontalBox::Slot().AutoWidth()
			[
				SNew(STextBlock).Font(Font(12)).ColorAndOpacity(TextColor).Text(FText::FromString(L[1]))
			]
		];
	}

	return SNew(SBorder)
		.BorderImage(&PanelBrush())
		.Padding(FMargin(20.f, 14.f))
		.Visibility_Lambda([M = Model]() { return M->bShowRaceHud && M->bShowHelp ? EVisibility::Visible : EVisibility::Collapsed; })
		[
			Box
		];
}

void FHudActivity::Touch()
{
	LastAt = FPlatformTime::Seconds();
}

bool FHudActivityWatcher::HandleKeyDownEvent(FSlateApplication&, const FKeyEvent& Event)
{
	if (RaceHudAutoHide::KeyCountsAsActivity(Event.GetKey(), State->bFreeCam)) { State->Touch(); }
	return false;
}

bool FHudActivityWatcher::HandleMouseMoveEvent(FSlateApplication&, const FPointerEvent& Event)
{
	// Synthesized moves (a widget appeared under a still cursor) carry no delta; a right-drag is
	// the free camera's look, not the viewer reaching for the controls.
	if (!Event.GetCursorDelta().IsNearlyZero() && !Event.IsMouseButtonDown(EKeys::RightMouseButton)) { State->Touch(); }
	return false;
}

bool FHudActivityWatcher::HandleMouseButtonDownEvent(FSlateApplication&, const FPointerEvent& Event)
{
	if (Event.GetEffectingButton() != EKeys::RightMouseButton) { State->Touch(); }
	return false;
}

bool FHudActivityWatcher::HandleMouseWheelOrGestureEvent(FSlateApplication&, const FPointerEvent&, const FPointerEvent*)
{
	if (!State->bFreeCam) { State->Touch(); }
	return false;
}

bool SRaceHud::IsBarHovered() const
{
	if (!BarCard.IsValid() || !Model.IsValid() || !Model->bShowControls) { return false; }
	// Hover tracking can lag a still cursor; the cursor position against the bar's rectangle is exact.
	if (BarCard->IsHovered()) { return true; }
	return FSlateApplication::IsInitialized() && BarCard->GetCachedGeometry().IsUnderLocation(FSlateApplication::Get().GetCursorPos());
}

FString SRaceHud::BarReport() const
{
	if (!BarCard.IsValid() || !Model.IsValid() || !Model->bShowControls)
	{
		return FString::Printf(TEXT("bar_rect=hidden\tbar_opacity=%.3f"), Model.IsValid() ? Model->ControlsOpacity : 0.f);
	}
	const FGeometry& G = BarCard->GetCachedGeometry();
	const FVector2D A = G.LocalToAbsolute(FVector2D::ZeroVector);
	const FVector2D B = G.LocalToAbsolute(G.GetLocalSize());
	return FString::Printf(TEXT("bar_rect=%.1f,%.1f,%.1f,%.1f\tbar_opacity=%.3f\tbar_hover=%d"), A.X, A.Y, B.X, B.Y, Model->ControlsOpacity, BarCard->IsHovered() ? 1 : 0);
}

FString SRaceHud::RightRailReport() const
{
    auto Describe=[](const TCHAR* Name,const auto& Card)
    {
        if(!Card || Card->GetVisibility()==EVisibility::Collapsed)
            return FString::Printf(TEXT("%s=hidden"),Name);
        const FGeometry& G=Card->GetCachedGeometry();
        const FVector2D A=G.LocalToAbsolute(FVector2D::ZeroVector);
        const FVector2D B=G.LocalToAbsolute(G.GetLocalSize());
        return FString::Printf(TEXT("%s=%.1f,%.1f,%.1f,%.1f"),Name,A.X,A.Y,B.X,B.Y);
    };
    return Describe(TEXT("map_rect"),MapCard)+TEXT("\t")+Describe(TEXT("pip_rect"),PipCard);
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FRaceHudTowerTest, "RaceSpectator.Hud.CompactTower",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FRaceHudTowerTest::RunTest(const FString&)
{
	FHudModel M;
	M.NumRows = 24;
	auto Count = [&M]() { int32 N = 0; for (int32 I = 0; I < FHudModel::MaxRows; ++I) { N += M.RowVisible(I); } return N; };
	auto Gaps = [&M]() { int32 N = 0; for (int32 I = 0; I < FHudModel::MaxRows; ++I) { N += M.GapAbove(I); } return N; };
	M.ShownRow = 0;
	TestEqual(TEXT("Leader on screen shows the top ten"), Count(), 10);
	TestEqual(TEXT("No separator without a window"), Gaps(), 0);
	M.ShownRow = 19;
	TestTrue(TEXT("The car on screen is never cut off"), M.RowVisible(19) && M.RowVisible(18) && M.RowVisible(20));
	TestFalse(TEXT("Cars between are left out"), M.RowVisible(14));
	TestEqual(TEXT("Top ten and three around P20"), Count(), 13);
	TestTrue(TEXT("Separator above the window"), M.GapAbove(18) && Gaps() == 1);
	M.ShownRow = 11;
	TestTrue(TEXT("A window joined to the top ten has no separator"), Count() == 13 && Gaps() == 0);
	M.bTowerExpanded = true;
	TestTrue(TEXT("Full view lists every car"), Count() == 24 && Gaps() == 0);
	M.bTowerExpanded = false;
	M.NumRows = 6;
	M.ShownRow = INDEX_NONE;
	TestEqual(TEXT("A small field shows everyone, no empty rows"), Count(), 6);
	// Two classes, twelve cars each, taking turns: one class alone has its own top ten.
	M.NumRows = 24;
	for (int32 I = 0; I < 24; ++I) { M.Rows[I].Class = I % 2; M.Rows[I].ClassPos = I / 2 + 1; }
	M.OnlyClass = 1;
	TestTrue(TEXT("Only the cars of the class"), Count() == 10 && !M.RowVisible(0) && M.RowVisible(19) && !M.RowVisible(21) && M.NumListed() == 12);
	M.ShownRow = 23;
	TestTrue(TEXT("The last of the class is shown with the one ahead"), Count() == 12 && Gaps() == 0);
	M.ShownRow = 22;
	TestEqual(TEXT("A car of the other class on screen adds nothing"), Count(), 10);
	return true;
}
#endif

#if WITH_DEV_AUTOMATION_TESTS
// Cars sharing a body shape must differ clearly in body colour (#8 and #20 were both lime).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FRaceLiveryTest, "RaceSpectator.Roster.LiveryDistinct",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FRaceLiveryTest::RunTest(const FString&)
{
	auto Lab = [](const FColor& C)
	{
		const FLinearColor L = FLinearColor::FromSRGBColor(C);
		auto F = [](double V) { return V > 0.008856 ? FMath::Pow(V, 1. / 3.) : 7.787 * V + 16. / 116.; };
		const double X = F((0.4124 * L.R + 0.3576 * L.G + 0.1805 * L.B) / 0.95047);
		const double Y = F(0.2126 * L.R + 0.7152 * L.G + 0.0722 * L.B);
		const double Z = F((0.0193 * L.R + 0.1192 * L.G + 0.9505 * L.B) / 1.08883);
		return FVector(116. * Y - 16., 500. * (X - Y), 200. * (Y - Z));
	};
	// Body family of a car id, as the game mode assigns them; the two Ridge slots are one family.
	auto Family = [](int32 Car) { return Car % 6 == 5 ? 2 : Car % 6; };
	double Nearest = 1000.;
	for (int32 A = 0; A < UE_ARRAY_COUNT(RaceRoster::Liveries); ++A)
		for (int32 B = A + 1; B < UE_ARRAY_COUNT(RaceRoster::Liveries); ++B)
			if (Family(A) == Family(B))
				Nearest = FMath::Min(Nearest, FVector::Dist(Lab(RaceRoster::LiveryOf(A).Body), Lab(RaceRoster::LiveryOf(B).Body)));
	TestTrue(TEXT("Same body shape, clearly different colour"), Nearest >= 20.);
	TestTrue(TEXT("The old pair of limes would fail"), FVector::Dist(Lab(FColor(0x9B, 0xC5, 0x3D)), Lab(FColor(0x7F, 0xD1, 0x3B))) < 20.);
	return true;
}
#endif

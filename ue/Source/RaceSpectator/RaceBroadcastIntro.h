#pragma once

#include "CoreMinimal.h"
#include "Widgets/SCompoundWidget.h"

class SRaceBroadcastIntro : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceBroadcastIntro) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&, FString Format, FString Rules, bool bRain, bool bFormula = false, bool bRoad = false);
	void SetGridLine(FString Line) { GridLine = MoveTemp(Line); }
	void SetPrerollProgress(int64 Published, int64 Target);
	bool HasPainted() const { return bPainted; }

	virtual int32 OnPaint(const FPaintArgs& Args, const FGeometry& AllottedGeometry, const FSlateRect& CullingRect,
		FSlateWindowElementList& OutDrawElements, int32 LayerId, const FWidgetStyle& InWidgetStyle,
		bool bParentEnabled) const override;

private:
	TOptional<float> PrerollProgress;
	FString GridLine;
	mutable bool bPainted = false;
};

#pragma once
#include "CoreMinimal.h"
#include "Widgets/SCompoundWidget.h"

/** What the qualifying table shows. Words and numbers only: it asks nothing of the simulation. */
struct FQualifyingBoardData
{
	struct FRow
	{
		FString Place;    // "1", "" while the times are coming in
		FColor Colour;    // team or livery
		FString Name;     // "#7 TANAKA"
		FString Model;    // "GT3  /  Crest"
		FString Time;     // "1:23.283", "NO TIME", "..."
		FString Gap;      // "+0.412", "" on the pole of the class
	};
	FString Title;        // "QUALIFYING" or "QUALIFYING RESULT"
	FString Pole;         // empty while the times are coming in
	FString Footer;
	TArray<FRow> Rows;    // top to bottom, left column first
};

/** The full-screen timing table before the race (two columns for a big field). */
class SRaceQualifyingBoard : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SRaceQualifyingBoard) {}
	SLATE_END_ARGS()

	void Construct(const FArguments&);
	void Show(const FQualifyingBoardData& Data);
	/** The commentary under the table, one line at a time; an empty text shows nothing. */
	void Caption(const FString& English, const FString& Japanese);
	/** Has been on the screen at least once. */
	bool HasPainted() const { return bPainted; }

	virtual int32 OnPaint(const FPaintArgs& Args, const FGeometry& AllottedGeometry, const FSlateRect& CullingRect,
		FSlateWindowElementList& OutDrawElements, int32 LayerId, const FWidgetStyle& InWidgetStyle,
		bool bParentEnabled) const override;

private:
	TSharedPtr<class SBox> Content;
	TSharedPtr<class STextBlock> Said[2];
	mutable bool bPainted = false;
};

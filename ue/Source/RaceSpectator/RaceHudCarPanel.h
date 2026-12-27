#pragma once
#include "CoreMinimal.h"
#include "Widgets/SWidget.h"

struct FHudModel;

namespace RaceHudCarPanel
{
	/** The car panel in the style the model asks for: the old widget, or proposal A or B, which read Model->Car only. */
	TSharedRef<SWidget> Make(TSharedRef<FHudModel> Model, TSharedRef<SWidget> Old);
}

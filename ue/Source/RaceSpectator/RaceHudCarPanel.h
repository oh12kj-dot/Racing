#pragma once
#include "CoreMinimal.h"
#include "Widgets/SWidget.h"

struct FHudModel;

namespace RaceHudCarPanel
{
	/** The car panel; it reads Model->Car, and follows the playback bar (Model->ControlsOpacity). */
	TSharedRef<SWidget> Make(TSharedRef<FHudModel> Model);
}

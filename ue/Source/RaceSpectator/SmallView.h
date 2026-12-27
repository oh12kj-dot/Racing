#pragma once
#include "Components/SceneCaptureComponent2D.h"

/** What the mirror and both small pictures leave out: without this every capture costs as much as a second full view. */
inline void MakeSmallView(USceneCaptureComponent2D& View)
{
	View.bCaptureEveryFrame = false;
	View.bCaptureOnMovement = false;
	View.bAlwaysPersistRenderingState = false;
	View.LODDistanceFactor = 2.f;
	View.CaptureSource = SCS_FinalColorLDR;
	View.ShowFlags.SetDynamicShadows(false);
	View.ShowFlags.SetMotionBlur(false);
	View.ShowFlags.SetEyeAdaptation(false);
	View.ShowFlags.SetBloom(false);
	View.ShowFlags.SetScreenSpaceReflections(false);
	View.ShowFlags.SetAmbientOcclusion(false);
	View.ShowFlags.SetVolumetricFog(false);
	View.PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod = true;
	View.PostProcessSettings.DynamicGlobalIlluminationMethod = EDynamicGlobalIlluminationMethod::None;
	View.PostProcessSettings.bOverride_ReflectionMethod = true;
	View.PostProcessSettings.ReflectionMethod = EReflectionMethod::None;
	View.PostProcessBlendWeight = 1.f;
}

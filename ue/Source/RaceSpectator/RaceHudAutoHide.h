#pragma once

#include "CoreMinimal.h"
#include "InputCoreTypes.h"

#include <limits>

// Playback-bar auto-hide policy (2026-12-19, live comparison item 7).
//
// The bar fades out after a short time without input and comes back on any
// pointer or key activity. The rules live here, free of Slate and game state, so
// the boundaries can be tested without opening a display (-SimAppHudAutoHideTest).
// What the bar must never do is hide state the viewer needs: paused, waiting,
// loading, an open panel, the pointer on the bar, or a held mouse button.
namespace RaceHudAutoHide
{
	constexpr double IdleSeconds = 4.0;     // quiet time before the bar starts to fade
	constexpr double FadeOutSeconds = 0.40; // fully shown -> hidden
	constexpr double FadeInSeconds = 0.12;  // hidden -> fully shown (quick: the viewer asked for it)
	constexpr double MaxStepSeconds = 0.10; // a long frame must not skip the fade

	/** True when the bar should be on screen. Hold keeps it up and restarts the countdown. */
	inline bool WantShown(bool bEnabled, bool bHold, double Now, double LastActivity, double Idle)
	{
		if (!bEnabled || bHold) { return true; }
		if (!FMath::IsFinite(Now) || !FMath::IsFinite(LastActivity)) { return true; }
		return Now - LastActivity < Idle;
	}

	/** One fade step toward the shown (1) or hidden (0) state. */
	inline float StepOpacity(float Opacity, bool bShown, double DeltaSeconds)
	{
		const double Dt = FMath::IsFinite(DeltaSeconds) ? FMath::Clamp(DeltaSeconds, 0.0, MaxStepSeconds) : 0.0;
		const float Safe = FMath::IsFinite(Opacity) ? FMath::Clamp(Opacity, 0.f, 1.f) : 1.f;
		if (bShown) { return FMath::Min(1.f, Safe + static_cast<float>(Dt / FadeInSeconds)); }
		return FMath::Max(0.f, Safe - static_cast<float>(Dt / FadeOutSeconds));
	}

	/**
	 * Whether a key press counts as the viewer using the controls. Modifier keys
	 * alone do not, and the free-camera movement keys do not (flying the camera
	 * must not keep the bar up).
	 */
	inline bool KeyCountsAsActivity(const FKey& Key, bool bFreeCam)
	{
		if (!Key.IsValid() || Key.IsModifierKey() || Key.IsMouseButton()) { return false; }
		if (bFreeCam)
		{
			return !(Key == EKeys::W || Key == EKeys::A || Key == EKeys::S || Key == EKeys::D
				|| Key == EKeys::Q || Key == EKeys::E);
		}
		return true;
	}

	inline bool SelfTest()
	{
		constexpr double Idle = IdleSeconds;
		// Enabled, nothing holding: hidden exactly at the idle boundary, shown just before it.
		if (!WantShown(true, false, 10.0, 10.0, Idle)) { return false; }
		if (!WantShown(true, false, 10.0 + Idle - 0.01, 10.0, Idle)) { return false; }
		if (WantShown(true, false, 10.0 + Idle, 10.0, Idle)) { return false; }
		if (WantShown(true, false, 1000.0, 10.0, Idle)) { return false; }
		// A hold (paused, panel open, pointer on the bar) keeps it up however old the activity is.
		if (!WantShown(true, true, 1000.0, 10.0, Idle)) { return false; }
		// Switched off in the settings: always shown.
		if (!WantShown(false, false, 1000.0, 10.0, Idle)) { return false; }
		// A clock that goes backwards or is not finite must not hide the bar.
		if (!WantShown(true, false, 5.0, 10.0, Idle)) { return false; }
		if (!WantShown(true, false, std::numeric_limits<double>::quiet_NaN(), 10.0, Idle)) { return false; }

		// Fade: out takes FadeOutSeconds, in takes FadeInSeconds, and both clamp.
		float O = 1.f;
		for (int32 I = 0; I < 22; ++I) { O = StepOpacity(O, false, 0.02); }
		if (O != 0.f) { return false; }
		O = 0.f;
		for (int32 I = 0; I < 5; ++I) { O = StepOpacity(O, true, 0.02); }
		if (O < 0.8f || O > 0.9f) { return false; }
		if (StepOpacity(0.f, true, 1000.0) != FMath::Min(1.f, static_cast<float>(MaxStepSeconds / FadeInSeconds))) { return false; }
		if (StepOpacity(1.f, false, -1.0) != 1.f) { return false; }
		if (StepOpacity(std::numeric_limits<float>::quiet_NaN(), false, 0.01) >= 1.f) { return false; }
		if (StepOpacity(0.5f, true, std::numeric_limits<double>::quiet_NaN()) != 0.5f) { return false; }

		// Keys: playback keys count, bare modifiers and the mouse buttons do not,
		// and free-camera movement keys are excluded only while flying the camera.
		if (!KeyCountsAsActivity(EKeys::SpaceBar, false) || !KeyCountsAsActivity(EKeys::Left, true)) { return false; }
		if (KeyCountsAsActivity(EKeys::LeftShift, false) || KeyCountsAsActivity(EKeys::LeftMouseButton, false)) { return false; }
		if (KeyCountsAsActivity(FKey(), false)) { return false; }
		if (KeyCountsAsActivity(EKeys::W, true) || KeyCountsAsActivity(EKeys::E, true)) { return false; }
		if (!KeyCountsAsActivity(EKeys::W, false)) { return false; }
		return true;
	}
}

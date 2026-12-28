#include "RaceControls.h"
#include "RaceSpectatorGameMode.h"
#include "BrakeLockSmoke.h"
#include "GenericPlatform/GenericWindow.h"
#include "GameFramework/GameModeBase.h"
#include "RaceHud.h"
#include "RaceDirector.h"
#include "RaceDirectorV1.h"
#include "RaceCameraStabilizer.h"
#include "BroadcastReplay.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "VenueMotion.h"
#include "VenueFacilities.h"
#include "VenueScreens.h"
#include "CineCameraSettings.h"
#include "GT3Effects.h"
#include "RaceWetVisuals.h"
#include "RaceDust.h"
#include "CourseSmoke.h"
#include "CourseHeatShimmer.h"
#include "CourseLensDrops.h"
#include "RaceYellowFlags.h"
#include "RaceImpactFx.h"
#include "RaceBattlePip.h"
#include "GT3Cockpit.h"
#include "FormulaGrid.h"
#include "RoadCarGrid.h"
#include "GaragePhotoCamera.h"
#include "GT3RearView.h"
#include "PitCrewPlayback.h"
#include "RaceAudio.h"
#include "PitComparison.h"
#include "SeriesStore.h"
#include "SimAppOptions.h"
#include "VenueCrowdAnimation.h"
#include "RoadSportRoster.h"
#include "GT3Roster.h"
#include "CoreGlobals.h"
#include "RaceBroadcastIntro.h"
#include "RaceDisplayPresets.h"
#include "ClearSkyAppearance.h"
#include "RoadHotParts.h"
#include "CourseLook.h"
#include "RaceRainAppearance.h"
#include "RaceStartMenu.h"
#include "RaceSettings.h"
#include "VenueRoadDetail.h"
#include "RaceRoster.h"
#include "RaceGarageStudio.h"
#include "RaceQaViews.h"
#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "Misc/App.h"
#include "Misc/MessageDialog.h"
#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/LocalPlayer.h"
#include "Kismet/GameplayStatics.h"
#include "GameFramework/GameUserSettings.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Framework/Application/SlateApplication.h"
#include "Components/InputComponent.h"
#include "Components/StaticMeshComponent.h"
#include "InputCoreTypes.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "HAL/FileManager.h"
#include "UnrealClient.h"
#include "Slate/SceneViewport.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/PlayerInput.h"
#include "GameFramework/SpectatorPawn.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/FileHelper.h"
#include "Misc/ConfigCacheIni.h"
#include "GenericPlatform/GenericApplication.h"
#include "Widgets/SWindow.h"
#include "SceneViewExtension.h"
#include "SceneView.h"
#include "DynamicResolutionState.h"
#include "Misc/Paths.h"
#include "RenderCore.h"
#include "RHI.h"
#include "HDRHelper.h"
#include "RaceScreenshot.h"
#include "RaceHdrOutput.h"
#include "RaceHudAutoHide.h"
#include "Components/PointLightComponent.h"
#include "Components/LightComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/SkyLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "ProceduralMeshComponent.h"
#include "Components/MeshComponent.h"
#include "SpectatorBodyMesh.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "RaceFiles.h"
#include "RaceText.h"

using namespace RaceFiles;
using namespace RaceText;

namespace
{
	// "Next pass" lands this long before the pass tick (PLAN APP1 §3 M3).
	constexpr double PassLeadSeconds = 4.0;
}

void FRaceControls::SeekSeconds(double Seconds)
{
	if (Host.Playback.Phase != ERacePhase::Playing)
	{
		return;
	}
	// Before the race every jump goes to its start.
	if (Host.Playback.GridShow < 0.0) { Host.Grid.EndGridShow(); return; }
	Host.Playback.ShowAt(FMath::Clamp(Seconds, 0.0, Host.Playback.LiveEdgeSeconds()));
	Host.Desk.NoteDirectorJump();
	if (Host.Replay.InstantReplay.OnAir().IsSet()) { Host.View.MarkReplayCameraCut(); Host.Desk.ForgetShot(); }
	Host.Replay.CancelReplay();
    Host.RaceAudio.Discontinuity();
    Host.Cabin.NoteCabinJump();
	Host.Desk.IsolatePhotoCar();
	Host.Field.ApplyPlayback(Host.Playback.PlaySeconds);
	Host.HudDesk.UpdateHud();
}

void FRaceControls::SkipSeconds(double Delta)
{
	SeekSeconds(Host.Playback.PlaySeconds + Delta);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op skip=%+.0f play_s=%.3f"), Delta, Host.Playback.PlaySeconds);
}

void FRaceControls::GoLive()
{
	SeekSeconds(Host.Playback.LiveEdgeSeconds());
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op live play_s=%.3f"), Host.Playback.PlaySeconds);
}

void FRaceControls::NextPass()
{
	if (Host.Playback.Phase != ERacePhase::Playing || Host.Playback.Recording->NumPublished() == 0)
	{
		return;
	}
	Host.Playback.RefreshPasses();
	const uint64 Tick0 = Host.Playback.Recording->Get(0).SimTick;
	for (const SimPassEvent& P : Host.Playback.PassCache)
	{
		const double PassSeconds = static_cast<double>(P.tick - Tick0) / SimFrameHz;
		if (PassSeconds > Host.Playback.LiveEdgeSeconds())
		{
			break;
		}
		const int64 SwapFrame = Host.Playback.OvertakeFrame(P);
		const double Target = FMath::Max(0.0, static_cast<double>(SwapFrame) / SimFrameHz - PassLeadSeconds);
		// Strictly after the shown time, so pressing again moves on to the following pass.
		// A pass is only listed once the frame of its tick is published, so it is always reachable.
		if (Target > Host.Playback.PlaySeconds + 0.5)
		{
			Host.Desk.FollowPass(static_cast<int32>(P.car), Target);
			Host.Playback.ShowBanner(P.opponent >= 0
				? FString::Printf(TEXT("PASS   %s  ON  %s"), *RaceRoster::Label(int32(P.car)), *RaceRoster::Label(P.opponent))
				: FString::Printf(TEXT("PASS   %s"), *RaceRoster::Label(int32(P.car))), P.tick + 3 * SimFrameHz);
			SeekSeconds(Target);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass tick=%llu car=%u opp=%d swap_frame=%lld play_s=%.3f"), P.tick, P.car, P.opponent, SwapFrame, Host.Playback.PlaySeconds);
			return;
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op next_pass none play_s=%.3f passes=%d"), Host.Playback.PlaySeconds, Host.Playback.PassCache.Num());
}

void FRaceControls::CreateHud()
{
	if (!GEngine || !GEngine->GameViewport)
	{
		return;
	}
	Host.HudDesk.HudActions->TogglePause = [this]() { Host.Playback.TogglePause(); };
	Host.HudDesk.HudActions->SetSpeed = [this](float S) { Host.Playback.SetSpeed(S); };
	Host.HudDesk.HudActions->Skip = [this](double D) { SkipSeconds(D); };
	Host.HudDesk.HudActions->SeekFraction = [this](float V) { SeekSeconds(static_cast<double>(V) * Host.Playback.LiveEdgeSeconds()); };
	Host.HudDesk.HudActions->GoLive = [this]() { GoLive(); };
	Host.HudDesk.HudActions->NextPass = [this]() { NextPass(); };
	Host.HudDesk.HudActions->SelectCar = [this](int32 Car) { Host.Desk.SelectCar(Car); };
	Host.HudDesk.HudActions->ToggleHelp = [this]() { Host.HudDesk.ToggleHelp(); };
	Host.HudDesk.HudActions->ToggleBoard = [this]() { Host.HudDesk.ToggleBoard(); };
	Host.HudDesk.HudActions->ToggleTower = [this]() { Host.HudDesk.ToggleTower(); };
	Host.HudDesk.HudActions->NextClass = [this]() { Host.HudDesk.NextClass(); };
    Host.HudDesk.HudActions->ToggleSettings = [this]() { Host.Menu.ToggleSettings(); };
    Host.HudDesk.HudActions->OpenStartMenu = [this]() { Host.Menu.OpenStartMenuPrompt(); };
	Host.HudDesk.HudActions->DisplayResolution = [this](FIntPoint Size, bool bUpscaled) { Host.Display.SetDisplayResolution(Size,bUpscaled); };
	Host.HudDesk.HudActions->DisplayWindowMode = [this](EWindowMode::Type Mode) { Host.Display.SetDisplayWindowMode(Mode); };
	SAssignNew(Host.Screen.Hud, SRaceHud, Host.Screen.HudModel, Host.HudDesk.HudActions).Visibility(EVisibility::Visible);
	GEngine->GameViewport->AddViewportWidgetContent(Host.Screen.Hud.ToSharedRef(), 10);
	Host.HudDesk.StartControlsBar();
	Host.HudDesk.UpdateHud();
}

void FRaceControls::KeyScreenshot()
{
	const auto* GS = GEngine ? GEngine->GetGameUserSettings() : nullptr;
	RaceScreenshot::Take(RaceScreenshot::NextPath(), GS ? GS->GetHDRPaperWhiteNits() : RaceHdrOutput::DefaultPaperWhiteNits);
}

void FRaceControls::BindKeys()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC)
	{
		return;
	}
	Host.EnableInput(PC);
	if (!Host.InputComponent)
	{
		return;
	}
	// The only list of the viewer's keys. The input component belongs to this actor, so the calls end with it.
	const auto Press = [this](const FInputChord& Chord, TFunction<void()> Do)
	{
		FInputKeyBinding Binding(Chord, IE_Pressed);
		Binding.KeyDelegate.GetDelegateForManualSet().BindLambda(MoveTemp(Do));
		Host.InputComponent->KeyBindings.Emplace(MoveTemp(Binding));
	};
	const auto Move = [this](const FKey& Axis, TFunction<void(float)> Do)
	{
		FInputAxisKeyBinding Binding(Axis);
		Binding.AxisDelegate.GetDelegateForManualSet().BindLambda(MoveTemp(Do));
		Host.InputComponent->AxisKeyBindings.Emplace(MoveTemp(Binding));
	};
	Press(EKeys::F12, [this]() { KeyScreenshot(); });
	if (Host.Run.bGarage)
	{
		// Only the viewer's own keys: none of the race, camera or replay controls apply here.
		if (Host.Run.bTestDrive)
		{
			Press(EKeys::E, [this]() { Host.Drive.ShiftUp(); });
			Press(EKeys::Q, [this]() { Host.Drive.ShiftDown(); });
			Press(EKeys::Gamepad_RightShoulder, [this]() { Host.Drive.ShiftUp(); });
			Press(EKeys::Gamepad_LeftShoulder, [this]() { Host.Drive.ShiftDown(); });
			Press(EKeys::M, [this]() { Host.Drive.ToggleAutoShift(); });
			Press(EKeys::R, [this]() { Host.Garage.GarageReload(true); });
			Press(EKeys::I, [this]() { Host.Garage.GarageCycleView(); });
			Press(EKeys::Escape, [this]() { HandleEscape(); });
			Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
			Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
			Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
			return;
		}
		Press(EKeys::One, [this]() { Host.Garage.GarageChooseClass(FRaceSetup::GT3); });
		Press(EKeys::Two, [this]() { Host.Garage.GarageChooseClass(FRaceSetup::Formula); });
		Press(EKeys::Three, [this]() { Host.Garage.GarageChooseClass(FRaceSetup::Road); });
		Press(EKeys::Enter, [this]() { Host.Garage.GarageReload(true); });
		Press(EKeys::Left, [this]() { Host.Garage.GarageStep(-1); });
		Press(EKeys::A, [this]() { Host.Garage.GarageStep(-1); });
		Press(EKeys::Right, [this]() { Host.Garage.GarageStep(1); });
		Press(EKeys::D, [this]() { Host.Garage.GarageStep(1); });
		Press(EKeys::C, [this]() { Host.Garage.GarageCyclePaint(); });
		Press(EKeys::SpaceBar, [this]() { Host.Garage.GarageToggleAuto(); });
		Press(EKeys::R, [this]() { Host.Garage.GarageResetView(); });
		Press(EKeys::I, [this]() { Host.Garage.GarageCycleView(); });
		Press(EKeys::L, [this]() { Host.Garage.GarageSetStudio(!Host.Garage.bGarageStudio); });
		Press(EKeys::F8, [this]() { Host.Menu.ToggleSettings(); });
		Press(EKeys::Escape, [this]() { HandleEscape(); });
		Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
		Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
		Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
		return;
	}
	Press(EKeys::SpaceBar, [this]() { Host.Playback.TogglePause(); });
	Press(FInputChord(EKeys::Left, false, false, false, false), [this]() { SkipSeconds(-10.0); });
	Press(FInputChord(EKeys::Left, true, false, false, false), [this]() { SkipSeconds(-60.0); });
	Press(EKeys::Right, [this]() { SkipSeconds(10.0); });
	Press(EKeys::Up, [this]() { Host.Playback.StepSpeed(1); });
	Press(EKeys::Down, [this]() { Host.Playback.StepSpeed(-1); });
	Press(EKeys::Home, [this]() { SeekSeconds(0.0); });
	Press(EKeys::L, [this]() { GoLive(); });
	Press(EKeys::N, [this]() { NextPass(); });
    Press(EKeys::F8, [this]() { Host.Menu.ToggleSettings(); });
    Press(EKeys::M, [this]() { ToggleRaceAudio(); });
    Press(EKeys::J, [this]() { ToggleTeamRadio(); });
    Press(EKeys::K, [this]() { ToggleCommentary(); });
	Press(EKeys::Escape, [this]() { HandleEscape(); });
	Press(EKeys::C, [this]() { KeyCamera(); });
	Press(EKeys::V, [this]() { KeyInspect(); });
	Press(EKeys::I, [this]() { KeyCockpit(); });
    Press(EKeys::R, [this]() { Host.Cabin.ResetCockpitLook(); });
    Press(EKeys::Tab, [this]() { Host.HudDesk.ToggleRaceHud(); });
    Move(EKeys::MouseX, [this](float Value) { CabinMouseX(Value); });
    Move(EKeys::MouseY, [this](float Value) { CabinMouseY(Value); });
    Move(EKeys::MouseWheelAxis, [this](float Value) { FreeMouseWheel(Value); });
	Press(EKeys::A, [this]() { KeyAuto(); });
	Press(EKeys::X, [this]() { KeyFreeCam(); });
	Press(EKeys::P, [this]() { Host.Pip.TogglePip(); });
	Press(EKeys::F9, [this]() { Host.Display.CycleDisplayResolution(); });
	Press(EKeys::F10, [this]() { Host.Display.ToggleDisplayFullscreen(); });
	Press(EKeys::H, [this]() { Host.HudDesk.ToggleHelp(); });
	Press(EKeys::B, [this]() { Host.HudDesk.ToggleBoard(); });
	Press(EKeys::T, [this]() { Host.HudDesk.ToggleTower(); });
	Press(EKeys::G, [this]() { Host.HudDesk.NextClass(); });
	Press(EKeys::Zero, [this]() { Host.Desk.KeyDigit(0); });
	Press(EKeys::One, [this]() { Host.Desk.KeyDigit(1); });
	Press(EKeys::Two, [this]() { Host.Desk.KeyDigit(2); });
	Press(EKeys::Three, [this]() { Host.Desk.KeyDigit(3); });
	Press(EKeys::Four, [this]() { Host.Desk.KeyDigit(4); });
	Press(EKeys::Five, [this]() { Host.Desk.KeyDigit(5); });
	Press(EKeys::Six, [this]() { Host.Desk.KeyDigit(6); });
	Press(EKeys::Seven, [this]() { Host.Desk.KeyDigit(7); });
	Press(EKeys::Eight, [this]() { Host.Desk.KeyDigit(8); });
	Press(EKeys::Nine, [this]() { Host.Desk.KeyDigit(9); });

	PC->bShowMouseCursor = true;
	FInputModeGameAndUI Mode;
	Mode.SetHideCursorDuringCapture(false);
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	PC->SetInputMode(Mode);
}

void FRaceControls::ToggleTeamRadio()
{
    Host.RaceAudio.ToggleRadio();
}

void FRaceControls::ToggleCommentary()
{
    Host.RaceAudio.ToggleCommentary();
}

void FRaceControls::ToggleRaceAudio()
{
    Host.RaceAudio.ToggleMute();
}

void FRaceControls::CabinMouseX(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Free camera right-drag look (no mouse capture; GetMousePosition stays
    // unavailable under this HUD, so use the axis deltas while RMB is held).
    if(Host.FreeCam.bFreeCam && !Host.Screen.SettingsPanel && !Host.Screen.StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        Host.FreeCam.LookFree(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(Host.Run.bGarage)
    {
        if(!Host.Screen.SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            Host.Garage.GarageLook(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
        return;
    }
    if(!Host.Cabin.bCockpitMouseCaptured) return;
    Host.Cabin.LookCockpit(FVector2D(PC->PlayerInput->GetRawKeyValue(EKeys::MouseX),0.));
}

void FRaceControls::CabinMouseY(float)
{
    const auto* PC=GetWorld()->GetFirstPlayerController();
    if(!PC || !PC->PlayerInput) return;
    // Read pre-smoothing deltas and ignore FOV/axis scaling. UE MouseY is upwards.
    if(Host.FreeCam.bFreeCam && !Host.Screen.SettingsPanel && !Host.Screen.StartMenuPrompt && PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton) > .5f)
    {
        Host.FreeCam.LookFree(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(Host.Run.bGarage)
    {
        if(!Host.Screen.SettingsPanel && (PC->PlayerInput->GetRawKeyValue(EKeys::LeftMouseButton)>.5f || PC->PlayerInput->GetRawKeyValue(EKeys::RightMouseButton)>.5f))
            Host.Garage.GarageLook(FVector2D(0.,PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
        return;
    }
    if(!Host.Cabin.bCockpitMouseCaptured) return;
    Host.Cabin.LookCockpit(FVector2D(0.,-PC->PlayerInput->GetRawKeyValue(EKeys::MouseY)));
}

void FRaceControls::FreeMouseWheel(float Delta)
{
    if(Host.Run.bGarage) { if(!Host.Screen.SettingsPanel) Host.Garage.GarageZoom(Delta); return; }
    if(!Host.FreeCam.bFreeCam || Host.Screen.SettingsPanel || Host.Screen.StartMenuPrompt || Delta == 0.f || !FMath::IsFinite(Delta)) return;
    ACineCameraActor* ViewActor = Host.FreeCam.ActiveViewActor();
    UCineCameraComponent* Cine = ViewActor ? ViewActor->GetCineCameraComponent() : nullptr;
    if(!Cine) return;
    // Optical zoom: one notch (Delta=1) multiplies the focal length by ~1.18;
    // fractional/trackpad deltas scale proportionally. Clamp keeps the wide end
    // usable and the long end below the director's telephoto shots.
    Cine->CurrentFocalLength = FMath::Clamp(Cine->CurrentFocalLength * FMath::Pow(1.18f, Delta), 8.f, 300.f);
}

void FRaceControls::HandleEscape()
{
    if(Host.Screen.SettingsPanel) { Host.Menu.CloseSettings(); return; }
    if(Host.Screen.StartMenuPrompt) { Host.Menu.ChooseStartMenuReturn(false); return; }
    // The garage holds no race worth confirming: Esc goes straight back to the menu.
    if(Host.Run.bGarage && Host.Run.bTestDrive) { Host.Garage.GarageReload(false); return; }
    if(Host.Run.bGarage) { Host.Menu.AskReturnToStart(); return; }
    // Free camera holds no mouse capture, so Esc leaves it in one press.
    if(Host.FreeCam.bFreeCam) { ExitFreeCam(); return; }
    // In the cockpit, give mouse control back before opening a menu.
    if(Host.Cabin.bCockpit && Host.Cabin.bCockpitMouseCaptured)
    {
        Host.Cabin.SetCockpitMouseCapture(false);
        return;
    }
    Host.Menu.OpenStartMenuPrompt();
}

void FRaceControls::KeyCockpit()
{
    if(!Host.Run.bUseDirector || !Host.Desk.Director || Host.FreeCam.bFreeCam) {return;}
    Host.Cabin.SetCockpitLook(!Host.Cabin.bCockpit);
    Host.View.SetInspect(false);
    if(Host.Cabin.bCockpit)
    {
        Host.Desk.Director->SetManual(Host.Desk.Director->Shot().Car,ECamKind::Onboard,Host.Playback.PlaySeconds);
    }
}

void FRaceControls::KeyInspect()
{
    if (Host.FreeCam.bFreeCam) { return; }
    Host.Cabin.SetCockpitLook(false);
	Host.View.SetInspect(!Host.View.bInspect);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op inspect=%d"), Host.View.bInspect ? 1 : 0);
}

void FRaceControls::KeyCamera()
{
	if (!Host.Run.bUseDirector || Host.FreeCam.bFreeCam)
	{
		return;
	}
	Host.Cabin.SetCockpitLook(false);
	const ECamKind K = Host.Desk.Director->Shot().Kind;
	const ECamKind Next = K == ECamKind::Trackside ? ECamKind::Chase
		: K == ECamKind::Chase ? ECamKind::Onboard
		: K == ECamKind::Onboard ? ECamKind::Heli : ECamKind::Trackside;
	Host.Desk.Director->SetManual(INDEX_NONE, Next, Host.Playback.PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op camera kind=%s car=%d"), CamKindName(Next), Host.Desk.Director->Shot().Car);
}

void FRaceControls::KeyAuto()
{
	if (!Host.Run.bUseDirector || Host.FreeCam.bFreeCam)
	{
		return;
	}
	Host.Cabin.SetCockpitLook(false);
	Host.Desk.Director->ClearManual(Host.Playback.PlaySeconds);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op auto"));
}

void FRaceControls::KeyFreeCam()
{
	if (Host.Playback.Phase != ERacePhase::Playing)
	{
		return;
	}
	if (Host.FreeCam.bFreeCam)
	{
		ExitFreeCam();
		return;
	}
	ACineCameraActor* ViewActor = Host.FreeCam.ActiveViewActor();
	if (!ViewActor)
	{
		return;
	}
	Host.Cabin.SetCockpitLook(false);
	Host.View.SetInspect(false);
	Host.FreeCam.StartFreeCamera(ViewActor->GetActorLocation(), ViewActor->GetActorRotation());
	if (UCineCameraComponent* Cine = ViewActor->GetCineCameraComponent())
	{
		Cine->CurrentFocalLength = 35.f;
		Cine->FocusSettings.FocusMethod = ECameraFocusMethod::Disable;
	}
	// No mouse capture on entry: WASD flies, holding the right button and dragging turns.
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam on loc=%s"), *Host.FreeCam.FreeLoc.ToString());
}

void FRaceControls::ExitFreeCam()
{
	if (!Host.FreeCam.bFreeCam)
	{
		return;
	}
	Host.FreeCam.StopFreeCamera();
	// Resume the broadcast picture with a cut, exactly like a seek.
	Host.Desk.NoteDirectorJump();
	Host.Desk.ForgetShot();
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op freecam off"));
}

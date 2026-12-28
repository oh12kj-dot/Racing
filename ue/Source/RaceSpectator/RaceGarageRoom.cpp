#include "RaceGarageRoom.h"
#include "RaceCarPanel.h"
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
	/** The studio looks at one car from close by: with the race values the edge of a shadow on the paint is a row of
	 *  steps. Finer shadow pages and a larger normal bias while it is on; the race values come back afterwards. */
	void StudioShadows(bool bOn)
	{
	    static const TPair<const TCHAR*, float> Fine[] = { {TEXT("r.Shadow.Virtual.NormalBias"), 4.f},
	        {TEXT("r.Shadow.Virtual.ResolutionLodBiasLocal"), -1.f}, {TEXT("r.Shadow.Virtual.MaxPhysicalPages"), 4096.f} };
	    static float Race[UE_ARRAY_COUNT(Fine)];
	    static bool bNow = false;
	    if (bNow == bOn) return;
	    bNow = bOn;
	    for (int32 I = 0; I < UE_ARRAY_COUNT(Fine); ++I)
	        if (IConsoleVariable* C = IConsoleManager::Get().FindConsoleVariable(Fine[I].Key))
	        {
	            if (bOn) Race[I] = C->GetFloat();
	            C->Set(bOn ? Fine[I].Value : Race[I], ECVF_SetByConsole);
	        }
	}
}

void FRaceGarageRoom::BuildGarageSlots()
{
    GarageSlots.Reset();
    if (Host.Run.bRoadRace)
    {
        // One entry per model: the first slot the simulation grid gives it.
        for (int32 Family=0; Family<RoadSportRoster::FamilyCount; ++Family)
            for (int32 Slot=0; Slot<SimMaxCars; ++Slot)
                if (RoadSportRoster::FamilyBySlot(Slot)==Family) { GarageSlots.Add(Slot); break; }
    }
    else
    {
        for (int32 Slot=0; Slot<SimMaxCars; ++Slot) GarageSlots.Add(Slot);
    }
}

// Frame zero is recorded before the first physics step: every spring is still
// unloaded and the wheels hang about 5 cm too low. Show the last frame within
// the first 1.2 s in which the whole grid is still standing.
double FRaceGarageRoom::GarageRestSeconds(int64 Published) const
{
    if (!Host.Playback.Recording) return 0.;
    const int64 Last = FMath::Min<int64>(Published - 1, static_cast<int64>(1.2 * SimFrameHz));
    int64 Rest = 0;
    for (int64 F = 1; F <= Last; ++F)
    {
        const FSimFrame& Frame = Host.Playback.Recording->Get(F);
        for (uint32 C = 0; C < Frame.CarCount; ++C)
            if (FMath::Abs(Frame.Status[C].speed_mps) > .05) return Rest / static_cast<double>(SimFrameHz);
        Rest = F;
    }
    return Rest / static_cast<double>(SimFrameHz);
}

void FRaceGarageRoom::GarageBegin(TFunction<void()> Back, TFunction<void()> Settings)
{
    BuildGarageSlots();
    GarageIndex = GarageSlots.IsValidIndex(Host.Run.GarageStartIndex) ? Host.Run.GarageStartIndex : 0;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage begin class=%s entries=%d"), Host.Run.bRoadRace ? TEXT("road") : Host.Run.bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageSlots.Num());
    // In the interactive catalog keep the entire body inside the viewport; scripted and photo QA retain their calibrated distance.
    const bool bCatalogView = !Host.Run.bScripted && !Host.Run.GaragePhotoCamera.bEnabled;
    GarageDist = Host.Run.bFormulaRace ? (bCatalogView ? 1080. : 720.) : (bCatalogView ? 1180. : 820.);
    // Explicit QA capture options only; absent options leave the normal viewer untouched.
    bool bQaPose = false;
    auto QaValue = [&](const TSimAppValue<double>& Option, const TCHAR* Key, double Min, double Max, double& Out) {
        double Value = 0.;
        if (!Option.Read(Value)) return false;
        if (!FMath::IsFinite(Value)) {
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP garage QA invalid %s"), Key);
            return false;
        }
        Out = FMath::Clamp(Value, Min, Max);
        UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP garage QA %s%.4f"), Key, Out);
        return true;
    };
    bQaPose |= QaValue(FSimAppOptions::Get().GarageYaw, TEXT("SimAppGarageYaw="), -360., 360., GarageYaw);
    bGarageQaPitch = QaValue(FSimAppOptions::Get().GaragePitch, TEXT("SimAppGaragePitch="), -45., 75., GaragePitch);
    bGarageQaDistance = QaValue(FSimAppOptions::Get().GarageDistance, TEXT("SimAppGarageDistance="), 330., 10000., GarageDist);
    bQaPose |= bGarageQaPitch || bGarageQaDistance;
    bGarageQaFocus = QaValue(FSimAppOptions::Get().GarageFocus, TEXT("SimAppGarageFocus="), -100., 300., GarageQaFocus);
    bGarageQaFocal = QaValue(FSimAppOptions::Get().GarageFocal, TEXT("SimAppGarageFocal="), 10., 1200., GarageQaFocal);
    if (bQaPose || bGarageQaFocus || bGarageQaFocal) bGarageAuto = false;
    // Paused at the stationary grid; the viewer never advances the race.
    Host.Playback.SetPaused(!Host.Run.bTestDrive);
    Host.Screen.bShowRaceHud = false;
    Host.Screen.bShowRaceInfo = false;
    if (Host.Run.bTestDrive)
    {
        GarageIndex = GarageSlots.IndexOfByKey(Host.Run.DriveSlot) != INDEX_NONE ? GarageSlots.IndexOfByKey(Host.Run.DriveSlot) : 0;
        GarageYaw = 0.; GaragePitch = 12.; GarageDist = Host.Run.bFormulaRace ? 600. : 700.;
        bGarageAuto = false;
    }
    if (auto* World=GetWorld(); World && World->GetGameViewport() && !Host.Screen.GarageOverlay && !Host.Run.GaragePhotoCamera.bEnabled)
    {
        FRaceGarageActions Actions;
        Actions.bBrowse=!Host.Run.bTestDrive;
        if (Actions.bBrowse)
        {
            Actions.Class=Host.Run.bRoadRace ? FRaceSetup::Road : Host.Run.bFormulaRace ? FRaceSetup::Formula : FRaceSetup::GT3;
            for (int32 I=0; I<GarageSlots.Num(); ++I) Actions.Entries.Add(GarageEntryTitle(I));
            Actions.Selected=[this](){return GarageIndex;};
            Actions.Select=[this](int32 Index){GarageSelect(Index);};
            Actions.ChooseClass=[this](uint32 Class){GarageChooseClass(Class);};
            Actions.Back=[this,Back=MoveTemp(Back)](){if(TakesKeys() && GarageReloadOptions.IsEmpty() && Back) Back();};
            Actions.TestDrive=[this](){GarageReload(true);};
            Actions.Paint=[this](){GarageCyclePaint();};
            Actions.View=[this](){GarageCycleView();};
            Actions.Studio=[this](){GarageSetStudio(!bGarageStudio);};
            Actions.Auto=[this](){GarageToggleAuto();};
            Actions.Reset=[this](){GarageResetView();};
            Actions.Settings=MoveTemp(Settings);
            if (APlayerController* PC=World->GetFirstPlayerController())
            {
                PC->bShowMouseCursor=true;
                FInputModeGameAndUI Mode;
                Mode.SetHideCursorDuringCapture(false);
                Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
                PC->SetInputMode(Mode);
            }
        }
        SAssignNew(Host.Screen.GarageOverlay, SRaceGarageOverlay,
            TFunction<FText()>([this]() { return GarageTitle(); }),
            TFunction<FText()>([this]() { return GarageDetail(); }),
            Host.Run.bTestDrive
                ? FString(TEXT("W / S  throttle, brake        A / D  steer        E / Q  shift        M  auto / manual        I  view        R  restart        Esc  garage"))
                : FString(TEXT("")), MoveTemp(Actions));
        World->GetGameViewport()->AddViewportWidgetContent(Host.Screen.GarageOverlay.ToSharedRef(), 30);
    }
    GarageSubject();
}

FText FRaceGarageRoom::GarageTitle() const { return GarageEntryTitle(GarageIndex); }

FText FRaceGarageRoom::GarageEntryTitle(int32 Index) const
{
    if (!GarageSlots.IsValidIndex(Index)) return FText::GetEmpty();
    const int32 Slot = GarageSlots[Index];
    const bool bGT3 = !Host.Run.bRoadRace && !Host.Run.bFormulaRace;
    const FString Name = RaceCarPanel::ModelName(Host.Run.RaceClass(), Slot, bGT3 ? Host.Field.GT3Cockpit.BodyStyle(Slot) : INDEX_NONE);
    return FText::FromString(Host.Run.bRoadRace ? Name : FString::Printf(TEXT("%s  /  CAR %d"), *Name, Slot+1));
}

FText FRaceGarageRoom::GarageDetail() const
{
    if (Host.Run.bTestDrive)
    {
        const int64 N = Host.Playback.Recording ? Host.Playback.Recording->NumPublished() : 0;
        if (N <= 0) return FText::GetEmpty();
        const FSimFrame& F = Host.Playback.Recording->Get(N-1);
        const bool bGreen = F.SimTick >= F.GreenTick;
        return FText::FromString(FString::Printf(TEXT("%3.0f km/h     gear %s     %4.0f rpm     %s     %s"),
            F.Status[Host.Run.DriveSlot].speed_mps*3.6, F.Gear[Host.Run.DriveSlot]<0 ? TEXT("R") : *FString::FromInt(F.Gear[Host.Run.DriveSlot]),
            F.EngineRpm[Host.Run.DriveSlot], Host.Drive.bDriveAuto ? TEXT("auto") : TEXT("manual"), bGreen ? TEXT("GO") : TEXT("wait for the start")));
    }
    const TCHAR* PaintNames[]={TEXT("original"),TEXT("red"),TEXT("blue"),TEXT("white"),TEXT("black"),TEXT("yellow")};
    const int32 PaintChoice=GaragePaintChoices.FindRef(GarageSlots.IsValidIndex(GarageIndex) ? GarageSlots[GarageIndex] : -1);
    return FText::FromString(FString::Printf(TEXT("%d / %d     paint: %s     %s     %s     %s"), GarageIndex+1, GarageSlots.Num(), PaintNames[PaintChoice],
        Host.Run.bRoadRace ? TEXT("Road Sport") : Host.Run.bFormulaRace ? TEXT("Open-wheel single-seater") : TEXT("Purpose-built GT race car"),
        bGarageStudio ? TEXT("studio") : TEXT("track"),
        GarageView==0 ? (bGarageAuto ? TEXT("orbit / auto-rotate on") : TEXT("orbit / auto-rotate off"))
            : GarageView==1 ? TEXT("driver's seat") : TEXT("passenger's seat")));
}

bool FRaceGarageRoom::TakesKeys() const
{
    return Host.Run.bGarage && !Host.Screen.SettingsPanel;
}

void FRaceGarageRoom::GarageSubject()
{
    if (!GarageSlots.IsValidIndex(GarageIndex)) return;
    Host.Field.ShowOnlyCar(GarageSlots[GarageIndex]);
    GaragePlaceStudio();
}

void FRaceGarageRoom::GarageCyclePaint()
{
    if (!TakesKeys() || Host.Run.bTestDrive || !GarageSlots.IsValidIndex(GarageIndex)) return;
    const int32 Slot=GarageSlots[GarageIndex];
    int32& Choice=GaragePaintChoices.FindOrAdd(Slot);
    Choice=(Choice+1)%6;
    const FLinearColor Colors[]={FLinearColor::White, FLinearColor(.75f,.025f,.025f), FLinearColor(.025f,.12f,.75f), FLinearColor(.8f,.8f,.8f), FLinearColor(.015f,.015f,.015f), FLinearColor(.85f,.55f,.015f)};
    const FLinearColor* Color=Choice ? &Colors[Choice] : nullptr;
    if (Host.Run.bRoadRace) Host.Field.RoadGrid.SetGaragePaint(Slot,Color);
    else if (Host.Run.bFormulaRace) Host.Field.FormulaGrid.SetGaragePaint(Slot,Color);
    else if (Host.Field.CarActors.IsValidIndex(Slot))
    {
        for (const TWeakObjectPtr<AActor>& Weak : Host.Field.CarActors[Slot])
        {
            const auto* Actor=Cast<AStaticMeshActor>(Weak.Get());
            auto* Comp=Actor ? Actor->GetStaticMeshComponent() : nullptr;
            const UStaticMesh* Mesh=Comp ? Comp->GetStaticMesh() : nullptr;
            if (!Mesh) continue;
            const auto& Slots=Mesh->GetStaticMaterials();
            for (int32 I=0; I<Slots.Num(); ++I)
            {
                if (Slots[I].MaterialSlotName != TEXT("M_Body")) continue;
                UMaterialInterface* Base=Comp->GetMaterial(I);
                if (!Base) continue;
                auto* Mat=Cast<UMaterialInstanceDynamic>(Base);
                if (!Mat)
                {
                    Mat=UMaterialInstanceDynamic::Create(Base,Comp);
                    if (!Mat) continue;
                    Comp->SetMaterial(I,Mat);
                }
                if (!GarageOriginalPaint.Contains(Mat))
                {
                    FLinearColor Original;
                    if (!Mat->GetVectorParameterValue(FMaterialParameterInfo(TEXT("BaseColorFactor")),Original)) continue;
                    GarageOriginalPaint.Add(Mat,Original);
                }
                Mat->SetVectorParameterValue(TEXT("BaseColorFactor"), Color ? *Color : GarageOriginalPaint.FindChecked(Mat));
            }
        }
    }
}

void FRaceGarageRoom::GarageStep(int32 Delta)
{
    if (!TakesKeys() || Host.Run.bTestDrive || GarageSlots.IsEmpty() || Host.Run.GaragePhotoCamera.bEnabled) return;
    const int32 Count = GarageSlots.Num();
    GarageSelect(((GarageIndex + Delta) % Count + Count) % Count);
}

void FRaceGarageRoom::GarageSelect(int32 Index)
{
    if (!TakesKeys() || Host.Run.bTestDrive || !GarageReloadOptions.IsEmpty() || Host.Run.GaragePhotoCamera.bEnabled || !GarageSlots.IsValidIndex(Index)) return;
    GarageIndex=Index;
    GarageSubject();
}

void FRaceGarageRoom::GarageChooseClass(uint32 Class)
{
    if (!TakesKeys() || Host.Run.bTestDrive || !GarageReloadOptions.IsEmpty() || Host.Run.GaragePhotoCamera.bEnabled || Class>FRaceSetup::Road) return;
    const uint32 Current=Host.Run.bRoadRace ? FRaceSetup::Road : Host.Run.bFormulaRace ? FRaceSetup::Formula : FRaceSetup::GT3;
    if (Class==Current) return;
    const TCHAR* Name=Class==FRaceSetup::Road ? TEXT("road") : Class==FRaceSetup::Formula ? TEXT("formula") : TEXT("gt3");
    GarageReloadOptions=FString::Printf(TEXT("SpectatorMenuReturned=1?SpectatorGarage=%s?GarageCar=0"),Name);
}

void FRaceGarageRoom::GarageResetView()
{
    if (!TakesKeys()) return;
    GarageYaw = 35.; GaragePitch = 12.;
    const bool bCatalogView = !Host.Run.bScripted && !Host.Run.GaragePhotoCamera.bEnabled;
    GarageDist = Host.Run.bFormulaRace ? (bCatalogView ? 1080. : 720.) : (bCatalogView ? 1180. : 820.);
    bGarageQaFocus = bGarageQaFocal = bGarageQaPitch = bGarageQaDistance = false;
    GarageView = 0; GarageSeatYaw = GarageSeatPitch = 0.;
    bGarageAuto = true; GarageIdleUntil = 0.;
}

void FRaceGarageRoom::GarageToggleAuto()
{
    if (!TakesKeys()) return;
    bGarageAuto = !bGarageAuto;
}

void FRaceGarageRoom::GarageLook(FVector2D Delta)
{
    if (!FMath::IsFinite(Delta.X) || !FMath::IsFinite(Delta.Y)) return;
    if (GarageView != 0)
    {
        // Seat views: drag looks around from the seat (right = look right, up = look up).
        GarageSeatYaw = FMath::Clamp(GarageSeatYaw + Delta.X*.20, -140., 140.);
        GarageSeatPitch = FMath::Clamp(GarageSeatPitch + Delta.Y*.20, -60., 60.);
        return;
    }
    GarageYaw = FMath::Fmod(GarageYaw - Delta.X*.30, 360.);
    GaragePitch = FMath::Clamp(GaragePitch - Delta.Y*.25, bGarageQaPitch ? -45. : 1., 75.);
    GarageIdleUntil = FPlatformTime::Seconds() + 3.;
}

void FRaceGarageRoom::GarageZoom(float Notches)
{
    if (!FMath::IsFinite(Notches) || Notches==0.f) return;
    if (GarageView != 0) return;
    GarageDist = FMath::Clamp(GarageDist * FMath::Pow(1.12, -static_cast<double>(Notches)), 330., bGarageQaDistance ? 10000. : (bGarageStudio ? 1250. : 1500.));
}

FString FRaceGarageRoom::TakeGarageReload()
{
    FString Options=MoveTemp(GarageReloadOptions);
    GarageReloadOptions.Reset();
    return Options;
}

void FRaceGarageRoom::RemoveGarageOverlay()
{
    if (GEngine && GEngine->GameViewport && Host.Screen.GarageOverlay.IsValid())
    {
        // Its text lambdas capture the garage: leaving it up across a level reload crashes in Prepass.
        GEngine->GameViewport->RemoveViewportWidgetContent(Host.Screen.GarageOverlay.ToSharedRef());
    }
    Host.Screen.GarageOverlay.Reset();
}

void FRaceGarageRoom::GarageReload(bool bDrive)
{
    if (!TakesKeys() || !GarageSlots.IsValidIndex(GarageIndex) || !GarageReloadOptions.IsEmpty()) return;
    GarageReloadOptions = FString::Printf(TEXT("SpectatorMenuReturned=1?SpectatorGarage=%s?GarageCar=%d%s"),
        Host.Run.bRoadRace ? TEXT("road") : Host.Run.bFormulaRace ? TEXT("formula") : TEXT("gt3"), GarageIndex, bDrive ? TEXT("?TestDrive=1") : TEXT(""));
}

void FRaceGarageRoom::GarageCycleView()
{
    if (!TakesKeys()) return;
    // GT3 and Formula cars have a driver's seat only.
    GarageView = (GarageView + 1) % (Host.Run.bRoadRace ? 3 : 2);
    GarageSeatYaw = GarageSeatPitch = 0.;
}

void FRaceGarageRoom::EndStudio()
{
    StudioShadows(false);
}

void FRaceGarageRoom::GarageSetStudio(bool bOn)
{
    if (!TakesKeys() || bGarageStudio==bOn) return;
    auto* World = GetWorld();
    if (!World) return;
    bGarageStudio = bOn;
    StudioShadows(bOn);
    if (bOn)
    {
        HideCircuit(World);
        StudioRoom = RaceGarageStudio::BuildRoom(World, Host.Run.GaragePhotoCamera);
        GaragePlaceStudio();
    }
    else
    {
        if (auto* Room = StudioRoom.Get()) Room->Destroy();
        StudioRoom.Reset();
        for (const auto& A : StudioHiddenScenery) if (auto* P = A.Get()) P->SetActorHiddenInGame(false);
        StudioHiddenScenery.Reset();
        for (const auto& C : StudioMuted) if (auto* P = C.Get()) P->SetVisibility(true);
        StudioMuted.Reset();
    }
}

/** Daylight, sky, fog and everything around the shown car go away while the studio is up. */
void FRaceGarageRoom::HideCircuit(UWorld* World)
{
    // Daylight off: the room is lit only by its own lamps.
    const auto Mute = [this](USceneComponent* C)
    {
        if (C && C->IsVisible()) { C->SetVisibility(false); StudioMuted.Add(C); }
    };
    for (TActorIterator<ADirectionalLight> It(World); It; ++It) Mute(It->GetLightComponent());
    for (TActorIterator<ASkyLight> It(World); It; ++It) Mute(It->GetLightComponent());
    for (TActorIterator<AExponentialHeightFog> It(World); It; ++It) Mute(It->FindComponentByClass<UExponentialHeightFogComponent>());
    // Hide the circuit (track, walls, stands) so nothing stands inside the room. The shown car's
    // own parts are small and next to it; everything big or far from it goes.
    if (GarageSlots.IsValidIndex(GarageIndex) && Host.Field.CarTransforms.IsValidIndex(GarageSlots[GarageIndex]))
    {
        const FVector CarAt = Host.Field.CarTransforms[GarageSlots[GarageIndex]].GetLocation();
        for (TActorIterator<AActor> It(World); It; ++It)
        {
            AActor* A = *It;
            if (A == &Host || A->IsHidden() || A->IsA<ACineCameraActor>() || A->IsA<APawn>() || A->IsA<AController>()) continue;
            if (!A->FindComponentByClass<UMeshComponent>()) continue;
            // Keep the actor when one of its own meshes is small and beside the car (the car's body,
            // wheels and cabin parts); venue actors are made of large or distant meshes.
            bool bCarPart = false;
            TArray<UMeshComponent*> Meshes;
            A->GetComponents<UMeshComponent>(Meshes);
            for (const UMeshComponent* M : Meshes)
                if (M->IsVisible() && M->Bounds.SphereRadius < 700. && FVector::Dist(M->Bounds.Origin, CarAt) < 700.) { bCarPart = true; break; }
            if (bCarPart) continue;
            A->SetActorHiddenInGame(true);
            StudioHiddenScenery.Add(A);
        }
    }
}

void FRaceGarageRoom::GaragePlaceStudio()
{
    auto* Room = StudioRoom.Get();
    if (!Room || !GarageSlots.IsValidIndex(GarageIndex) || !Host.Field.CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = Host.Field.CarTransforms[GarageSlots[GarageIndex]];
    const double Yaw = Body.GetRotation().Rotator().Yaw;
    // The body origin sits at the axle line near the ground, the same height the tyres touch.
    Room->SetActorLocationAndRotation(FVector(Body.GetLocation().X, Body.GetLocation().Y, Body.GetLocation().Z + 1.), FRotator(0., Yaw, 0.));
}

void FRaceGarageRoom::GarageAim(float DeltaSeconds)
{
    if (!GarageSlots.IsValidIndex(GarageIndex) || !Host.Field.CarTransforms.IsValidIndex(GarageSlots[GarageIndex])) return;
    const FTransform& Body = Host.Field.CarTransforms[GarageSlots[GarageIndex]];
    if (Host.Run.GaragePhotoCamera.bEnabled)
    {
        Host.View.SetCameraPose(Body.TransformPositionNoScale(Host.Run.GaragePhotoCamera.Eye),
            Body.TransformRotation(Host.Run.GaragePhotoCamera.Rotation.Quaternion()).Rotator(),
            Host.Run.GaragePhotoCamera.bOrtho ? 35.f : 36.f * Host.Run.GaragePhotoCamera.FocalPx / Host.Run.GaragePhotoCamera.Width);
        return;
    }
    if (bGarageAuto && FPlatformTime::Seconds() >= GarageIdleUntil)
        GarageYaw = FMath::Fmod(GarageYaw + DeltaSeconds*16., 360.);
    if (GarageView != 0)
    {
        FVector SeatEye, SeatTarget;
        const int32 Slot = GarageSlots[GarageIndex];
        const bool bOk = Host.Run.bRoadRace ? FRoadCarGrid::View(Slot, GarageView==2, SeatEye, SeatTarget)
            : Host.Run.bFormulaRace ? FFormulaGrid::View(Slot, SeatEye, SeatTarget) : Host.Field.GT3Cockpit.View(Slot, SeatEye, SeatTarget);
        if (bOk)
        {
            FRotator Look = (SeatTarget - SeatEye).Rotation();
            Look.Yaw = FMath::UnwindDegrees(Look.Yaw + GarageSeatYaw);
            // QA-only fixed seat-look offset (degrees); mouse drag adds to it.
            static const double QaSeatPitch=[]{ double V=0.; FSimAppOptions::Get().GarageSeatPitch.Read(V); return FMath::Clamp(V,-40.,40.); }();
            Look.Pitch = FMath::Clamp(Look.Pitch + GarageSeatPitch + QaSeatPitch, -68., 63.);
            Host.View.SetCameraPose(Body.TransformPosition(SeatEye), Body.TransformRotation(Look.Quaternion()).Rotator(), 15.4f);
            return;
        }
        GarageView = 0;
    }
    if (Host.Run.bTestDrive)
    {
        // Chase view: behind the car, following its heading with a lag; drag looks around.
        const FVector Fwd = Body.GetRotation().GetForwardVector();
        const FVector Flat = FVector(Fwd.X, Fwd.Y, 0.).GetSafeNormal();
        if (!bChaseInit) { ChaseFlat = Flat; bChaseInit = true; }
        ChaseFlat = (ChaseFlat + (Flat - ChaseFlat) * FMath::Min(1., DeltaSeconds * 4.5)).GetSafeNormal();
        const FVector Back = FRotator(0., GarageYaw, 0.).RotateVector(-ChaseFlat);
        const FVector Focus = Body.GetLocation() + FVector(0., 0., Host.Run.bFormulaRace ? 55. : 85.);
        const double Pitch = FMath::DegreesToRadians(GaragePitch);
        const FVector Loc = Focus + Back * (GarageDist * FMath::Cos(Pitch)) + FVector(0., 0., GarageDist * FMath::Sin(Pitch));
        Host.View.SetCameraPose(Loc, (Focus + ChaseFlat * 250. - Loc).Rotation(), 32.f);
        return;
    }
    // The body's local frame (+X forward, +Y right, +Z up); yaw 0 looks at the nose.
    const FVector Target(Host.Run.bFormulaRace ? 10. : 0., 0., bGarageQaFocus ? GarageQaFocus : (Host.Run.bFormulaRace ? 48. : 62.));
    const double Yaw = FMath::DegreesToRadians(GarageYaw), Pitch = FMath::DegreesToRadians(GaragePitch);
    const FVector Eye = Target + GarageDist*FVector(FMath::Cos(Pitch)*FMath::Cos(Yaw), FMath::Cos(Pitch)*FMath::Sin(Yaw), FMath::Sin(Pitch));
    const FVector Loc = Body.TransformPositionNoScale(Eye);
    Host.View.SetCameraPose(Loc, (Body.TransformPositionNoScale(Target) - Loc).Rotation(),
        bGarageQaFocal ? static_cast<float>(GarageQaFocal) : 35.f);
}

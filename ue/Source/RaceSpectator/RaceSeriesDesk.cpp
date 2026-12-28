#include "RaceSeriesDesk.h"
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
#include "RaceLineup.h"
#include "RaceSetup.h"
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
    FString SeriesFile()
    {
        FString Path;
        if (FSimAppOptions::Get().Series.Read(Path)) { return Path; }
        return FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Series.txt"));
    }
    // The cars of the series: what every one of its races must have in common.
    FString GridFile() { return FPaths::ChangeExtension(SeriesFile(), TEXT("setup.json")); }
    void WriteGrid(const FRaceSetup& Setup)
    {
        TSharedPtr<FJsonObject> Json = FRaceSetupFile::ObjectIn(GridFile());
        if (!Json) { Json = MakeShared<FJsonObject>(); }
        // Only these keys are ours; others keep what they had.
        const TSharedRef<FJsonObject> All = Setup.ToJson();
        for (const TCHAR* Key : {TEXT("class"), TEXT("field_size"), TEXT("lineup"), TEXT("counts"), TEXT("grid")}) { Json->SetField(Key, All->TryGetField(Key)); }
        FString Text;
        FJsonSerializer::Serialize(Json.ToSharedRef(), TJsonWriterFactory<>::Create(&Text));
        FRaceSetupFile::Replace(GridFile(), Text);
    }
    // False when there is no file or it cannot be read; Store is then empty.
    bool LoadSeries(RaceSeries::FStore& Store)
    {
        FString Text;
        if (!FFileHelper::LoadFileToString(Text, *SeriesFile())) { Store.Reset(0); return false; }
        return Store.Decode(TCHAR_TO_ANSI(*Text));
    }
    void WriteSeries(const RaceSeries::FStore& Store)
    {
        FRaceSetupFile::Replace(SeriesFile(), FString(ANSI_TO_TCHAR(Store.Encode().c_str())));
    }
}

void FRaceSeriesDesk::RestartSeries()
{
    IFileManager::Get().Delete(*SeriesFile(), false, false, true);
    IFileManager::Get().Delete(*GridFile(), false, false, true);
}

bool FRaceSeriesDesk::NeedsRestart(const FRaceSetup& Next) const
{
    const TUniquePtr<RaceSeries::FStore> Store = MakeUnique<RaceSeries::FStore>();
    LoadSeries(*Store);
    if (Store->Races == 0 || Store->Complete()) { return false; }
    if (Store->Cars != int32(Next.Cars)) { return true; }
    // A series from before setups, or one of scripts, has no file about its cars: any class may join it, as it could then.
    if (!IFileManager::Get().FileExists(*GridFile())) { return false; }
    FRaceSetup Under;
    const TSharedPtr<FJsonObject> Json = FRaceSetupFile::ObjectIn(GridFile());
    // One that cannot be read says nothing either, but it did name cars: do not add to their points.
    return !Json || !FRaceSetup::FromJson(Json, Under) || !Under.SameGrid(Next);
}

int32 FRaceSeriesDesk::SeriesProgress(FString& Text) const
{
    const TUniquePtr<RaceSeries::FStore> Store = MakeUnique<RaceSeries::FStore>();
    LoadSeries(*Store);
    const int32 Top = Store->Leader();
    if (Top < 0 || Store->Complete())
    {
        Text = FString::Printf(TEXT("%d races, the same %u drivers, 25-18-15-12-10-8-6-4-2-1 points"), RaceSeries::Length, Host.Setup.Chosen.Cars);
        return 0;
    }
    Text = FString::Printf(TEXT("Next: round %d of %d  /  leader #%d, %d points"), Store->Races + 1, RaceSeries::Length, Top + 1, Store->Points(Top));
    return Store->Races;
}

// Called by StartRace before the drivers are drawn. Returns the seed for the draw.
uint64 FRaceSeriesDesk::BeginSeriesRace()
{
    Series.Reset();
    FString Forced;
    if (Host.Run.bGarage || Host.Run.bTestDrive || Host.Run.TotalLaps == 0 || !(Host.Setup.IsOpen() ? Host.Setup.WantsSeries() : FSimAppOptions::Get().Series.Read(Forced)))
    {
        return Host.Run.Seed;
    }
    Series = MakeUnique<FSeriesRace>();
    RaceSeries::FStore& Store = Series->Before;
    if (!LoadSeries(Store) && IFileManager::Get().FileExists(*SeriesFile()))
    {
        // Not readable: keep it aside and start again rather than count from wrong numbers.
        IFileManager::Get().Move(*(SeriesFile() + TEXT(".bad")), *SeriesFile(), true, true);
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series file not readable, kept as .bad"));
    }
    const bool bUnderWay = Store.Races > 0 && !Store.Complete();
    const bool bOtherCars = bUnderWay && (Store.Cars != RaceLineup::Num() || (Host.Setup.InUse() && NeedsRestart(Host.Setup.Chosen)));
    if (bOtherCars)
    {
        // The menu asks before it comes to this; a race from a file cannot. The points are kept beside the new ones.
        if (!FRaceSetupFile::KeepAside(SeriesFile()) || (IFileManager::Get().FileExists(*GridFile()) && !FRaceSetupFile::KeepAside(GridFile())))
        {
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series has other cars and could not be kept aside: this race does not count"));
            Series.Reset();
            return Host.Run.Seed;
        }
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series has other cars: kept as .bad, a new one starts"));
    }
    if (!bUnderWay || bOtherCars)
    {
        Store.Reset(Host.Run.Seed, RaceLineup::Num());
        IFileManager::Get().Delete(*GridFile(), false, false, true);
    }
    Series->After = Store;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP series seed=%llu round=%d of %d leader=%d"), Store.Seed, Store.Races + 1, RaceSeries::Length, Store.Leader() + 1);
    return Store.Seed;
}

// The order at a frame after the leader's finish: the cars that have taken the flag, those still running, the retired.
void FRaceSeriesDesk::ReadSeriesOrder(int64 Frame, RaceSeries::FRace& Out, bool& bTopTen, bool& bAll) const
{
    const FSimFrame& F = Host.Playback.Recording->Get(Frame);
    const TArray<uint32> Flagged = Host.Facts.FinishOrderAt(Frame);
    Out = RaceSeries::FRace();
    Out.Laps = int32(Host.Run.TotalLaps);
    int32 Place = 0, Running = 0;
    for (const uint32 Car : Flagged) { if (Car < uint32(RaceSeries::MaxCars)) { Out.Position[Car] = ++Place; } }
    for (int32 Pass = 0; Pass < 2; ++Pass)
        for (uint32 I = 0; I < F.ClassCount; ++I)
        {
            const uint32 Car = F.Classification[I];
            if (Car >= uint32(RaceSeries::MaxCars) || Car >= F.CarCount || Flagged.Contains(Car)) { continue; }
            const bool bOut = F.Status[Car].run_state != SIM_RUN_RUNNING;
            if (bOut != (Pass == 1)) { continue; }
            Out.Position[Car] = ++Place;
            Out.bDnf[Car] = bOut;
            Running += !bOut;
        }
    const FSimFrame& GridFrame = Host.Playback.Recording->Get(0);
    for (uint32 I = 0; I < GridFrame.ClassCount; ++I)
        if (GridFrame.Classification[I] < uint32(RaceSeries::MaxCars)) { Out.Grid[GridFrame.Classification[I]] = int32(I) + 1; }
    bAll = Running == 0;
    bTopTen = bAll || Flagged.Num() >= FMath::Min<int32>(10, F.CarCount);
}

// Every frame, after the flags have been scanned and before the commentary and the HUD.
void FRaceSeriesDesk::UpdateSeries()
{
    if (!Series) { return; }
    const int64 Frame = Host.Playback.ShownFrame();
    Series->bFinished = Series->bTopTen = Series->bAll = false;
    if (Frame >= 0 && Host.Facts.LeaderFinishFrame >= 0 && Frame >= Host.Facts.LeaderFinishFrame)
    {
        Series->bFinished = true;
        ReadSeriesOrder(Frame, Series->Now, Series->bTopTen, Series->bAll);
        if (Series->bAll) { SaveSeries(Frame); }
    }
    Host.RaceAudio.SetSeries(&Series->Before, Series->bFinished ? &Series->Now : nullptr, Series->bTopTen);
}

// Leaving after the winner's finish: the race counts when the rest of the field is already known.
void FRaceSeriesDesk::LeaveSeries()
{
    if (!Series || !Host.Playback.Recording || Series->bSaved || Host.Facts.LeaderFinishFrame < 0 || Host.Playback.ShownFrame() < Host.Facts.LeaderFinishFrame) { return; }
    const int64 Edge = Host.Playback.Recording->NumPublished() - 1;
    Host.Facts.ScanFlags();
    if (Host.Venue.Track.Stations.Num() >= 2 && Host.Run.bUseDirector) { Host.IncidentLog.ScanIncidents(); }
    ReadSeriesOrder(Edge, Series->Now, Series->bTopTen, Series->bAll);
    if (Series->bAll) { SaveSeries(Edge); }
}

void FRaceSeriesDesk::SaveSeries(int64 Frame)
{
    if (Series->bSaved) { return; }
    Series->bSaved = true;
    RaceSeries::FStore& Store = Series->After;
    Store.AddRace(Series->Now);
    const uint64 Tick0 = Host.Playback.Recording->Get(0).SimTick;
    for (const SimPassEvent& P : Host.Playback.PassCache)
        if (int64(P.tick - Tick0) <= Frame) { Store.NotePass(int32(P.car), int32(P.opponent)); }
    for (const FRaceIncidentNote& Note : Host.IncidentLog.IncidentNotes)
        if (Note.Kind == FRaceIncidentNote::Contact && Note.Frame <= Frame) { Store.NoteContact(Note.Car, Note.Car2); }
    if (Host.Setup.InUse()) { WriteGrid(Host.Setup.Chosen); }
    WriteSeries(Store);
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP series saved round=%d frame=%lld leader=%d points=%d"), Store.Races, Frame, Store.Leader() + 1, Store.Points(Store.Leader()));
}

// The standings: over the pictures of the grid, and again once the whole field has finished. Never during the race.
void FRaceSeriesDesk::UpdateSeriesHud(FHudModel& M) const
{
    M.SeriesTitle.Reset();
    M.SeriesRows.Reset();
    if (!Series) { return; }
    const bool bBefore = Host.Playback.GridShow < 0.0, bAfter = Series->bFinished && Series->bAll && Series->bSaved && !Host.Replay.InstantReplay.OnAir().IsSet();
    if (!bBefore && !bAfter) { return; }
    const RaceSeries::FStore& Store = bAfter ? Series->After : Series->Before;
    M.SeriesTitle = bBefore ? FString::Printf(TEXT("SERIES   ROUND %d OF %d"), Store.Races + 1, RaceSeries::Length)
        : Store.Complete() ? FString(TEXT("SERIES   FINAL STANDINGS")) : FString::Printf(TEXT("SERIES   AFTER ROUND %d OF %d"), Store.Races, RaceSeries::Length);
    if (Store.Races == 0) { return; }
    int32 ByPlace[RaceSeries::MaxCars];
    for (int32 C = 0; C < RaceSeries::MaxCars; ++C) { ByPlace[Store.Standing(C) - 1] = C; }
    for (int32 I = 0; I < FMath::Min(10, Store.Cars); ++I)
    {
        const int32 Car = ByPlace[I];
        FSeriesRow& Row = M.SeriesRows.AddDefaulted_GetRef();
        Row.Pos = FString::FromInt(I + 1);
        Row.Name = RaceRoster::Label(Car);
        Row.Points = FString::FromInt(Store.Points(Car));
        const int32 Won = bAfter ? Store.Points(Car) - Series->Before.Points(Car) : 0;
        if (Won > 0) { Row.Won = FString::Printf(TEXT("+%d"), Won); }
    }
}

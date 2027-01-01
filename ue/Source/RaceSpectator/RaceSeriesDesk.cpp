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
    template<typename Race>
    uint32 ClassMask(const Race& Setup)
    {
        uint32 Mask = 0;
        for (ERaceClass Class : {ERaceClass::GT3, ERaceClass::Formula, ERaceClass::Road})
            if (Setup.Has(Class)) { Mask |= 1u << static_cast<uint32>(Class); }
        return Mask;
    }

    bool GridMatchesPoints(const TSharedPtr<FJsonObject>& Json, const RaceSeries::FStore& Store)
    {
        if (!Json) { return true; } // unreadable existing file is rejected by PersonalityChanged
        const bool bTagged = Json->HasField(TEXT("persona")) || Json->HasField(TEXT("persona_classes")) || Json->HasField(TEXT("points_fingerprint"));
        // Partial new metadata must never be mistaken for a historical off-only grid.
        if (!bTagged) { return true; }
        bool bSaved = false;
        double Classes = 0;
        FString Fingerprint;
        if (!Json->TryGetBoolField(TEXT("persona"), bSaved)
            || !Json->TryGetNumberField(TEXT("persona_classes"), Classes)
            || !FMath::IsFinite(Classes) || Classes < 1 || Classes > 7 || Classes != static_cast<uint32>(Classes)
            || !Json->TryGetStringField(TEXT("points_fingerprint"), Fingerprint)) { return false; }
        return RaceSeries::PairFingerprintMatches(true, TCHAR_TO_ANSI(*Fingerprint), Store.Encode());
    }

    bool PersonalityChanged(const TSharedPtr<FJsonObject>& Json, bool bExists, bool bNext, uint32 NextClasses, bool bNextAbilities)
    {
        bool bSavedAbilities = false; // a series from before abilities had none
        if (Json && Json->HasField(TEXT("abilities")) && !Json->TryGetBoolField(TEXT("abilities"), bSavedAbilities)) { return true; }
        if (bSavedAbilities != bNextAbilities) { return true; }
        bool bSaved = false;
        double SavedClasses = 0;
        if (Json)
        {
            // Older sidecars have neither key. Malformed new metadata is not safe to continue.
            if (Json->HasField(TEXT("persona")) && !Json->TryGetBoolField(TEXT("persona"), bSaved)) { return true; }
            if (bSaved && (!Json->TryGetNumberField(TEXT("persona_classes"), SavedClasses)
                || !FMath::IsFinite(SavedClasses) || SavedClasses < 1 || SavedClasses > 7 || SavedClasses != static_cast<uint32>(SavedClasses))) { return true; }
        }
        return RaceSeries::PersonalityNeedsRestart(bSaved, uint32(SavedClasses), bNext, NextClasses, !bExists || Json.IsValid());
    }

    bool WriteGrid(const FRaceSetup* Setup, bool bPersona, bool bAbilities, uint32 Classes, bool bFresh, const RaceSeries::FStore& Store)
    {
        // Legacy direct launch without a grid/identity file may still continue as before.
        // Any existing identity must be refreshed with the new points fingerprint.
        if (!Setup && !bPersona && !bFresh && !IFileManager::Get().FileExists(*GridFile())) { return true; }
        TSharedPtr<FJsonObject> Json = bFresh ? nullptr : FRaceSetupFile::ObjectIn(GridFile());
        if (!Json) { Json = MakeShared<FJsonObject>(); }
        // Only these keys are ours; others keep what they had.
        if (Setup)
        {
            const TSharedRef<FJsonObject> All = Setup->ToJson();
            for (const TCHAR* Key : {TEXT("class"), TEXT("field_size"), TEXT("lineup"), TEXT("counts"), TEXT("grid")}) { Json->SetField(Key, All->TryGetField(Key)); }
            // A series stays on one circuit; the default one is not written.
            if (Setup->Track) { Json->SetField(TEXT("track"), All->TryGetField(TEXT("track"))); }
            else { Json->RemoveField(TEXT("track")); }
            // Mixed grids also need the pair of classes for SameGrid to be stable on the next round.
            if (Setup->Class == FRaceSetup::Mixed) { Json->SetField(TEXT("mix"), All->TryGetField(TEXT("mix"))); }
            else { Json->RemoveField(TEXT("mix")); }
        }
        Json->SetBoolField(TEXT("persona"), bPersona);
        Json->SetBoolField(TEXT("abilities"), bAbilities);
        Json->SetNumberField(TEXT("persona_classes"), Classes);
        const std::string Fingerprint = RaceSeries::PointsFingerprint(Store.Encode());
        Json->SetStringField(TEXT("points_fingerprint"), ANSI_TO_TCHAR(Fingerprint.c_str()));
        FString Text;
        FJsonSerializer::Serialize(Json.ToSharedRef(), TJsonWriterFactory<>::Create(&Text));
        return FRaceSetupFile::Replace(GridFile(), Text);
    }
    // False when there is no file or it cannot be read; Store is then empty.
    bool LoadSeries(RaceSeries::FStore& Store)
    {
        FString Text;
        if (!FFileHelper::LoadFileToString(Text, *SeriesFile())) { Store.Reset(0); return false; }
        return Store.Decode(TCHAR_TO_ANSI(*Text));
    }
    bool WriteSeries(const RaceSeries::FStore& Store)
    {
        return FRaceSetupFile::Replace(SeriesFile(), FString(ANSI_TO_TCHAR(Store.Encode().c_str())));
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
    const TSharedPtr<FJsonObject> Json = FRaceSetupFile::ObjectIn(GridFile());
    if (!GridMatchesPoints(Json, *Store) || PersonalityChanged(Json, IFileManager::Get().FileExists(*GridFile()),
        Next.PersonaRequested(FSimAppOptions::Get().bPersona) && FSimPersonaApi::Resolve(Host.Playback.FfiDllHandle).Ready(), ClassMask(Next),
        Next.PersonaRequested(FSimAppOptions::Get().bPersona) && RaceSetupRules::AbilitiesRequested(Next.Abilities != 0)
            && FSimAbilityApi::Resolve(Host.Playback.FfiDllHandle).Ready())) { return true; }
    // A series from before setups, or a direct launch with only the persona identity,
    // has no full grid record: preserve the existing rule for the remaining grid checks.
    if (!IFileManager::Get().FileExists(*GridFile()) || (Json && Json->HasField(TEXT("persona")) && !Json->HasField(TEXT("class")))) { return false; }
    FRaceSetup Under;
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
uint64 FRaceSeriesDesk::BeginSeriesRace(bool bPersona, bool bAbilities)
{
    Series.Reset();
    FString Forced;
    if (Host.Run.bGarage || Host.Run.bTestDrive || Host.Run.TotalLaps == 0 || !(Host.Setup.IsOpen() ? Host.Setup.WantsSeries() : FSimAppOptions::Get().Series.Read(Forced)))
    {
        return Host.Run.Seed;
    }
    Series = MakeUnique<FSeriesRace>();
    Series->bPersona = bPersona;
    Series->bAbilities = bAbilities;
    RaceSeries::FStore& Store = Series->Before;
    const bool bInvalidStore = !LoadSeries(Store) && IFileManager::Get().FileExists(*SeriesFile());
    const bool bUnderWay = Store.Races > 0 && !Store.Complete();
    const TSharedPtr<FJsonObject> Grid = FRaceSetupFile::ObjectIn(GridFile());
    const bool bOtherCars = bUnderWay && (Store.Cars != RaceLineup::Num()
        || !GridMatchesPoints(Grid, Store)
        || PersonalityChanged(Grid, IFileManager::Get().FileExists(*GridFile()), bPersona, ClassMask(Host.Run), bAbilities)
        || (Host.Setup.InUse() && NeedsRestart(Host.Setup.Chosen)));
    if (bOtherCars || bInvalidStore)
    {
        // The menu asks before it comes to this; a race from a file cannot. The points are kept beside the new ones.
        if (!RaceSeries::ArchiveForRestart(
            [] { return FRaceSetupFile::KeepAside(SeriesFile()); },
            [] { return !IFileManager::Get().FileExists(*GridFile()) || FRaceSetupFile::KeepAside(GridFile()); }))
        {
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series has other cars and could not be kept aside: this race does not count"));
            Series.Reset();
            return Host.Run.Seed;
        }
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series has other cars: kept as .bad, a new one starts"));
    }
    if (!bUnderWay || bOtherCars || bInvalidStore)
    {
        Store.Reset(Host.Run.Seed, RaceLineup::Num());
        Series->bFresh = true; // Keep the old sidecar intact until a result is actually saved.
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
    if (const auto* Timeline=Host.Playback.Recording->PenaltyTimeline())
    {
        const auto* Cursor=Host.Playback.Recording->GetPenaltyCursor(Frame);
        const auto* State=Cursor?Timeline->Read(*Cursor,F.SimTick):nullptr;
        // No series points/early save from provisional flag order.
        bAll=bTopTen=false;
        if (RacePenalty::CanSealOfficial(State,Host.Playback.Worker && Host.Playback.Worker->IsOfficialComplete(),Frame,Host.Playback.Recording->NumPublished())
            && State->CarCount==F.CarCount)
        {
            for (uint32 I=0;I<State->CarCount;++I)
            {
                const auto& Row=State->OfficialRows[I];
                if (Row.car<uint32(RaceSeries::MaxCars)) Out.Position[Row.car]=int32(Row.position);
            }
            bAll=bTopTen=true;
        }
    }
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
    if (Series->bSaveAttempted) { return; }
    Series->bSaveAttempted = true;
    RaceSeries::FStore& Store = Series->After;
    Store.AddRace(Series->Now);
    const uint64 Tick0 = Host.Playback.Recording->Get(0).SimTick;
    for (const SimPassEvent& P : Host.Playback.PassCache)
        if (int64(P.tick - Tick0) <= Frame) { Store.NotePass(int32(P.car), int32(P.opponent)); }
    for (const FRaceIncidentNote& Note : Host.IncidentLog.IncidentNotes)
        if (Note.Kind == FRaceIncidentNote::Contact && Note.Frame <= Frame) { Store.NoteContact(Note.Car, Note.Car2); }
    const bool bHadGrid = IFileManager::Get().FileExists(*GridFile());
    FString PreviousGrid;
    if (bHadGrid && !FFileHelper::LoadFileToString(PreviousGrid, *GridFile()))
    {
        Store = Series->Before;
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP previous series setup could not be read: this race does not count"));
        return;
    }
    const auto Result = RaceSeries::SavePair(
        [&] { return WriteGrid(Host.Setup.InUse() ? &Host.Setup.Chosen : nullptr,
            Series->bPersona, Series->bAbilities, ClassMask(Host.Run), Series->bFresh, Store); },
        [&] { return WriteSeries(Store); },
        [&] { return bHadGrid ? FRaceSetupFile::Replace(GridFile(), PreviousGrid)
            : !IFileManager::Get().FileExists(*GridFile()) || IFileManager::Get().Delete(*GridFile(), false, false, true); });
    if (Result != RaceSeries::EPairSave::Saved)
    {
        Store = Series->Before;
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series save failed (%d): this race does not count"), int32(Result));
        if (Result == RaceSeries::EPairSave::RollbackFailed)
            UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP series sidecar rollback failed: use the .bad backup"));
        return;
    }
    Series->bSaved = true;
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

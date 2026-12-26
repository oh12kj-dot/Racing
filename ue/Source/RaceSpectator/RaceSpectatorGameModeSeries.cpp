// The series (docs/commentary/design-contract-2.md 8): five races with the same 24 drivers, their points and who has
// met whom, kept in one text file. Display and commentary only: the race seed, the grid and the race itself are the
// same with and without it. A race counts once the winner has been seen to finish and every other car has finished or
// retired; a race left before that is not counted.
#include "RaceSpectatorGameMode.h"
#include "SimAppOptions.h"
#include "RaceSpectator.h"
#include "RaceRoster.h"
#include "SimRecording.h"
#include "HAL/FileManager.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"

namespace
{
    const TCHAR* const SeriesSection = TEXT("RaceSpectator.Series");
    FString SeriesFile()
    {
        FString Path;
        if (FSimAppOptions::Get().Series.Read(Path)) { return Path; }
        return FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Series.txt"));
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
        const FString Path = SeriesFile(), Draft = Path + TEXT(".tmp");
        IFileManager& Files = IFileManager::Get();
        Files.MakeDirectory(*FPaths::GetPath(Path), true);
        if (!FFileHelper::SaveStringToFile(FString(ANSI_TO_TCHAR(Store.Encode().c_str())), *Draft, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)
            || !Files.Move(*Path, *Draft, true, true))
        {
            Files.Delete(*Draft, false, false, true);
            UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series could not be saved to %s"), *Path);
        }
    }
}

bool ARaceSpectatorGameMode::SeriesChosen() const
{
    bool bOn = false;
    if (GConfig) { GConfig->GetBool(SeriesSection, TEXT("On"), bOn, GGameUserSettingsIni); }
    return bOn;
}

void ARaceSpectatorGameMode::ChooseSeries(bool bOn)
{
    if (!GConfig) { return; }
    GConfig->SetBool(SeriesSection, TEXT("On"), bOn, GGameUserSettingsIni);
    GConfig->Flush(false, GGameUserSettingsIni);
}

void ARaceSpectatorGameMode::RestartSeries()
{
    IFileManager::Get().Delete(*SeriesFile(), false, false, true);
}

int32 ARaceSpectatorGameMode::SeriesProgress(FString& Text) const
{
    const TUniquePtr<RaceSeries::FStore> Store = MakeUnique<RaceSeries::FStore>();
    LoadSeries(*Store);
    const int32 Top = Store->Leader();
    if (Top < 0 || Store->Complete())
    {
        Text = FString::Printf(TEXT("%d races, the same 24 drivers, 25-18-15-12-10-8-6-4-2-1 points"), RaceSeries::Length);
        return 0;
    }
    Text = FString::Printf(TEXT("Next: round %d of %d  /  leader #%d, %d points"), Store->Races + 1, RaceSeries::Length, Top + 1, Store->Points(Top));
    return Store->Races;
}

// Called by StartRace before the drivers are drawn. Returns the seed for the draw.
uint64 ARaceSpectatorGameMode::BeginSeriesRace(bool bFromMenu)
{
    Series.Reset();
    FString Forced;
    if (Run.bGarage || Run.bTestDrive || Run.TotalLaps == 0 || !(FSimAppOptions::Get().Series.Read(Forced) || (bFromMenu && SeriesChosen())))
    {
        return Run.Seed;
    }
    Series = MakeUnique<FSeriesRace>();
    RaceSeries::FStore& Store = Series->Before;
    if (!LoadSeries(Store) && IFileManager::Get().FileExists(*SeriesFile()))
    {
        // Not readable: keep it aside and start again rather than count from wrong numbers.
        IFileManager::Get().Move(*(SeriesFile() + TEXT(".bad")), *SeriesFile(), true, true);
        UE_LOG(LogRaceSpectator, Warning, TEXT("SIMAPP series file not readable, kept as .bad"));
    }
    if (Store.Races == 0 || Store.Complete()) { Store.Reset(Run.Seed); }
    Series->After = Store;
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP series seed=%llu round=%d of %d leader=%d"), Store.Seed, Store.Races + 1, RaceSeries::Length, Store.Leader() + 1);
    return Store.Seed;
}

// The order at a frame after the leader's finish: the cars that have taken the flag, those still running, the retired.
void ARaceSpectatorGameMode::ReadSeriesOrder(int64 Frame, RaceSeries::FRace& Out, bool& bTopTen, bool& bAll) const
{
    const FSimFrame& F = Playback.Recording->Get(Frame);
    const TArray<uint32> Flagged = Facts.FinishOrderAt(Frame);
    Out = RaceSeries::FRace();
    Out.Laps = int32(Run.TotalLaps);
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
    const FSimFrame& GridFrame = Playback.Recording->Get(0);
    for (uint32 I = 0; I < GridFrame.ClassCount; ++I)
        if (GridFrame.Classification[I] < uint32(RaceSeries::MaxCars)) { Out.Grid[GridFrame.Classification[I]] = int32(I) + 1; }
    bAll = Running == 0;
    bTopTen = bAll || Flagged.Num() >= 10;
}

// Every frame, after the flags have been scanned and before the commentary and the HUD.
void ARaceSpectatorGameMode::UpdateSeries()
{
    if (!Series) { return; }
    const int64 Frame = Playback.ShownFrame();
    Series->bFinished = Series->bTopTen = Series->bAll = false;
    if (Frame >= 0 && Facts.LeaderFinishFrame >= 0 && Frame >= Facts.LeaderFinishFrame)
    {
        Series->bFinished = true;
        ReadSeriesOrder(Frame, Series->Now, Series->bTopTen, Series->bAll);
        if (Series->bAll) { SaveSeries(Frame); }
    }
    RaceAudio.SetSeries(&Series->Before, Series->bFinished ? &Series->Now : nullptr, Series->bTopTen);
}

// Leaving after the winner's finish: the race counts when the rest of the field is already known.
void ARaceSpectatorGameMode::LeaveSeries()
{
    if (!Series || !Playback.Recording || Series->bSaved || Facts.LeaderFinishFrame < 0 || Playback.ShownFrame() < Facts.LeaderFinishFrame) { return; }
    const int64 Edge = Playback.Recording->NumPublished() - 1;
    Facts.ScanFlags();
    if (Venue.Track.Stations.Num() >= 2 && Run.bUseDirector) { IncidentLog.ScanIncidents(); }
    ReadSeriesOrder(Edge, Series->Now, Series->bTopTen, Series->bAll);
    if (Series->bAll) { SaveSeries(Edge); }
}

void ARaceSpectatorGameMode::SaveSeries(int64 Frame)
{
    if (Series->bSaved) { return; }
    Series->bSaved = true;
    RaceSeries::FStore& Store = Series->After;
    Store.AddRace(Series->Now);
    const uint64 Tick0 = Playback.Recording->Get(0).SimTick;
    for (const SimPassEvent& P : Playback.PassCache)
        if (int64(P.tick - Tick0) <= Frame) { Store.NotePass(int32(P.car), int32(P.opponent)); }
    for (const FRaceIncidentNote& Note : IncidentLog.IncidentNotes)
        if (Note.Kind == FRaceIncidentNote::Contact && Note.Frame <= Frame) { Store.NoteContact(Note.Car, Note.Car2); }
    WriteSeries(Store);
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP series saved round=%d frame=%lld leader=%d points=%d"), Store.Races, Frame, Store.Leader() + 1, Store.Points(Store.Leader()));
}

// The standings: over the pictures of the grid, and again once the whole field has finished. Never during the race.
void ARaceSpectatorGameMode::UpdateSeriesHud(FHudModel& M) const
{
    M.SeriesTitle.Reset();
    M.SeriesRows.Reset();
    if (!Series) { return; }
    const bool bBefore = Playback.GridShow < 0.0, bAfter = Series->bFinished && Series->bAll && Series->bSaved && !Replay.InstantReplay.OnAir().IsSet();
    if (!bBefore && !bAfter) { return; }
    const RaceSeries::FStore& Store = bAfter ? Series->After : Series->Before;
    M.SeriesTitle = bBefore ? FString::Printf(TEXT("SERIES   ROUND %d OF %d"), Store.Races + 1, RaceSeries::Length)
        : Store.Complete() ? FString(TEXT("SERIES   FINAL STANDINGS")) : FString::Printf(TEXT("SERIES   AFTER ROUND %d OF %d"), Store.Races, RaceSeries::Length);
    if (Store.Races == 0) { return; }
    int32 ByPlace[RaceSeries::MaxCars];
    for (int32 C = 0; C < RaceSeries::MaxCars; ++C) { ByPlace[Store.Standing(C) - 1] = C; }
    for (int32 I = 0; I < 10; ++I)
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

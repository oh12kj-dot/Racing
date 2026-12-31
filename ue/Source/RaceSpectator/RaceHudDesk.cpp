#include "RaceHudDesk.h"
#include "RacePenaltyPresentation.h"
#include "Algo/StableSort.h"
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
#include "FormulaRoster.h"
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
#include "RaceStatus.h"
#include "RaceRoster.h"
#include "RaceWheels.h"
#include "RaceText.h"

using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;

// The running order (or the final result) of a recorded frame: header, rows, gaps. The timing tower and the
// spectators' screens both show this. Returns the number of rows.
int32 FRaceHudDesk::FillTower(int64 FrameIdx, FHudModel& M) const
{
	const FSimFrame& F = Host.Playback.Recording->Get(FrameIdx);
	const SimCarStatus* Leader = F.ClassCount > 0 ? FindStatus(F, F.Classification[0]) : nullptr;
	const bool bFinal = Host.Facts.LeaderFinishFrame >= 0 && FrameIdx >= Host.Facts.LeaderFinishFrame;
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	int32 Row = 0;
	// Gaps are measured in the whole order, or in the order of the class that is shown alone.
	const auto OrderOf = [&M, this](uint32 Car) { return M.OnlyClass == INDEX_NONE ? 0 : int32(Host.Run.ClassOf(int32(Car))); };
	if (!bFinal)
	{
		// Running order is the recorded classification, shown as is.
		const uint32 LeaderLap = Leader ? RacingLaps(Leader->laps) + 1 : 1;
		M.Header = Host.Run.TotalLaps > 0
			? FString::Printf(TEXT("LAP %u / %u"), FMath::Min(LeaderLap, Host.Run.TotalLaps), Host.Run.TotalLaps)
			: FString::Printf(TEXT("LAP %u"), LeaderLap);
		const SimCarStatus* Front[3] = {}; // the first car of each order
		const SimCarStatus* Last[3] = {};  // the one before
		for (uint32 I = 0; I < F.ClassCount && Row < FHudModel::MaxRows; ++I)
		{
			const SimCarStatus* S = FindStatus(F, F.Classification[I]);
			if (!S)
			{
				continue;
			}
			FTowerRow& R = M.Rows[Row++];
			const bool bOut = S->run_state != SIM_RUN_RUNNING;
			const int32 Order = OrderOf(S->car);
			const SimCarStatus* First = Front[Order];
			const SimCarStatus* Ahead = Last[Order];
			if (!First) { Front[Order] = S; }
			Last[Order] = S;
			R.Ahead = Ahead ? static_cast<int32>(Ahead->car) : INDEX_NONE;
			R.Pos = FString::Printf(TEXT("%u"), I + 1);
			R.Num = FString::Printf(TEXT("#%u"), S->car + 1);
			R.Gap = !bTimingAvailable || bOut ? FString() : !First ? FString(TEXT("LEADER"))
				: GapText(Host.Facts.TimeBehind(FrameIdx, First->car, *S), LapsDown(*First, *S));
			R.Interval = !bTimingAvailable || !Ahead || bOut ? FString()
				: GapText(Host.Facts.TimeBehind(FrameIdx, Ahead->car, *S), LapsDown(*Ahead, *S));
			R.State = bOut ? FString(TEXT("DNF"))
				: (S->pit_phase == SIM_PIT_IN_LANE || S->pit_phase == SIM_PIT_STATIONARY || S->pit_phase == SIM_PIT_RELEASED) ? FString(TEXT("PIT"))
				: FString();
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(S->laps));
			R.Car = static_cast<int32>(S->car);
			R.bFocus = static_cast<int32>(S->car) == Host.Desk.FocusCar;
		}
	}
	else
	{
		// Final result: cars that have taken the flag by the shown frame, by laps then flag time;
		// then the cars still on their last lap in running order; then the retirements.
		M.Header = TEXT("FINAL RESULT");
		TArray<uint32> Flagged = Host.Facts.FinishOrderAt(FrameIdx), Running, Out;
		for (uint32 I = 0; I < F.ClassCount; ++I)
		{
			const uint32 Car = F.Classification[I];
			const SimCarStatus* S = FindStatus(F, Car);
			if (!S || Car >= static_cast<uint32>(SimMaxCars)) { continue; }
			if (Host.Facts.FlagFrame[Car] >= 0 && Host.Facts.FlagFrame[Car] <= FrameIdx) { continue; }
			else if (S->run_state == SIM_RUN_RUNNING) { Running.Add(Car); }
			else { Out.Add(Car); }
		}
		int32 Pos = 0;
		int32 Winner[3] = {INDEX_NONE, INDEX_NONE, INDEX_NONE}, Last[3] = {INDEX_NONE, INDEX_NONE, INDEX_NONE};
		for (uint32 Car : Flagged)
		{
			if (Row >= FHudModel::MaxRows) { break; }
			FTowerRow& R = M.Rows[Row++];
			const int32 Order = OrderOf(Car), First = Winner[Order], Prev = Last[Order];
			const auto Behind = [this, Car](int32 Other)
			{
				return GapText(static_cast<double>(Host.Facts.FlagFrame[Car] - Host.Facts.FlagFrame[Other]) / SimFrameHz,
					static_cast<int32>(Host.Facts.FlagLaps[Other]) - static_cast<int32>(Host.Facts.FlagLaps[Car]));
			};
			R.Pos = FString::Printf(TEXT("%d"), ++Pos);
			R.Num = FString::Printf(TEXT("#%u"), Car + 1);
			R.Gap = First < 0 ? FString(TEXT("WINNER")) : Behind(First);
			R.Interval = Prev < 0 ? FString() : Behind(Prev);
			R.State = TEXT("FIN");
			R.Lap = FString::Printf(TEXT("%u"), RacingLaps(Host.Facts.FlagLaps[Car]));
			R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == Host.Desk.FocusCar;
			if (First < 0) { Winner[Order] = static_cast<int32>(Car); }
			Last[Order] = static_cast<int32>(Car);
		}
		for (const TArray<uint32>* List : {&Running, &Out})
		{
			for (uint32 Car : *List)
			{
				if (Row >= FHudModel::MaxRows) { break; }
				const SimCarStatus* S = FindStatus(F, Car);
				FTowerRow& R = M.Rows[Row++];
				R.Pos = FString::Printf(TEXT("%d"), ++Pos);
				R.Num = FString::Printf(TEXT("#%u"), Car + 1);
				R.Gap = FString();
				R.Interval = FString();
				R.State = List == &Out ? FString(TEXT("DNF")) : FString();
				R.Lap = FString::Printf(TEXT("%u"), S ? RacingLaps(S->laps) : 0u);
				R.Car = static_cast<int32>(Car);
			R.bFocus = static_cast<int32>(Car) == Host.Desk.FocusCar;
			}
		}
	}
	if (RaceLineup::IsMixed()) { PlaceClasses(FrameIdx, bFinal, MakeArrayView(&M.Rows[0], Row)); }
	return Row;
}

void FRaceHudDesk::PlaceClasses(int64 FrameIdx, bool bFinal, TArrayView<FTowerRow> Rows) const
{
	const auto Flagged = [this, FrameIdx](const FTowerRow& R) { return Host.Facts.FlagFrame[R.Car] >= 0 && Host.Facts.FlagFrame[R.Car] <= FrameIdx; };
	if (bFinal)
	{
		// The flag falls for the fastest class. The leader of the other may have to do one more lap, while cars that it leads
		// take the flag before it: a car still running with as many laps as a flagged one is in front of it.
		const FSimFrame& F = Host.Playback.Recording->Get(FrameIdx);
		const auto Laps = [&](const FTowerRow& R)
		{
			const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
			return Flagged(R) ? static_cast<int32>(Host.Facts.FlagLaps[R.Car]) : !S || S->run_state != SIM_RUN_RUNNING ? -1 : static_cast<int32>(S->laps);
		};
		Algo::StableSort(Rows, [&](const FTowerRow& A, const FTowerRow& B)
		{
			const int32 LapsA = Laps(A), LapsB = Laps(B);
			return LapsA != LapsB ? LapsA > LapsB : !Flagged(A) && Flagged(B);
		});
	}
	int32 Places[3] = {};
	bool bWon[3] = {};
	for (int32 I = 0; I < Rows.Num(); ++I)
	{
		FTowerRow& R = Rows[I];
		R.Class = static_cast<int32>(Host.Run.ClassOf(R.Car));
		R.ClassPos = ++Places[R.Class];
		if (!bFinal) { continue; }
		R.Pos = FString::Printf(TEXT("%d"), I + 1);
		if (R.ClassPos == 1) { bWon[R.Class] = Flagged(R); }
		if (!bWon[R.Class]) { R.Gap.Reset(); R.Interval.Reset(); } // not known before the class has its winner
	}
}

void FRaceHudDesk::UpdateVenueScreens(double PictureSeconds)
{
	const AActor* ViewActor = Host.Run.bUseDirector && Host.AppCam ? static_cast<AActor*>(Host.AppCam.Get()) : static_cast<AActor*>(Host.Camera.Get());
	const int64 Published = Host.Playback.Recording ? Host.Playback.Recording->NumPublished() : 0;
	if (!ViewActor || Published == 0) { return; }
	// One picture a second, from the first recorded frame of the shown second.
	const int64 Second = FMath::Max<int64>(0, FMath::FloorToInt64(PictureSeconds + 1.0e-6));
	double HalfAngle = UE_PI / 4.0;
	if (const auto* Lens = Host.AppCam && ViewActor == Host.AppCam.Get() ? Host.AppCam->GetCineCameraComponent() : nullptr)
	{
		HalfAngle = 1.2 * FMath::Atan2(0.5 * Lens->Filmback.SensorWidth, FMath::Max(1.f, Lens->CurrentFocalLength));
	}
	if (!Host.Venue.VenueScreens.WantsPicture(Second, ViewActor->GetActorLocation(), ViewActor->GetActorForwardVector(), HalfAngle)) { return; }
	const int64 FrameIdx = FMath::Clamp<int64>(Second * SimFrameHz, 0, Published - 1);
	const FSimFrame& F = Host.Playback.Recording->Get(FrameIdx);
	FHudModel Tower;
    const int32 Rows = FillTower(FrameIdx, Tower);
    Tower.NumRows=Rows;
    if (Host.Playback.Recording->PenaltyTimeline())
        RacePenaltyPresentation::Fill(Tower,Host.Playback.Recording.Get(),FrameIdx,false,true,false,false,
            Host.Playback.Worker && Host.Playback.Worker->IsOfficialComplete());
    const bool bGreen = F.GreenTick != TNumericLimits<uint64>::Max() && F.SimTick >= F.GreenTick;
	FVenueScreenModel Picture;
	Picture.Header = bGreen ? Tower.Header : FString(TEXT("STARTING GRID"));
	for (int32 I = 0; I < Rows && I < FVenueScreenModel::MaxRows; ++I)
	{
		const FTowerRow& R = Tower.Rows[I];
		FVenueScreenRow& Line = Picture.Rows.AddDefaulted_GetRef();
		Line.Position = I + 1;
		Line.Car = R.Car;
		Line.Number = R.Num;
		Line.Name = RaceRoster::Surname(R.Car);
		Line.Gap = R.Gap;
		Line.State = R.State;
		const FormulaRoster::FTeam* Team = Host.Run.ClassOf(R.Car)==ERaceClass::Formula ? FormulaRoster::Find(R.Car) : nullptr;
		Line.Colour = FLinearColor(Team ? Team->Colour : RaceRoster::LiveryOf(R.Car).Body);
	}
	Host.Venue.VenueScreens.Draw(Second, Picture);
	static const FString TracePath = []
	{
		FString Path;
		FSimAppOptions::Get().VenueScreenTrace.Read(Path);
		return Path;
	}();
	if (TracePath.IsEmpty()) { return; }
	// Beside what was drawn, the raw recorded state of all cars, so a separate tool can work the picture out again.
	FString Out;
	for (const FVenueScreenRow& Line : Picture.Rows)
	{
		Out += FString::Printf(TEXT("shown,%lld,%lld,%s,%d,%d,%s,%s,%s\n"), Second, FrameIdx, *Picture.Header, Line.Position, Line.Car,
			*Line.Name, *Line.Gap, *Line.State);
	}
	for (uint32 I = 0; I < F.CarCount; ++I)
	{
		const SimCarStatus& C = F.Status[I];
		Out += FString::Printf(TEXT("raw,%lld,%lld,%u,%u,%u,%.4f,%.4f,%d,%d,%d\n"), Second, FrameIdx, C.car, C.position, C.laps, C.s, C.speed_mps,
			int32(C.run_state), int32(C.pit_phase), bGreen ? 1 : 0);
	}
	static bool bFresh = true;
	FFileHelper::SaveStringToFile(Out, *TracePath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM, &IFileManager::Get(),
		bFresh ? FILEWRITE_None : FILEWRITE_Append);
	bFresh = false;
}

void FRaceHudDesk::UpdateHud()
{
	FHudModel& M = *Host.Screen.HudModel;
	FillControls(M);
	const int64 FrameIdx = Host.Playback.ShownFrame();
	if (FrameIdx < 0)
	{
		M.NumRows = 0;
		M.bShowStrategy=false;
		for(FString& Window:M.PitWindows) { Window.Reset(); }
		M.Header = TEXT("RACE");
		M.Banner.Reset();
		M.bPanelVisible = false;
		M.TickerText.Reset();
		M.bMapVisible = false;
        M.Yellow.Reset();
        RacePenaltyPresentation::Fill(M,nullptr,-1,false,false,false,false,false);
        return;
    }
    const FSimFrame& F = Host.Playback.Recording->Get(FrameIdx);
	M.Banner = F.SimTick <= Host.Playback.BannerUntilTick ? Host.Playback.BannerText : FString();
	if (Host.Replay.InstantReplay.OnAir().IsSet()) M.Banner = ReplayBanner();
	const bool bFinal = Host.Facts.LeaderFinishFrame >= 0 && FrameIdx >= Host.Facts.LeaderFinishFrame;
    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
    M.Yellow = bFinal ? FString() : Host.Field.YellowFlags.HudText(*Host.Playback.Recording, FrameIdx, Host.Facts.LeaderFinishFrame);
	if (Host.Playback.GridShow < 0.0)
	{
		M.RedLights = 0;
		M.bAtLive = false;
		if (!Host.Playback.bPaused) { M.StateText = TEXT("GRID"); }
		if (Host.Playback.GridShow < -Host.Grid.GridShowLength() + 6.0) { M.Banner = TEXT("ANY KEY: START THE RACE"); }
	}
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	Host.SeriesDesk.UpdateSeriesHud(M);
	M.bTwoClasses = RaceLineup::IsMixed();
	M.NumClasses = 0;
	for (const ERaceClass Class : {ERaceClass::Formula, ERaceClass::GT3, ERaceClass::Road}) { M.NumClasses += RaceLineup::Classes.Contains(Class); }
	const int32 Row = FillTower(FrameIdx, M);
	if (bFinal && M.Banner.IsEmpty() && FrameIdx < Host.Facts.LeaderFinishFrame + 5 * SimFrameHz)
	{
		M.Banner = TEXT("CHEQUERED FLAG");
	}
	FillRowTimes(M, F, FrameIdx, Row);
	M.NumRows = Row;
	FillRowMoves(M, F, FrameIdx, Row, bFinal || !bTimingAvailable);

	// Focus-car panel, incident ticker and track map: facts of the shown frame only,
	// so seeking back shows the same values (scan histories are absolute-frame marks).
	M.bPanelVisible = false;
	M.TickerText.Reset();
	FillMap(M, F);
	FillTicker(M);
    M.ShownRow=INDEX_NONE;
    const auto& Clip=Host.Replay.InstantReplay.OnAir();
    const bool bReplay=Clip.IsSet();
    const int64 PenaltyFrame=bReplay?BroadcastPictureFrame(Clip->Video,SimFrameHz,Host.Playback.Recording->NumPublished()):FrameIdx;
    const bool bShowPenalty=!FSimAppOptions::Get().bNoPenalties;
    const bool bEnglish=Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English);
    const bool bJapanese=Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese);
    RacePenaltyPresentation::Fill(M,Host.Playback.Recording.Get(),PenaltyFrame,bShowPenalty,bEnglish,bJapanese,
        bReplay && Host.Replay.ShownContactInvestigation(),
        !bReplay && Host.Playback.Worker && Host.Playback.Worker->IsOfficialComplete());
    FillPanel(M,F,FrameIdx);
    for (int32 I=0;I<M.NumRows;++I)
        if (M.Rows[I].Car==M.MapFocusCar) {M.ShownRow=I;break;}
    if (!bReplay && Host.Playback.Worker && Host.Playback.Worker->IsPenaltyCapacityPending()
        && FrameIdx>=Host.Playback.Recording->NumPublished()-1)
    {
        M.StateText=RacePenaltyPresentation::Words(bEnglish||!bJapanese,bJapanese,TEXT("RECORDING CAPACITY - RESULTS PENDING"),TEXT("録画容量不足・結果未確定"));
    }
}

/** The state of the app itself: what is switched on, the clock, the seek bar. */
void FRaceHudDesk::FillControls(FHudModel& M) const
{
    M.bShowRaceHud = Host.Screen.bShowRaceHud;
    M.Subtitle = Host.Playback.bPaused ? FRaceSubtitleText{} : Host.RaceAudio.CurrentSubtitle();
    M.bShowBoard = (Host.Screen.bShowRaceHud ? Host.Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
    M.bShowControls = ControlsShown();
    M.bFreeCam = Host.FreeCam.bFreeCam;
    M.bLightRain = Host.Run.bRaceRain;
    M.RacePhase.Reset();
    M.RedLights = 0;
    M.StoryLabel.Reset();
    M.StoryDrivers.Reset();
    M.StoryMetric.Reset();
    M.bRaceMuted=Host.RaceAudio.IsMuted();
    M.bRadioEnabled=Host.RaceAudio.IsRadioEnabled();
    M.bCommentaryEnabled=Host.RaceAudio.IsCommentaryEnabled();
    if(GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
        M.DisplaySize=GEngine->GameViewport->Viewport->GetSizeXY();
    if(M.bShowHelp)
        if(const auto* Settings=GEngine ? GEngine->GetGameUserSettings() : nullptr)
        {
            M.DisplayMode=Settings->GetFullscreenMode();
            M.DisplayPreset=Host.Display.DisplayPreset;
            M.DisplayRenderSize=Host.Display.DisplayRenderSize;
            M.bUpscaled4K=Host.Display.bDisplayUpscaled;
        }
	const double Edge = Host.Playback.LiveEdgeSeconds();
	M.Speed = Host.Playback.Speed;
	M.bPaused = Host.Playback.bPaused;
	M.bAtLive = Host.Playback.Phase == ERacePhase::Playing && Host.Playback.PlaySeconds >= Edge - 0.5;
	M.SeekFraction = Edge > 0.0 ? static_cast<float>(Host.Playback.PlaySeconds / Edge) : 0.f;
	M.TimeText = FString::Printf(TEXT("%s / %s"), *Clock(Host.Playback.PlaySeconds), *Clock(Edge));
	M.StateText = Host.Playback.Phase == ERacePhase::Preroll ? FString(TEXT("LOADING"))
		: Host.Playback.bPaused ? FString(TEXT("PAUSED"))
		: Host.Playback.bWaiting ? FString(TEXT("WAITING"))
		: M.bAtLive ? FString(TEXT("LIVE"))
        : FString::Printf(TEXT("x%g"), Host.Playback.Speed);
    if (Host.Playback.Worker && Host.Playback.Worker->IsPenaltyCapacityPending()
        && Host.Playback.Recording && Host.Playback.Recording->NumPublished()==0)
        M.StateText=RacePenaltyPresentation::Words(Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English)||!Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese),
            Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese),TEXT("RECORDING CAPACITY - RESULTS PENDING"),TEXT("録画容量不足・結果未確定"));
}

FString FRaceHudDesk::ReplayBanner() const
{
	const auto& C = *Host.Replay.InstantReplay.OnAir();
	if (C.Kind != FReplayIncident::Pass)
	{
		const FString Name = RaceRoster::Label(C.Pass.Car);
		const FString What = C.Kind == FReplayIncident::Contact ? FString::Printf(TEXT("%s and %s touch"), *Name, *RaceRoster::Label(C.Pass.Opp))
			: Name + (C.Kind == FReplayIncident::Spin ? TEXT(" spins") : TEXT(" goes off"));
		return FString::Printf(TEXT("REPLAY  |  %s  |  LIVE %s"), *What, *Clock(Host.Playback.PlaySeconds));
	}
	return FString::Printf(TEXT("%s  |  %s passes %s  |  %s %s"),
		Host.Replay.bFinishReviewClip ? TEXT("RACE RECAP") : TEXT("REPLAY"), *RaceRoster::Label(C.Pass.Car), *RaceRoster::Label(C.Pass.Opp),
		Host.Replay.bFinishReviewClip ? TEXT("RACE CLOCK") : TEXT("LIVE"), *Clock(Host.Playback.PlaySeconds));
}

void FRaceHudDesk::FillRowTimes(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row) const
{
	// Use the shown recording frame, not the live worker or the car being filmed.
	// This also supplies the speed for finished cars still on their cooling lap.
    const FSimStrategyFrame* Strategy=Host.Playback.Recording->GetStrategyFrame(FrameIdx);
    M.bShowStrategy=Strategy!=nullptr;
    for(FString& Window:M.PitWindows) { Window.Reset(); }
    bool SeenClass[3]={false,false,false};
    for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		R.SpeedKmh = S && S->run_state != SIM_RUN_WITHDRAWN && FMath::IsFinite(S->speed_mps)
			? FString::Printf(TEXT("%.0f"), 3.6 * FMath::Max(0.0, S->speed_mps))
			: FString(TEXT("-"));
		R.LapTime = LapClock(Host.Facts.LastLapAt(R.Car, FrameIdx));
        R.CompoundMark.Reset(); R.StopCount.Reset(); R.CompoundColor=FLinearColor::White;
        if(Strategy && S && R.Car>=0 && R.Car<SimMaxCars)
        {
            const auto& C=Strategy->Cars[R.Car];
            R.CompoundMark=RaceCarPanel::CompoundMark(C.Compound);
            R.CompoundColor=RaceCarPanel::CompoundColor(C.Compound);
            R.StopCount=FString::Printf(TEXT("P%u"),uint32(C.Stops));
            const int32 Class=int32(Host.Run.ClassOf(R.Car));
            if(Class>=0 && Class<3 && !SeenClass[Class])
            {
                SeenClass[Class]=true;
                const TCHAR* Phase=C.WindowState==1 ? TEXT("AHEAD") : C.WindowState==2 ? TEXT("OPEN") : C.WindowState==3 ? TEXT("CLOSED") : TEXT("NONE");
                M.PitWindows[Class]=C.WindowState!=0
                    ? FString::Printf(TEXT("%s LEADER PIT %u-%u | %s"), RaceCarPanel::ClassName(Class), uint32(C.First), uint32(C.Last), Phase)
                    : FString::Printf(TEXT("%s LEADER | NO PIT PLAN"), RaceCarPanel::ClassName(Class));
            }
        }
	}
}

/** Places won or lost and close intervals, from the shown frame and the one five seconds before. */
void FRaceHudDesk::FillRowMoves(FHudModel& M, const FSimFrame& F, int64 FrameIdx, int32 Row, bool bNoTiming) const
{
	const FSimFrame& Earlier = Host.Playback.Recording->Get(FMath::Max<int64>(0, FrameIdx - 5 * SimFrameHz));
	for (int32 I = 0; I < Row; ++I)
	{
		FTowerRow& R = M.Rows[I];
		R.PosDelta = 0;
		R.bClose = false;
		const SimCarStatus* S = FindStatus(F, static_cast<uint32>(R.Car));
		if (bNoTiming || !S || S->run_state != SIM_RUN_RUNNING) { continue; }
		int32 Before = 0;
		for (uint32 J = 0; J < Earlier.ClassCount; ++J)
		{
			if (Earlier.Classification[J] == static_cast<uint32>(R.Car)) { R.PosDelta = Before - M.RowRank(I); break; }
			Before += M.OnlyClass == INDEX_NONE || int32(Host.Run.ClassOf(int32(Earlier.Classification[J]))) == M.OnlyClass;
		}
		const SimCarStatus* Ahead = R.Ahead >= 0 ? FindStatus(F, static_cast<uint32>(R.Ahead)) : nullptr;
		R.bClose = Ahead && LapsDown(*Ahead, *S) == 0
			&& Host.Facts.TimeBehind(FrameIdx, static_cast<uint32>(R.Ahead), *S) < 1.0;
	}
}

void FRaceHudDesk::FillMap(FHudModel& M, const FSimFrame& F) const
{
	M.bMapVisible = bMapReady;
	M.MapFocusCar = INDEX_NONE;
	if (M.bMapVisible)
	{
		if (M.MapLine.Num() != MapLinePts.Num()) { M.MapLine = MapLinePts; }
		if (M.MapCars.Num() != SimMaxCars) { M.MapCars.SetNum(SimMaxCars); }
		for (int32 C = 0; C < SimMaxCars; ++C) { M.MapCars[C] = FVector2D(-1.f, -1.f); }
		for (uint32 I = 0; I < F.CarCount; ++I)
		{
			const SimCarStatus& S = F.Status[I];
			if (S.car >= static_cast<uint32>(SimMaxCars) || S.run_state == SIM_RUN_WITHDRAWN) { continue; }
			const double X = F.Body[I].position[0], Z = F.Body[I].position[2];
			if (!FMath::IsFinite(X) || !FMath::IsFinite(Z)) { continue; }
			M.MapCars[S.car] = FVector2D((X - MapMinX) * MapInvX, (Z - MapMinZ) * MapInvZ);
		}
	}
}

/** The two newest incidents of the last ten seconds. */
void FRaceHudDesk::FillTicker(FHudModel& M) const
{
	FString Parts[2];
	int32 Found = 0;
	for (int32 I = Host.IncidentLog.Incidents.Num() - 1; I >= 0 && Found < 2; --I)
	{
		const FDirectorIncident& E = Host.IncidentLog.Incidents[I];
		if (E.StartT > Host.Playback.PlaySeconds || Host.Playback.PlaySeconds - E.StartT > 10.0) { continue; }
		if (E.Kind == 0 && E.bMinor) { continue; }
		const TCHAR* What = E.Kind == 1 ? TEXT("SPIN") : E.Kind == 2 ? TEXT("SLOW") : E.Kind == 3 ? TEXT("DNF") : TEXT("OFF TRACK");
		Parts[Found++] = FString::Printf(TEXT("#%d %s"), E.Car + 1, What);
	}
	if (Found == 2) { M.TickerText = Parts[1] + TEXT("   |   ") + Parts[0]; }
	else if (Found == 1) { M.TickerText = Parts[0]; }
}

void FRaceHudDesk::FillPanel(FHudModel& M, const FSimFrame& F, int64 FrameIdx) const
{
	int32 PanelCar = Host.Desk.FocusCar;
	if (PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0)
	{
		PanelCar = Host.Desk.bHasAppliedShot ? Host.Desk.AppliedShot.Car : INDEX_NONE;
	}
	if ((PanelCar < 0 || FindCarIndex(F, static_cast<uint32>(PanelCar)) < 0) && F.ClassCount > 0)
	{
		PanelCar = static_cast<int32>(F.Classification[0]);
	}
	const int32 Idx = PanelCar >= 0 ? FindCarIndex(F, static_cast<uint32>(PanelCar)) : INDEX_NONE;
	if (Idx < 0) return;
	M.bPanelVisible = true;
	M.MapFocusCar = PanelCar;
	FillCarPanel(M, FrameIdx, PanelCar, Idx);
}

/** What the car panel shows: the shown frame, the facts up to it, and the car's name and rev limit. */
void FRaceHudDesk::FillCarPanel(FHudModel& M, int64 FrameIdx, int32 Car, int32 Index) const
{
	const int64 Stepped = FrameIdx - FrameIdx % (SimFrameHz / 10);
	FCarPanelInput In;
	In.Shown = &Host.Playback.Recording->Get(FrameIdx);
	In.Stepped = &Host.Playback.Recording->Get(Stepped);
	In.Car = Car;
	In.Index = Index;
	In.Lap = RacingLaps(In.Shown->Status[Index].laps) + 1;
	In.TotalLaps = Host.Run.TotalLaps;
	const ERaceClass Class = Host.Run.ClassOf(Car);
	In.Model = RaceCarPanel::ModelName(Class, Car, Class == ERaceClass::GT3 ? Host.Field.GT3Cockpit.BodyStyle(Car) : INDEX_NONE);
	In.Driver = RaceRoster::Surname(Car);
	const FString Type = RaceRoster::PersonaName(Car, true);
	In.Persona = Type;
	In.Ability = RaceRoster::AbilityLine(Car,
		Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::Japanese) && !Host.RaceAudio.SubtitleEnabled(ERaceSubtitle::English), false);
	for (int32 I = 0; I < M.NumRows; ++I)
	{
		const FTowerRow& R = M.Rows[I];
		if (R.Car != Car) { continue; }
		In.Gap = R.Gap;
		In.Interval = R.Interval;
		In.Class = R.Class;
		In.ClassPos = R.ClassPos;
		break;
	}
	In.Sectors = Host.Facts.BestSectorsText(Car, Stepped);
	In.LastLap = Host.Facts.LastLapAt(Car, Stepped);
	In.BestLap = Host.Facts.BestLapAt(Car, Stepped);
	In.CurrentLap = Host.Facts.CurrentLapAt(Car, Stepped);
	In.LimiterRpm = LimiterRpm(Car);
	In.Color = M.CarColors.IsValidIndex(Car) ? M.CarColors[Car] : FLinearColor::Transparent;
	In.Window = Host.Playback.Recording->GetTyreWindow(Stepped,Index);
    if(const auto* Strategy=Host.Playback.Recording->GetStrategyFrame(Stepped))
        if(Car>=0 && Car<SimMaxCars) { In.Strategy=&Strategy->Cars[Car]; }
	RaceCarPanel::Fill(M.Car, In);
}

/** The rev limit of a car: the model the app has already read, else the specification the race runs on. */
float FRaceHudDesk::LimiterRpm(int32 Car) const
{
	const bool bFormula = Host.Run.ClassOf(Car) == ERaceClass::Formula;
	if (!bFormula && Host.Field.Wheels)
	{
		const RaceWheels::FWheelPlayback& W = *Host.Field.Wheels;
		if (W.Style[W.CarStyle[Car]].Limiter > 0.0) { return static_cast<float>(W.Style[W.CarStyle[Car]].Limiter); }
	}
	// Formula, and a GT3 field without body models: one specification for all of them, read once.
	static const float Formula = RaceCarPanel::ReadLimiterRpm(TEXT("formula_x.spec.json"));
	static const float Proto = RaceCarPanel::ReadLimiterRpm(TEXT("gt_proto_a.spec.json"));
	return bFormula ? Formula : Proto;
}

void FRaceHudDesk::UpdateBroadcastHud(FHudModel& M, int64 Frame, const FSimFrame& F, bool bFinal)
{
    if (Host.Playback.Phase != ERacePhase::Playing) { return; }
    const bool bGreenKnown = F.GreenTick != TNumericLimits<uint64>::Max();
    if ((!bGreenKnown || F.SimTick < F.GreenTick) && F.CarCount > 0)
    {
        M.RacePhase = FString::Printf(TEXT("STARTING GRID  |  %u CARS"), F.CarCount);
        M.RedLights = FVenueFacilities::RedCount(F.SimTick, F.GreenTick);
        return;
    }
    if (bGreenKnown && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick < SimFrameHz * 3 / 2)
    {
        M.RacePhase = TEXT("GREEN FLAG");
        return;
    }
    if (bFinal)
    {
        int32 Flagged = 0, Racing = 0;
        for (uint32 I=0; I<F.CarCount; ++I)
        {
            const SimCarStatus& S = F.Status[I];
            if (!Host.Facts.FlagFrame.IsValidIndex(static_cast<int32>(S.car))) { continue; }
            if (Host.Facts.FlagFrame[S.car] >= 0 && Host.Facts.FlagFrame[S.car] <= Frame) { ++Flagged; }
            else if (S.run_state == SIM_RUN_RUNNING) { ++Racing; }
        }
        const int32 Subject = Host.Desk.bHasAppliedShot ? Host.Desk.AppliedShot.Car : Host.Desk.FocusCar;
        const bool bSubjectChecked = Host.Facts.FlagFrame.IsValidIndex(Subject)
            && Host.Facts.FlagFrame[Subject] >= 0 && Host.Facts.FlagFrame[Subject] <= Frame;
        const auto* S = bSubjectChecked ? FindStatus(F, static_cast<uint32>(Subject)) : nullptr;
        const bool bCooldown = S && S->run_state == SIM_RUN_RUNNING && S->speed_mps > 1.0;
        if (Host.Replay.FinishReviewTime > 0. && !Host.Desk.bJumpedSinceDirector && Racing == 0)
        {
            M.StoryLabel = Host.Replay.bFinishReviewClip ? TEXT("RACE RECAP  |  KEY PASS") : TEXT("RACE RECAP  |  FINAL CLASSIFICATION");
            M.StoryDrivers = Host.Replay.FinishReviewWinner;
            M.StoryMetric = Host.Replay.bFinishReviewClip ? Host.Replay.FinishReviewMove : Host.Replay.FinishReviewMover;
        }
        if (Host.Replay.bFinishReviewClip) M.RacePhase = TEXT("FINAL RESULT");
        else if (bCooldown && Racing > 0)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  %d STILL RACING"), *RaceRoster::Label(Subject), Racing);
        else if (Racing > 0)
            M.RacePhase = FString::Printf(TEXT("CHEQUERED  |  %d FINISHED  |  %d STILL RACING"), Flagged, Racing);
        else if (bCooldown)
            M.RacePhase = FString::Printf(TEXT("%s COOLDOWN  |  FINAL RESULT"), *RaceRoster::Label(Subject));
        else
            M.RacePhase = TEXT("FINAL RESULT");
        return;
    }

    if (!Host.Desk.IsLiveBroadcastView() || Host.Desk.bJumpedSinceDirector || !Host.Desk.bHasAppliedShot || Host.Venue.Track.Length <= 0.0) { return; }
    const FShot& Shot = Host.Desk.AppliedShot;
    const EBroadcastFocus Focus = Shot.BroadcastFocus;
    const bool bBattle = Focus == EBroadcastFocus::Closing || Focus == EBroadcastFocus::SideBySide
        || Focus == EBroadcastFocus::Settling;
    const bool bPit = Focus == EBroadcastFocus::PitRejoin;
    const auto& PC=Host.Facts.PitCompareView;
    if(!Host.Replay.InstantReplay.OnAir().IsSet() && PC.Stage!=FPitComparison::EStage::Off && Focus!=EBroadcastFocus::SideBySide
        && (Shot.Car==PC.A || Shot.Car==PC.B))
    {
        const auto LeadText=[](int32 A,int32 B,double Gap,const TCHAR* Unit)
        {
            if(FMath::Abs(Gap)<.049) { return FString(TEXT("level")); }
            return FString::Printf(TEXT("#%d +%.1f%s"),(Gap>0.?A:B)+1,FMath::Abs(Gap),Unit);
        };
        M.StoryDrivers=FString::Printf(TEXT("%s FIRST IN   /   %s RIVAL"),*RaceRoster::Label(PC.A),*RaceRoster::Label(PC.B));
        const FString Before=LeadText(PC.A,PC.B,PC.Before,TEXT("s"));
        if(PC.Stage==FPitComparison::EStage::Entry)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | FIRST IN");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   RIVAL YET TO STOP");
        }
        else if(PC.Stage==FPitComparison::EStage::Rejoin)
        {
            M.StoryLabel=TEXT("PIT STRATEGY | ON REJOIN");
            const FString Road=LeadText(PC.A,PC.B,PC.Rejoin,TEXT("m"));
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   ON ROAD: ")+Road;
        }
        else
        {
            M.StoryLabel=PC.Undercut==FPitComparison::EUndercut::Succeeded ? TEXT("UNDERCUT | SUCCESS")
                : PC.Undercut==FPitComparison::EUndercut::Failed ? TEXT("UNDERCUT | FAILED")
                : PC.bStrategy ? TEXT("PIT STRATEGY | +2 LAP COMPARISON") : TEXT("PIT STRATEGY | BOTH STOPS COMPLETE");
            M.StoryMetric=TEXT("BEFORE: ")+Before+TEXT("   /   AFTER: ")+LeadText(PC.A,PC.B,PC.After,TEXT("s"));
        }
        return;
    }
    if ((!bBattle && !bPit) || Shot.FocusCar < 0 || Shot.FocusRival < 0
        || Shot.FocusCar == Shot.FocusRival) { return; }
    const auto* A = FindStatus(F, static_cast<uint32>(Shot.FocusCar));
    const auto* B = FindStatus(F, static_cast<uint32>(Shot.FocusRival));
    if (!A || !B || A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING) { return; }
    if (!FMath::IsFinite(A->s) || !FMath::IsFinite(B->s) || !A->position || !B->position) { return; }
    double D = (static_cast<double>(A->laps) - static_cast<double>(B->laps)) * Host.Venue.Track.Length + A->s - B->s;
    if (bPit)
    {
        if (A->pit_phase != SIM_PIT_RELEASED && A->pit_phase != SIM_PIT_RACING) { return; }
        if (B->pit_phase != SIM_PIT_RACING) { return; }
        // Pit geometry can cross the start/finish coordinate ahead of the race surface.
        D = FMath::Fmod(D, Host.Venue.Track.Length);
        if (D > Host.Venue.Track.Length * 0.5) { D -= Host.Venue.Track.Length; }
        if (D < -Host.Venue.Track.Length * 0.5) { D += Host.Venue.Track.Length; }
        if (FMath::Abs(D) > 75.0) { return; }
        M.StoryLabel = TEXT("PIT REJOIN");
    }
    else
    {
        if (A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
            || FMath::Abs(D) > 65.0 || A->speed_mps < 5.0 || B->speed_mps < 5.0) { return; }
        const double Across = FMath::Abs(A->t - B->t);
        const bool bAlongside = Focus == EBroadcastFocus::SideBySide && FMath::Abs(D) <= 6.0
            && Across >= 1.4 && Across <= 6.5;
        M.StoryLabel = bAlongside ? TEXT("SIDE BY SIDE") : TEXT("ON-TRACK BATTLE");
    }
    M.StoryDrivers = FString::Printf(TEXT("P%u  %s   /   P%u  %s"), A->position, *RaceRoster::Label(int32(A->car)), B->position, *RaceRoster::Label(int32(B->car)));
    const double Metres = FMath::Abs(D);
    // A pit-lane arc separation is not a timing-loop gap. Close, overlapping cars need no false tenth.
    const auto* Ahead = D >= 0.0 ? A : B;
    const auto* Behind = D >= 0.0 ? B : A;
    const auto* GridAhead = !bPit && Metres >= 5.0 ? FindStatus(Host.Playback.Recording->Get(0), Ahead->car) : nullptr;
    // Exclude TimeBehind's legacy estimate when the leading car started past this point.
    const double Gap = GridAhead && !AtOrPast(*GridAhead, *Behind)
        ? Host.Facts.TimeBehind(Frame, Ahead->car, *Behind) : -1.0;
    M.StoryMetric = FMath::IsFinite(Gap) && Gap >= 0.0
        ? FString::Printf(TEXT("%.1f s TIMING GAP  |  %.0f m ALONG TRACK"), Gap, Metres)
        : FString::Printf(TEXT("%.0f m ALONG TRACK"), Metres);
}

void FRaceHudDesk::DrawTrackMap()
{
	// Track-map centreline, normalized once (stations are sim x/z on the ground plane).
	MapLinePts.Reset();
	bMapReady = false;
	if (Host.Venue.Track.Stations.Num() >= 2 && Host.Venue.Track.Length > 0.0)
	{
		double MinX = TNumericLimits<double>::Max(), MaxX = -MinX, MinZ = MinX, MaxZ = -MinX;
		for (const FTrackStation& St : Host.Venue.Track.Stations)
		{
			MinX = FMath::Min(MinX, St.Pos.X); MaxX = FMath::Max(MaxX, St.Pos.X);
			MinZ = FMath::Min(MinZ, St.Pos.Z); MaxZ = FMath::Max(MaxZ, St.Pos.Z);
		}
		const double PadX = (MaxX - MinX) * 0.04, PadZ = (MaxZ - MinZ) * 0.04;
		MapMinX = MinX - PadX;
		MapMinZ = MinZ - PadZ;
		MapInvX = 1.0 / FMath::Max(1.0, (MaxX - MinX) + 2.0 * PadX);
		MapInvZ = 1.0 / FMath::Max(1.0, (MaxZ - MinZ) + 2.0 * PadZ);
		const int32 Stride = FMath::Max(1, Host.Venue.Track.Stations.Num() / 360);
		for (int32 I = 0; I < Host.Venue.Track.Stations.Num(); I += Stride)
		{
			const FTrackStation& St = Host.Venue.Track.Stations[I];
			MapLinePts.Add(FVector2D((St.Pos.X - MapMinX) * MapInvX, (St.Pos.Z - MapMinZ) * MapInvZ));
		}
		bMapReady = MapLinePts.Num() >= 2;
	}
}

bool FRaceHudDesk::PlaybackBarVisible() const
{
    return Host.Screen.bShowRaceHud && (!Host.Cabin.bCockpit || Host.View.bInspect || !Host.Run.VenueOverview.IsEmpty() || !Host.Cabin.bCockpitMouseCaptured);
}

// The bar is on screen while the mode allows it and auto-hide has not faded it out.
bool FRaceHudDesk::ControlsShown() const
{
    return PlaybackBarVisible() && Host.Screen.HudModel->ControlsOpacity > 0.f;
}

void FRaceHudDesk::NoteHudActivity()
{
    HudActivity->Touch();
}

void FRaceHudDesk::SetControlsAutoHide(bool bOn)
{
    bControlsAutoHide=bOn;
    NoteHudActivity();
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Immersion"),TEXT("ControlsAutoHide"),bOn,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
    UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP op bar_autohide=%d"),bOn?1:0);
}

void FRaceHudDesk::StartControlsBar()
{
	// Playback bar auto-hide. Scripted verification runs keep the bar (their screenshots predate the
	// feature); -SimAppBarAutoHide / -SimAppNoBarAutoHide force it either way, -SimAppBarIdle= sets the time.
	if (Host.Run.bScripted) bControlsAutoHide = false;
	if (FSimAppOptions::Get().bBarAutoHide) bControlsAutoHide = true;
	if (FSimAppOptions::Get().bNoBarAutoHide) bControlsAutoHide = false;
	double IdleOverride = 0.0;
	if (FSimAppOptions::Get().BarIdle.Read(IdleOverride) && FMath::IsFinite(IdleOverride))
		ControlsIdleSeconds = FMath::Clamp(IdleOverride, 0.5, 600.0);
	FSimAppOptions::Get().BarLog.Read(Host.Reports.ControlsLogPath);
	HudActivity->Touch();
	Host.Screen.HudModel->ControlsOpacity = 1.f;
	if (FSlateApplication::IsInitialized() && !HudActivityWatcher.IsValid())
	{
		HudActivityWatcher = MakeShared<FHudActivityWatcher>(HudActivity);
		FSlateApplication::Get().RegisterInputPreProcessor(HudActivityWatcher);
	}
}

void FRaceHudDesk::RemoveHud()
{
	if (Host.Screen.Hud && GEngine && GEngine->GameViewport)
	{
		GEngine->GameViewport->RemoveViewportWidgetContent(Host.Screen.Hud.ToSharedRef());
	}
	Host.Screen.Hud.Reset();
	if (HudActivityWatcher.IsValid())
	{
		if (FSlateApplication::IsInitialized()) FSlateApplication::Get().UnregisterInputPreProcessor(HudActivityWatcher);
		HudActivityWatcher.Reset();
	}
}

void FRaceHudDesk::TickControlsAutoHide()
{
    const double Now=FPlatformTime::Seconds();
    const double Dt=ControlsTickAt>0.0 ? Now-ControlsTickAt : 0.0;
    ControlsTickAt=Now;
    HudActivity->bFreeCam=Host.FreeCam.bFreeCam;
    const bool bEligible=PlaybackBarVisible();
    // Coming back from a mode that hid the bar (Tab, leaving the cockpit) starts a fresh countdown.
    if(bEligible && !bControlsEligiblePrev) NoteHudActivity();
    bControlsEligiblePrev=bEligible;
    // State the viewer needs to see, or is using right now, keeps the bar up.
    const bool bPointerBusy=FSlateApplication::IsInitialized() && FSlateApplication::Get().GetPressedMouseButtons().Contains(EKeys::LeftMouseButton);
    const bool bHold=Host.Playback.bPaused || Host.Playback.bWaiting || Host.Playback.Phase!=ERacePhase::Playing || Host.Screen.HudModel->bShowHelp || Host.Screen.SettingsPanel.IsValid()
        || Host.Screen.StartMenu.IsValid() || Host.Screen.StartMenuPrompt.IsValid() || bPointerBusy || (Host.Screen.Hud.IsValid() && Host.Screen.Hud->IsBarHovered());
    if(bHold) NoteHudActivity();
    const bool bShown=RaceHudAutoHide::WantShown(bControlsAutoHide,bHold,Now,HudActivity->LastAt,ControlsIdleSeconds);
    Host.Screen.HudModel->ControlsOpacity=RaceHudAutoHide::StepOpacity(Host.Screen.HudModel->ControlsOpacity,bShown,Dt);
    Host.Screen.HudModel->bShowControls=ControlsShown();
    // Verification log: one line per settled state change (fully hidden / fully shown), wall time and play time.
    if(!Host.Reports.ControlsLogPath.IsEmpty())
    {
        const int32 Settled=Host.Screen.HudModel->ControlsOpacity<=0.f ? 0 : Host.Screen.HudModel->ControlsOpacity>=1.f ? 1 : -2;
        if(Settled>=0 && Settled!=ControlsLoggedState)
        {
            ControlsLoggedState=Settled;
            FFileHelper::SaveStringToFile(FString::Printf(TEXT("wall=%.3f\tplay_s=%.2f\tbar=%s\thold=%d\tidle=%.2f\tpaused=%d\t%s\n"),
                Now,Host.Playback.PlaySeconds,Settled?TEXT("shown"):TEXT("hidden"),bHold?1:0,Now-HudActivity->LastAt,Host.Playback.bPaused?1:0,
                Host.Screen.Hud.IsValid()?*Host.Screen.Hud->BarReport():TEXT("bar_rect=none")),
                *Host.Reports.ControlsLogPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
        }
    }
}

FString FRaceHudDesk::BarAutoHideReport() const
{
    const double Now=FPlatformTime::Seconds();
    return FString::Printf(TEXT("autohide=%d\tidle_s=%.2f\tsince_activity_s=%.2f\tcontrols=%d\tpaused=%d\twaiting=%d\thelp=%d\tsettings=%d\t%s"),
        bControlsAutoHide?1:0,ControlsIdleSeconds,Now-HudActivity->LastAt,Host.Screen.HudModel->bShowControls?1:0,Host.Playback.bPaused?1:0,Host.Playback.bWaiting?1:0,
        Host.Screen.HudModel->bShowHelp?1:0,Host.Screen.SettingsPanel.IsValid()?1:0,Host.Screen.Hud.IsValid()?*Host.Screen.Hud->BarReport():TEXT("bar_rect=none"));
}

void FRaceHudDesk::ToggleRaceHud()
{
    if (Host.Screen.StartMenu || Host.Screen.SettingsPanel) return;
    Host.Screen.bShowRaceHud = !Host.Screen.bShowRaceHud;
    if (!Host.Screen.bShowRaceHud) bShowRaceInfoDuringCleanView = false;
    if (Host.Cabin.bCockpit && !Host.View.bInspect && Host.Run.VenueOverview.IsEmpty())
    {
        Host.Screen.bCabinHudReleased = Host.Screen.bShowRaceHud;
        Host.Cabin.SetCockpitMouseCapture(!Host.Screen.bShowRaceHud);
    }
    Host.Screen.HudModel->bShowRaceHud = Host.Screen.bShowRaceHud;
    Host.Screen.HudModel->bShowBoard = (Host.Screen.bShowRaceHud ? Host.Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
    NoteHudActivity();
    Host.Screen.HudModel->bShowControls = ControlsShown();
}

void FRaceHudDesk::ToggleBoard()
{
    if (Host.Screen.bShowRaceHud) Host.Screen.bShowRaceInfo = !Host.Screen.bShowRaceInfo;
    else
    {
        bShowRaceInfoDuringCleanView = !bShowRaceInfoDuringCleanView;
        Host.Screen.bShowRaceInfo = bShowRaceInfoDuringCleanView;
    }
    Host.Screen.HudModel->bShowBoard = (Host.Screen.bShowRaceHud ? Host.Screen.bShowRaceInfo : bShowRaceInfoDuringCleanView);
}

void FRaceHudDesk::ToggleTower()
{
    Host.Screen.HudModel->bTowerExpanded = !Host.Screen.HudModel->bTowerExpanded;
}

/** All classes, then each one that is in the race, the fastest first. */
void FRaceHudDesk::NextClass()
{
	if (!RaceLineup::IsMixed()) return;
	int32& Only = Host.Screen.HudModel->OnlyClass;
	TArray<int32, TInlineAllocator<3>> Present;
	for (const ERaceClass Class : {ERaceClass::Formula, ERaceClass::GT3, ERaceClass::Road})
	{
		if (RaceLineup::Classes.Contains(Class)) { Present.Add(int32(Class)); }
	}
	Only = RaceTower::NextClass(Present, Only);
}

void FRaceHudDesk::ToggleHelp()
{
	Host.Screen.HudModel->bShowHelp = !Host.Screen.HudModel->bShowHelp;
    if(Host.Screen.HudModel->bShowHelp) Host.Cabin.SetCockpitMouseCapture(false);
    else if (Host.Cabin.bCockpit && !Host.View.bInspect && Host.Run.VenueOverview.IsEmpty() && !Host.Screen.SettingsPanel
        && !Host.Screen.bCabinHudReleased)
        Host.Cabin.SetCockpitMouseCapture(true);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP op help=%d"), Host.Screen.HudModel->bShowHelp ? 1 : 0);
}

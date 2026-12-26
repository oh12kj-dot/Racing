# GameMode のメンバーとメソッドの地図（第0段）

書く（w）か読む（r）かは字句で判定した概数。`他:` は、その役割が持たないメンバー。

## 部品を作り、決まった順で呼ぶ。GC に見せる参照（ARaceSpectatorGameMode）

メンバー: `Camera`, `AppCam`, `RaceAudio`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ARaceSpectatorGameMode` | 5 |  |  |  |
| `BeginPlay` | 149 |  | CabinMotionStrength(Cabin), bControlsAutoHide(HudDesk), ExposureBias(View), bRoadPhotoIsolate(Garage), bCmdVenueWalls(Run), bCmdRaceReport(Startup), bCmdSeconds(Startup), bCmdGarageMenuTest(Qa), bCmdDriveInput(Drive), bCmdDriveLog(Drive), bCmdRenderOffscreen(Qa), bForceBroadcastIntro(Menu), StartMenuTestLaps(Qa), bStartMenuTestFormula(Qa), bStartMenuTestRoad(Qa), bStartMenuTestMouse(Qa), bStartMenuTestRain(Qa), bStartMenuTestDamage(Qa), bMenuRoundTripFirst(Qa), bGarage(Run), bRoadRace(Run), bFormulaRace(Run), GarageStartIndex(Garage), bTestDrive(Run), PendingMenuLaps(Menu), bWaitingForRaceChoice(Menu) | BattlePip(Pip), CmdSecondsValue(Startup), CmdRaceReportPath(Reports), CmdGT3ReportPath(Reports), CmdDriveInput(Drive), BroadcastIntroCapturePath(Menu), BroadcastIntroReportPath(Menu), SettingsTest(Qa), SettingsTestReport(Qa), SettingsTestCapture(Qa), StartMenuReportPath(Qa), StartMenuHudCapturePath(Qa), StartMenuCapturePath(Qa) |
| `Tick` | 413 |  | LoadingShownFrames(Menu), LoadingHoldFrames(Menu), GarageReloadOptions(Garage), bReturnToStartPending(Menu), BroadcastIntroPendingLaps(Menu), Phase(Playback), bViewTargetSet(View), CameraRot(View), CameraHomeRot(View), CameraHomeFocal(View), StartMenuHudCaptureAt(Qa), bGridPreviewShown(Menu), PlaySeconds(Playback), PlayWallStart(Reports), LastFrameWall(Playback), FrameMs(Reports), GameMs(Reports), RenderMs(Reports), GpuMs(Reports), bWaiting(Playback), StarvedFrames(Playback), PitCompareView(Facts), bLiveCameraCut(View), bHasAppliedShot(Desk), DirectorStepped(Desk), LiveCameraSamples(View), LiveCameraReportRows(View), LastPitCompareKey(Facts), LastPitSpokenKey(Facts) | bGarage(Run), GaragePhotoCamera(Garage), LoadingOverlay(Menu), GarageOverlay(Garage), bTestDrive(Run), Recording(Playback), bWaitingForRaceChoice(Menu), BroadcastIntro(Menu), BroadcastIntroQueuedFrame(Menu), Worker(Playback), bUseDirector(Desk), Hud(HudDesk), bNoHud(Run), bCockpitMouseCaptured(Cabin), bCmdRenderOffscreen(Qa), CaptureStartedAt(Cabin), StartMenuTestLaps(Qa), PrerollSeconds(Run), BroadcastIntroCapturePath(Menu), Director(Desk), GridShow(Grid), bFormulaRace(Run), StartMenuHudCapturePath(Qa), bCollectFrameStats(Reports), TimingReportPath(Reports), PlaybackTiming(Reports), bPaused(Playback), Speed(Playback), TotalLaps(Run), PitComparison(Facts), Track(Venue), InstantReplay(Replay), bInstantReplayEnabled(Replay), AppliedShot(Desk), bFreeCam(FreeCam), BattlePip(Pip), VenueOverview(View), LiveCameraReportPath(View), bRoadRace(Run), GT3Effects(Field), CarTransforms(Field), RaceDust(Field), CourseSmoke(Field), HeatShimmer(Field), CamFocal(View), bCockpit(Cabin), bInspect(View), bRaceRain(Run), LensDrops(Field), RainStreaks(Field), LastCabinCameraCar(Cabin), WetVisuals(Field), BrakeLockSmoke(Field), YellowFlags(Field), LeaderFinishFrame(Facts), ImpactFx(Field), OnAirRing(Desk), OnAirRingSize(Desk), NewestOnAir(Desk), IncidentNotes(IncidentLog), bFinishReviewClip(Replay), InstantReplayBroke(Replay), PassCache(Playback), PitCompareReport(Facts), bScripted(Run), RunSeconds(Run) |
| `EndPlay` | 34 |  | GarageOverlay(Garage), Hud(HudDesk), HudActivityWatcher(HudDesk), Worker(Playback), Recording(Playback) | GT3RearView(Field), BattlePip(Pip), SettingsPanel(Menu), PitCrew(Field) |
| `BindKeys` | 94 |  |  | bGarage(Run), bTestDrive(Run) |
| `Quit` | 6 |  |  | Phase(Playback) |
| `Fail` | 15 |  | Phase(Playback) | BroadcastIntro(Menu) |
| `HandleEscape` | 16 |  | bReturnToStartPending(Menu) | SettingsPanel(Menu), StartMenuPrompt(Menu), bGarage(Run), bTestDrive(Run), bFreeCam(FreeCam), bCockpit(Cabin), bCockpitMouseCaptured(Cabin) |
| `KeyInspect` | 6 |  | bInspect(View) | bFreeCam(FreeCam) |
| `KeyCamera` | 13 |  |  | bUseDirector(Desk), bFreeCam(FreeCam), Director(Desk), PlaySeconds(Playback) |
| `KeyAuto` | 9 |  |  | bUseDirector(Desk), bFreeCam(FreeCam), Director(Desk), PlaySeconds(Playback) |
| `CabinMouseX` | 19 |  |  | bFreeCam(FreeCam), SettingsPanel(Menu), StartMenuPrompt(Menu), bGarage(Run), bCockpitMouseCaptured(Cabin) |
| `CabinMouseY` | 18 |  |  | bFreeCam(FreeCam), SettingsPanel(Menu), StartMenuPrompt(Menu), bGarage(Run), bCockpitMouseCaptured(Cabin) |
| `FreeMouseWheel` | 11 |  |  | bGarage(Run), SettingsPanel(Menu), bFreeCam(FreeCam), StartMenuPrompt(Menu) |
| `ToggleTeamRadio` | 1 |  |  |  |
| `ToggleCommentary` | 1 |  |  |  |
| `ToggleRaceAudio` | 3 |  |  |  |

## このレースの条件（クラス、周回、雨、種、時間）（FRaceRunConfig）

メンバー: `bFormulaRace`, `bRoadRace`, `bRaceRain`, `bRaceContactDamage`, `RunSeconds`, `PrerollSeconds`, `Seed`, `TotalLaps`, `bGarage`, `bTestDrive`, `DriveSlot`, `bNoHud`, `bScripted`, `bCmdVenueWalls`, `CgHeightM`

## レースの準備の順番（FRaceStartup）

メンバー: `bCmdRaceReport`, `bCmdSeconds`, `CmdSecondsValue`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `StartRace` | 518 |  | RunSeconds(Run), PrerollSeconds(Run), Seed(Run), bRaceRain(Run), bRaceContactDamage(Run), bRoadRace(Run), bFormulaRace(Run), bGarage(Run), bTestDrive(Run), RaceAudio(GM), RainStreaks(Field), bNoHud(Run), bScripted(Run), GaragePhotoCamera(Garage), DisplayProbe(Display), bInstantReplayEnabled(Replay), bIncidentReplay(Replay), bReplayHold(Replay), bRigSight(View), bCollectFrameStats(Reports), FfiDllHandle(Playback), DriveSlot(Run), TotalLaps(Run), FlagFrame(Facts), FlagLaps(Facts), LapsAtFinish(Facts), LapScanFrame(Facts), LapHist(Facts), SectorEvents(Facts), PrevLastLap(Facts), bPrevLapInit(Facts), SecU(Facts), SecPrevRaw(Facts), SecNextBoundU(Facts), SecNextIdx(Facts), SecCur(Facts), SecBoundFrame(Facts), SecInit(Facts), SecHonest(Facts), LapSectorBounds(Facts), LapSectorSfIdx(Facts), LapSectorCount(Facts), bFreeCam(FreeCam), bPipEnabled(Pip), PipLastFrame(Pip), PipLastCar(Pip), HeliPhase(View), Camera(GM), bUseDirector(Desk), Director(Desk), OffRun(IncidentLog), LastIncident(IncidentLog), IncidentOpen(IncidentLog), IncidentNoted(IncidentLog), IncidentNotes(IncidentLog), ReplayIncidents(Replay), ReplayNoteAt(Replay), ContactNoted(IncidentLog), YellowNoted(IncidentLog), LastRunState(IncidentLog), SlowRun(IncidentLog), RefLastBin(IncidentLog), AirByCar(Desk), PitComparison(Facts), PitCompareView(Facts), LastPitCompareKey(Facts), LastPitSpokenKey(Facts), Recording(Playback), Worker(Playback) | GarageStartIndex(Garage), Script(Qa), TimingReportPath(Reports), LiveCameraReportPath(View), LiveCameraReportRows(View), InstantReplayReportPath(Replay), FinishReviewReport(Replay), BroadcastReportPath(Desk), SightReportPath(View), PlaybackTiming(Reports), FrameMs(Reports), GameMs(Reports), RenderMs(Reports), GpuMs(Reports), GarageSlots(Garage), bCmdVenueWalls(Run), CgHeightM(Run), CarActors(Field), FormulaGrid(Field), HudModel(HudDesk), RoadGrid(Field), GT3Effects(Field), Track(Venue), ClassMarks(Field), CourseSmoke(Field), ImpactFx(Field), BrakeLockSmoke(Field), RaceDust(Field), YellowFlags(Field), LensDrops(Field), GT3Cockpit(Field), WetVisuals(Field), CmdRaceReportPath(Reports), HeatShimmer(Field), PitCompareReport(Facts), StartMenuTestLaps(Qa), NumCarGroups(Field) |

## 記録とワーカーの持ち主、再生の時計、早送り、追い抜きの一覧（FRacePlayback）

メンバー: `Recording`, `Worker`, `FfiDllHandle`, `Phase`, `PlaySeconds`, `bPaused`, `Speed`, `bWaiting`, `PassCache`, `DirPasses`, `BannerUntilTick`, `BannerText`, `LastFrameWall`, `StarvedFrames`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `LiveEdgeSeconds` | 4 |  |  |  |
| `ShownFrame` | 9 |  |  |  |
| `TogglePause` | 4 | bPaused |  |  |
| `SetSpeed` | 4 | Speed |  |  |
| `StepSpeed` | 8 |  |  |  |
| `SeekSeconds` | 18 | PlaySeconds | bJumpedSinceDirector(Desk), bHasAppliedShot(Desk), bFinishReviewClip(Replay), FinishReviewTime(Replay), bCabinCameraCutPending(Cabin) | GridShow(Grid), InstantReplay(Replay), RaceAudio(GM), bCockpit(Cabin) |
| `SkipSeconds` | 4 |  |  |  |
| `GoLive` | 4 |  |  |  |
| `NextPass` | 36 | BannerText, BannerUntilTick | FocusCar(Desk) | Director(Desk) |
| `OvertakeFrame` | 28 |  |  |  |
| `RefreshPasses` | 20 | PassCache, DirPasses | PassSeen(Desk) |  |
| `ShutdownWorker` | 6 |  |  |  |

## 旗・ゴール順・周回とセクターの時間（記録から読むだけ）（FRaceFacts）

メンバー: `LeaderFinishFrame`, `FlagFrame`, `FlagLaps`, `LapsAtFinish`, `ScannedFrames`, `LapHist`, `SectorEvents`, `LapScanFrame`, `PrevLastLap`, `bPrevLapInit`, `LapSectorBounds`, `LapSectorSfIdx`, `LapSectorCount`, `SecU`, `SecPrevRaw`, `SecNextBoundU`, `SecNextIdx`, `SecCur`, `SecBoundFrame`, `SecInit`, `SecHonest`, `PitComparison`, `PitCompareView`, `LastPitCompareKey`, `LastPitSpokenKey`, `PitCompareReport`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ScanFlags` | 50 | ScannedFrames, LeaderFinishFrame, FlagFrame, LapsAtFinish, FlagLaps |  | Recording(Playback), TotalLaps(Run) |
| `ScanLaps` | 86 | LapScanFrame, bPrevLapInit, PrevLastLap, LapHist, SecInit, SecU, SecPrevRaw, SecCur, SecNextIdx, SecNextBoundU, SecBoundFrame, SecHonest, SectorEvents |  | Recording(Playback), Track(Venue) |
| `LastLapAt` | 14 |  |  |  |
| `BestLapAt` | 15 |  |  |  |
| `BestSectorAt` | 15 |  |  |  |
| `FinishOrderAt` | 15 |  |  | Recording(Playback) |
| `TimeBehind` | 32 |  |  | Recording(Playback), Track(Venue) |

## コース外・停止・接触・黄旗の記録（FRaceIncidentLog）

メンバー: `Incidents`, `IncidentScanned`, `GreenT`, `OffRun`, `LastIncident`, `IncidentOpen`, `IncidentNotes`, `IncidentNoted`, `ContactNoted`, `YellowNoted`, `YellowScratch`, `LastRunState`, `SlowRun`, `RefLastBin`, `RefBinM`, `RefBins`, `RefBinsReady`, `RefReadyT`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ScanIncidents` | 140 | RefBins, IncidentScanned, GreenT, LastRunState, Incidents, IncidentNotes, IncidentOpen, RefLastBin, RefBinsReady, RefReadyT, OffRun, SlowRun, LastIncident |  | Track(Venue), Recording(Playback), IncidentSeen(Desk) |
| `NoteContactsAndYellows` | 57 | ContactNoted, IncidentNotes, YellowNoted |  | Track(Venue), Recording(Playback), YellowFlags(Field), LeaderFinishFrame(Facts) |

## ディレクターへの材料、カットの決定、放送時間の集計（FRaceDirectorDesk）

メンバー: `Director`, `bUseDirector`, `DirectorStepped`, `OnAirRingSize`, `OnAirRing`, `NewestOnAir`, `FocusCar`, `AppliedShot`, `bHasAppliedShot`, `bJumpedSinceDirector`, `DigitBuffer`, `DigitDeadline`, `CutsCounted`, `CutsShort`, `ShortestCutShot`, `LongestShot`, `PassSeen`, `AirRace`, `AirBattleAvail`, `AirBattle`, `AirLeader`, `AirOnboard`, `AirShotSum`, `AirShots`, `AirPingPong`, `AirWide`, `AirWideEarly`, `AirByCar`, `AirStoryEnd`, `AirCarEnd`, `IncidentSeen`, `BroadcastReportPath`, `BroadcastReportRows`, `BroadcastReportNext`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `BuildDirectorInput` | 83 |  |  | Recording(Playback), PlaySeconds(Playback), Track(Venue), PitCrew(Field), PitCompareView(Facts), DirPasses(Playback), Incidents(IncidentLog), GreenT(IncidentLog), TotalLaps(Run), LeaderFinishFrame(Facts) |
| `UpdateDirector` | 96 | DigitBuffer, bJumpedSinceDirector, DirectorStepped, FocusCar, CutsCounted, CutsShort, ShortestCutShot, LongestShot, bHasAppliedShot, AppliedShot, BroadcastReportNext, BroadcastReportRows | bLiveCameraCut(View) | AppCam(GM), Speed(Playback), bPaused(Playback), bWaiting(Playback), RaceAudio(GM), PlaySeconds(Playback), CamLoc(View), CamRot(View), CamFocal(View) |
| `AccumulateAir` | 67 | AirStoryEnd, AirCarEnd, AirPingPong, AirShotSum, AirShots, AirWide, AirWideEarly, AirRace, AirBattleAvail, AirBattle, AirLeader, AirOnboard, AirByCar, IncidentSeen |  | GreenT(IncidentLog), bPaused(Playback), Speed(Playback), LeaderFinishFrame(Facts), DirPasses(Playback), Incidents(IncidentLog) |
| `RecordOnAir` | 10 | OnAirRing, NewestOnAir |  | RaceAudio(GM) |
| `HasUrgentLiveAction` | 30 |  |  | Incidents(IncidentLog), PlaySeconds(Playback), DirPasses(Playback), Track(Venue) |
| `TrackPassVisibility` | 15 | PassSeen |  | DirPasses(Playback), PlaySeconds(Playback) |
| `SelectCar` | 8 |  |  | bFreeCam(FreeCam), PlaySeconds(Playback) |
| `KeyDigit` | 9 | DigitDeadline |  | bFreeCam(FreeCam) |

## リプレイとゴール後の振り返り（FRaceReplayDesk）

メンバー: `FinishReviewReport`, `FinishReviewWinner`, `FinishReviewMover`, `FinishReviewMove`, `FinishReviewTime`, `bFinishReviewShown`, `bFinishReviewClip`, `InstantReplay`, `bInstantReplayEnabled`, `bReplayHold`, `InstantReplayLive`, `InstantReplayLeader`, `InstantReplayBroke`, `bIncidentReplay`, `ReplayIncidents`, `ReplayNoteAt`, `InstantReplayReportPath`, `InstantReplaySamples`, `InstantReplayEye`, `InstantReplayRotation`, `InstantReplayFocal`, `InstantReplayNextSample`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `GatherReplayIncidents` | 36 | ReplayNoteAt, ReplayIncidents |  | Recording(Playback), IncidentNotes(IncidentLog) |
| `BreaksReplay` | 10 |  |  | Incidents(IncidentLog), PlaySeconds(Playback) |
| `TraceFinishReview` | 8 |  |  | PlaySeconds(Playback) |
| `StartFinishReview` | 59 | FinishReviewWinner, FinishReviewMover, bFinishReviewShown, FinishReviewTime, bFinishReviewClip, FinishReviewMove |  | Recording(Playback), FlagFrame(Facts), LeaderFinishFrame(Facts), DirPasses(Playback), GreenT(IncidentLog) |
| `UpdateInstantReplay` | 46 | bFinishReviewClip, InstantReplayBroke, FinishReviewTime, InstantReplayLive, InstantReplayLeader, InstantReplayNextSample, InstantReplaySamples |  | AppCam(GM), bPaused(Playback), bWaiting(Playback), Speed(Playback), LeaderFinishFrame(Facts), bJumpedSinceDirector(Desk), Hud(HudDesk), HudModel(HudDesk), PlaySeconds(Playback), RaceAudio(GM), Recording(Playback), GreenT(IncidentLog), DirPasses(Playback) |
| `MarkReplayCameraCut` | 6 |  |  |  |
| `AimInstantReplay` | 36 | InstantReplayEye, InstantReplayRotation, InstantReplayFocal |  | CarTransforms(Field), Recording(Playback), Track(Venue), bVenueSight(View), VenueScene(Venue), AppCam(GM) |

## 中継・ヘリ・固定・検分カメラの位置と向き、見通しの持ち上げ（FRaceCameraRig）

メンバー: `CamLoc`, `CamRot`, `CamFocal`, `CameraRot`, `CameraHomeRot`, `CameraHomeFocal`, `bViewTargetSet`, `HeliPhase`, `bInspect`, `InspectAngle`, `ExposureBias`, `VenueOverview`, `VenueBaseEye`, `VenueCameraLift`, `bVenueBaseEye`, `bVenueSight`, `bRigSight`, `SightReportPath`, `SightReportRows`, `SightQueryRows`, `SightMsTotal`, `SightMsMax`, `SightQueries`, `RigLoc`, `LowRigLoc`, `RigS`, `BroadcastEye`, `RoadEnvelopeCache`, `BroadcastSightLift`, `BroadcastAim`, `BroadcastStartFocal`, `StableCameraOperator`, `LiveCameraReportPath`, `LiveCameraReportRows`, `LiveCameraSamples`, `bLiveCameraCut`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `UpdateCamera` | 31 | CameraRot |  | Camera(GM), CarActors(Field), CarTransforms(Field) |
| `AimCamera` | 697 | bVenueBaseEye, CamLoc, VenueBaseEye, CamRot, CamFocal, BroadcastSightLift, BroadcastEye, StableCameraOperator, BroadcastAim, BroadcastStartFocal, HeliPhase, InspectAngle, VenueCameraLift | CabinMotionNow(Cabin), CabinMotionAngle(Cabin), bCabinCameraCutPending(Cabin), LastCabinCameraCar(Cabin) | Director(Desk), CarTransforms(Field), bPaused(Playback), Speed(Playback), bCockpit(Cabin), PitCrew(Field), Recording(Playback), Track(Venue), VenueScene(Venue), bScripted(Run), bRoadRace(Run), bFormulaRace(Run), GT3Cockpit(Field), SettingsPanel(Menu), CabinMotionStrength(Cabin), PlaySeconds(Playback), CabinYaw(Cabin), CabinPitch(Cabin), bGarage(Run), AppCam(GM), GT3RearView(Field), CarActors(Field), bRaceRain(Run), bShowRaceHud(HudDesk), StartMenu(Menu), BattlePip(Pip), GaragePhotoCamera(Garage) |
| `SightLift` | 86 | RoadEnvelopeCache |  | VenueScene(Venue), Recording(Playback), Track(Venue) |
| `RecordSightSample` | 37 | SightReportRows |  | VenueScene(Venue), bCockpit(Cabin), CarTransforms(Field), Recording(Playback), Track(Venue), PlaySeconds(Playback) |
| `IsLiveBroadcastView` | 3 |  |  | bUseDirector(Desk), Director(Desk), bCockpit(Cabin) |
| `IsOnScreen` | 21 |  |  | AppCam(GM), CarTransforms(Field) |

## 運転席の視点とマウスの取り込み（FRaceCabinView）

メンバー: `bCockpit`, `bCabinCameraCutPending`, `LastCabinCameraCar`, `CabinYaw`, `CabinPitch`, `CabinMotionStrength`, `CabinMotionNow`, `CabinMotionAngle`, `bCockpitMouseCaptured`, `CaptureStartedAt`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ResetCockpitLook` | 3 | CabinYaw, CabinPitch |  |  |
| `LookCockpit` | 6 | CabinYaw, CabinPitch |  |  |
| `SetCockpitLook` | 7 | bCabinCameraCutPending, bCockpit |  | HudModel(HudDesk), SettingsPanel(Menu), bShowRaceHud(HudDesk), bCabinHudReleased(HudDesk) |
| `SetCockpitMouseCapture` | 22 | bCockpitMouseCaptured, CaptureStartedAt |  | HudModel(HudDesk) |
| `KeyCockpit` | 9 |  | bInspect(View) | bUseDirector(Desk), Director(Desk), bFreeCam(FreeCam), PlaySeconds(Playback) |
| `SetCabinMotion` | 5 | CabinMotionStrength |  |  |

## 自由視点（FRaceFreeCamera）

メンバー: `bFreeCam`, `FreeLoc`, `FreeRot`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ActiveViewActor` | 3 |  |  | bUseDirector(Desk), AppCam(GM), Camera(GM) |
| `KeyFreeCam` | 28 | bFreeCam, FreeLoc, FreeRot | bInspect(View) | Phase(Playback) |
| `ExitFreeCam` | 11 | bFreeCam | bJumpedSinceDirector(Desk), bHasAppliedShot(Desk) |  |
| `LookFree` | 12 |  |  |  |
| `UpdateFreeCamera` | 28 | FreeLoc |  | SettingsPanel(Menu), StartMenuPrompt(Menu) |

## 小窓（P キー）とバトル小窓（FRacePipWindow）

メンバー: `bPipEnabled`, `PipCamActor`, `PipCapture`, `PipRT`, `PipLastFrame`, `PipLastCapture`, `PipLastCar`, `BattlePip`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `TogglePip` | 5 | bPipEnabled, PipLastFrame |  |  |
| `UpdatePipPicture` | 52 | PipLastFrame, PipLastCar, PipLastCapture |  | bShowRaceHud(HudDesk), HudModel(HudDesk), SettingsPanel(Menu), bFreeCam(FreeCam), bCockpit(Cabin), bInspect(View), VenueOverview(View), Phase(Playback), bUseDirector(Desk), Director(Desk), bHasAppliedShot(Desk), FocusCar(Desk), CarTransforms(Field), AppliedShot(Desk), bRaceRain(Run) |

## ガレージとスタジオ（FRaceGarageRoom）

メンバー: `bRoadPhotoIsolate`, `GarageSlots`, `GarageIndex`, `GarageStartIndex`, `GaragePhotoCamera`, `GarageYaw`, `GaragePitch`, `GarageDist`, `GarageQaFocus`, `GarageQaFocal`, `bGarageQaFocus`, `bGarageQaFocal`, `bGarageQaPitch`, `bGarageQaDistance`, `GarageIdleUntil`, `bGarageAuto`, `GarageOverlay`, `GaragePaintChoices`, `GarageOriginalPaint`, `ChaseFlat`, `bChaseInit`, `GarageReloadOptions`, `GarageView`, `GarageSeatYaw`, `GarageSeatPitch`, `bGarageStudio`, `StudioRoom`, `StudioMuted`, `StudioHiddenScenery`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `BuildGarageSlots` | 14 | GarageSlots |  | bRoadRace(Run) |
| `GarageRestSeconds` | 13 |  |  | Recording(Playback) |
| `GarageBegin` | 49 | GarageIndex, GarageDist, GarageYaw, bGarageQaPitch, GaragePitch, bGarageQaDistance, bGarageQaFocus, bGarageQaFocal, bGarageAuto | bPaused(Playback), bShowRaceHud(HudDesk), bShowRaceInfo(HudDesk) | bRoadRace(Run), bFormulaRace(Run), bTestDrive(Run), DriveSlot(Run), Director(Desk) |
| `GarageTitle` | 10 |  |  | bRoadRace(Run), bFormulaRace(Run), GT3Cockpit(Field) |
| `GarageDetail` | 19 |  |  | bTestDrive(Run), Recording(Playback), DriveSlot(Run), bDriveAuto(Drive), bRoadRace(Run), bFormulaRace(Run) |
| `GarageSubject` | 9 |  |  | bRoadRace(Run), RoadGrid(Field), bFormulaRace(Run), FormulaGrid(Field) |
| `GarageCyclePaint` | 41 | GarageOriginalPaint |  | bGarage(Run), bTestDrive(Run), SettingsPanel(Menu), bRoadRace(Run), RoadGrid(Field), bFormulaRace(Run), FormulaGrid(Field), CarActors(Field) |
| `GarageStep` | 6 | GarageIndex |  | bGarage(Run), bTestDrive(Run), SettingsPanel(Menu) |
| `GarageResetView` | 7 | GarageYaw, GaragePitch, GarageDist, bGarageQaFocus, bGarageQaFocal, bGarageQaPitch, bGarageQaDistance, GarageView, GarageSeatYaw, GarageSeatPitch, bGarageAuto, GarageIdleUntil |  | bGarage(Run), SettingsPanel(Menu), bFormulaRace(Run) |
| `GarageToggleAuto` | 4 | bGarageAuto |  | bGarage(Run), SettingsPanel(Menu) |
| `GarageLook` | 13 | GarageSeatYaw, GarageSeatPitch, GarageYaw, GaragePitch, GarageIdleUntil |  |  |
| `GarageZoom` | 5 | GarageDist |  |  |
| `GarageReload` | 5 | GarageReloadOptions |  | bGarage(Run), SettingsPanel(Menu), bRoadRace(Run), bFormulaRace(Run) |
| `GarageCycleView` | 6 | GarageView, GarageSeatYaw, GarageSeatPitch |  | bGarage(Run), SettingsPanel(Menu), bRoadRace(Run) |
| `GarageSetStudio` | 166 | bGarageStudio, StudioMuted, StudioHiddenScenery, StudioRoom |  | bGarage(Run), SettingsPanel(Menu), CarTransforms(Field) |
| `GaragePlaceStudio` | 8 |  |  | CarTransforms(Field) |
| `GarageAim` | 56 | GarageYaw, GarageView, bChaseInit, ChaseFlat | CamLoc(View), CamRot(View), CamFocal(View) | CarTransforms(Field), bRoadRace(Run), bFormulaRace(Run), GT3Cockpit(Field), bTestDrive(Run) |

## 試乗の入力（FRaceTestDrive）

メンバー: `DriveInput`, `bDriveAuto`, `bCmdDriveInput`, `CmdDriveInput`, `bCmdDriveLog`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `TickDrive` | 35 |  |  | Worker(Playback), Recording(Playback), DriveSlot(Run) |

## 解像度・ウィンドウ・HDR（FRaceDisplayControl）

メンバー: `DisplayPreset`, `LastDisplayViewport`, `DisplayRenderSize`, `bDisplayUpscaled`, `DisplayProbe`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `ReadDisplayPreset` | 19 | DisplayPreset, bDisplayUpscaled |  |  |
| `RefreshDisplayRenderScale` | 17 | LastDisplayViewport, DisplayRenderSize |  |  |
| `ApplyDisplaySettings` | 29 | LastDisplayViewport |  | bScripted(Run), SettingsTest(Qa) |
| `SetDisplayResolution` | 7 | DisplayPreset, bDisplayUpscaled |  |  |
| `SetDisplayWindowMode` | 3 |  |  |  |
| `ToggleDisplayFullscreen` | 7 |  |  |  |
| `CycleDisplayResolution` | 4 |  |  |  |
| `IsHdrAvailable` | 3 |  |  |  |
| `IsHdrEnabled` | 4 |  |  |  |
| `HdrPeakNits` | 4 |  |  |  |
| `HdrPaperWhiteIndex` | 5 |  |  |  |
| `ToggleHdr` | 22 |  |  |  |
| `SetHdrPaperWhite` | 10 |  |  |  |

## HUD の中身を毎フレーム作る、表示の切り替え、操作バーの自動非表示（FRaceHudDesk）

メンバー: `HudModel`, `HudActions`, `Hud`, `bShowRaceInfo`, `bShowRaceInfoDuringCleanView`, `bShowRaceHud`, `bCabinHudReleased`, `bControlsAutoHide`, `ControlsIdleSeconds`, `ControlsTickAt`, `bControlsEligiblePrev`, `ControlsLoggedState`, `ControlsLogPath`, `HudActivity`, `HudActivityWatcher`, `MapLinePts`, `MapMinX`, `MapMinZ`, `MapInvX`, `MapInvZ`, `bMapReady`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `CreateHud` | 40 | bControlsAutoHide, ControlsIdleSeconds, HudActivityWatcher |  | bScripted(Run) |
| `FillTower` | 92 |  |  | Recording(Playback), LeaderFinishFrame(Facts), TotalLaps(Run), FocusCar(Desk), FlagFrame(Facts), FlagLaps(Facts) |
| `UpdateHud` | 222 |  |  | bPaused(Playback), RaceAudio(GM), bFreeCam(FreeCam), bRaceRain(Run), DisplayPreset(Display), DisplayRenderSize(Display), bDisplayUpscaled(Display), Speed(Playback), Phase(Playback), PlaySeconds(Playback), bWaiting(Playback), Recording(Playback), BannerUntilTick(Playback), BannerText(Playback), InstantReplay(Replay), bFinishReviewClip(Replay), LeaderFinishFrame(Facts), YellowFlags(Field), GridShow(Grid), Incidents(IncidentLog), FocusCar(Desk), bHasAppliedShot(Desk), AppliedShot(Desk), TotalLaps(Run), LapSectorCount(Facts), LapSectorSfIdx(Facts), SectorEvents(Facts) |
| `UpdateBroadcastHud` | 122 |  |  | Phase(Playback), FlagFrame(Facts), bHasAppliedShot(Desk), AppliedShot(Desk), FocusCar(Desk), FinishReviewTime(Replay), bJumpedSinceDirector(Desk), bFinishReviewClip(Replay), FinishReviewWinner(Replay), FinishReviewMove(Replay), FinishReviewMover(Replay), Track(Venue), PitCompareView(Facts), InstantReplay(Replay), Recording(Playback) |
| `PlaybackBarVisible` | 3 |  |  | bCockpit(Cabin), bInspect(View), VenueOverview(View), bCockpitMouseCaptured(Cabin) |
| `ControlsShown` | 3 |  |  |  |
| `NoteHudActivity` | 3 |  |  |  |
| `SetControlsAutoHide` | 10 | bControlsAutoHide |  |  |
| `TickControlsAutoHide` | 31 | ControlsTickAt, bControlsEligiblePrev, ControlsLoggedState |  | bFreeCam(FreeCam), bPaused(Playback), bWaiting(Playback), Phase(Playback), SettingsPanel(Menu), StartMenu(Menu), StartMenuPrompt(Menu), PlaySeconds(Playback) |
| `BarAutoHideReport` | 6 |  |  | bPaused(Playback), bWaiting(Playback), SettingsPanel(Menu) |
| `ToggleRaceHud` | 14 | bShowRaceHud, bShowRaceInfoDuringCleanView, bCabinHudReleased |  | StartMenu(Menu), SettingsPanel(Menu), bCockpit(Cabin), bInspect(View), VenueOverview(View) |
| `ToggleBoard` | 9 | bShowRaceInfo, bShowRaceInfoDuringCleanView |  |  |
| `ToggleTower` | 3 |  |  |  |
| `ToggleHelp` | 8 |  |  | bCockpit(Cabin), bInspect(View), VenueOverview(View), SettingsPanel(Menu) |
| `KeyScreenshot` | 4 |  |  |  |

## 開始メニュー、設定画面の開閉、導入画面、読み込み表示、戻る確認（FRaceMenuFlow）

メンバー: `BroadcastIntro`, `BroadcastIntroPendingLaps`, `BroadcastIntroQueuedFrame`, `bGridPreviewShown`, `bForceBroadcastIntro`, `BroadcastIntroCapturePath`, `BroadcastIntroReportPath`, `SettingsPanel`, `bSettingsPriorPaused`, `bSettingsPriorCapture`, `bSettingsPriorCursor`, `StartMenu`, `bWaitingForRaceChoice`, `bRefocusStartMenu`, `PendingMenuLaps`, `StartMenuShownAt`, `StartMenuPrompt`, `bReturnToStartPending`, `bReturnPromptPriorPaused`, `bReturnPromptPriorCapture`, `bReturnPromptPriorCursor`, `LoadingOverlay`, `LoadingHoldFrames`, `LoadingShownFrames`, `bStartMenuCaptureRequested`, `bStartMenuTestInputSent`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `FocusStartMenu` | 14 |  |  |  |
| `FocusSettings` | 10 |  |  |  |
| `ToggleSettings` | 70 | bSettingsPriorPaused, bSettingsPriorCapture, bSettingsPriorCursor | bPaused(Playback) | bCockpitMouseCaptured(Cabin), DisplayPreset(Display), bDisplayUpscaled(Display), DisplayRenderSize(Display), RaceAudio(GM), BattlePip(Pip), bControlsAutoHide(HudDesk), CabinMotionStrength(Cabin) |
| `CloseSettings` | 20 | SettingsPanel | bPaused(Playback) | RaceAudio(GM), bCockpit(Cabin) |
| `TickStartMenu` | 102 | PendingMenuLaps, LoadingHoldFrames, bWaitingForRaceChoice, bRefocusStartMenu, StartMenuShownAt, bStartMenuCaptureRequested, bStartMenuTestInputSent | bGarage(Run), bFormulaRace(Run), bRoadRace(Run), bRaceRain(Run), bRaceContactDamage(Run) | bTestDrive(Run), DisplayPreset(Display), bDisplayUpscaled(Display), SettingsTest(Qa), StartMenuCapturePath(Qa), bCmdGarageMenuTest(Qa), StartMenuTestLaps(Qa), Worker(Playback), Recording(Playback), bStartMenuTestMouse(Qa), bStartMenuTestRain(Qa), bStartMenuTestDamage(Qa), bStartMenuTestFormula(Qa), bStartMenuTestRoad(Qa) |
| `ShowLoading` | 8 | LoadingShownFrames |  |  |
| `HideLoading` | 5 | LoadingOverlay |  |  |
| `RemoveStartMenu` | 7 | StartMenu |  |  |
| `QueueBroadcastIntro` | 17 | BroadcastIntroPendingLaps, BroadcastIntroQueuedFrame |  | StartMenuTestLaps(Qa), bRaceRain(Run), bFormulaRace(Run), bRoadRace(Run) |
| `TraceBroadcastIntro` | 10 |  |  | RaceAudio(GM), PlaySeconds(Playback) |
| `RemoveBroadcastIntro` | 6 | BroadcastIntroPendingLaps, BroadcastIntro |  |  |
| `OpenStartMenuPrompt` | 22 | bReturnPromptPriorPaused, bReturnPromptPriorCapture, bReturnPromptPriorCursor | bPaused(Playback) | Worker(Playback), Phase(Playback), bCockpitMouseCaptured(Cabin) |
| `CloseStartMenuPrompt` | 19 | StartMenuPrompt | bPaused(Playback) | bCockpit(Cabin) |
| `ChooseStartMenuReturn` | 5 | bReturnToStartPending |  |  |

## 車体・運転席・タイヤ跡・煙・雨・ピットの人を、再生の時刻に合わせる（FRaceField）

メンバー: `CarActors`, `CarTransforms`, `NumCarGroups`, `BrakeLockSmoke`, `RainStreaks`, `WetVisuals`, `GT3Effects`, `ClassMarks`, `RaceDust`, `CourseSmoke`, `HeatShimmer`, `LensDrops`, `YellowFlags`, `ImpactFx`, `GT3Cockpit`, `FormulaGrid`, `RoadGrid`, `GT3RearView`, `PitCrew`, `NextCoordSample`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `FindCarActors` | 22 | CarActors, CarTransforms, NumCarGroups |  |  |
| `ApplyLiveries` | 112 |  |  | bRaceRain(Run), HudModel(HudDesk) |
| `ApplyPlayback` | 161 | CarTransforms |  | Recording(Playback), GridShow(Grid), VenueFacilities(Venue), VenueWind(Venue), bFormulaRace(Run), bRoadRace(Run), bScripted(Run), bRoadPhotoIsolate(Garage), Director(Desk), VenueOverview(View), CgHeightM(Run) |
| `LogCoordSample` | 16 |  |  | Recording(Playback) |
| `PoseHash` | 16 |  |  |  |

## コース、会場、風、場内の画面（FRaceVenueStage）

メンバー: `Track`, `VenueScene`, `VenueFacilities`, `VenueWind`, `VenueScreens`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `SetupTrackAndRigs` | 229 |  | bVenueSight(View), RigS(View), RigLoc(View), LowRigLoc(View), SightMsTotal(View), SightMsMax(View), SightQueries(View), SightQueryRows(View), AppCam(GM), LapSectorBounds(Facts), LapSectorSfIdx(Facts), LapSectorCount(Facts), MapLinePts(HudDesk), bMapReady(HudDesk), MapMinX(HudDesk), MapMinZ(HudDesk), MapInvX(HudDesk), MapInvZ(HudDesk), PipCamActor(Pip), PipRT(Pip), PipCapture(Pip), bPipEnabled(Pip) | bRaceRain(Run), bCmdVenueWalls(Run), Seed(Run), bRoadRace(Run), TotalLaps(Run), PitCrew(Field), bFormulaRace(Run), Director(Desk), bRigSight(View), SightReportPath(View), Recording(Playback), GaragePhotoCamera(Garage) |
| `UpdateVenueScreens` | 57 |  |  | bUseDirector(Desk), AppCam(GM), Camera(GM), Recording(Playback) |

## スタート前のグリッドの場面（FRaceGridShow）

メンバー: `GridShow`, `GridShot`, `bGridOpening`, `GridLensFocal`, `GridLensFocus`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `WantsGridShow` | 9 |  |  | bGarage(Run), bTestDrive(Run), bUseDirector(Desk), Director(Desk), AppCam(GM), Track(Venue), BroadcastIntro(Menu), StartMenuTestLaps(Qa) |
| `BeginGridShow` | 6 | GridShow, GridShot, bGridOpening |  |  |
| `AdvanceGridShow` | 19 | GridShow |  | SettingsPanel(Menu), StartMenuPrompt(Menu) |
| `EndGridShow` | 6 | GridShow |  |  |
| `OpenRacePicture` | 13 | bGridOpening |  | AppCam(GM) |
| `GridShownCar` | 17 |  |  | Recording(Playback) |
| `UpdateGridCamera` | 27 | GridShot, GridLensFocal, GridLensFocus |  | AppCam(GM), Recording(Playback), CarTransforms(Field), Track(Venue) |

## シリーズの得点と保存（FRaceSeriesDesk）

メンバー: `Series`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `SeriesChosen` | 5 |  |  |  |
| `ChooseSeries` | 5 |  |  |  |
| `RestartSeries` | 3 |  |  |  |
| `SeriesProgress` | 12 |  |  |  |
| `BeginSeriesRace` | 20 | Series |  | bGarage(Run), bTestDrive(Run), TotalLaps(Run), Seed(Run) |
| `ReadSeriesOrder` | 24 |  |  | Recording(Playback), TotalLaps(Run) |
| `UpdateSeries` | 12 |  |  | LeaderFinishFrame(Facts), RaceAudio(GM) |
| `LeaveSeries` | 8 |  |  | Recording(Playback), LeaderFinishFrame(Facts), Track(Venue), bUseDirector(Desk) |
| `SaveSeries` | 13 |  |  | Recording(Playback), PassCache(Playback), IncidentNotes(IncidentLog) |
| `UpdateSeriesHud` | 23 |  |  | GridShow(Grid), InstantReplay(Replay) |

## スクリプト、自己テスト、メニューと設定の試験（FRaceSpectatorQa）

メンバー: `Script`, `ScriptPos`, `ScriptWaitUntil`, `PendingRelease`, `bShiftHeld`, `SettingsTest`, `SettingsTestReport`, `SettingsTestCapture`, `SettingsTestOpenedAt`, `SettingsTestFinishedAt`, `SettingsTestExit`, `StartMenuTestLaps`, `bStartMenuTestMouse`, `bStartMenuTestRain`, `bStartMenuTestDamage`, `bStartMenuTestFormula`, `bStartMenuTestRoad`, `StartMenuReportPath`, `StartMenuCapturePath`, `StartMenuHudCapturePath`, `StartMenuHudCaptureAt`, `bMenuRoundTripFirst`, `bCmdGarageMenuTest`, `bCmdRenderOffscreen`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `RunScript` | 396 | ScriptWaitUntil, PendingRelease, bShiftHeld, ScriptPos | VenueOverview(View), GridShow(Grid), GaragePhotoCamera(Garage), GarageYaw(Garage), GaragePitch(Garage), GarageDist(Garage), GarageQaFocal(Garage), bGarageQaFocal(Garage), GarageQaFocus(Garage), bGarageQaFocus(Garage), bGarageAuto(Garage), GarageView(Garage), FrameMs(Reports), GameMs(Reports), RenderMs(Reports), GpuMs(Reports), PlaybackTiming(Reports) | Phase(Playback), Recording(Playback), Worker(Playback), PlaySeconds(Playback), bPaused(Playback), PitCrew(Field), LeaderFinishFrame(Facts), AppCam(GM), bGarage(Run), Hud(HudDesk), bCockpitMouseCaptured(Cabin), HudActions(HudDesk), DisplayPreset(Display), DisplayRenderSize(Display), bDisplayUpscaled(Display), DisplayProbe(Display), RaceAudio(GM), bCockpit(Cabin), CabinYaw(Cabin), CabinPitch(Cabin), CabinMotionNow(Cabin), CabinMotionAngle(Cabin), CabinMotionStrength(Cabin), GT3RearView(Field), HudModel(HudDesk), SettingsPanel(Menu), CmdGT3ReportPath(Reports), GT3Effects(Field), GarageSlots(Garage), GarageIndex(Garage), CarTransforms(Field) |
| `SettingsReport` | 10 |  |  | SettingsPanel(Menu), bPaused(Playback), bCockpitMouseCaptured(Cabin), DisplayPreset(Display), bDisplayUpscaled(Display), RaceAudio(GM) |
| `TickSettingsTest` | 31 | SettingsTestFinishedAt, SettingsTestExit, SettingsTestOpenedAt |  | SettingsPanel(Menu), StartMenu(Menu), DisplayPreset(Display), bDisplayUpscaled(Display), RaceAudio(GM) |
| `ReportStartMenuTest` | 85 | StartMenuTestLaps | Phase(Playback) | Recording(Playback), bRoadRace(Run), TotalLaps(Run), Hud(HudDesk), StartMenu(Menu), Worker(Playback), bFormulaRace(Run), FormulaGrid(Field), RoadGrid(Field), HudModel(HudDesk), bRaceRain(Run), bRaceContactDamage(Run), HudActions(HudDesk), bPaused(Playback), StartMenuPrompt(Menu), bReturnToStartPending(Menu), RaceAudio(GM) |

## 計測と報告のファイル（FRaceReports）

メンバー: `TimingReportPath`, `PlaybackTiming`, `bCollectFrameStats`, `FrameMs`, `GameMs`, `RenderMs`, `GpuMs`, `PlayWallStart`, `CmdRaceReportPath`, `CmdGT3ReportPath`

| メソッド | 行 | 自分の状態を書く | 他の状態を書く | 他の状態を読む |
|---|---|---|---|---|
| `FinishRun` | 271 |  | Phase(Playback) | RaceAudio(GM), RunSeconds(Run), Recording(Playback), Worker(Playback), PlaySeconds(Playback), StarvedFrames(Playback), TotalLaps(Run), GT3Effects(Field), WetVisuals(Field), RaceDust(Field), CourseSmoke(Field), GT3Cockpit(Field), CarTransforms(Field), BrakeLockSmoke(Field), Track(Venue), PitCrew(Field), YellowFlags(Field), LeaderFinishFrame(Facts), BattlePip(Pip), ImpactFx(Field), InstantReplayReportPath(Replay), InstantReplay(Replay), InstantReplaySamples(Replay), LiveCameraReportPath(View), LiveCameraReportRows(View), BroadcastReportPath(Desk), BroadcastReportRows(Desk), SightReportPath(View), SightReportRows(View), SightQueries(View), SightMsTotal(View), SightMsMax(View), SightQueryRows(View), bUseDirector(Desk), PassSeen(Desk), DirPasses(Playback), AirByCar(Desk), IncidentSeen(Desk), Incidents(IncidentLog), RefReadyT(IncidentLog), AirRace(Desk), AirBattleAvail(Desk), AirBattle(Desk), AirLeader(Desk), AirOnboard(Desk), AirPingPong(Desk), AirShots(Desk), AirShotSum(Desk), AirWide(Desk), AirWideEarly(Desk), CutsCounted(Desk), CutsShort(Desk), ShortestCutShot(Desk), LongestShot(Desk), FlagFrame(Facts) |


# 設計の約束（第2段: UE アプリの整理）

- 対象: `ue/Source/RaceSpectator`（`RaceAudio.cpp/.h` と `crates/**` を除く）
- 基準: `a46ed8dc`。材料: [00-inventory.md](00-inventory.md)、[gamemode-map.md](gamemode-map.md)、[options.md](options.md)
- 目的: 見た目・音・レースの結果・キー操作・保存するファイルを**変えずに**、1 つの役割を 1 つの部品に置く。

## 1. 部品の形

部品は、GameMode が**値で持つ普通の C++ クラス**にする（`FRaceXxx`、ファイルは `RaceXxx.h/.cpp`）。

```cpp
class FRacePart                     // RacePart.h。全部の部品の土台
{
protected:
    explicit FRacePart(ARaceSpectatorGameMode& InHost) : Host(InHost) {}
    UWorld* GetWorld() const;
    ARaceSpectatorGameMode& Host;   // 兄弟の部品と、GameMode の窓口（下の 4）へ行く道
};
```

ActorComponent や WorldSubsystem にしない理由:
- 作る時と消える時が、いまの GameMode のメンバーと同じになる（`BeginPlay` の前に在り、`EndPlay` で今と同じ順に片付ける）。レベルを読み直すたびに新しくなる今の動きも同じ。
- 自分の Tick を持てない形なので、毎フレームの順番が GameMode の `Tick` の 1 か所にしか書けない。
- 今のメンバーは UObject のゼロ埋めされた場所に置かれている。初期値の書かれていない配列がそれに頼っているので、置き場所を変えない（ヒープに出すと値が変わりうる）。

UObject の持ち方: 強い参照（`UPROPERTY`）は `Camera` と `AppCam` の 2 つだけで、GameMode に残す。部品は `TWeakObjectPtr` か、レベルが持つアクターへの参照だけを持つ（今と同じ）。部品のクラスに `UPROPERTY` は置けないので、強い参照が要る物を足すときは GameMode に置く。

## 2. 部品と責任、向き

数字の小さい段が下。**部品が読んだり呼んだりしてよいのは、自分より下の段の部品だけ**。同じ段どうしは触らない。

| 段 | 部品 | 責任 |
|---|---|---|
| 0 | `Run` FRaceRunConfig | このレースの条件（クラス、周回、雨、種、時間、台本・試験で動かすか）。始める時に決めたら、あとは読むだけ |
| 0 | `Reports` FRaceReports | 計測と報告の材料の入れ物（書き出し先の名前と、たまった行） |
| 0 | `Screen` FRaceScreen | 画面に出ている部品（HUD・メニュー・設定・確認・導入・読み込み）と HUD の中身の入れ物 |
| 1 | `Playback` FRacePlayback | 記録とワーカーの持ち主、再生の時計（レース前の時間を含む）、速さ、一時停止、追い抜きの一覧 |
| 1 | `Venue` FRaceVenueStage | コースの形、会場、風、場内の画面の板 |
| 2 | `Field` FRaceField | 車体・運転席・タイヤ跡・煙・雨・ピットの人を、再生の時刻に合わせる |
| 3 | `Facts` FRaceFacts | 旗・ゴール順・周回とセクターの時間（記録から読むだけ） |
| 4 | `IncidentLog` FRaceIncidentLog | コース外・停止・接触・黄旗の記録 |
| 5 | `Cabin` FRaceCabinView | 運転席の視点とマウスの取り込み |
| 5 | `FreeCam` FRaceFreeCamera | 自由視点 |
| 5 | `Pip` FRacePipWindow | 小窓（P キー）とバトル小窓 |
| 5 | `Drive` FRaceTestDrive | 試乗の入力 |
| 6 | `View` FRaceCameraRig | 中継・ヘリ・固定・検分のカメラの位置と向き、見通しのための持ち上げ |
| 7 | `Garage` FRaceGarageRoom | ガレージ、スタジオ、試乗の追いかけカメラ |
| 8 | `Desk` FRaceDirectorDesk | ディレクターへの材料、カットの決定、放送時間の集計 |
| 9 | `Replay` FRaceReplayDesk | リプレイとゴール後の振り返り |
| 9 | `Grid` FRaceGridShow | スタート前のグリッドの場面 |
| 10 | `Display` FRaceDisplayControl | 解像度・ウィンドウ・HDR |
| 10 | `SeriesDesk` FRaceSeriesDesk | シリーズの得点と保存 |
| 11 | `HudDesk` FRaceHudDesk | HUD の中身を毎フレーム作る。操作バーの自動非表示。場内の画面に出す中身 |
| 12 | `Menu` FRaceMenuFlow | 開始メニュー、設定画面の開閉、導入画面、読み込み表示、戻る確認 |
| 13 | `Controls` FRaceControls | 見る人の操作のうち、いくつもの部品にまたがるもの |
| 14 | `Summary` FRaceRunSummary | 終わりのまとめ: ダイジェスト、速さ、各部品の報告の書き出し |
| 15 | `Qa` FRaceSpectatorQa | スクリプト、自己テスト、メニューと設定の試験 |
| 16 | `Startup` FRaceStartup | レースの準備の順番 |
| 17 | `GM` ARaceSpectatorGameMode | 部品を作り、決まった順で呼ぶ。GC に見せる参照 |

今のコードでこの向きに逆らう所と、ほどき方（全部。これ以外に見つかったら、ここに足してから直す）:

| 今 | ほどき方 |
|---|---|
| `RefreshPasses` と `ScanIncidents` が、`Desk` の「見えたか」の配列の長さをのばす | `Desk` が、使う直前（`TrackPassVisibility`・`AccumulateAir`）とまとめの前に、自分でのばす。足す値は 0 なので同じ結果になる |
| `SetupTrackAndRigs` が 7 つの部品の中身を作る | 役割ごとに分け、`Startup` が今と同じ順に呼ぶ |
| `ApplyPlayback` が写真用にディレクターの車を見る。`GarageHides` をガレージに聞く | 車の番号を引数で渡す。見せる車は `Field` が持ち、ガレージが選んだときに書いてもらう関数を呼ぶ |
| `AimCamera` がディレクターのショットを読み、途中でガレージのカメラを呼ぶ | ショットは引数。「構図を決める」「画面に出す」の 2 つに分け、間のガレージは `Desk` が呼ぶ |
| 小窓（P キー）がディレクターとカメラの状態を読む | 出してよいかと、映す車を引数で渡す |
| 試乗の始まりでガレージがディレクターを手動にする | 呼んだ側（再生の始まり）が、その直後に手動にする |
| 開始メニューがレースを始める・試験を進める | メニューは結果を返し、GameMode がその場で続きを呼ぶ（1 フレームも遅らせない） |
| 設定画面が音の切り替えを `Controls` に頼む | `RaceAudio` を直接呼ぶ（今の `Toggle…` は 1 行だけの取り次ぎ） |
| HUD のボタンが操作を呼ぶ | ボタンの割り当て（`CreateHud`）を `Controls` に置く。HUD を作る前に全部入れる |
| 車輪の再生の状態が、ファイルの中の全体の表にある | `Field` の持ち物にする |

`SelectCar`・`KeyDigit` は `Desk` に置く（番号を打って選ぶ処理は、ディレクターを進める前に終わっていないと、カットが 1 フレーム遅れるため）。

GameMode の窓口（どの段からも使ってよいもの）は次だけ: `GetWorld()`、`Camera`、`AppCam`、`RaceAudio`、`Fail()`。`Fail()` は導入の画面を片付けてから終わるので、下の部品から呼ぶと上の `Menu` まで届く。これは「続けられないので終わる」ときだけの、わざと残す例外。`RaceAudio` は音の作業中で形を変えられないので GameMode の値のまま置く。

ヘッダの向き: 部品のヘッダは、GameMode のヘッダもほかの部品のヘッダも include しない。`.cpp` は `RaceSpectatorGameMode.h` を include する。部品は写せない（コピー禁止）。GameMode では `FRaceField Field{*this};` のように、その場の初期値で作る。

## 3. 状態の持ち主と、読み書きしてよい部品

持ち物の正本はこの表（[gamemode-map.md](gamemode-map.md) は第0段で見た「今」の地図で、違う所はこちらが正しい）。

| 部品 | 持つ状態 |
|---|---|
| `Run` | `bFormulaRace`, `bRoadRace`, `bRaceRain`, `bRaceContactDamage`, `RunSeconds`, `PrerollSeconds`, `Seed`, `TotalLaps`, `bGarage`, `bTestDrive`, `DriveSlot`, `bNoHud`, `bScripted`, `bCmdVenueWalls`, `CgHeightM`, `GaragePhotoCamera`, `bRoadPhotoIsolate`, `VenueOverview`, `StartMenuTestLaps`, `GarageStartIndex`, `bUseDirector`, `SettingsTest`, `bCmdRenderOffscreen` |
| `Reports` | `TimingReportPath`, `PlaybackTiming`, `bCollectFrameStats`, `FrameMs`, `GameMs`, `RenderMs`, `GpuMs`, `PlayWallStart`, `CmdRaceReportPath`, `CmdGT3ReportPath`, `LiveCameraReportPath`, `LiveCameraReportRows`, `LiveCameraSamples`, `SightReportPath`, `SightReportRows`, `SightQueryRows`, `SightMsTotal`, `SightMsMax`, `SightQueries`, `BroadcastReportPath`, `BroadcastReportRows`, `InstantReplayReportPath`, `InstantReplaySamples`, `PitCompareReport`, `FinishReviewReport`, `BroadcastIntroCapturePath`, `BroadcastIntroReportPath`, `ControlsLogPath`, `LastFrameWall` |
| `Screen` | `HudModel`, `Hud`, `bShowRaceHud`, `bCabinHudReleased`, `SettingsPanel`, `StartMenu`, `StartMenuPrompt`, `BroadcastIntro`, `GarageOverlay`, `LoadingOverlay`, `bShowRaceInfo` |
| `Playback` | `Recording`, `Worker`, `FfiDllHandle`, `Phase`, `PlaySeconds`, `bPaused`, `Speed`, `bWaiting`, `PassCache`, `DirPasses`, `BannerUntilTick`, `BannerText`, `StarvedFrames`, `GridShow` |
| `Venue` | `Track`, `VenueScene`, `VenueFacilities`, `VenueWind`, `VenueScreens`, `bVenueSight` |
| `Field` | `CarActors`, `CarTransforms`, `NumCarGroups`, `BrakeLockSmoke`, `RainStreaks`, `WetVisuals`, `GT3Effects`, `ClassMarks`, `RaceDust`, `CourseSmoke`, `HeatShimmer`, `LensDrops`, `YellowFlags`, `ImpactFx`, `GT3Cockpit`, `FormulaGrid`, `RoadGrid`, `GT3RearView`, `PitCrew`, `NextCoordSample`, `Wheels`, `OnlyCar` |
| `Facts` | `LeaderFinishFrame`, `FlagFrame`, `FlagLaps`, `LapsAtFinish`, `ScannedFrames`, `LapHist`, `SectorEvents`, `LapScanFrame`, `PrevLastLap`, `bPrevLapInit`, `LapSectorBounds`, `LapSectorSfIdx`, `LapSectorCount`, `SecU`, `SecPrevRaw`, `SecNextBoundU`, `SecNextIdx`, `SecCur`, `SecBoundFrame`, `SecInit`, `SecHonest`, `PitComparison`, `PitCompareView`, `LastPitCompareKey` |
| `IncidentLog` | `Incidents`, `IncidentScanned`, `GreenT`, `OffRun`, `LastIncident`, `IncidentOpen`, `IncidentNotes`, `IncidentNoted`, `ContactNoted`, `YellowNoted`, `YellowScratch`, `LastRunState`, `SlowRun`, `RefLastBin`, `RefBinM`, `RefBins`, `RefBinsReady`, `RefReadyT` |
| `Cabin` | `bCockpit`, `bCabinCameraCutPending`, `LastCabinCameraCar`, `CabinYaw`, `CabinPitch`, `CabinMotionStrength`, `CabinMotionNow`, `CabinMotionAngle`, `bCockpitMouseCaptured`, `CaptureStartedAt` |
| `FreeCam` | `bFreeCam`, `FreeLoc`, `FreeRot` |
| `Pip` | `bPipEnabled`, `PipCamActor`, `PipCapture`, `PipRT`, `PipLastFrame`, `PipLastCapture`, `PipLastCar`, `BattlePip` |
| `Drive` | `DriveInput`, `bDriveAuto`, `bCmdDriveInput`, `CmdDriveInput`, `bCmdDriveLog` |
| `View` | `CamLoc`, `CamRot`, `CamFocal`, `CameraRot`, `CameraHomeRot`, `CameraHomeFocal`, `bViewTargetSet`, `HeliPhase`, `bInspect`, `InspectAngle`, `ExposureBias`, `VenueBaseEye`, `VenueCameraLift`, `bVenueBaseEye`, `bRigSight`, `RigLoc`, `LowRigLoc`, `RigS`, `BroadcastEye`, `RoadEnvelopeCache`, `BroadcastSightLift`, `BroadcastAim`, `BroadcastStartFocal`, `StableCameraOperator`, `bLiveCameraCut` |
| `Garage` | `GarageSlots`, `GarageIndex`, `GarageYaw`, `GaragePitch`, `GarageDist`, `GarageQaFocus`, `GarageQaFocal`, `bGarageQaFocus`, `bGarageQaFocal`, `bGarageQaPitch`, `bGarageQaDistance`, `GarageIdleUntil`, `bGarageAuto`, `GaragePaintChoices`, `GarageOriginalPaint`, `ChaseFlat`, `bChaseInit`, `GarageReloadOptions`, `GarageView`, `GarageSeatYaw`, `GarageSeatPitch`, `bGarageStudio`, `StudioRoom`, `StudioMuted`, `StudioHiddenScenery` |
| `Desk` | `Director`, `DirectorStepped`, `OnAirRingSize`, `OnAirRing`, `NewestOnAir`, `FocusCar`, `AppliedShot`, `bHasAppliedShot`, `bJumpedSinceDirector`, `DigitBuffer`, `DigitDeadline`, `CutsCounted`, `CutsShort`, `ShortestCutShot`, `LongestShot`, `PassSeen`, `AirRace`, `AirBattleAvail`, `AirBattle`, `AirLeader`, `AirOnboard`, `AirShotSum`, `AirShots`, `AirPingPong`, `AirWide`, `AirWideEarly`, `AirByCar`, `AirStoryEnd`, `AirCarEnd`, `IncidentSeen`, `BroadcastReportNext`, `LastPitSpokenKey` |
| `Replay` | `FinishReviewWinner`, `FinishReviewMover`, `FinishReviewMove`, `FinishReviewTime`, `bFinishReviewShown`, `bFinishReviewClip`, `InstantReplay`, `bInstantReplayEnabled`, `bReplayHold`, `InstantReplayLive`, `InstantReplayLeader`, `InstantReplayBroke`, `bIncidentReplay`, `ReplayIncidents`, `ReplayNoteAt`, `InstantReplayEye`, `InstantReplayRotation`, `InstantReplayFocal`, `InstantReplayNextSample` |
| `Grid` | `GridShot`, `bGridOpening`, `GridLensFocal`, `GridLensFocus` |
| `Display` | `DisplayPreset`, `LastDisplayViewport`, `DisplayRenderSize`, `bDisplayUpscaled`, `DisplayProbe` |
| `SeriesDesk` | `Series` |
| `HudDesk` | `HudActions`, `bShowRaceInfoDuringCleanView`, `bControlsAutoHide`, `ControlsIdleSeconds`, `ControlsTickAt`, `bControlsEligiblePrev`, `ControlsLoggedState`, `HudActivity`, `HudActivityWatcher`, `MapLinePts`, `MapMinX`, `MapMinZ`, `MapInvX`, `MapInvZ`, `bMapReady` |
| `Menu` | `BroadcastIntroPendingLaps`, `BroadcastIntroQueuedFrame`, `bGridPreviewShown`, `bForceBroadcastIntro`, `bSettingsPriorPaused`, `bSettingsPriorCapture`, `bSettingsPriorCursor`, `bWaitingForRaceChoice`, `bRefocusStartMenu`, `PendingMenuLaps`, `StartMenuShownAt`, `bReturnToStartPending`, `bReturnPromptPriorPaused`, `bReturnPromptPriorCapture`, `bReturnPromptPriorCursor`, `LoadingHoldFrames`, `LoadingShownFrames`, `bStartMenuCaptureRequested`, `bStartMenuTestInputSent` |
| `Controls` | （なし） |
| `Qa` | `Script`, `ScriptPos`, `ScriptWaitUntil`, `PendingRelease`, `bShiftHeld`, `SettingsTestReport`, `SettingsTestCapture`, `SettingsTestOpenedAt`, `SettingsTestFinishedAt`, `SettingsTestExit`, `bStartMenuTestMouse`, `bStartMenuTestRain`, `bStartMenuTestDamage`, `bStartMenuTestFormula`, `bStartMenuTestRoad`, `StartMenuReportPath`, `StartMenuCapturePath`, `StartMenuHudCapturePath`, `StartMenuHudCaptureAt`, `bMenuRoundTripFirst`, `bCmdGarageMenuTest` |
| `Summary` | （なし） |
| `Startup` | `bCmdRaceReport`, `bCmdSeconds`, `CmdSecondsValue` |
| `GM` | `Camera`, `AppCam`, `RaceAudio` |

- 書いてよいのは**持ち主だけ**。ほかの部品は、持ち主の関数を呼んで頼む。
- 決めておく例外: (0) `View` が `AppCam` を作る（窓口に置く参照を、使う所が最初に作る 1 件だけ）。(1) `Startup` は始める前に 1 回だけ中身を入れる。(2) `Qa` は試験のために状態を作る。(3) 入れ物の部品 `Screen`・`Reports`・`Run` は、下の表の部品が書く。

| 入れ物 | 書く部品 |
|---|---|
| `Screen.HudModel` | `HudDesk`（毎フレーム）、`Pip`（小窓の絵）、`Cabin`（運転席の 2 つの印）、`Field`（車の色。始めるときだけ） |
| `Screen` のウィジェット | `Menu`（メニュー・設定・確認・導入・読み込み）、`Garage`（ガレージの重ね表示）、`Controls`（HUD を作る） |
| `Screen` の見せる印 | `HudDesk`、`Garage`（始まりに消す） |
| `Reports` | 計る部品が自分の行を足す。書き出すのは `Summary` だけ |
| `Run` | 始まる前の `Menu`（クラス・雨・接触・ガレージの選び）、`Startup`、`Qa`（固定視点の名前） |

- 読んでよいのは、上の段の部品。
- `tools/check_ue_structure.py`（第3段）が、段の表と「書いてよい部品」の表を持ち、ソース（ヘッダの中の関数と、ファイルの中の全体の変数も含む）を調べて、反したら落とす。

## 4. 毎フレームの順番（今と同じ）

これが `Tick` の唯一の表。移したあとも、この順番と、途中で抜ける条件を変えない。

| 順 | すること | 抜ける条件 |
|---|---|---|
| 1 | ガレージの読み込み表示を出す・消す | |
| 2 | ガレージの読み直しの頼みがあれば、表示を 3 フレーム見せてからレベルを開く | 頼みがある間はここで終わる |
| 3 | 開始メニューへ戻る頼みがあれば、レベルを開く | 頼みがあればここで終わる |
| 4 | 画面の大きさに合わせて描画の倍率を直す | |
| 5 | 開始メニューを進める | メニューの間はここで終わる |
| 6 | 導入の画面が出ているとき: 1 回描かれた**か、次のフレームが始まった**ら、レースを準備する（`Startup`）。最小化した窓で永久に待たないため | どちらもまだなら終わる |
| 7 | 終わっている・ワーカーが無い・ワーカーの失敗 | 終わる |
| 8 | 最初の 1 回: 視点のアクターを決める | |
| 9 | 最初の 1 回: HUD を作りキーを割り当てる。操作バーの自動非表示 | |
| 10 | 運転席のマウスの取り込みが外れていたら戻す | |
| 11 | メニューの試験の報告（`Qa`） | 報告したら終わる |
| 12 | 助走の間: 導入の画面を進め、記録が足りたら再生を始める（下の「再生の始まり」） | 助走の間は終わる |
| 13 | フレームの時間を記録（`Reports`） | |
| 14 | 再生の時計を進め、計算の先端で止める。レース前の場面がここで終わると、時計が進む**前に** `EndGridShow` → `OpenRacePicture` → `UpdateDirector(0)` とカットの印まで済ませる。試乗は先端に合わせ、入力を送る | |
| 15 | 追い抜き → 旗 → 周回 → 出来事 を記録から読む | |
| 16 | 計測: Scan | |
| 17 | ピットの比べ（8 周のとき） | |
| 18 | リプレイの出入り。変わったらカットの印と音の切り替え | |
| 19 | 車と見た目を絵の時刻に合わせる（`Field`） | |
| 20 | 計測: Parts | |
| 21 | カメラを 1 つだけ動かす（ディレクターの中でバトルの小窓も更新する）: 自由視点／レース前の場面／ディレクター（＋リプレイのねらい）／固定 | |
| 22 | 小窓の絵 | |
| 23 | カメラの報告（`Reports`）、計測: Director | |
| 24 | 効果: 排気の熱 → 土ぼこり → 煙 → かげろう → 雨（レンズ、路面、筋、車の水）→ ブレーキの煙 → 黄旗 → 赤いブレーキ | |
| 25 | 場内の画面。計測: Effects | |
| 26 | 音: 放送の材料 → シリーズ → リプレイ → 更新 → レース前の声 → 画面との合い方の記録。計測: Audio | |
| 27 | ピットの比べの報告と、声の合図 | |
| 28 | HUD。計測: HUD | |
| 29 | 台本を進める（`Qa`）、または決めた時間で終える（`Reports`） | |

再生の始まり（12 の中。この順番を変えない）: 1 段階と時計を決める → 2 ガレージなら `GarageBegin`、その車が落ち着いた時刻に合わせる → 3 `ApplyPlayback`（最初の絵） → 4 写真用ならスタジオ → 5 レース前の場面を見せるなら `BeginGridShow` と `UpdateGridCamera`（**導入の画面がまだ在ることを見て決める**） → 6 導入の画面があるとき: レース前の場面をしないなら `UpdateDirector(0)`、HUD とキー、導入の画面を消す → 7 メニューの試験。

片付け（`EndPlay`。この順番を変えない）: シリーズの保存 → スタジオの影の設定 → 鏡 → バトルの小窓 → 戻る確認 → 設定画面 → 音 → ピットの人 → ガレージの重ね表示 → 読み込み → 車輪の状態 → メニュー → 導入 → HUD → 入力の見張り → ワーカーを止めて待つ → ワーカー → 記録。

## 5. 起動オプションの登録表（2a）

`SimAppOptionTable.inl` に 1 行 1 オプション。読むのは起動時の 1 回だけで、`FCommandLine` と `FParse` を使ってよいファイルは `SimAppOptions.cpp` だけ（`RaceAudio.*` は音の作業が入るまで今のまま。表には種類 `AUDIO` で載せ、二重に読むことはしない）。

```
//            メンバー    型       名前（値は後ろの = まで）  分類      既定    入れた日        消してよい条件  説明
SIMAPP_SWITCH(bNoRigSight,          "SimAppNoRigSight",       Revert,           "2026-12-19",   "…",            "…")
SIMAPP_VALUE (BarIdle,    double,   "SimAppBarIdle=",         Product,  "4",    "2026-12-19",   "",             "…")
SIMAPP_LINE  (Script,               "SimAppScript=",          Check,    "なし", "2026-12-08",   "",             "…")
```

- `SIMAPP_SWITCH` は `FParse::Param`、`SIMAPP_VALUE` は `FParse::Value`（文字列はコンマで止まる）、`SIMAPP_LINE` は**コンマで止めない**文字列（`-SimAppScript=`、`-SimAppGaragePhoto=`）。今の読み方と 1 つずつ同じ。
- 分類は 5 つ: 製品の設定 `Product`、機能を切る `Off`、前の動きに戻す `Revert`、検証 `Check`、その他 `Other`。`Revert` は「消してよい条件」が空だと検査で落ちる。
- 「既定」は説明のための文字で、動きには使わない。渡されなかったときの値は、今と同じく使う場所の変数が持つ。
- 値の型は `TSimAppValue<T>`。渡されなかったことが分かり、`Read(Var)` は渡されたときだけ書く（`FParse::Value` と同じ）。範囲の制限は、今ある場所と順番のまま残す。
- 名前・意味・既定値は 1 つも変えない。同じ名前を別の意味で読む所は無かった。
- `docs/simapp-options.md` は表から `tools/list_simapp_options.py` が作る。

設定画面も同じ表から作る。画面に出す行は `SIMAPP_PANEL_*` で、まとまり・名前・値・余白・保存先（今の ini の項目名）を書く。今ある設定で、起動オプションと保存した値の両方があるときは、今と同じく**起動オプションが勝つ**。

画面に項目を増やすときの決まり（既定では何も増やさない）:
- 出せるのは `Product` だけ。検査が落とす。
- 保存すると画面そのものが開けなくなるものは出せない: 開始メニューを飛ばす（`-SimAppFormula`、`-SimAppRoad`、`-SimAppLaps=`、`-SimAppGarage=` など、`BeginPlay` の `bAutomation` に入るもの）と、HUD とキーを作らない `-SimAppNoHud`。検査がこの一覧を持って落とす。
- スイッチを画面で「入」にして保存したあと、起動時だけ切りたいときは `-SimAppXxx=0` と書く。画面に出したスイッチだけの決まりで、ほかのスイッチの読み方は変えない。

## 6. Shipping から外すもの

`RACE_QA_TOOLS`（Shipping で 0、ほかで 1）で囲む。外すのは、Shipping で使う手順が無いと確かめた 2 つだけ: `-SimAppDebugVenue`、`-SimAppRoadBounds`。ほかの検証用オプションは、`course_vfx/scenes.py`・`perf/bench.py`・`qa_*.ps1` などが Shipping で使うので残す。
外したものが Shipping に渡されたら、`Saved/IgnoredOptions.txt` に 1 行書く（Shipping は `UE_LOG` が消えるため）。

## 7. 変えないもの

- `crates/**`、FFI の形、シミュレーションへの入力。アプリは記録を読むだけで、書き戻さない。
- 起動オプションの名前と意味、設定ファイルの項目名、報告ファイルの列、ログの行の文字。
- `DefaultEngine.ini`・`DefaultGame.ini`、素材、`RaceAudio.*`。
- 乱数の種と、その使い方。浮動小数点の計算の順番（移すときに式をまとめ直さない）。

## 8. 進め方

1. **移すだけ**のコミット: 所有の表からスクリプトで名前を書き換え、1 部品ずつ移す。式・条件・順番は変えない。
2. **変える**コミット: 逆向きの組をほどく、長い関数を分ける、同じ条件を 1 つにする。1 種類ずつ。
3. 純粋な計算の切り出し（2e）は最後。期待値は、切り出す前のコードで出した値。

まとめる条件: 青山リングの判定（12 か所。`RaceAudio` の 1 か所は残す）、小窓の絵を撮る部品の作り方（3）、8 周の特例（3）、ガレージでパネルが開いているか（3）、車とフレームの番号の範囲（3）。

目標: GameMode.cpp 1,500 行以下、`Tick` 100 行以下、関数 150 行以下。

## 9. 確かめ方

部品ごとに: Development と Shipping のビルド（新しい警告なし）、S1〜S4 のダイジェスト、自己テスト 16 種、画面の一式とキー操作、晴れの固定視点 6 か所、オプションの検査、CI の Python の検査。

1 部品あたりの時間を短くするため、次のまとめ方をする。どれも基準の版で元のやり方と並べて走らせ、同じ値・同じ判定になることを見てから使った（証拠は [03b-faster-checks.md](03b-faster-checks.md)）。
- C++ だけの変更なので、クックはやり直さず、exe だけを差し替えたパッケージで確かめる。段の終わりに全部作り直したパッケージと比べる。
- 画像は 1 回の起動でまとめて撮る（`tools/diagnostics/visual_check/`）。基準も同じ撮り方で 3 組撮り直した。
- 絵の要らない自己テスト 8 種は `-nullrhi`。基準も同じ条件で 2 回取った。
- 音は S1・S4 の 60 秒を固定の刻みで録ると基準の 2 回が全サンプル同じなので、完全一致で比べる。音の順番に触る部品だけで行う。
- 移すだけで、画面・自己テストに出る処理に触らないもの（s01、s03 など）は、ダイジェストとカメラの記録だけ。

ダイジェストはレースの計算、固定視点は止まった絵しか見ないので、「1 フレーム遅れたカット」や「レース前の場面が出ない」を見逃す。そのため `tools/diagnostics/visual_check/app_checks.py flow`（Development 版）を足し、部品ごとに基準と比べる:
- カメラの記録（`-SimAppLiveCameraReport`、`-SimAppBroadcastReport`、`-SimAppInstantReplayReport`）を、時間の刻みを固定して取る。基準の 2 回が同じなら 1 文字も違わないこと。違うなら、カットの列（種類・櫓・車・始まった時刻）を基準の揺れの範囲で比べる。
- 導入の画面とレース前の場面を出す 1 回と、途中で飛ばす 1 回。
- `Desk`・`Replay`・音の順番に触ったあとは、S1 の録音も比べる。

段の終わりに: Shipping のビルドと大きさ、全部の画像、S1〜S5 の速さ、起動、音。合格の線は [01-baseline.md](01-baseline.md) の 1。

ダイジェストが変わったら、そのコミットを戻し、原因を書いて止まる。

## 10. 点検の記録

2026-12-26、別の Opus による点検: **APPROVED WITH NOTES**。必須の指摘 5 つ（状態の表が無い、Tick の表の 3 行のずれ、逆向きになる割り当て、オプションの型の不足、見逃す間違い）は全部採用し、この文書を直した。採らなかった指摘は無い。

## 11. 決めたあとに直した所

| 直した所 | 理由 |
|---|---|
| `Summary` を 14、`Qa` を 15、`Startup` を 16、GameMode を 17 段に | 自己テストが終わりのまとめを呼ぶため。同じ段どうしは触らない決まりに合わせた |
| `LastFrameWall` は `Reports`、`LastPitSpokenKey` は `Desk`、`Wheels`・`OnlyCar` は `Field` | 書く部品が 1 つになる場所へ |
| 小窓の絵を撮る部品の作り方は 2 か所でなく 3 か所 | 後方の画面も同じ形だった |

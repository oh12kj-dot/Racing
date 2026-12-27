# 第0段: 読んで数えた結果

基準は `a46ed8dc`（master = origin/master）。何も変えていない。数え方: 行数は `splitlines()`、関数は中かっこの対応を追う簡易スクリプト（`inv.py`）、オプションは `tools/list_simapp_options.py` の一覧と `git log -S`、メンバーの読み書きは GameMode の本文から名前を拾うスクリプト。スクリプトは git の外の `target/optimize-20261226/` にある。関数とメンバーの数は字句だけで数えた概数で、コンパイラで確かめた値ではない。

## 1. ファイルと関数の大きさ

全 183 ファイル 262,557 行。うち生成物（`RoadSculpt*`）が 18 本 205,135 行。下は生成物を除く上位 30。

| 行 | ファイル |
|---|---|
| 7221 | RaceSpectatorGameMode.cpp |
| 5660 | RaceAudio.cpp |
| 3910 | RoadCarGrid.cpp |
| 2563 | PitCrewPlayback.cpp |
| 2397 | GT3Cockpit.cpp |
| 1770 | RoadNewCoupeArt.h |
| 1119 | RaceHud.cpp |
| 1090 | VenueFacilities.cpp |
| 962 | TrackMesh.cpp |
| 916 | RoadHeroCoachEnds.h |
| 853 | RaceDirectorV1.cpp |
| 828 | RoadHeroCoachSurface.h |
| 761 | RoadAdd4.h |
| 718 | RaceAudio.h |
| 708 | RoadHeroCabin.h |
| 706 | VenueCrowdMesh.cpp |
| 650 | RaceSpectatorGameMode.h |
| 648 | RoadCivicGr86Art.h |
| 609 | RaceImpactFx.cpp |
| 593 | RoadEmblemDataAdd4.h |
| 581 | FormulaGrid.cpp |
| 564 | CourseSmoke.cpp |
| 524 | RaceDust.cpp |
| 510 | VenueCrowdAnimation.cpp |
| 508 | RoadGmArt.h |
| 504 | VenueBarrierDress.inl |
| 487 | RaceVenuePA.cpp |
| 484 | RaceWetVisuals.cpp |
| 482 | RaceStartMenu.cpp |
| 458 | VenueRoadDetail.cpp |

関数は 1583 個、150 行を超えるものは 43 個。上位 30:

| 行 | 関数 | 場所 |
|---|---|---|
| 1373 | `FGT3Cockpit::Bind` | GT3Cockpit.cpp:696 |
| 927 | `FPitCrewPlayback::Apply` | PitCrewPlayback.cpp:906 |
| 709 | `FVenueFacilities::Build` | VenueFacilities.cpp:382 |
| 697 | `ARaceSpectatorGameMode::AimCamera` | RaceSpectatorGameMode.cpp:5691 |
| 628 | `FPitCrewPlayback::FormulaService` | PitCrewPlayback.cpp:1838 |
| 608 | `FRaceAudio::DispatchSpeech` | RaceAudio.cpp:4915 |
| 606 | `SpawnTrackMesh` | TrackMesh.cpp:357 |
| 531 | `FRaceAudio::DispatchScored` | RaceAudio.cpp:4067 |
| 518 | `ARaceSpectatorGameMode::StartRace` | RaceSpectatorGameMode.cpp:1604 |
| 485 | `Face` | RoadCarGrid.cpp:2109 |
| 427 | `FRaceAudio::Generate` | RaceAudio.cpp:1084 |
| 413 | `ARaceSpectatorGameMode::Tick` | RaceSpectatorGameMode.cpp:2276 |
| 403 | `Cut` | RoadHeroCoachEnds.h:205 |
| 397 | `FRoadCarGrid::Bind` | RoadCarGrid.cpp:3319 |
| 397 | `Shell` | RoadCarGrid.cpp:1585 |
| 396 | `ARaceSpectatorGameMode::RunScript` | RaceSpectatorGameMode.cpp:3624 |
| 378 | `RunDirectorSelfTest` | DirectorSelfTest.cpp:50 |
| 377 | `FRaceAudio::Update` | RaceAudio.cpp:665 |
| 339 | `FRaceAudio::PlaySpeech` | RaceAudio.cpp:2592 |
| 332 | `Cabin` | RoadCivicGr86Art.h:129 |
| 323 | `Cabin` | RoadCarGrid.cpp:2596 |
| 311 | `RearFascia` | RoadNewCoupeArt.h:1157 |
| 301 | `FRaceDirectorV1::BuildCandidates` | RaceDirectorV1.cpp:27 |
| 298 | `SpawnVenueRoadDetail` | VenueRoadDetail.cpp:161 |
| 271 | `ARaceSpectatorGameMode::FinishRun` | RaceSpectatorGameMode.cpp:4259 |
| 238 | `Cabin` | RoadNewCoupeArt.h:1525 |
| 229 | `ARaceSpectatorGameMode::SetupTrackAndRigs` | RaceSpectatorGameMode.cpp:4604 |
| 222 | `ARaceSpectatorGameMode::UpdateHud` | RaceSpectatorGameMode.cpp:3203 |
| 218 | `FVenueScene::Build` | VenueScene.cpp:182 |
| 208 | `FRaceDirectorV1::UpdateWith` | RaceDirectorV1.cpp:646 |

## 2. 起動オプション

`FCommandLine::Get()`・`FParse::Param`・`FParse::Value` のある行は 225 行、37 ファイル。

| 行 | ファイル |
|---|---|
| 110 | RaceSpectatorGameMode.cpp |
| 31 | RaceAudio.cpp |
| 10 | SimAppOptions.h |
| 10 | TrackMesh.cpp |
| 7 | VenueFacilities.cpp |
| 5 | RoadCarGrid.cpp |
| 4 | RaceSpectatorGameModeGrid.cpp |
| 3 | ClearSkyAppearance.h |
| 3 | GT3Effects.cpp |
| 3 | RaceDust.cpp |
| 3 | RaceImpactFx.cpp |
| 3 | VenueMotion.h |
| 3 | VenueScreens.cpp |
| 2 | CourseLook.h |
| 2 | PitCrewPlayback.cpp |
| 2 | RaceBattlePip.cpp |
| 2 | RaceSpectatorGameModeSeries.cpp |
| 2 | RaceVenuePA.cpp |
| 2 | VenueLandscape.inl |
| 1 | CourseHeatShimmer.h |
| 1 | GT3Cockpit.cpp |
| 1 | GT3RearView.cpp |
| 1 | RaceRoster.h |
| 1 | RaceWetVisuals.cpp |
| 1 | RaceYellowFlags.cpp |
| 1 | RoadEmblems.h |
| 1 | RoadR35Measured.h |
| 1 | VenueBackdropBuildings.inl |
| 1 | VenueBackdropWoods.inl |
| 1 | VenueCrowdAnimation.cpp |
| 1 | VenueCrowdAnimation.h |
| 1 | VenueFlagPosts.inl |
| 1 | VenueGround.h |
| 1 | VenueRoadEdge.inl |
| 1 | VenueScene.cpp |
| 1 | VenueSpectatorBanks.h |
| 1 | VenueSponsors.h |

毎フレーム・毎回の操作で通る読み取り: **毎フレーム解析し直す場所は、もう残っていない**（12/23 の監査 §6 で `BeginPlay` の控えと `SimAppOptions.h` に移した）。関数の中の `static` で 1 回だけ読む形が残るのは `RaceDust.cpp`（2）、`RaceWetVisuals.cpp`、`RaceRoster.h`、`VenueCrowdAnimation.h`、`VenueGround.h`、`VenueRoadEdge.inl`、`VenueSponsors.h`、`RoadR35Measured.h`、`GarageAim`。`RunScript` は命令が来たときだけ読む（計測用）。`VenueMotion::TreeSwayWanted()`・`VenueSpectatorBanks::Enabled()`・`SetCarFinish` 周りは準備のときだけ。

213 種の内訳: 製品の設定 35、機能を切る（既定は入） 57、前の動きに戻す 27、検証・計測・撮影 91、そのほか 3。全部の表（分類・入れた日・使う場所）は [options.md](options.md)。

## 3. 検証用の仕掛けと Shipping

C++ の自己テスト・スクリプト・報告は、`WITH_DEV_AUTOMATION_TESTS` で囲まれたエディタ用の試験（CourseSmoke、RaceDust、RaceHud、RaceSurfaceEffects、VenueCrowdAnimation、VenueCrowdMesh、VenuePaddockActivity）を除き、**全部 Shipping に入っている**。`UE_BUILD_SHIPPING` で外しているのは `VenueCrowdMesh.cpp` の 1 か所だけ。

判定は、tools/・docs/・.github/ の全文からオプション名を探し、同じスクリプト（文書は前後の段落）に Shipping・配布版・パッケージの語があるかで分けた。字句の判定なので、「使っている」は多めに出る。

- **Shipping で使っている（または使いうる）: 47 種。** `SimAppAudioCapture=` `SimAppAudioCaptureSeconds=` `SimAppAudioSilentDeviceCheck` `SimAppAudioSolo=` `SimAppBarLog=` `SimAppBarReport=` `SimAppBrakeSmokeReport=` `SimAppCockpitMouseReport=` `SimAppDirectorTest` `SimAppDisplayPresetTest` `SimAppDriveInput=` `SimAppDriveLog` `SimAppEnableBroadcastIntro` `SimAppEnableGridShow` `SimAppEnableInstantReplay` `SimAppFacilityTest` `SimAppFlagPostReport=` `SimAppFreezeCrowd` `SimAppGarageMenuTest` `SimAppGarageSeatPitch=` `SimAppGT3CockpitReport=` `SimAppGT3Report=` `SimAppHdrTest` `SimAppHudAutoHideTest` `SimAppImmersionReport=` `SimAppInstantReplayTest` `SimAppLiveCameraReport=` `SimAppOut=` `SimAppPitCrewReport=` `SimAppRaceMenuTest=` `SimAppRaceReport` `SimAppRaceReport=` `SimAppResolutionReport=` `SimAppResolutionTestDesktop` `SimAppRoadDetailTest` `SimAppRoadMeshDump=` `SimAppRoadPhotoIsolate` `SimAppScript=` `SimAppSeconds=` `SimAppSettingsTest=` `SimAppSightReport=` `SimAppTimingReport=` `SimAppVenuePATest` `SimAppVenueSightTest` `SimAppVoiceCastReport=` `SimAppWallArtReport=` `SimAppWetVisualReport=`
- **Shipping では使っていない: 2 種。** `-SimAppDebugVenue`（壁を検査用の色で描く。手順書は Development と書いている）、`-SimAppRoadBounds`（車の寸法をログへ出す。Shipping はこのログを出さないので、Shipping で使っても何も起きない）
- **分からない: 42 種。** 手順に見つからないか、どのパッケージで使うか書いていない。`SimAppAudioCaptureNoDownshift` `SimAppAudioReferenceAcoustics` `SimAppAudioReferenceCabinContacts` `SimAppBoardReport=` `SimAppBroadcastHudReport=` `SimAppBroadcastIntroCapture=` `SimAppBroadcastIntroReport=` `SimAppBroadcastReport=` `SimAppEmblemProfile` `SimAppExportFacilityObj` `SimAppFieldFinishTest` `SimAppFinishReviewReport=` `SimAppFixedPitProbe` `SimAppGarageDistance=` `SimAppGarageFocal=` `SimAppGarageFocus=` `SimAppGaragePhoto=` `SimAppGaragePhotoBrake` `SimAppGaragePhotoThrottle=` `SimAppGaragePitch=` `SimAppGarageYaw=` `SimAppHdrReport=` `SimAppHudAutoHideReport=` `SimAppInstantReplayReport=` `SimAppLandscapeReport=` `SimAppLiveCameraTest` `SimAppMenuRoundTrip=` `SimAppModelReport=` `SimAppPitCompareReport=` `SimAppR35CorrScale=` `SimAppRaceHudCapture=` `SimAppRaceMenuCapture=` `SimAppRaceMenuReport=` `SimAppRaceMenuTestDamage` `SimAppRaceMenuTestRain` `SimAppRoadEdgeReport=` `SimAppSettingsCapture=` `SimAppSettingsReport=` `SimAppStopAtFinish` `SimAppStudioCd=` `SimAppVenueProbe=` `SimAppVenueScreenTrace=`
- `-SimAppStopAtFinish` は字句の判定では外れたが、`tools/diagnostics/course_vfx/scenes.py` が Shipping に渡している。外さない。

自己テスト（渡すと試験だけして終わるもの）: `DirectorTest`、`VenueSightTest`、`FacilityTest`、`RoadDetailTest`、`FieldFinishTest`、`InstantReplayTest`、`LiveCameraTest`、`DisplayPresetTest`、`HdrTest`、`HudAutoHideTest`、画面を動かす `RaceMenuTest=`・`MenuRoundTrip=`・`SettingsTest=`・`GarageMenuTest`（どれも GameMode）、`VenuePATest`（RaceVenuePA）、音の試験（RaceAudio）。合格は終了コード 0、不合格は 4。

## 4. 書き写された条件と値

| 何が | どこに | 数 |
|---|---|---|
| 青山リングかどうか（長さ 4139.087 m ± 1、S/F 0 ± 0.1） | GameMode 1、Grid 1、RaceAudio 1、VenueFacilities 6、VenueScene 2、VenueLandscape 2 | 13 |
| 後方画面とバトル小窓のキャプチャの表示フラグの表 | GT3RearView、RaceBattlePip | 2 |
| ガレージか設定画面が開いているときは操作しない `!bGarage \|\| SettingsPanel` | GameMode | 3 |
| 車番号とフレーム番号の範囲の確認 | GameMode（LastLapAt、BestLapAt、BestSectorAt） | 3 |
| 計測・撮影中か `!VoiceReportPath.IsEmpty() \|\| !CapturePath.IsEmpty()` | RaceAudio（今回は触らない） | 31 |
| 「走行中でピットに居ない」 | RaceAudio（今回は触らない） | 3 |
| 放送の生映像か | `IsLiveBroadcastView()` に既に 1 つにまとまっている | 1 |

## 5. GameMode の地図

メンバー 343 個、メソッド 162 個。役割ごとの割り当てと、メソッドごとの読み書きは [gamemode-map.md](gamemode-map.md)。

| 役割 | メンバー | メソッド | 行 |
|---|---|---|---|
| 部品を作り、決まった順で呼ぶ。GC に見せる参照 | 3 | 17 | 813 |
| このレースの条件（クラス、周回、雨、種、時間） | 15 | 0 | 0 |
| レースの準備の順番 | 3 | 1 | 518 |
| 記録とワーカーの持ち主、再生の時計、早送り、追い抜きの一覧 | 14 | 12 | 145 |
| 旗・ゴール順・周回とセクターの時間（記録から読むだけ） | 26 | 7 | 227 |
| コース外・停止・接触・黄旗の記録 | 18 | 2 | 197 |
| ディレクターへの材料、カットの決定、放送時間の集計 | 34 | 8 | 318 |
| リプレイとゴール後の振り返り | 22 | 7 | 201 |
| 中継・ヘリ・固定・検分カメラの位置と向き、見通しの持ち上げ | 36 | 6 | 875 |
| 運転席の視点とマウスの取り込み | 10 | 6 | 52 |
| 自由視点 | 3 | 5 | 82 |
| 小窓（P キー）とバトル小窓 | 8 | 2 | 57 |
| ガレージとスタジオ | 29 | 17 | 431 |
| 試乗の入力 | 5 | 1 | 35 |
| 解像度・ウィンドウ・HDR | 5 | 13 | 134 |
| HUD の中身を毎フレーム作る、表示の切り替え、操作バーの自動非表示 | 21 | 15 | 570 |
| 開始メニュー、設定画面の開閉、導入画面、読み込み表示、戻る確認 | 26 | 14 | 315 |
| 車体・運転席・タイヤ跡・煙・雨・ピットの人を、再生の時刻に合わせる | 20 | 5 | 327 |
| コース、会場、風、場内の画面 | 5 | 2 | 286 |
| スタート前のグリッドの場面 | 5 | 7 | 97 |
| シリーズの得点と保存 | 1 | 10 | 125 |
| スクリプト、自己テスト、メニューと設定の試験 | 24 | 4 | 522 |
| 計測と報告のファイル | 10 | 1 | 271 |

## 6. 監査（2026-12-21）で未修正だった ue/Source の指摘を、今のコードで確かめた結果

| 指摘 | 今 |
|---|---|
| A5-5ab-01 オプションの読み取りが散らばる | 一部直した（毎フレームの読み取りは無くなり、表 `docs/simapp-options.md` ができた）。読む場所はまだ 37 ファイル → 第2段 2a |
| A5-5ab-02 検証用の仕掛けが製品に入っている | 残る → 2b |
| A5-5ab-03 GameMode の肥大 | 残る。6,694 行から 7,221 行に増えた → 2c |
| A5-5ab-05 Tick 内の小さな確保と文字列 | 残る（読んだだけ。時間は第4段で測る） |
| A5-5ab-06 追い抜きの一覧を毎 tick 全件読み直す | 残る（SimWorker）。第4段で測る |
| A5-5ab-07・5cde-21 書き込み件数の確認 | 直した（`da8d6b30`） |
| A5-5ab-10 実況キュー番号と並び順、A5-5ab-12〜17 音 | RaceAudio なので今回は触らない（一部は修正済み） |
| A5-5ab-14 呼び出し順に頼る生ポインタ | 残る。2c で「借りている相手」を部品の説明に書く |
| A5-5cde-01 太陽の色 | 直した（`e0ca2327`） |
| A5-5cde-02 `ObjectId`・`LockedObject` が使われない | 残る（ディレクターの計算が変わりうるので、案だけ） |
| A5-5cde-03 ディレクターの `Printf` | 残る（RaceDirectorV1.cpp に 18 か所）。第4段で測る |
| A5-5cde-04・08・11（一部）・20・22・23・29 | 直した |
| A5-5cde-05 操作説明の Esc の表記 | 残る（画面の文字なので変えない。KJ に聞く） |
| A5-5cde-06 設定画面の ON/OFF ボタンの写し | 残る → 2a の 5 |
| A5-5cde-07 「音量を初期値に戻す」が 5 本目を戻さない | 残る。動きの変更になるので直さず、KJ に聞く |
| A5-5cde-09 自己テストが製品の画面部品にある | 残る → 2b |
| A5-5cde-12 ピットの再生に計測用のコードが混ざる | 残る（PitCrewPlayback）→ 2d |
| A5-5cde-14 「8 周だけ」の特例 | 残る（TotalLaps==8 が 3 か所）→ 2c で名前の付いた 1 つの関数に |
| A5-5cde-15・16 砂煙が全車種に GT3 の寸法を使う、静的な格子 | 残る（見た目が変わるので案だけ） |
| A5-5cde-17 マーシャルポストの配置の写し | 残る（案だけ） |
| A5-5cde-18 7 セグメント表の写し | 残る。車の作り込みのデータの中にあるので触らない |
| A5-5cde-19・28 効果と観客の作り直し | 残る。第4・5段で測る |
| A5-5cde-24 オプションの散らばり | 5ab-01 と同じ |
| A5-5cde-25・26・27 座標変換・青山リングの判定・乱数の写し | 青山リングの判定は 13 か所 → 2c で 1 つに。残りは 2d で触るファイルだけ |
| A5-5cde-30 プロジェクトの説明が「試作」のまま | 残る（DefaultGame.ini。出荷の設定なので案だけ） |

## 7. 描画と読み込みの材料

- `UProceduralMeshComponent` を作る `NewObject` は 24 か所、18 ファイル。`CreateMeshSection` を呼ぶのは 20 ファイル 35 行。1 レースで実際にできる数・セクション数・頂点数は、字句では数えられない。**第4段で動いているアプリから数える。**
- 塊で描くもの（インスタンス描画）は `RaceSurfaceEffects.cpp` の 1 種類（タイヤ跡）だけ。
- シーンキャプチャ: 後方画面 384×96、バトル小窓 640×360、P キーの小窓 640×360、場内の画面（`VenueScreens`、自動の書式）、観客の焼き込み用 2 つ（32×32 と 64×64、エディタの試験だけ）。
- 遠くで描かなくする距離を付けているのは 7 か所（会場の画面、看板、林、設備、壁の部品、タイヤ跡）。
- `DirectoriesToAlwaysCook` は 7 個: `Spike/Materials`（41 ファイル、11.4 MB）、`Cockpit`（1）、`Instruments`（1）、`RaceDisplay`（1）、`CarEffects`（19、0.26 MB）、`Afterfire`（1）、`FacilityPrototype/.../StaticMeshes`（**フォルダが無い**。指定だけ残っている）。
- `MapsToCook` は `L_Spike`（最初の試作の地図）と `L_Expanded`（製品が開く地図）。`L_Spike` は配布前の検査（`distribution.json`）が要求している。

## 8. 素材の置き場

| 場所 | ファイル | 大きさ | 配布版との差 |
|---|---|---|---|
| 配布版 `7e75d1ee` を作った素材（`cookiecutter`。この作業は中身が同じ写しを使う） | 1,233 | 152.2 MB | — |
| `build/release-trunk/ue/Content` | 1,227 | 152.1 MB | 6 個足りない、13 個は中身が違う |
| 本体 `ue/Content` | 1,217 | 148.9 MB | 16 個足りない、865 個は中身が違う |

- **HANDOFF.md は「素材は release-trunk」と書いているが、今の配布版はそれと違う素材で作られている。** `package_app.ps1` は、自分の作業フォルダの `ue\Content` を黙って使う。だから、作る場所で中身が変わる。第3段の目録と検査でこれを落とす。
- `tools/ue_python/build_*.py` は `Spike/` の下のマテリアルと、`GT3Expansion`・`GT3WheelFit` の取り込みを作る。元の形（Blender の GLB）と写真の一部は git の外にあり、**スクリプトだけで同じハッシュの素材を作り直せるかは確かめていない**。`.uasset` は作り直すとハッシュが変わるのが普通なので、目録は「中身のハッシュ」を正本にする。
- 配布版の音声は 3,000 本。KJ が反映を指示した 3,500 本（`bank-3500-mx`）ではない。3,000 本は中身が 3,500 本側と同じで、500 本が足りない。配布版は変えない。

## 9. 古いブランチ

[branches.md](branches.md)。`master` を除いて手元 573 本、GitHub 526 本。中身が全部 `origin/master` に入っていて、作業フォルダも開いた PR も無い「消してよさそう」が手元 121 本、GitHub 3 本。消していない。前回の 108 本の一覧（racing-cleanup）は、このリポジトリには見つからなかったので比べていない。

## 10. 前回までの結果（第5段で繰り返さない）

| 案 | 前回の結果 | 今 |
|---|---|---|
| D1 雲の影の地図の範囲 150 → 37.5 km | S1 で −2.2 ms | **採用済み**（`a1188c8f`） |
| D2 半透明用の間接光の格子 32 → 64 px | −0.9〜−1.4 ms | **採用済み**（`6508202c`） |
| C1 P キーの小窓を軽く | 小窓を出し続けて 43 → 74 fps | **採用済み**（`aa370cda`） |
| K1 `.pdb` を配布から外す | −234 MiB | **採用済み** |
| M1 Nanite のプール 512 → 128 MB | VRAM −382 MB、画像は未確認 | 残っている → 第5段の候補 |
| G1 反射に映らない遠景をレイトレーシングから外す | 見積もり −0.5〜−1 ms | 残っている → 候補 |
| B1 始まる前の計算 10 → 5 秒 | 見積もり 起動 −2.5 秒 | 残っている → 候補 |
| G2 コース本体の形を区画に分ける | 見積もり −0.5 ms | 残っている → 候補 |
| K2 使わない DirectML・onnxruntime・D3D12 デバッグ層 | −34〜−39 MiB | 残っている → 候補 |
| B2 PSO キャッシュを同梱 | 効果は不明 | 依頼で必ず試す |
| A1 音声を可逆圧縮 | −230〜−280 MiB の見積もり | RaceAudio に触るので案だけ |
| G3 GT3 の動かない部品をまとめる | CPU −1〜1.5 ms の見積もり | 残っている |
| G4 小物をレイトレーシングから外す | −0.1〜−0.3 ms の見積もり | 残っている |
| P1 観客の計算を複数スレッドに | 上限 0.23 ms | 小さい |
| D3 レイトレーシングのデータの作り方 | 重ねると効果なし、VRAM +60 MB | **採らない** |
| D1' 雲の影の解像度だけ半分 | 稜線の明るさが変わった | **採らない** |
| D4 TSR、D5 反射、D6 影、D7 レイトレーシング切 | 見た目が落ちる | **採らない** |
| C2 バトル小窓を 1 秒 10 回 | かくつく見込み | **採らない** |

会場の改修（12/22）の性能は、上限 +0.5 ms に対し GPU +2.36・game +4.20 ms の不合格のまま、KJ の指示で反映された。観客の分割で game は約 2.4 ms 戻した。GPU の +1.7 ms は原因が分かっていない（観客の影、VSM、観客のレイトレーシングではないことは確かめてある）。第4段で見る。

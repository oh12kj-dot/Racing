# 観戦アプリの起動オプション（`-SimApp…`）

`py -I tools/list_simapp_options.py` がソースから作る表。名前・種類・場所は書き換えない（次の実行で消える）。
説明の列だけは手で書き、再実行しても残る。種類は、`=` の付くものが値、付かないものが有無だけのスイッチ。
複数のファイルで使うものと毎フレーム使うものは `SimAppOptions.h` が起動時に1回だけ読む。
`-SimAppVenueWalls` は、会場ありが既定になった2026-12-23から受け付けるだけで何もしない（古いショートカットのため）。

| オプション | 種類 | 読む場所 | 説明 |
|---|---|---|---|
| `-SimAppAudioCapture=` | 値 | RaceAudio.cpp | 音を WAV に書き出す先 |
| `-SimAppAudioCaptureNoDownshift` | スイッチ | RaceAudio.cpp | 書き出し時、シフトダウンの音を除く |
| `-SimAppAudioCaptureSeconds=` | 値 | RaceAudio.cpp | 書き出す長さ（秒、1〜1800、既定 135）。指定すると一時停止の間は書き出さない |
| `-SimAppAudioReferenceAcoustics` | スイッチ | RaceAudio.cpp | 書き出し時、比較用の音響にする |
| `-SimAppAudioReferenceCabinContacts` | スイッチ | RaceAudio.cpp | 車内の接触音を比較用の旧い音にする |
| `-SimAppAudioSilentDeviceCheck` | スイッチ | RaceAudio.cpp | ごく小さい音量（0.8%）で出力機器を確かめる |
| `-SimAppAudioSolo=` | 値 | RaceAudio.cpp | 書き出し時、この番号（1〜）の車の音だけを残す |
| `-SimAppBarAutoHide` | スイッチ | RaceSpectatorGameMode.cpp | 操作バーを自動で隠す |
| `-SimAppBarIdle=` | 値 | RaceSpectatorGameMode.cpp | 操作バーが隠れるまでの秒数（既定 4） |
| `-SimAppBarLog=` | 値 | RaceSpectatorGameMode.cpp | 操作バーの表示・非表示の記録の出力先 |
| `-SimAppBarReport=` | 値 | RaceSpectatorGameMode.cpp | 操作バーの状態の出力先 |
| `-SimAppBoardReport=` | 値 | RaceSpectatorGameMode.cpp | 計時タワーの記録の出力先 |
| `-SimAppBrakeSmokeReport=` | 値 | RaceSpectatorGameMode.cpp | ブレーキ煙の記録の出力先 |
| `-SimAppBroadcastHudReport=` | 値 | RaceSpectatorGameMode.cpp | 中継の画面表示の記録の出力先 |
| `-SimAppBroadcastIntroCapture=` | 値 | RaceSpectatorGameMode.cpp | 導入画面の画像の出力先 |
| `-SimAppBroadcastIntroReport=` | 値 | RaceSpectatorGameMode.cpp | 導入画面の記録の出力先 |
| `-SimAppBroadcastReport=` | 値 | RaceSpectatorGameMode.cpp | 中継の内容の記録の出力先 |
| `-SimAppCloudShadowKm=` | 値 | ClearSkyAppearance.h | 雲の影を計算する範囲の半径（km、37.5〜150、既定 37.5。150 で以前の広さ） |
| `-SimAppCockpitMouseReport=` | 値 | RaceSpectatorGameMode.cpp | 運転席視点のマウス操作の記録の出力先 |
| `-SimAppContactDamage` | スイッチ | RaceSpectatorGameMode.cpp | 接触による損傷あり |
| `-SimAppDebugVenue` | スイッチ | TrackMesh.cpp | 会場の壁を検査用の色で描く |
| `-SimAppDirectorTest` | スイッチ | RaceSpectatorGameMode.cpp | 自動カメラの規則の自己試験をして終わる |
| `-SimAppDisplayPresetTest` | スイッチ | RaceSpectatorGameMode.cpp | 画面サイズの選択の自己試験 |
| `-SimAppDriveInput=` | 値 | RaceSpectatorGameMode.cpp | 試乗の入力を固定する（throttle_brake_steer。例 1_0_-0.2） |
| `-SimAppDriveLog` | スイッチ | RaceSpectatorGameMode.cpp | 試乗の状態をログに出す |
| `-SimAppEmblemProfile` | スイッチ | RoadEmblems.h | 前後の車体面の断面（エンブレムを付ける位置の検査用）をログに出す |
| `-SimAppEnableBroadcastIntro` | スイッチ | RaceSpectatorGameMode.cpp | 自動実行でも中継の導入画面を出す |
| `-SimAppEnableGridShow` | スイッチ | RaceSpectatorGameModeGrid.cpp | 検査や撮影の起動でも、レース前の場面を出す（ふだんは開始メニューから選んだレースだけ） |
| `-SimAppEnableInstantReplay` | スイッチ | RaceSpectatorGameMode.cpp | 自動実行でも即時リプレイを使う |
| `-SimAppExportFacilityObj` | スイッチ | VenueFacilities.cpp | 施設のメッシュを OBJ に書き出す |
| `-SimAppExposureBias=` | 値 | RaceSpectatorGameMode.cpp | 露出の補正[EV]（-8〜8、既定 -0.5） |
| `-SimAppFacilityStaticPrototype` | スイッチ | VenueFacilities.cpp | 試作。施設を静的メッシュで描く |
| `-SimAppFacilityTest` | スイッチ | RaceSpectatorGameMode.cpp | 会場の施設の自己試験をして終わる |
| `-SimAppFieldFinishTest` | スイッチ | RaceSpectatorGameMode.cpp | 全車ゴールの判定の自己試験をして終わる |
| `-SimAppFinishReviewReport=` | 値 | RaceSpectatorGameMode.cpp | ゴール後の振り返りの記録の出力先 |
| `-SimAppFixedPitProbe` | スイッチ | PitCrewPlayback.cpp | 検査用のピット撮影カメラを、車に付けず作業場所に固定する |
| `-SimAppFlagPostReport=` | 値 | VenueFlagPosts.inl | 旗ポストの配置の出力先 |
| `-SimAppFollowGap=` | 値 | RaceSpectatorGameMode.cpp | 車間の調整 C-d1 + C-d2（0 / 1） |
| `-SimAppFormula` | スイッチ | RaceSpectatorGameMode.cpp | Formula AX-26 で、メニューを出さずに始める |
| `-SimAppFreezeCrowd` | スイッチ | SimAppOptions.h | 観客と係員の動きを止める |
| `-SimAppGarage=` | 値 | SimAppOptions.h | ガレージで始める。クラス（gt3 / formula / road） |
| `-SimAppGarageCar=` | 値 | RaceSpectatorGameMode.cpp | ガレージで最初に見せる車の番号 |
| `-SimAppGarageDistance=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージのカメラの距離[cm] |
| `-SimAppGarageFocal=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージのカメラの焦点距離[mm] |
| `-SimAppGarageFocus=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージのカメラが見る高さ |
| `-SimAppGarageMenuTest` | スイッチ | RaceSpectatorGameMode.cpp | メニューから V キーでガレージに入る自動確認 |
| `-SimAppGaragePhoto=` | 値 | SimAppOptions.h | 撮影用。Road のガレージ写真のカメラ指定（Script= が必要） |
| `-SimAppGaragePhotoBrake` | スイッチ | RoadCarGrid.cpp | ガレージ写真で尾灯を点ける |
| `-SimAppGaragePhotoThrottle=` | 値 | RoadCarGrid.cpp | ガレージの撮影で使うアクセル開度（0〜1）。吸気口のフラップの確認用 |
| `-SimAppGaragePitch=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージのカメラの上下角[度] |
| `-SimAppGarageSeatPitch=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージの運転席視点の上下角[度] |
| `-SimAppGarageYaw=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージのカメラの水平角[度] |
| `-SimAppGT3CockpitReport=` | 値 | RaceSpectatorGameMode.cpp | GT3 の運転席の記録の出力先 |
| `-SimAppGT3Report=` | 値 | RaceSpectatorGameMode.cpp | GT3 の車の報告の出力先 |
| `-SimAppHdrReport=` | 値 | RaceSpectatorGameMode.cpp | HDR の自己試験の出力先 |
| `-SimAppHdrTest` | スイッチ | RaceSpectatorGameMode.cpp | HDR 出力の自己試験 |
| `-SimAppHeatShimmerGain=` | 値 | CourseHeatShimmer.h | 陽炎の強さの倍率（既定 1、0〜20）。目で強さを決めるため |
| `-SimAppHudAutoHideReport=` | 値 | RaceSpectatorGameMode.cpp | 操作バーの自己試験の出力先 |
| `-SimAppHudAutoHideTest` | スイッチ | RaceSpectatorGameMode.cpp | 操作バーの自動非表示の自己試験 |
| `-SimAppImmersionReport=` | 値 | RaceSpectatorGameMode.cpp | 臨場感の項目の記録の出力先 |
| `-SimAppInstantReplayReport=` | 値 | RaceSpectatorGameMode.cpp | 即時リプレイの記録の出力先 |
| `-SimAppInstantReplayTest` | スイッチ | RaceSpectatorGameMode.cpp | 即時リプレイの自己試験をして終わる |
| `-SimAppLandscapeReport=` | 値 | VenueLandscape.inl | 地形の記録の出力先 |
| `-SimAppLaps=` | 値 | RaceSpectatorGameMode.cpp | 周回数（1〜50、既定 5）。メニューを出さずに始める |
| `-SimAppLegacyCanopyTone` | スイッチ | CourseLook.h | 木ごとの色のばらつきをやめ、木の色を元に戻す |
| `-SimAppLegacyClearSky` | スイッチ | ClearSkyAppearance.h, VenueMotion.h | 晴れの空の調整を使わない（旧い空） |
| `-SimAppLegacyDayLight` | スイッチ | CourseLook.h | 昼の太陽の色・空の明るさ・色調を、写真に合わせる前の暖色に戻す |
| `-SimAppLegacyDust` | スイッチ | CourseLook.h | 芝・砂利の土ぼこりと小石、横滑りの煙、接触のほこりを前の形に戻す |
| `-SimAppLegacyGroundTone` | スイッチ | CourseLook.h | 芝・砂利・舗装のランオフの色を、写真に合わせる前に戻す |
| `-SimAppLegacyHaze` | スイッチ | CourseLook.h | 遠景のかすみを、写真に合わせる前の暗い青に戻す |
| `-SimAppLegacyLockSmoke` | スイッチ | CourseLook.h | ロックアップの煙を前の形（灰色の玉）に戻す |
| `-SimAppLegacyRainSky` | スイッチ | CourseLook.h | 雨の空・霧・光を前の値に戻す |
| `-SimAppLegacyRainTrail` | スイッチ | CourseLook.h | 雨の間接光の設定を前に戻す（車の後ろに影が何本も残る） |
| `-SimAppLegacyRoadFinish` | スイッチ | CourseLook.h | 路面と縁石の材質（まだら・走行方向の筋・タイヤの汚れ）を、写真に合わせる前に戻す |
| `-SimAppLegacyScreenWater` | スイッチ | CourseLook.h | 車内から見たフロントガラスの水滴を、景色が曲がって映る粒から、以前の縁取りの板に戻す |
| `-SimAppLegacySparks` | スイッチ | CourseLook.h | 火花を全クラス共通の前の形に戻し、フォーミュラの底の火花を出さない |
| `-SimAppLegacyWetGlass` | スイッチ | CourseLook.h | 雨のワイパーと水滴を、GT3 の車内だけに戻す（一般車と外からの眺めでは描かない） |
| `-SimAppLegacyWetRoad` | スイッチ | CourseLook.h | 雨の路面（水たまりの縁、波紋、濡れた芝と砂利）を前の形に戻す |
| `-SimAppLightRain` | スイッチ | RaceSpectatorGameMode.cpp | 小雨 |
| `-SimAppLiveCameraReport=` | 値 | RaceSpectatorGameMode.cpp | ライブカメラの記録の出力先 |
| `-SimAppLiveCameraTest` | スイッチ | RaceSpectatorGameMode.cpp | ライブカメラの自己試験をして終わる |
| `-SimAppMenuRoundTrip=` | 値 | RaceSpectatorGameMode.cpp | メニュー→レース→メニューの往復確認の出力先 |
| `-SimAppMixed=` | 値 | RaceSpectatorGameMode.cpp | 車種の混ぜ方 |
| `-SimAppModelReport=` | 値 | RaceSpectatorGameMode.cpp | 車のモデルの記録の出力先 |
| `-SimAppNoAoyamaStructure` | スイッチ | TrackMesh.cpp | 青山の構造物の材質を使わない |
| `-SimAppNoAoyamaSurface` | スイッチ | TrackMesh.cpp | 青山の路面の材質を使わない |
| `-SimAppNoAsides` | スイッチ | RaceAudio.cpp | 実況の余談を言わない |
| `-SimAppNoBackdropWoods` | スイッチ | VenueBackdropBuildings.inl, VenueBackdropWoods.inl | 奥の林と建物を出さない |
| `-SimAppNoBackgroundFill` | スイッチ | VenueFacilities.cpp | 背景を埋める物を出さない |
| `-SimAppNoBarAutoHide` | スイッチ | RaceSpectatorGameMode.cpp | 操作バーを隠さない（BarAutoHide より優先） |
| `-SimAppNoBrakeGlow` | スイッチ | RaceImpactFx.cpp | ブレーキの赤熱を切る |
| `-SimAppNoClassBrakeGlow` | スイッチ | CourseLook.h | ブレーキの光を前の形（GT3 だけの一様な輪）に戻す |
| `-SimAppNoClassExhaust` | スイッチ | CourseLook.h | フォーミュラと一般車の排気の揺らぎと、一般車の炎を出さない |
| `-SimAppNoClassTyreMarks` | スイッチ | CourseLook.h | 走行中のタイヤの跡を元に戻す（GT3 だけ、縁の硬い跡） |
| `-SimAppNoCloudDrift` | スイッチ | VenueMotion.h | 雲の流れを止める |
| `-SimAppNoCornerCompare` | スイッチ | RaceAudio.cpp | 2台のコーナーごとの比較（2周続けて速い・遅い、直線の最高速、ブレーキの奥さ）を言わない |
| `-SimAppNoCrowdReaction` | スイッチ | VenueCrowdAnimation.cpp | 観客の反応を切る |
| `-SimAppNoCrowdSplit` | スイッチ | VenueFacilities.cpp | スタンドと土手の観客を区画に分けず1つにまとめる |
| `-SimAppNoCrowdThrottle` | スイッチ | VenueCrowdAnimation.h | 観客の姿勢を 20 Hz 刻みではなく毎フレーム更新する |
| `-SimAppNoDirector` | スイッチ | RaceSpectatorGameMode.cpp | 自動の中継カメラを切り、固定カメラにする |
| `-SimAppNoDust` | スイッチ | CourseLook.h, RaceDust.cpp | 土煙・タイヤスモークを切る |
| `-SimAppNoEmblems` | スイッチ | RoadCarGrid.cpp | Road の車のエンブレムを付けない |
| `-SimAppNoFactMemory` | スイッチ | RaceAudio.cpp | 実況の事実の記憶（同じ差・同じ2台の休み）を使わない |
| `-SimAppNoFastRail` | スイッチ | TrackMesh.cpp | 高速区間のガードレールを旧い単純な形で描く |
| `-SimAppNoGridShow` | スイッチ | RaceSpectatorGameModeGrid.cpp | レース前の約25秒の場面を出さない |
| `-SimAppNoGridTalk` | スイッチ | RaceAudio.cpp | レース前の映像の間に実況が話さない（場内アナウンスだけになる） |
| `-SimAppNoGroundVariation` | スイッチ | VenueGround.h | 芝と砂利のむらを消し、元の均一な材質にする |
| `-SimAppNoGT3Afterfire` | スイッチ | GT3Effects.cpp | GT3 の排気の炎を切る |
| `-SimAppNoGT3Cockpit` | スイッチ | GT3Cockpit.cpp | GT3 の運転席を作らない |
| `-SimAppNoGT3Effects` | スイッチ | GT3Effects.cpp | GT3 の車の効果を全部切る（熱、排気の炎、尾灯、車体の汚れ、タイヤの跡） |
| `-SimAppNoGT3Heat` | スイッチ | GT3Effects.cpp | GT3 の熱のゆらぎを切る |
| `-SimAppNoHeardMemory` | スイッチ | RaceAudio.cpp | 前のレースで聞いた実況の文の記憶を使わない |
| `-SimAppNoHeatShimmer` | スイッチ | CourseLook.h | 長い直線の陽炎を出さない |
| `-SimAppNoHud` | スイッチ | RaceSpectatorGameMode.cpp | 計時タワーと再生バーを出さない |
| `-SimAppNoImpactFx` | スイッチ | RaceImpactFx.cpp | 接触の火花・ブレーキの赤熱を全部切る |
| `-SimAppNoIncidentReplay` | スイッチ | RaceAudio.cpp, RaceSpectatorGameMode.cpp | スピン・接触・コースオフのリプレイと、リプレイの前後のひとことを使わない |
| `-SimAppNoInstantReplay` | スイッチ | RaceSpectatorGameMode.cpp | 即時リプレイを切る |
| `-SimAppNoIntensity` | スイッチ | RaceAudio.cpp | 同じ2台の争いを、落ち着いた・普通・熱いの3段階で話し分けるのをやめる |
| `-SimAppNoLensDrops` | スイッチ | CourseLook.h | 雨のとき、コース脇のカメラのレンズに水滴を付けない |
| `-SimAppNoLivery` | スイッチ | RaceSpectatorGameMode.cpp | 車体のデザインを貼らない |
| `-SimAppNoMown` | スイッチ | VenueScene.cpp | 芝の刈り目を出さない |
| `-SimAppNoPaddockActivity` | スイッチ | VenueFacilities.cpp | パドックの係員と台車を出さない |
| `-SimAppNoPip` | スイッチ | RaceBattlePip.cpp | 子画面（バトル・ピット）を切る |
| `-SimAppNoPitCrew` | スイッチ | PitCrewPlayback.cpp, RaceSpectatorGameMode.cpp | ピット作業員を出さない |
| `-SimAppNoPitMarkings` | スイッチ | TrackMesh.cpp | ピットの路面表示を出さない |
| `-SimAppNoPostRace` | スイッチ | RaceAudio.cpp | レース後のまとめに足した文（ドライバー・オブ・ザ・デイ）を言わない |
| `-SimAppNoPredictions` | スイッチ | RaceAudio.cpp | 実況の予想と追いつく見通しを言わない |
| `-SimAppNoRaceAudio` | スイッチ | RaceAudio.cpp | レース音を全部切る |
| `-SimAppNoRadioStrategy` | スイッチ | RaceAudio.cpp | ピットインの無線の放送と、ドライバーが差を聞くやり取りを使わない |
| `-SimAppNoRearView` | スイッチ | GT3RearView.cpp | 運転席のバックミラー映像を切る |
| `-SimAppNoReplayHold` | スイッチ | RaceSpectatorGameMode.cpp | リプレイが実況の文の終わりを待たず、始まったあとも並走などで生中継に戻る（以前の動き） |
| `-SimAppNoReplayHoldPA` | スイッチ | RaceAudio.cpp | リプレイが場内放送の文の終わりを待たない（2026-12-24 より前の動き） |
| `-SimAppNoRidges` | スイッチ | SimAppOptions.h | 遠景の山並みを出さない |
| `-SimAppNoRigSight` | スイッチ | RaceSpectatorGameMode.cpp | カメラ選びに見通しを使わない（旧い動き） |
| `-SimAppNoRoadEdge` | スイッチ | TrackMesh.cpp | 路肩の作り込みを出さない |
| `-SimAppNoRoosterTail` | スイッチ | CourseLook.h | 雨の水の柱と水煙を出さず、前の低い霧に戻す |
| `-SimAppNoRoster` | スイッチ | RaceRoster.h | 選手名を使わず車番だけにする |
| `-SimAppNoRubberLine` | スイッチ | TrackMesh.cpp | 走行ラインのゴムの跡を出さない |
| `-SimAppNoRunoffWear` | スイッチ | VenueRoadEdge.inl | 退避路の傷みを出さない |
| `-SimAppNoSeriesTalk` | スイッチ | RaceAudio.cpp | 実況がシリーズ（ランキング、前のレースでの接触など）を話さない。順位表と保存はそのまま |
| `-SimAppNoSparks` | スイッチ | RaceImpactFx.cpp | 火花を切る |
| `-SimAppNoSpectatorBanks` | スイッチ | VenueSpectatorBanks.h | 観客席の土手を出さない |
| `-SimAppNoSponsorArt` | スイッチ | VenueSponsors.h | 看板の絵を出さない |
| `-SimAppNoStorylines` | スイッチ | RaceAudio.cpp | 実況の物語の回収を使わない |
| `-SimAppNoStrategyTalk` | スイッチ | RaceAudio.cpp | 作戦の説明（アンダーカットなどのピットの結果、タイヤの新しさ、ペースの切り替え）を言わない |
| `-SimAppNoSurfaceWear` | スイッチ | SimAppOptions.h | 車体の汚れと、路面のゴムの跡・タイヤかすを出さない |
| `-SimAppNoSurround51` | スイッチ | RaceAudio.cpp | 5.1ch を切る（Surround51 より優先） |
| `-SimAppNoTireSpray` | スイッチ | CourseLook.h, RaceWetVisuals.cpp | タイヤの水しぶきを切る |
| `-SimAppNoTopicScore` | スイッチ | RaceAudio.cpp | 実況の話題を点数で選ばず、旧い順番と間隔で選ぶ |
| `-SimAppNoTracksideCrowd` | スイッチ | VenueFacilities.cpp | コース脇の観客を出さない |
| `-SimAppNoTracksideFurniture` | スイッチ | SimAppOptions.h | コース脇の設備（旗ポストなど）を出さない |
| `-SimAppNoTreeSway` | スイッチ | VenueMotion.h | 木の揺れを止める |
| `-SimAppNoVenueFlags` | スイッチ | VenueFacilities.cpp | 会場の旗を出さない |
| `-SimAppNoVenuePA` | スイッチ | RaceVenuePA.cpp | 場内放送を切る |
| `-SimAppNoVenuePAEcho` | スイッチ | RaceAudio.cpp | 場内放送を最寄りのスピーカー1か所だけにし、響きをつけない |
| `-SimAppNoVenuePALift` | スイッチ | RaceAudio.cpp | 場内放送を大きくせず、周りの音も下げない（2026-12-24 より前の音量） |
| `-SimAppNoVenuePolish` | スイッチ | RaceSpectatorGameMode.cpp | 会場の細かい作り込みを省く |
| `-SimAppNoVenueScenery` | スイッチ | RaceSpectatorGameMode.cpp | 会場の景色だけを作らない（壁と路面は残る） |
| `-SimAppNoVenueScreens` | スイッチ | VenueScreens.cpp | 会場の順位画面4基を出さない |
| `-SimAppNoVenueSight` | スイッチ | RaceSpectatorGameMode.cpp | 会場の物による見通しの遮りをカメラ選びに使わない |
| `-SimAppNoVenueWalls` | スイッチ | RaceSpectatorGameMode.cpp | 会場（壁・退避路・景色・開始メニュー）を無しにする |
| `-SimAppNoWallArt` | スイッチ | TrackMesh.cpp | 壁の装飾を出さない |
| `-SimAppNoWheelspinSmoke` | スイッチ | CourseLook.h | 空転（発進・加速）の煙を出さない |
| `-SimAppNoWoodland` | スイッチ | VenueLandscape.inl | 森を出さない |
| `-SimAppNoYellowFlags` | スイッチ | RaceYellowFlags.cpp | 黄旗の表示を切る |
| `-SimAppOut=` | 値 | RaceSpectatorGameMode.cpp | スクリーンショットなどの出力先（既定 target/app1） |
| `-SimAppPip` | スイッチ | RaceSpectatorGameMode.cpp, SimAppOptions.h | 子画面を出す。スクリプト実行中でも出す |
| `-SimAppPitCompareReport=` | 値 | RaceSpectatorGameMode.cpp | ピット比較の記録の出力先 |
| `-SimAppPitCrewReport=` | 値 | RaceSpectatorGameMode.cpp | ピット作業員の記録の出力先 |
| `-SimAppPreroll=` | 値 | RaceSpectatorGameMode.cpp | 再生を始める前に先に計算する秒数（既定 10） |
| `-SimAppPreset=` | 値 | RaceSpectatorGameMode.cpp | シミュレーションの設定 SIM_PRESET_* |
| `-SimAppR35CorrScale=` | 値 | RoadR35Measured.h | 検査用。GT-R の形の補正の強さ |
| `-SimAppRaceHudCapture=` | 値 | RaceSpectatorGameMode.cpp | レース開始直後の画面の画像の出力先 |
| `-SimAppRaceMenuCapture=` | 値 | RaceSpectatorGameMode.cpp | 開始メニューの画像の出力先 |
| `-SimAppRaceMenuReport=` | 値 | RaceSpectatorGameMode.cpp | 開始メニューの確認結果の出力先 |
| `-SimAppRaceMenuTest=` | 値 | RaceSpectatorGameMode.cpp | 開始メニューの自動確認（5-key、8-click、formula-click、road-key など） |
| `-SimAppRaceMenuTestDamage` | スイッチ | RaceSpectatorGameMode.cpp | 開始メニューの確認で損傷ありを選ぶ |
| `-SimAppRaceMenuTestRain` | スイッチ | RaceSpectatorGameMode.cpp | 開始メニューの確認で雨を選ぶ |
| `-SimAppRaceReport` | スイッチ | RaceSpectatorGameMode.cpp | メニューを出さずに始め、フレーム時間を集計する。結果のファイルは `-SimAppRaceReport=` を付けたときだけ書く |
| `-SimAppRaceReport=` | 値 | RaceSpectatorGameMode.cpp | レース結果の報告の出力先 |
| `-SimAppResetHeardMemory` | スイッチ | RaceAudio.cpp | 前のレースで聞いた実況の文の記憶を消す |
| `-SimAppResolutionReport=` | 値 | RaceSpectatorGameMode.cpp | 画面サイズの報告の出力先 |
| `-SimAppResolutionTestDesktop` | スイッチ | RaceSpectatorGameMode.cpp | 画面なし実行で、画面を 3840x2160 とみなす |
| `-SimAppRoad` | スイッチ | RaceSpectatorGameMode.cpp | Road Sport で、メニューを出さずに始める |
| `-SimAppRoadBounds` | スイッチ | RoadCarGrid.cpp | Road の車の寸法をログに出す |
| `-SimAppRoadDetailTest` | スイッチ | RaceSpectatorGameMode.cpp | 路面まわりの自己試験をして終わる |
| `-SimAppRoadEdgeReport=` | 値 | TrackMesh.cpp | 路肩の作り込みの記録の出力先 |
| `-SimAppRoadMeshDump=` | 値 | SimAppOptions.h | Road の車のメッシュと処理時間の出力先フォルダ |
| `-SimAppRoadPhotoIsolate` | スイッチ | RaceSpectatorGameMode.cpp | Road の車を単独で写す撮影用 |
| `-SimAppRoadStockFinish` | スイッチ | RoadCarGrid.cpp | Road の車の塗装と車内の色を元の仕上げにする |
| `-SimAppScript=` | 値 | RaceSpectatorGameMode.cpp | 再生の操作を並べた文字列（`;` 区切り。RunScript()） |
| `-SimAppSeconds=` | 値 | RaceSpectatorGameMode.cpp | N 秒分のレースを再生し、集計を記録して終わる（0 = 終わらない） |
| `-SimAppSeed=` | 値 | RaceSpectatorGameMode.cpp | レースの種（省略すると起動のたびに別） |
| `-SimAppSeries=` | 値 | RaceSpectatorGameModeSeries.cpp | このファイルの成績を使ったシリーズの1レースにする（なければ新しく作る） |
| `-SimAppSettingsCapture=` | 値 | RaceSpectatorGameMode.cpp | 設定画面の画像の出力先 |
| `-SimAppSettingsReport=` | 値 | RaceSpectatorGameMode.cpp | 設定画面の確認結果の出力先 |
| `-SimAppSettingsTest=` | 値 | RaceSpectatorGameMode.cpp | 設定画面の自動確認の種類 |
| `-SimAppSightReport=` | 値 | RaceSpectatorGameMode.cpp | 放送中のカメラの見通しをフレームごとに記録する先 |
| `-SimAppSmokeDeg=` | 値 | RaceDust.cpp | 煙を出す横滑り角[度]（既定 10） |
| `-SimAppSmokeSlip=` | 値 | RaceDust.cpp | 煙を出すタイヤの滑り（既定 0.20） |
| `-SimAppStopAtFinish` | スイッチ | RaceSpectatorGameMode.cpp | 全車のゴールで計算を止める |
| `-SimAppStudioCd=` | 値 | RaceSpectatorGameMode.cpp | 撮影用。ガレージの照明の明るさ |
| `-SimAppSunPath=` | 値 | ClearSkyAppearance.h, CourseLook.h | 太陽の時刻。morning / noon / sunset / default |
| `-SimAppSurround51` | スイッチ | RaceAudio.cpp | 5.1ch にする |
| `-SimAppTestDrive` | スイッチ | RaceSpectatorGameMode.cpp | ガレージの車で試乗を始める |
| `-SimAppTimingReport=` | 値 | RaceSpectatorGameMode.cpp | フレーム時間の記録の出力先 |
| `-SimAppVenuePATest` | スイッチ | RaceVenuePA.cpp | 場内放送の自己試験 |
| `-SimAppVenueProbe=` | 値 | RaceSpectatorGameMode.cpp | 会場を作る段階ごとの進み具合の出力先 |
| `-SimAppVenueScreenBrightness=` | 値 | VenueScreens.cpp | 会場の順位画面の明るさ（既定 3） |
| `-SimAppVenueScreenTrace=` | 値 | RaceSpectatorGameMode.cpp, VenueScreens.cpp | 会場の順位画面に描いた内容の記録（CSV）の出力先。`tools/check_venue_screens.py` で照合する |
| `-SimAppVenueSightTest` | スイッチ | RaceSpectatorGameMode.cpp | 会場の見通しの自己試験をして終わる |
| `-SimAppVoiceCastReport=` | 値 | RaceAudio.cpp | 実況・無線の再生記録の出力先 |
| `-SimAppWallArtReport=` | 値 | TrackMesh.cpp | 壁の装飾の記録の出力先 |
| `-SimAppWetVisualReport=` | 値 | RaceSpectatorGameMode.cpp | 雨の見た目の記録の出力先 |

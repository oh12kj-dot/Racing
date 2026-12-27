# 起動オプションの表（第0段）

| オプション | 種類 | 分類 | 読む所 | 使う tools | 最初のコミット | 説明 |
|---|---|---|---|---|---|---|
| `-SimAppBarAutoHide` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーを自動で隠す |
| `-SimAppBarIdle=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーが隠れるまでの秒数（既定 4） |
| `-SimAppCloudShadowKm=` | 値 | 製品の設定 | ClearSkyAppearance.h |  | a1188c8f 2026-12-24 | 雲の影を計算する範囲の半径（km、37.5〜150、既定 37.5。150 で以前の広さ） |
| `-SimAppContactDamage` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | a92ae53e 2026-12-13 | 接触による損傷あり |
| `-SimAppExposureBias=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 3929a78e 2026-12-13 | 露出の補正[EV]（-8〜8、既定 -0.5） |
| `-SimAppFollowGap=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 2931509a 2026-12-08 | 車間の調整 C-d1 + C-d2（0 / 1） |
| `-SimAppFormula` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp | 4 | 74ee1ddf 2026-12-14 | Formula AX-26 で、メニューを出さずに始める |
| `-SimAppGarage=` | 値 | 製品の設定 | SimAppOptions.h |  | 2ad092f6 2026-12-19 | ガレージで始める。クラス（gt3 / formula / road） |
| `-SimAppGarageCar=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 2ad092f6 2026-12-19 | ガレージで最初に見せる車の番号 |
| `-SimAppHeatShimmerGain=` | 値 | 製品の設定 | CourseHeatShimmer.h |  | 0b935d77 2026-12-26 | 陽炎の強さの倍率（既定 1、0〜20）。目で強さを決めるため |
| `-SimAppLaps=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp | 9 | 2931509a 2026-12-08 | 周回数（1〜50、既定 5）。メニューを出さずに始める |
| `-SimAppLightRain` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp | 3 | 777d603a 2026-12-13 | 小雨 |
| `-SimAppMixed=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 2931509a 2026-12-08 | 車種の混ぜ方 |
| `-SimAppNoBarAutoHide` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーを隠さない（BarAutoHide より優先） |
| `-SimAppNoDirector` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | 6098d3c3 2026-12-08 | 自動の中継カメラを切り、固定カメラにする |
| `-SimAppNoHud` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp | 1 | 6715d7f8 2026-12-08 | 計時タワーと再生バーを出さない |
| `-SimAppNoInstantReplay` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | dea019ba 2026-12-12 | 即時リプレイを切る |
| `-SimAppNoPip` | スイッチ | 製品の設定 | RaceBattlePip.cpp |  | 21b3ba06 2026-12-13 | 子画面（バトル・ピット）を切る |
| `-SimAppNoRaceAudio` | スイッチ | 製品の設定 | RaceAudio.cpp | 1 | 616f9767 2026-12-12 | レース音を全部切る |
| `-SimAppNoRearView` | スイッチ | 製品の設定 | GT3RearView.cpp |  | e61f9754 2026-12-12 | 運転席のバックミラー映像を切る |
| `-SimAppNoRoster` | スイッチ | 製品の設定 | RaceRoster.h |  | 21b3ba06 2026-12-13 | 選手名を使わず車番だけにする |
| `-SimAppNoSurround51` | スイッチ | 製品の設定 | RaceAudio.cpp |  | 21b3ba06 2026-12-13 | 5.1ch を切る（Surround51 より優先） |
| `-SimAppNoVenueWalls` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp | 10 | 1a9c0e03 2026-12-23 | 会場（壁・退避路・景色・開始メニュー）を無しにする |
| `-SimAppPip` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp, SimAppOptions.h | 1 | 21b3ba06 2026-12-13 | 子画面を出す。スクリプト実行中でも出す |
| `-SimAppPreset=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp |  | 2931509a 2026-12-08 | シミュレーションの設定 SIM_PRESET_* |
| `-SimAppResetHeardMemory` | スイッチ | 製品の設定 | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 前のレースで聞いた実況の文の記憶を消す |
| `-SimAppRoad` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp | 6 | af94a0fa 2026-12-14 | Road Sport で、メニューを出さずに始める |
| `-SimAppSeed=` | 値 | 製品の設定 | RaceSpectatorGameMode.cpp | 13 | a55dd2eb 2026-12-08 | レースの種（省略すると起動のたびに別） |
| `-SimAppSeries=` | 値 | 製品の設定 | RaceSpectatorGameModeSeries.cpp |  | b7df050f 2026-12-25 | このファイルの成績を使ったシリーズの1レースにする（なければ新しく作る） |
| `-SimAppSmokeDeg=` | 値 | 製品の設定 | RaceDust.cpp |  | 0fb38664 2026-12-13 | 煙を出す横滑り角[度]（既定 10） |
| `-SimAppSmokeSlip=` | 値 | 製品の設定 | RaceDust.cpp |  | 2cef6482 2026-12-16 | 煙を出すタイヤの滑り（既定 0.20） |
| `-SimAppSunPath=` | 値 | 製品の設定 | ClearSkyAppearance.h, CourseLook.h |  | 3258bfa1 2026-12-18 | 太陽の時刻。morning / noon / sunset / default |
| `-SimAppSurround51` | スイッチ | 製品の設定 | RaceAudio.cpp |  | 21b3ba06 2026-12-13 | 5.1ch にする |
| `-SimAppTestDrive` | スイッチ | 製品の設定 | RaceSpectatorGameMode.cpp |  | b438317d 2026-12-19 | ガレージの車で試乗を始める |
| `-SimAppVenueScreenBrightness=` | 値 | 製品の設定 | VenueScreens.cpp |  | ce359be2 2026-12-24 | 会場の順位画面の明るさ（既定 3） |
| `-SimAppNoAoyamaStructure` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | 740324b8 2026-12-18 | 青山の構造物の材質を使わない |
| `-SimAppNoAoyamaSurface` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | 616f9767 2026-12-12 | 青山の路面の材質を使わない |
| `-SimAppNoAsides` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 実況の余談を言わない |
| `-SimAppNoBackdropWoods` | スイッチ | 機能を切る（既定は入） | VenueBackdropBuildings.inl, VenueBackdropWoods.inl |  | bcec9050 2026-12-24 | 奥の林と建物を出さない |
| `-SimAppNoBackgroundFill` | スイッチ | 機能を切る（既定は入） | VenueFacilities.cpp |  | d7cc7598 2026-12-21 | 背景を埋める物を出さない |
| `-SimAppNoBrakeGlow` | スイッチ | 機能を切る（既定は入） | RaceImpactFx.cpp |  | 21b3ba06 2026-12-13 | ブレーキの赤熱を切る |
| `-SimAppNoClassExhaust` | スイッチ | 機能を切る（既定は入） | CourseLook.h |  | e689f314 2026-12-26 | フォーミュラと一般車の排気の揺らぎと、一般車の炎を出さない |
| `-SimAppNoCloudDrift` | スイッチ | 機能を切る（既定は入） | VenueMotion.h |  | c91df739 2026-12-23 | 雲の流れを止める |
| `-SimAppNoCornerCompare` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | cb1742b9 2026-12-24 | 2台のコーナーごとの比較（2周続けて速い・遅い、直線の最高速、ブレーキの奥さ）を言わない |
| `-SimAppNoCrowdReaction` | スイッチ | 機能を切る（既定は入） | VenueCrowdAnimation.cpp |  | d36184b4 2026-12-16 | 観客の反応を切る |
| `-SimAppNoDust` | スイッチ | 機能を切る（既定は入） | CourseLook.h, RaceDust.cpp |  | 0fb38664 2026-12-13 | 土煙・タイヤスモークを切る |
| `-SimAppNoEmblems` | スイッチ | 機能を切る（既定は入） | RoadCarGrid.cpp |  | cb4cb597 2026-12-20 | Road の車のエンブレムを付けない |
| `-SimAppNoFactMemory` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 実況の事実の記憶（同じ差・同じ2台の休み）を使わない |
| `-SimAppNoGridShow` | スイッチ | 機能を切る（既定は入） | RaceSpectatorGameModeGrid.cpp |  | acb8cb93 2026-12-24 | レース前の約25秒の場面を出さない |
| `-SimAppNoGridTalk` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 8ec7fe10 2026-12-24 | レース前の映像の間に実況が話さない（場内アナウンスだけになる） |
| `-SimAppNoGT3Afterfire` | スイッチ | 機能を切る（既定は入） | GT3Effects.cpp |  | 616f9767 2026-12-12 | GT3 の排気の炎を切る |
| `-SimAppNoGT3Cockpit` | スイッチ | 機能を切る（既定は入） | GT3Cockpit.cpp |  | 616f9767 2026-12-12 | GT3 の運転席を作らない |
| `-SimAppNoGT3Effects` | スイッチ | 機能を切る（既定は入） | GT3Effects.cpp |  | 616f9767 2026-12-12 | GT3 の車の効果を全部切る（熱、排気の炎、尾灯、車体の汚れ、タイヤの跡） |
| `-SimAppNoGT3Heat` | スイッチ | 機能を切る（既定は入） | GT3Effects.cpp |  | 616f9767 2026-12-12 | GT3 の熱のゆらぎを切る |
| `-SimAppNoHeardMemory` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 前のレースで聞いた実況の文の記憶を使わない |
| `-SimAppNoHeatShimmer` | スイッチ | 機能を切る（既定は入） | CourseLook.h |  | 0b935d77 2026-12-26 | 長い直線の陽炎を出さない |
| `-SimAppNoImpactFx` | スイッチ | 機能を切る（既定は入） | RaceImpactFx.cpp |  | 21b3ba06 2026-12-13 | 接触の火花・ブレーキの赤熱を全部切る |
| `-SimAppNoIncidentReplay` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp, RaceSpectatorGameMode.cpp |  | b7c0e4f0 2026-12-24 | スピン・接触・コースオフのリプレイと、リプレイの前後のひとことを使わない |
| `-SimAppNoIntensity` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 8ec7fe10 2026-12-24 | 同じ2台の争いを、落ち着いた・普通・熱いの3段階で話し分けるのをやめる |
| `-SimAppNoLensDrops` | スイッチ | 機能を切る（既定は入） | CourseLook.h |  | e689f314 2026-12-26 | 雨のとき、コース脇のカメラのレンズに水滴を付けない |
| `-SimAppNoLivery` | スイッチ | 機能を切る（既定は入） | RaceSpectatorGameMode.cpp |  | 850c208e 2026-12-09 | 車体のデザインを貼らない |
| `-SimAppNoMown` | スイッチ | 機能を切る（既定は入） | VenueScene.cpp |  | 7188e0e2 2026-12-15 | 芝の刈り目を出さない |
| `-SimAppNoPaddockActivity` | スイッチ | 機能を切る（既定は入） | VenueFacilities.cpp |  | 6ff5e12b 2026-12-16 | パドックの係員と台車を出さない |
| `-SimAppNoPitCrew` | スイッチ | 機能を切る（既定は入） | PitCrewPlayback.cpp, RaceSpectatorGameMode.cpp | 1 | 922870b4 2026-12-12 | ピット作業員を出さない |
| `-SimAppNoPitMarkings` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | b7b84716 2026-12-12 | ピットの路面表示を出さない |
| `-SimAppNoPostRace` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | レース後のまとめに足した文（ドライバー・オブ・ザ・デイ）を言わない |
| `-SimAppNoPredictions` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 実況の予想と追いつく見通しを言わない |
| `-SimAppNoRadioStrategy` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | ピットインの無線の放送と、ドライバーが差を聞くやり取りを使わない |
| `-SimAppNoRidges` | スイッチ | 機能を切る（既定は入） | SimAppOptions.h |  | 616f9767 2026-12-12 | 遠景の山並みを出さない |
| `-SimAppNoRoadEdge` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | 616f9767 2026-12-12 | 路肩の作り込みを出さない |
| `-SimAppNoRubberLine` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | 616f9767 2026-12-12 | 走行ラインのゴムの跡を出さない |
| `-SimAppNoRunoffWear` | スイッチ | 機能を切る（既定は入） | VenueRoadEdge.inl |  | d7cc7598 2026-12-21 | 退避路の傷みを出さない |
| `-SimAppNoSeriesTalk` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | b7df050f 2026-12-25 | 実況がシリーズ（ランキング、前のレースでの接触など）を話さない。順位表と保存はそのまま |
| `-SimAppNoSparks` | スイッチ | 機能を切る（既定は入） | RaceImpactFx.cpp |  | 21b3ba06 2026-12-13 | 火花を切る |
| `-SimAppNoSpectatorBanks` | スイッチ | 機能を切る（既定は入） | VenueSpectatorBanks.h |  | 5369c76f 2026-12-20 | 観客席の土手を出さない |
| `-SimAppNoSponsorArt` | スイッチ | 機能を切る（既定は入） | VenueSponsors.h |  | f06fb92b 2026-12-21 | 看板の絵を出さない |
| `-SimAppNoStorylines` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | 3e4cdfc0 2026-12-21 | 実況の物語の回収を使わない |
| `-SimAppNoStrategyTalk` | スイッチ | 機能を切る（既定は入） | RaceAudio.cpp |  | cb1742b9 2026-12-24 | 作戦の説明（アンダーカットなどのピットの結果、タイヤの新しさ、ペースの切り替え）を言わない |
| `-SimAppNoSurfaceWear` | スイッチ | 機能を切る（既定は入） | SimAppOptions.h |  | e61f9754 2026-12-12 | 車体の汚れと、路面のゴムの跡・タイヤかすを出さない |
| `-SimAppNoTireSpray` | スイッチ | 機能を切る（既定は入） | CourseLook.h, RaceWetVisuals.cpp |  | 11bff2bf 2026-12-13 | タイヤの水しぶきを切る |
| `-SimAppNoTracksideCrowd` | スイッチ | 機能を切る（既定は入） | VenueFacilities.cpp |  | d7cc7598 2026-12-21 | コース脇の観客を出さない |
| `-SimAppNoTracksideFurniture` | スイッチ | 機能を切る（既定は入） | SimAppOptions.h |  | 70fb83c0 2026-12-19 | コース脇の設備（旗ポストなど）を出さない |
| `-SimAppNoTreeSway` | スイッチ | 機能を切る（既定は入） | VenueMotion.h | 1 | c91df739 2026-12-23 | 木の揺れを止める |
| `-SimAppNoVenueFlags` | スイッチ | 機能を切る（既定は入） | VenueFacilities.cpp |  | d7cc7598 2026-12-21 | 会場の旗を出さない |
| `-SimAppNoVenuePA` | スイッチ | 機能を切る（既定は入） | RaceVenuePA.cpp |  | 677e5f58 2026-12-21 | 場内放送を切る |
| `-SimAppNoVenuePolish` | スイッチ | 機能を切る（既定は入） | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場の細かい作り込みを省く |
| `-SimAppNoVenueScenery` | スイッチ | 機能を切る（既定は入） | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場の景色だけを作らない（壁と路面は残る） |
| `-SimAppNoVenueScreens` | スイッチ | 機能を切る（既定は入） | VenueScreens.cpp |  | ce359be2 2026-12-24 | 会場の順位画面4基を出さない |
| `-SimAppNoWallArt` | スイッチ | 機能を切る（既定は入） | TrackMesh.cpp |  | 616f9767 2026-12-12 | 壁の装飾を出さない |
| `-SimAppNoWheelspinSmoke` | スイッチ | 機能を切る（既定は入） | CourseLook.h |  | ca6c6d1a 2026-12-26 | 空転（発進・加速）の煙を出さない |
| `-SimAppNoWoodland` | スイッチ | 機能を切る（既定は入） | VenueLandscape.inl |  | 616f9767 2026-12-12 | 森を出さない |
| `-SimAppNoYellowFlags` | スイッチ | 機能を切る（既定は入） | RaceYellowFlags.cpp |  | 21b3ba06 2026-12-13 | 黄旗の表示を切る |
| `-SimAppLegacyCanopyTone` | スイッチ | 前の動きに戻す | CourseLook.h |  | 0b935d77 2026-12-26 | 木ごとの色のばらつきをやめ、木の色を元に戻す |
| `-SimAppLegacyClearSky` | スイッチ | 前の動きに戻す | ClearSkyAppearance.h, VenueMotion.h |  | d342d068 2026-12-13 | 晴れの空の調整を使わない（旧い空） |
| `-SimAppLegacyDayLight` | スイッチ | 前の動きに戻す | CourseLook.h |  | 58421ad0 2026-12-25 | 昼の太陽の色・空の明るさ・色調を、写真に合わせる前の暖色に戻す |
| `-SimAppLegacyDust` | スイッチ | 前の動きに戻す | CourseLook.h |  | ca6c6d1a 2026-12-26 | 芝・砂利の土ぼこりと小石、横滑りの煙、接触のほこりを前の形に戻す |
| `-SimAppLegacyGroundTone` | スイッチ | 前の動きに戻す | CourseLook.h |  | 58421ad0 2026-12-25 | 芝・砂利・舗装のランオフの色を、写真に合わせる前に戻す |
| `-SimAppLegacyHaze` | スイッチ | 前の動きに戻す | CourseLook.h |  | 0b935d77 2026-12-26 | 遠景のかすみを、写真に合わせる前の暗い青に戻す |
| `-SimAppLegacyLockSmoke` | スイッチ | 前の動きに戻す | CourseLook.h |  | ca6c6d1a 2026-12-26 | ロックアップの煙を前の形（灰色の玉）に戻す |
| `-SimAppLegacyRainSky` | スイッチ | 前の動きに戻す | CourseLook.h |  | e689f314 2026-12-26 | 雨の空・霧・光を前の値に戻す |
| `-SimAppLegacyRainTrail` | スイッチ | 前の動きに戻す | CourseLook.h |  | 7de4a97e 2026-12-26 | 雨の間接光の設定を前に戻す（車の後ろに影が何本も残る） |
| `-SimAppLegacyRoadFinish` | スイッチ | 前の動きに戻す | CourseLook.h |  | 58421ad0 2026-12-25 | 路面と縁石の材質（まだら・走行方向の筋・タイヤの汚れ）を、写真に合わせる前に戻す |
| `-SimAppLegacySparks` | スイッチ | 前の動きに戻す | CourseLook.h |  | ca6c6d1a 2026-12-26 | 火花を全クラス共通の前の形に戻し、フォーミュラの底の火花を出さない |
| `-SimAppLegacyWetGlass` | スイッチ | 前の動きに戻す | CourseLook.h |  | d15b7205 2026-12-26 | 雨のワイパーと水滴を、GT3 の車内だけに戻す（一般車と外からの眺めでは描かない） |
| `-SimAppLegacyWetRoad` | スイッチ | 前の動きに戻す | CourseLook.h |  | e689f314 2026-12-26 | 雨の路面（水たまりの縁、波紋、濡れた芝と砂利）を前の形に戻す |
| `-SimAppNoClassBrakeGlow` | スイッチ | 前の動きに戻す | CourseLook.h |  | e689f314 2026-12-26 | ブレーキの光を前の形（GT3 だけの一様な輪）に戻す |
| `-SimAppNoClassTyreMarks` | スイッチ | 前の動きに戻す | CourseLook.h |  | 58421ad0 2026-12-25 | 走行中のタイヤの跡を元に戻す（GT3 だけ、縁の硬い跡） |
| `-SimAppNoCrowdSplit` | スイッチ | 前の動きに戻す | VenueFacilities.cpp |  | b0f7cfa0 2026-12-23 | スタンドと土手の観客を区画に分けず1つにまとめる |
| `-SimAppNoCrowdThrottle` | スイッチ | 前の動きに戻す | VenueCrowdAnimation.h |  | bce27e1f 2026-12-22 | 観客の姿勢を 20 Hz 刻みではなく毎フレーム更新する |
| `-SimAppNoFastRail` | スイッチ | 前の動きに戻す | TrackMesh.cpp |  | 616f9767 2026-12-12 | 高速区間のガードレールを旧い単純な形で描く |
| `-SimAppNoGroundVariation` | スイッチ | 前の動きに戻す | VenueGround.h | 1 | 7b6ea0d3 2026-12-24 | 芝と砂利のむらを消し、元の均一な材質にする |
| `-SimAppNoReplayHold` | スイッチ | 前の動きに戻す | RaceSpectatorGameMode.cpp |  | b7c0e4f0 2026-12-24 | リプレイが実況の文の終わりを待たず、始まったあとも並走などで生中継に戻る（以前の動き） |
| `-SimAppNoReplayHoldPA` | スイッチ | 前の動きに戻す | RaceAudio.cpp |  | fb4a048c 2026-12-24 | リプレイが場内放送の文の終わりを待たない（2026-12-24 より前の動き） |
| `-SimAppNoRigSight` | スイッチ | 前の動きに戻す | RaceSpectatorGameMode.cpp |  | 9934d26c 2026-12-19 | カメラ選びに見通しを使わない（旧い動き） |
| `-SimAppNoRoosterTail` | スイッチ | 前の動きに戻す | CourseLook.h |  | e689f314 2026-12-26 | 雨の水の柱と水煙を出さず、前の低い霧に戻す |
| `-SimAppNoTopicScore` | スイッチ | 前の動きに戻す | RaceAudio.cpp | 1 | 3e4cdfc0 2026-12-21 | 実況の話題を点数で選ばず、旧い順番と間隔で選ぶ |
| `-SimAppNoVenuePAEcho` | スイッチ | 前の動きに戻す | RaceAudio.cpp |  | 11f9acae 2026-12-25 | 場内放送を最寄りのスピーカー1か所だけにし、響きをつけない |
| `-SimAppNoVenuePALift` | スイッチ | 前の動きに戻す | RaceAudio.cpp |  | a6ab0ba9 2026-12-24 | 場内放送を大きくせず、周りの音も下げない（2026-12-24 より前の音量） |
| `-SimAppNoVenueSight` | スイッチ | 前の動きに戻す | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場の物による見通しの遮りをカメラ選びに使わない |
| `-SimAppAudioCapture=` | 値 | 検証・計測・撮影 | RaceAudio.cpp | 3 | 616f9767 2026-12-12 | 音を WAV に書き出す先 |
| `-SimAppAudioCaptureNoDownshift` | スイッチ | 検証・計測・撮影 | RaceAudio.cpp |  | 616f9767 2026-12-12 | 書き出し時、シフトダウンの音を除く |
| `-SimAppAudioCaptureSeconds=` | 値 | 検証・計測・撮影 | RaceAudio.cpp | 1 | 6413b52d 2026-12-24 | 書き出す長さ（秒、1〜1800、既定 135）。指定すると一時停止の間は書き出さない |
| `-SimAppAudioReferenceAcoustics` | スイッチ | 検証・計測・撮影 | RaceAudio.cpp |  | e61f9754 2026-12-12 | 書き出し時、比較用の音響にする |
| `-SimAppAudioReferenceCabinContacts` | スイッチ | 検証・計測・撮影 | RaceAudio.cpp |  | dea019ba 2026-12-12 | 車内の接触音を比較用の旧い音にする |
| `-SimAppAudioSilentDeviceCheck` | スイッチ | 検証・計測・撮影 | RaceAudio.cpp | 2 | 616f9767 2026-12-12 | ごく小さい音量（0.8%）で出力機器を確かめる |
| `-SimAppAudioSolo=` | 値 | 検証・計測・撮影 | RaceAudio.cpp | 1 | 616f9767 2026-12-12 | 書き出し時、この番号（1〜）の車の音だけを残す |
| `-SimAppBarLog=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーの表示・非表示の記録の出力先 |
| `-SimAppBarReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーの状態の出力先 |
| `-SimAppBoardReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | bf10b359 2026-12-12 | 計時タワーの記録の出力先 |
| `-SimAppBrakeSmokeReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | a92ae53e 2026-12-13 | ブレーキ煙の記録の出力先 |
| `-SimAppBroadcastHudReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | e61f9754 2026-12-12 | 中継の画面表示の記録の出力先 |
| `-SimAppBroadcastIntroCapture=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b1096525 2026-12-13 | 導入画面の画像の出力先 |
| `-SimAppBroadcastIntroReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b1096525 2026-12-13 | 導入画面の記録の出力先 |
| `-SimAppBroadcastReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | e61f9754 2026-12-12 | 中継の内容の記録の出力先 |
| `-SimAppCockpitMouseReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | 616f9767 2026-12-12 | 運転席視点のマウス操作の記録の出力先 |
| `-SimAppDebugVenue` | スイッチ | 検証・計測・撮影 | TrackMesh.cpp |  | 616f9767 2026-12-12 | 会場の壁を検査用の色で描く |
| `-SimAppDirectorTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 080b340f 2026-12-09 | 自動カメラの規則の自己試験をして終わる |
| `-SimAppDisplayPresetTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | df28d008 2026-12-13 | 画面サイズの選択の自己試験 |
| `-SimAppDriveInput=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b438317d 2026-12-19 | 試乗の入力を固定する（throttle_brake_steer。例 1_0_-0.2） |
| `-SimAppDriveLog` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b438317d 2026-12-19 | 試乗の状態をログに出す |
| `-SimAppEmblemProfile` | スイッチ | 検証・計測・撮影 | RoadEmblems.h |  | cb4cb597 2026-12-20 | 前後の車体面の断面（エンブレムを付ける位置の検査用）をログに出す |
| `-SimAppEnableBroadcastIntro` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b1096525 2026-12-13 | 自動実行でも中継の導入画面を出す |
| `-SimAppEnableGridShow` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameModeGrid.cpp |  | acb8cb93 2026-12-24 | 検査や撮影の起動でも、レース前の場面を出す（ふだんは開始メニューから選んだレースだけ） |
| `-SimAppEnableInstantReplay` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | dea019ba 2026-12-12 | 自動実行でも即時リプレイを使う |
| `-SimAppExportFacilityObj` | スイッチ | 検証・計測・撮影 | VenueFacilities.cpp |  | 88e9bd36 2026-12-19 | 施設のメッシュを OBJ に書き出す |
| `-SimAppFacilityTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場の施設の自己試験をして終わる |
| `-SimAppFieldFinishTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 全車ゴールの判定の自己試験をして終わる |
| `-SimAppFinishReviewReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 8b33ca14 2026-12-13 | ゴール後の振り返りの記録の出力先 |
| `-SimAppFixedPitProbe` | スイッチ | 検証・計測・撮影 | PitCrewPlayback.cpp | 1 | e1cbec71 2026-12-14 | 検査用のピット撮影カメラを、車に付けず作業場所に固定する |
| `-SimAppFlagPostReport=` | 値 | 検証・計測・撮影 | VenueFlagPosts.inl |  | 70fb83c0 2026-12-19 | 旗ポストの配置の出力先 |
| `-SimAppFreezeCrowd` | スイッチ | 検証・計測・撮影 | SimAppOptions.h |  | 6454354e 2026-12-16 | 観客と係員の動きを止める |
| `-SimAppGarageDistance=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 74415a40 2026-12-19 | 撮影用。ガレージのカメラの距離[cm] |
| `-SimAppGarageFocal=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 74415a40 2026-12-19 | 撮影用。ガレージのカメラの焦点距離[mm] |
| `-SimAppGarageFocus=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 74415a40 2026-12-19 | 撮影用。ガレージのカメラが見る高さ |
| `-SimAppGarageMenuTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 2ad092f6 2026-12-19 | メニューから V キーでガレージに入る自動確認 |
| `-SimAppGaragePhoto=` | 値 | 検証・計測・撮影 | SimAppOptions.h |  | 9badf3b6 2026-12-21 | 撮影用。Road のガレージ写真のカメラ指定（Script= が必要） |
| `-SimAppGaragePhotoBrake` | スイッチ | 検証・計測・撮影 | RoadCarGrid.cpp |  | 9badf3b6 2026-12-21 | ガレージ写真で尾灯を点ける |
| `-SimAppGaragePhotoThrottle=` | 値 | 検証・計測・撮影 | RoadCarGrid.cpp |  | d13c63e9 2026-12-25 | ガレージの撮影で使うアクセル開度（0〜1）。吸気口のフラップの確認用 |
| `-SimAppGaragePitch=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 74415a40 2026-12-19 | 撮影用。ガレージのカメラの上下角[度] |
| `-SimAppGarageSeatPitch=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | c33a8006 2026-12-20 | 撮影用。ガレージの運転席視点の上下角[度] |
| `-SimAppGarageYaw=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 74415a40 2026-12-19 | 撮影用。ガレージのカメラの水平角[度] |
| `-SimAppGT3CockpitReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 616f9767 2026-12-12 | GT3 の運転席の記録の出力先 |
| `-SimAppGT3Report=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | GT3 の車の報告の出力先 |
| `-SimAppHdrReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | cd96b687 2026-12-17 | HDR の自己試験の出力先 |
| `-SimAppHdrTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | cd96b687 2026-12-17 | HDR 出力の自己試験 |
| `-SimAppHudAutoHideReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーの自己試験の出力先 |
| `-SimAppHudAutoHideTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 3e8f24ed 2026-12-19 | 操作バーの自動非表示の自己試験 |
| `-SimAppImmersionReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 21b3ba06 2026-12-13 | 臨場感の項目の記録の出力先 |
| `-SimAppInstantReplayReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | dea019ba 2026-12-12 | 即時リプレイの記録の出力先 |
| `-SimAppInstantReplayTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | dea019ba 2026-12-12 | 即時リプレイの自己試験をして終わる |
| `-SimAppLandscapeReport=` | 値 | 検証・計測・撮影 | VenueLandscape.inl |  | 616f9767 2026-12-12 | 地形の記録の出力先 |
| `-SimAppLiveCameraReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b05630ad 2026-12-13 | ライブカメラの記録の出力先 |
| `-SimAppLiveCameraTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | b05630ad 2026-12-13 | ライブカメラの自己試験をして終わる |
| `-SimAppMenuRoundTrip=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 82996989 2026-12-13 | メニュー→レース→メニューの往復確認の出力先 |
| `-SimAppModelReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 車のモデルの記録の出力先 |
| `-SimAppOut=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 8 | cc1fe72c 2026-12-08 | スクリーンショットなどの出力先（既定 target/app1） |
| `-SimAppPitCompareReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | dea019ba 2026-12-12 | ピット比較の記録の出力先 |
| `-SimAppPitCrewReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | 922870b4 2026-12-12 | ピット作業員の記録の出力先 |
| `-SimAppR35CorrScale=` | 値 | 検証・計測・撮影 | RoadR35Measured.h |  | d984ae50 2026-12-20 | 検査用。GT-R の形の補正の強さ |
| `-SimAppRaceHudCapture=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 7a3d6479 2026-12-12 | レース開始直後の画面の画像の出力先 |
| `-SimAppRaceMenuCapture=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 7a3d6479 2026-12-12 | 開始メニューの画像の出力先 |
| `-SimAppRaceMenuReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 7a3d6479 2026-12-12 | 開始メニューの確認結果の出力先 |
| `-SimAppRaceMenuTest=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 7a3d6479 2026-12-12 | 開始メニューの自動確認（5-key、8-click、formula-click、road-key など） |
| `-SimAppRaceMenuTestDamage` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | a92ae53e 2026-12-13 | 開始メニューの確認で損傷ありを選ぶ |
| `-SimAppRaceMenuTestRain` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 777d603a 2026-12-13 | 開始メニューの確認で雨を選ぶ |
| `-SimAppRaceReport` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | 616f9767 2026-12-12 | メニューを出さずに始め、フレーム時間を集計する。結果のファイルは `-SimAppRaceReport=` を付けたときだけ書く |
| `-SimAppRaceReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | 616f9767 2026-12-12 | レース結果の報告の出力先 |
| `-SimAppResolutionReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | 616f9767 2026-12-12 | 画面サイズの報告の出力先 |
| `-SimAppResolutionTestDesktop` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 616f9767 2026-12-12 | 画面なし実行で、画面を 3840x2160 とみなす |
| `-SimAppRoadBounds` | スイッチ | 検証・計測・撮影 | RoadCarGrid.cpp |  | cb4cb597 2026-12-20 | Road の車の寸法をログに出す |
| `-SimAppRoadDetailTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 路面まわりの自己試験をして終わる |
| `-SimAppRoadEdgeReport=` | 値 | 検証・計測・撮影 | TrackMesh.cpp |  | 616f9767 2026-12-12 | 路肩の作り込みの記録の出力先 |
| `-SimAppRoadMeshDump=` | 値 | 検証・計測・撮影 | SimAppOptions.h |  | 7cb1ba7d 2026-12-23 | Road の車のメッシュと処理時間の出力先フォルダ |
| `-SimAppRoadPhotoIsolate` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 2 | b38edeeb 2026-12-18 | Road の車を単独で写す撮影用 |
| `-SimAppScript=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 12 | 6715d7f8 2026-12-08 | 再生の操作を並べた文字列（`;` 区切り。RunScript()） |
| `-SimAppSeconds=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 9 | a55dd2eb 2026-12-08 | N 秒分のレースを再生し、集計を記録して終わる（0 = 終わらない） |
| `-SimAppSettingsCapture=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | f10142ad 2026-12-12 | 設定画面の画像の出力先 |
| `-SimAppSettingsReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | f10142ad 2026-12-12 | 設定画面の確認結果の出力先 |
| `-SimAppSettingsTest=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | f10142ad 2026-12-12 | 設定画面の自動確認の種類 |
| `-SimAppSightReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 9934d26c 2026-12-19 | 放送中のカメラの見通しをフレームごとに記録する先 |
| `-SimAppStopAtFinish` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 616f9767 2026-12-12 | 全車のゴールで計算を止める |
| `-SimAppStudioCd=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | cf5bc837 2026-12-19 | 撮影用。ガレージの照明の明るさ |
| `-SimAppTimingReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp | 1 | 616f9767 2026-12-12 | フレーム時間の記録の出力先 |
| `-SimAppVenuePATest` | スイッチ | 検証・計測・撮影 | RaceVenuePA.cpp |  | 677e5f58 2026-12-21 | 場内放送の自己試験 |
| `-SimAppVenueProbe=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場を作る段階ごとの進み具合の出力先 |
| `-SimAppVenueScreenTrace=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp, VenueScreens.cpp | 2 | ce359be2 2026-12-24 | 会場の順位画面に描いた内容の記録（CSV）の出力先。`tools/check_venue_screens.py` で照合する |
| `-SimAppVenueSightTest` | スイッチ | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | 616f9767 2026-12-12 | 会場の見通しの自己試験をして終わる |
| `-SimAppVoiceCastReport=` | 値 | 検証・計測・撮影 | RaceAudio.cpp | 4 | 5c961433 2026-12-12 | 実況・無線の再生記録の出力先 |
| `-SimAppWallArtReport=` | 値 | 検証・計測・撮影 | TrackMesh.cpp |  | 616f9767 2026-12-12 | 壁の装飾の記録の出力先 |
| `-SimAppWetVisualReport=` | 値 | 検証・計測・撮影 | RaceSpectatorGameMode.cpp |  | a92ae53e 2026-12-13 | 雨の見た目の記録の出力先 |
| `-SimAppFacilityStaticPrototype` | スイッチ | そのほか | VenueFacilities.cpp |  | 88e9bd36 2026-12-19 | 試作。施設を静的メッシュで描く |
| `-SimAppPreroll=` | 値 | そのほか | RaceSpectatorGameMode.cpp | 7 | a55dd2eb 2026-12-08 | 再生を始める前に先に計算する秒数（既定 10） |
| `-SimAppRoadStockFinish` | スイッチ | そのほか | RoadCarGrid.cpp | 1 | 0c6c0998 2026-12-15 | Road の車の塗装と車内の色を元の仕上げにする |

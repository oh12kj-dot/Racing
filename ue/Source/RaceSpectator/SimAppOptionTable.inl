// Every command-line option the app reads. This table is the only place that names them: SimAppOptions.h
// makes one member per row, SimAppOptions.cpp fills them once at start, and tools/list_simapp_options.py
// writes docs/simapp-options.md from it (CI checks that). Add an option by adding a row.
//
//   SIMAPP_SWITCH(bMember, "SimAppName",  Class, "date added", "when it may go", "what it does")   -SimAppName
//   SIMAPP_VALUE (Member, Type, "SimAppName=", Class, "default", ...)   -SimAppName=value; it ends at a comma or a space
//   SIMAPP_LINE  (Member, "SimAppName=", Class, "default", ...)         text up to the next space, commas included
//   SIMAPP_ENGINE(bMember, "Name", ...)                      a switch of the engine that the app looks at too
//
// Class: Product = a setting of the product; Off = turns a feature off; Revert = brings the former behaviour
// back (needs "when it may go"); Check = tests, measuring and pictures; Other.
//
// A file that includes this defines only the macros it needs; the others expand to nothing, and all are
// undefined again at the end.
#ifndef SIMAPP_SWITCH
#define SIMAPP_SWITCH(...)
#endif
#ifndef SIMAPP_VALUE
#define SIMAPP_VALUE(...)
#endif
#ifndef SIMAPP_LINE
#define SIMAPP_LINE(...)
#endif
#ifndef SIMAPP_ENGINE
#define SIMAPP_ENGINE(...)
#endif
#ifndef SIMAPP_PANEL_GROUP
#define SIMAPP_PANEL_GROUP(...)
#endif
#ifndef SIMAPP_PANEL_CHOICE
#define SIMAPP_PANEL_CHOICE(...)
#endif
#ifndef SIMAPP_PANEL_TOGGLE
#define SIMAPP_PANEL_TOGGLE(...)
#endif
#ifndef SIMAPP_PANEL_SLIDER
#define SIMAPP_PANEL_SLIDER(...)
#endif
#ifndef SIMAPP_PANEL_SWITCH
#define SIMAPP_PANEL_SWITCH(...)
#endif
#ifndef SIMAPP_PANEL_FEATURE
#define SIMAPP_PANEL_FEATURE(...)
#endif
#ifndef SIMAPP_PANEL_NUMBER
#define SIMAPP_PANEL_NUMBER(...)
#endif

// ---- Settings of the product
SIMAPP_SWITCH(bBarAutoHide, "SimAppBarAutoHide", Product, "2026-12-19", "", "操作バーを自動で隠す")
SIMAPP_VALUE(BarIdle, double, "SimAppBarIdle=", Product, "4", "2026-12-19", "", "操作バーが隠れるまでの秒数（既定 4）")
SIMAPP_VALUE(CloudShadowKm, float, "SimAppCloudShadowKm=", Product, "37.5", "2026-12-24", "", "雲の影を計算する範囲の半径（km、37.5〜150、既定 37.5。150 で以前の広さ）")
SIMAPP_SWITCH(bContactDamage, "SimAppContactDamage", Product, "2026-12-13", "", "接触による損傷あり")
SIMAPP_VALUE(ExposureBias, double, "SimAppExposureBias=", Product, "-0.5", "2026-12-13", "", "露出の補正[EV]（-8〜8、既定 -0.5）")
SIMAPP_VALUE(FollowGap, uint32, "SimAppFollowGap=", Product, "1", "2026-12-08", "", "車間の調整 C-d1 + C-d2（0 / 1）")
SIMAPP_SWITCH(bFormula, "SimAppFormula", Product, "2026-12-14", "", "F1 で、メニューを出さずに始める")
SIMAPP_VALUE(Garage, FString, "SimAppGarage=", Product, "なし", "2026-12-19", "", "ガレージで始める。クラス（gt3 / formula / road）")
SIMAPP_VALUE(GarageCar, int32, "SimAppGarageCar=", Product, "0", "2026-12-19", "", "ガレージで最初に見せる車の番号")
SIMAPP_VALUE(HeatShimmerGain, float, "SimAppHeatShimmerGain=", Product, "1", "2026-12-26", "", "陽炎の強さの倍率（既定 1、0〜20）。目で強さを決めるため")
SIMAPP_VALUE(Laps, uint32, "SimAppLaps=", Product, "5", "2026-12-08", "", "周回数（1〜50、既定 5）。メニューを出さずに始める")
SIMAPP_SWITCH(bLightRain, "SimAppLightRain", Product, "2026-12-13", "", "小雨")
SIMAPP_VALUE(Mixed, uint32, "SimAppMixed=", Product, "3（L_Expanded の外では 2）", "2026-12-08", "", "車種の混ぜ方")
SIMAPP_SWITCH(bNoBarAutoHide, "SimAppNoBarAutoHide", Product, "2026-12-19", "", "操作バーを隠さない（BarAutoHide より優先）")
SIMAPP_SWITCH(bNoDirector, "SimAppNoDirector", Product, "2026-12-08", "", "自動の中継カメラを切り、固定カメラにする")
SIMAPP_SWITCH(bNoHud, "SimAppNoHud", Product, "2026-12-08", "", "計時タワーと再生バーを出さない")
SIMAPP_SWITCH(bNoInstantReplay, "SimAppNoInstantReplay", Product, "2026-12-12", "", "即時リプレイを切る")
SIMAPP_SWITCH(bNoPip, "SimAppNoPip", Product, "2026-12-13", "", "子画面（バトル・ピット）を切る")
SIMAPP_SWITCH(bNoRaceAudio, "SimAppNoRaceAudio", Product, "2026-12-12", "", "レース音を全部切る")
SIMAPP_SWITCH(bNoRearView, "SimAppNoRearView", Product, "2026-12-12", "", "運転席のバックミラー映像を切る")
SIMAPP_SWITCH(bPenalties, "SimAppPenalties", Product, "2026-12-28", "", "接触記録・審判・公式結果を有効にする（既定は切、ABI9のレース構成による観戦のみ。スタートメニューの保存済み選択を優先し、ガレージ・試乗は自動OFF）")
SIMAPP_SWITCH(bNoPenalties, "SimAppNoPenalties", Off, "2026-12-28", "", "SimAppPenalties使用時に審議・警告・秒加算の表示と実況だけを隠す（記録・公式順位・得点は維持）")
SIMAPP_SWITCH(bPersona, "SimAppPersona", Product, "2026-12-28", "", "ドライバーの個性を走りに入れて、型の名前を英語で出す（スタートメニューの保存済み選択を優先、ガレージ・試乗は自動OFF）")
SIMAPP_SWITCH(bNoPersona, "SimAppNoPersona", Off, "2026-12-28", "", "個性の型の名前を出さない（走りは変えない）")
SIMAPP_VALUE(Abilities, FString, "SimAppAbilities=", Product, "構成の保存値", "2027-01-01", "", "on: ドライバーの得意・苦手を走りに入れる（個性が on のときだけ）／off: 入れない。この回だけで保存しない")
SIMAPP_SWITCH(bNoAbilities, "SimAppNoAbilities", Off, "2027-01-01", "", "得意・苦手の表示を出さない（走りは変えない）")
SIMAPP_SWITCH(bNoRoster, "SimAppNoRoster", Product, "2026-12-13", "", "選手名を使わず車番だけにする")
SIMAPP_SWITCH(bNoSurround51, "SimAppNoSurround51", Product, "2026-12-13", "", "5.1ch を切る（Surround51 より優先）")
SIMAPP_SWITCH(bNoVenueWalls, "SimAppNoVenueWalls", Product, "2026-12-23", "", "会場（壁・退避路・景色・開始メニュー）を無しにする")
SIMAPP_SWITCH(bPip, "SimAppPip", Product, "2026-12-13", "", "子画面を出す。スクリプト実行中でも出す")
SIMAPP_VALUE(Preset, uint32, "SimAppPreset=", Product, "SIM_PRESET_APP", "2026-12-08", "", "シミュレーションの設定 SIM_PRESET_*")
SIMAPP_SWITCH(bResetHeardMemory, "SimAppResetHeardMemory", Product, "2026-12-21", "", "前のレースで聞いた実況の文の記憶を消す")
SIMAPP_SWITCH(bRoad, "SimAppRoad", Product, "2026-12-14", "", "Road Sport で、メニューを出さずに始める")
SIMAPP_VALUE(Seed, uint64, "SimAppSeed=", Product, "起動のたびに別", "2026-12-08", "", "レースの種（省略すると起動のたびに別）")
SIMAPP_SWITCH(bNoQualifyingCommentary, "SimAppNoQualifyingCommentary", Off, "2026-12-29", "", "予選の結果の表の実況の字幕を出さない")
SIMAPP_VALUE(Qualifying, FString, "SimAppQualifying=", Product, "off", "2026-12-29", "", "on: レースの前に予選をしてグリッドを決める／off: しない。この回だけで保存しない")
SIMAPP_VALUE(QualifyingBoard, int32, "SimAppQualifyingBoard=", Product, "10", "2026-12-29", "", "予選の結果の表を出す秒数（0〜60、0 は出さずにグリッドへ）")
SIMAPP_VALUE(MixedGrid, FString, "SimAppMixedGrid=", Product, "qualifying", "2026-12-29", "", "混走の予選のグリッド。qualifying: 速いクラスが前／slow_first: 遅いクラスが前。この回だけで保存しない")
SIMAPP_VALUE(RaceSetup, FString, "SimAppRaceSetup=", Product, "なし", "2026-12-28", "", "この JSON（Saved/RaceSetup.json と同じ形）の `last` のレースで、メニューを出さずに始める。読むだけ")
SIMAPP_VALUE(Series, FString, "SimAppSeries=", Product, "Saved/Series.txt", "2026-12-25", "", "このファイルの成績を使ったシリーズの1レースにする（なければ新しく作る）")
SIMAPP_VALUE(SmokeDeg, double, "SimAppSmokeDeg=", Product, "10", "2026-12-13", "", "煙を出す横滑り角[度]（既定 10）")
SIMAPP_VALUE(SmokeSlip, double, "SimAppSmokeSlip=", Product, "0.20", "2026-12-16", "", "煙を出すタイヤの滑り（既定 0.20）")
SIMAPP_VALUE(SunPath, FString, "SimAppSunPath=", Product, "default", "2026-12-18", "", "太陽の時刻。morning / noon / sunset / default")
SIMAPP_SWITCH(bSurround51, "SimAppSurround51", Product, "2026-12-13", "", "5.1ch にする")
SIMAPP_SWITCH(bTestDrive, "SimAppTestDrive", Product, "2026-12-19", "", "ガレージの車で試乗を始める")
SIMAPP_VALUE(VenueScreenBrightness, float, "SimAppVenueScreenBrightness=", Product, "3", "2026-12-24", "", "会場の順位画面の明るさ（既定 3）")

// ---- Turn a feature off
SIMAPP_SWITCH(bNoAoyamaStructure, "SimAppNoAoyamaStructure", Off, "2026-12-18", "", "青山の構造物の材質を使わない")
SIMAPP_SWITCH(bNoAoyamaSurface, "SimAppNoAoyamaSurface", Off, "2026-12-12", "", "青山の路面の材質を使わない")
SIMAPP_SWITCH(bNoAsides, "SimAppNoAsides", Off, "2026-12-21", "", "実況の余談を言わない")
SIMAPP_SWITCH(bNoBackdropWoods, "SimAppNoBackdropWoods", Off, "2026-12-24", "", "奥の林と建物を出さない")
SIMAPP_SWITCH(bNoBackgroundFill, "SimAppNoBackgroundFill", Off, "2026-12-21", "", "背景を埋める物を出さない")
SIMAPP_SWITCH(bNoBrakeGlow, "SimAppNoBrakeGlow", Off, "2026-12-13", "", "ブレーキの赤熱を切る")
SIMAPP_SWITCH(bNoClassExhaust, "SimAppNoClassExhaust", Off, "2026-12-26", "", "フォーミュラと一般車の排気の揺らぎと、一般車の炎を出さない")
SIMAPP_SWITCH(bNoCloudDrift, "SimAppNoCloudDrift", Off, "2026-12-23", "", "雲の流れを止める")
SIMAPP_SWITCH(bNoCornerCompare, "SimAppNoCornerCompare", Off, "2026-12-24", "", "2台のコーナーごとの比較（2周続けて速い・遅い、直線の最高速、ブレーキの奥さ）を言わない")
SIMAPP_SWITCH(bNoCrowdReaction, "SimAppNoCrowdReaction", Off, "2026-12-16", "", "観客の反応を切る")
SIMAPP_SWITCH(bNoDust, "SimAppNoDust", Off, "2026-12-13", "", "土煙・タイヤスモークを切る")
SIMAPP_SWITCH(bNoEmblems, "SimAppNoEmblems", Off, "2026-12-20", "", "Road の車のエンブレムを付けない")
SIMAPP_SWITCH(bNoFactMemory, "SimAppNoFactMemory", Off, "2026-12-21", "", "実況の事実の記憶（同じ差・同じ2台の休み）を使わない")
SIMAPP_SWITCH(bNoGridShow, "SimAppNoGridShow", Off, "2026-12-24", "", "レース前の約25秒の場面を出さない")
SIMAPP_SWITCH(bNoGridTalk, "SimAppNoGridTalk", Off, "2026-12-24", "", "レース前の映像の間に実況が話さない（場内アナウンスだけになる）")
SIMAPP_SWITCH(bNoGT3Afterfire, "SimAppNoGT3Afterfire", Off, "2026-12-12", "", "GT3 の排気の炎を切る")
SIMAPP_SWITCH(bNoGT3Cockpit, "SimAppNoGT3Cockpit", Off, "2026-12-12", "", "GT3 の運転席を作らない")
SIMAPP_SWITCH(bNoGT3Effects, "SimAppNoGT3Effects", Off, "2026-12-12", "", "GT3 の車の効果を全部切る（熱、排気の炎、尾灯、車体の汚れ、タイヤの跡）")
SIMAPP_SWITCH(bNoGT3Heat, "SimAppNoGT3Heat", Off, "2026-12-12", "", "GT3 の熱のゆらぎを切る")
SIMAPP_SWITCH(bNoHeardMemory, "SimAppNoHeardMemory", Off, "2026-12-21", "", "前のレースで聞いた実況の文の記憶を使わない")
SIMAPP_SWITCH(bNoHeatShimmer, "SimAppNoHeatShimmer", Off, "2026-12-26", "", "長い直線の陽炎を出さない")
SIMAPP_SWITCH(bNoImpactFx, "SimAppNoImpactFx", Off, "2026-12-13", "", "接触の火花・ブレーキの赤熱を全部切る")
SIMAPP_SWITCH(bNoIncidentReplay, "SimAppNoIncidentReplay", Off, "2026-12-24", "", "スピン・接触・コースオフのリプレイと、リプレイの前後のひとことを使わない")
SIMAPP_SWITCH(bNoIntensity, "SimAppNoIntensity", Off, "2026-12-24", "", "同じ2台の争いを、落ち着いた・普通・熱いの3段階で話し分けるのをやめる")
SIMAPP_SWITCH(bNoLensDrops, "SimAppNoLensDrops", Off, "2026-12-26", "", "雨のとき、コース脇のカメラのレンズに水滴を付けない")
SIMAPP_SWITCH(bNoLivery, "SimAppNoLivery", Off, "2026-12-09", "", "車体のデザインを貼らない")
SIMAPP_SWITCH(bNoMown, "SimAppNoMown", Off, "2026-12-15", "", "芝の刈り目を出さない")
SIMAPP_SWITCH(bNoPaddockActivity, "SimAppNoPaddockActivity", Off, "2026-12-16", "", "パドックの係員と台車を出さない")
SIMAPP_SWITCH(bNoPitCrew, "SimAppNoPitCrew", Off, "2026-12-12", "", "ピット作業員を出さない")
SIMAPP_SWITCH(bNoPitMarkings, "SimAppNoPitMarkings", Off, "2026-12-12", "", "ピットの路面表示を出さない")
SIMAPP_SWITCH(bNoPostRace, "SimAppNoPostRace", Off, "2026-12-21", "", "レース後のまとめに足した文（ドライバー・オブ・ザ・デイ）を言わない")
SIMAPP_SWITCH(bNoPredictions, "SimAppNoPredictions", Off, "2026-12-21", "", "実況の予想と追いつく見通しを言わない")
SIMAPP_SWITCH(bNoRadioStrategy, "SimAppNoRadioStrategy", Off, "2026-12-21", "", "ピットインの無線の放送と、ドライバーが差を聞くやり取りを使わない")
SIMAPP_SWITCH(bNoRidges, "SimAppNoRidges", Off, "2026-12-12", "", "遠景の山並みを出さない")
SIMAPP_SWITCH(bNoRoadEdge, "SimAppNoRoadEdge", Off, "2026-12-12", "", "路肩の作り込みを出さない")
SIMAPP_SWITCH(bNoRubberLine, "SimAppNoRubberLine", Off, "2026-12-12", "", "走行ラインのゴムの跡を出さない")
SIMAPP_SWITCH(bNoRunoffWear, "SimAppNoRunoffWear", Off, "2026-12-21", "", "退避路の傷みを出さない")
SIMAPP_SWITCH(bNoSeriesTalk, "SimAppNoSeriesTalk", Off, "2026-12-25", "", "実況がシリーズ（ランキング、前のレースでの接触など）を話さない。順位表と保存はそのまま")
SIMAPP_SWITCH(bNoSparks, "SimAppNoSparks", Off, "2026-12-13", "", "火花を切る")
SIMAPP_SWITCH(bNoSpectatorBanks, "SimAppNoSpectatorBanks", Off, "2026-12-20", "", "観客席の土手を出さない")
SIMAPP_SWITCH(bNoSponsorArt, "SimAppNoSponsorArt", Off, "2026-12-21", "", "看板の絵を出さない")
SIMAPP_SWITCH(bNoStorylines, "SimAppNoStorylines", Off, "2026-12-21", "", "実況の物語の回収を使わない")
SIMAPP_SWITCH(bNoStrategyTalk, "SimAppNoStrategyTalk", Off, "2026-12-24", "", "作戦の説明（アンダーカットなどのピットの結果、タイヤの新しさ、ペースの切り替え）を言わない")
SIMAPP_SWITCH(bNoSurfaceWear, "SimAppNoSurfaceWear", Off, "2026-12-12", "", "車体の汚れと、路面のゴムの跡・タイヤかすを出さない")
SIMAPP_SWITCH(bNoTireSpray, "SimAppNoTireSpray", Off, "2026-12-13", "", "タイヤの水しぶきを切る")
SIMAPP_SWITCH(bNoTracksideCrowd, "SimAppNoTracksideCrowd", Off, "2026-12-21", "", "コース脇の観客を出さない")
SIMAPP_SWITCH(bNoTracksideFurniture, "SimAppNoTracksideFurniture", Off, "2026-12-19", "", "コース脇の設備（旗ポストなど）を出さない")
SIMAPP_SWITCH(bNoTreeSway, "SimAppNoTreeSway", Off, "2026-12-23", "", "木の揺れを止める")
SIMAPP_SWITCH(bNoVenueFlags, "SimAppNoVenueFlags", Off, "2026-12-21", "", "会場の旗を出さない")
SIMAPP_SWITCH(bNoVenuePA, "SimAppNoVenuePA", Off, "2026-12-21", "", "場内放送を切る")
SIMAPP_SWITCH(bNoVenuePolish, "SimAppNoVenuePolish", Off, "2026-12-12", "", "会場の細かい作り込みを省く")
SIMAPP_SWITCH(bNoVenueScenery, "SimAppNoVenueScenery", Off, "2026-12-12", "", "会場の景色だけを作らない（壁と路面は残る）")
SIMAPP_SWITCH(bNoVenueScreens, "SimAppNoVenueScreens", Off, "2026-12-24", "", "会場の順位画面4基を出さない")
SIMAPP_SWITCH(bNoWallArt, "SimAppNoWallArt", Off, "2026-12-12", "", "壁の装飾を出さない")
SIMAPP_SWITCH(bNoWheelspinSmoke, "SimAppNoWheelspinSmoke", Off, "2026-12-26", "", "空転（発進・加速）の煙を出さない")
SIMAPP_SWITCH(bNoWoodland, "SimAppNoWoodland", Off, "2026-12-12", "", "森を出さない")
SIMAPP_SWITCH(bNoYellowFlags, "SimAppNoYellowFlags", Off, "2026-12-13", "", "黄旗の表示を切る")

// ---- Bring the former behaviour back
SIMAPP_SWITCH(bLegacyCanopyTone, "SimAppLegacyCanopyTone", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "木ごとの色のばらつきをやめ、木の色を元に戻す")
SIMAPP_SWITCH(bLegacyDayLight, "SimAppLegacyDayLight", Revert, "2026-12-25", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "昼の太陽の色・空の明るさ・色調を、写真に合わせる前の暖色に戻す")
SIMAPP_SWITCH(bLegacyDust, "SimAppLegacyDust", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "芝・砂利の土ぼこりと小石、横滑りの煙、接触のほこりを前の形に戻す")
SIMAPP_SWITCH(bLegacyGroundSeams, "SimAppLegacyGroundSeams", Revert, "2026-12-30", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "地面のつなぎ目（ヘアピンの塀の内側、ピットの地面、舗装の色、砂利の端）と雨のちらつきを、直す前の画に戻す")
SIMAPP_SWITCH(bLegacyGroundTone, "SimAppLegacyGroundTone", Revert, "2026-12-25", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "芝・砂利・舗装のランオフの色を、写真に合わせる前に戻す")
SIMAPP_SWITCH(bLegacyHaze, "SimAppLegacyHaze", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "遠景のかすみを、写真に合わせる前の暗い青に戻す")
SIMAPP_SWITCH(bLegacyLockSmoke, "SimAppLegacyLockSmoke", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "ロックアップの煙を前の形（灰色の玉）に戻す")
SIMAPP_SWITCH(bLegacyRainSky, "SimAppLegacyRainSky", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "雨の空・霧・光を前の値に戻す")
SIMAPP_SWITCH(bLegacyRainTrail, "SimAppLegacyRainTrail", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "雨の間接光の設定を前に戻す（車の後ろに影が何本も残る）")
SIMAPP_SWITCH(bLegacyRoadFinish, "SimAppLegacyRoadFinish", Revert, "2026-12-25", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "路面と縁石の材質（まだら・走行方向の筋・タイヤの汚れ）を、写真に合わせる前に戻す")
SIMAPP_SWITCH(bLegacyScreenWater, "SimAppLegacyScreenWater", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "車内から見たフロントガラスの水滴を、景色が曲がって映る粒から、以前の縁取りの板に戻す")
SIMAPP_SWITCH(bLegacySparks, "SimAppLegacySparks", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "火花を全クラス共通の前の形に戻し、フォーミュラの底の火花を出さない")
SIMAPP_SWITCH(bLegacyWetGlass, "SimAppLegacyWetGlass", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "雨のワイパーと水滴を、GT3 の車内だけに戻す（一般車と外からの眺めでは描かない）")
SIMAPP_SWITCH(bLegacyWetRoad, "SimAppLegacyWetRoad", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "雨の路面（水たまりの縁、波紋、濡れた芝と砂利）を前の形に戻す")
SIMAPP_SWITCH(bNoClassBrakeGlow, "SimAppNoClassBrakeGlow", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "ブレーキの光を前の形（GT3 だけの一様な輪）に戻す")
SIMAPP_SWITCH(bNoClassTyreMarks, "SimAppNoClassTyreMarks", Revert, "2026-12-25", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "走行中のタイヤの跡を元に戻す（GT3 だけ、縁の硬い跡）")
SIMAPP_SWITCH(bNoCrowdSplit, "SimAppNoCrowdSplit", Revert, "2026-12-23", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "スタンドと土手の観客を区画に分けず1つにまとめる")
SIMAPP_SWITCH(bNoCrowdThrottle, "SimAppNoCrowdThrottle", Revert, "2026-12-22", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "観客の姿勢を 20 Hz 刻みではなく毎フレーム更新する")
SIMAPP_SWITCH(bNoGroundVariation, "SimAppNoGroundVariation", Revert, "2026-12-24", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "芝と砂利のむらを消し、元の均一な材質にする")
SIMAPP_SWITCH(bNoReplayHold, "SimAppNoReplayHold", Revert, "2026-12-24", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "リプレイが実況の文の終わりを待たず、始まったあとも並走などで生中継に戻る（以前の動き）")
SIMAPP_SWITCH(bNoReplayHoldPA, "SimAppNoReplayHoldPA", Revert, "2026-12-24", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "リプレイが場内放送の文の終わりを待たない（2026-12-24 より前の動き）")
SIMAPP_SWITCH(bNoRoosterTail, "SimAppNoRoosterTail", Revert, "2026-12-26", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "雨の水の柱と水煙を出さず、前の低い霧に戻す")
SIMAPP_SWITCH(bNoTopicScore, "SimAppNoTopicScore", Revert, "2026-12-21", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "実況の話題を点数で選ばず、旧い順番と間隔で選ぶ")
SIMAPP_SWITCH(bNoVenuePAEcho, "SimAppNoVenuePAEcho", Revert, "2026-12-25", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "場内放送を最寄りのスピーカー1か所だけにし、響きをつけない")
SIMAPP_SWITCH(bNoVenuePALift, "SimAppNoVenuePALift", Revert, "2026-12-24", "KJ が前の画や音と比べて、新しい方だけでよいと決めたら", "場内放送を大きくせず、周りの音も下げない（2026-12-24 より前の音量）")

// ---- Tests, measuring and pictures
SIMAPP_VALUE(AudioCapture, FString, "SimAppAudioCapture=", Check, "なし", "2026-12-12", "", "音を WAV に書き出す先")
SIMAPP_SWITCH(bAudioCaptureNoDownshift, "SimAppAudioCaptureNoDownshift", Check, "2026-12-12", "", "書き出し時、シフトダウンの音を除く")
SIMAPP_VALUE(AudioCaptureSeconds, int32, "SimAppAudioCaptureSeconds=", Check, "135", "2026-12-24", "", "書き出す長さ（秒、1〜1800、既定 135）。指定すると一時停止の間は書き出さない")
SIMAPP_SWITCH(bAudioCaptureStems, "SimAppAudioCaptureStems", Check, "2026-12-25", "", "WAV 書き出し時に同じ長さの機関音・接地と風・その他の3本も保存する")
SIMAPP_SWITCH(bAudioReferenceAcoustics, "SimAppAudioReferenceAcoustics", Check, "2026-12-12", "", "書き出し時、比較用の音響にする")
SIMAPP_SWITCH(bAudioReferenceCabinContacts, "SimAppAudioReferenceCabinContacts", Check, "2026-12-12", "", "車内の接触音を比較用の旧い音にする")
SIMAPP_SWITCH(bAudioSilentDeviceCheck, "SimAppAudioSilentDeviceCheck", Check, "2026-12-12", "", "ごく小さい音量（0.8%）で出力機器を確かめる")
SIMAPP_VALUE(AudioSolo, int32, "SimAppAudioSolo=", Check, "なし", "2026-12-12", "", "書き出し時、この番号（1〜）の車の音だけを残す")
SIMAPP_VALUE(BarLog, FString, "SimAppBarLog=", Check, "なし", "2026-12-19", "", "操作バーの表示・非表示の記録の出力先")
SIMAPP_VALUE(BarReport, FString, "SimAppBarReport=", Check, "なし", "2026-12-19", "", "操作バーの状態の出力先")
SIMAPP_VALUE(BoardReport, FString, "SimAppBoardReport=", Check, "なし", "2026-12-12", "", "計時タワーの記録の出力先")
SIMAPP_VALUE(BrakeSmokeReport, FString, "SimAppBrakeSmokeReport=", Check, "なし", "2026-12-13", "", "ブレーキ煙の記録の出力先")
SIMAPP_VALUE(BroadcastHudReport, FString, "SimAppBroadcastHudReport=", Check, "なし", "2026-12-12", "", "中継の画面表示の記録の出力先")
SIMAPP_VALUE(BroadcastIntroCapture, FString, "SimAppBroadcastIntroCapture=", Check, "なし", "2026-12-13", "", "導入画面の画像の出力先")
SIMAPP_VALUE(BroadcastIntroReport, FString, "SimAppBroadcastIntroReport=", Check, "なし", "2026-12-13", "", "導入画面の記録の出力先")
SIMAPP_VALUE(BroadcastReport, FString, "SimAppBroadcastReport=", Check, "なし", "2026-12-12", "", "中継の内容の記録の出力先")
SIMAPP_VALUE(CockpitMouseReport, FString, "SimAppCockpitMouseReport=", Check, "なし", "2026-12-12", "", "運転席視点のマウス操作の記録の出力先")
SIMAPP_SWITCH(bDebugVenue, "SimAppDebugVenue", Check, "2026-12-12", "", "会場の壁を検査用の色で描く")
SIMAPP_SWITCH(bDirectorTest, "SimAppDirectorTest", Check, "2026-12-09", "", "自動カメラの規則の自己試験をして終わる")
SIMAPP_SWITCH(bDisplayPresetTest, "SimAppDisplayPresetTest", Check, "2026-12-13", "", "画面サイズの選択の自己試験")
SIMAPP_VALUE(DriveInput, FString, "SimAppDriveInput=", Check, "なし", "2026-12-19", "", "試乗の入力を固定する（throttle_brake_steer。例 1_0_-0.2）")
SIMAPP_SWITCH(bDriveLog, "SimAppDriveLog", Check, "2026-12-19", "", "試乗の状態をログに出す")
SIMAPP_SWITCH(bEmblemProfile, "SimAppEmblemProfile", Check, "2026-12-20", "", "前後の車体面の断面（エンブレムを付ける位置の検査用）をログに出す")
SIMAPP_SWITCH(bEnableBroadcastIntro, "SimAppEnableBroadcastIntro", Check, "2026-12-13", "", "自動実行でも中継の導入画面を出す")
SIMAPP_SWITCH(bEnableGridShow, "SimAppEnableGridShow", Check, "2026-12-24", "", "検査や撮影の起動でも、レース前の場面を出す（ふだんは開始メニューから選んだレースだけ）")
SIMAPP_SWITCH(bEnableInstantReplay, "SimAppEnableInstantReplay", Check, "2026-12-12", "", "自動実行でも即時リプレイを使う")
SIMAPP_SWITCH(bExportFacilityObj, "SimAppExportFacilityObj", Check, "2026-12-19", "", "施設のメッシュを OBJ に書き出す")
SIMAPP_SWITCH(bFacilityTest, "SimAppFacilityTest", Check, "2026-12-12", "", "会場の施設の自己試験をして終わる")
SIMAPP_SWITCH(bFieldFinishTest, "SimAppFieldFinishTest", Check, "2026-12-12", "", "全車ゴールの判定の自己試験をして終わる")
SIMAPP_VALUE(FinishReviewReport, FString, "SimAppFinishReviewReport=", Check, "なし", "2026-12-13", "", "ゴール後の振り返りの記録の出力先")
SIMAPP_SWITCH(bFixedPitProbe, "SimAppFixedPitProbe", Check, "2026-12-14", "", "検査用のピット撮影カメラを、車に付けず作業場所に固定する")
SIMAPP_VALUE(FlagPostReport, FString, "SimAppFlagPostReport=", Check, "なし", "2026-12-19", "", "旗ポストの配置の出力先")
SIMAPP_SWITCH(bFreezeCrowd, "SimAppFreezeCrowd", Check, "2026-12-16", "", "観客と係員の動きを止める")
SIMAPP_VALUE(GarageDistance, double, "SimAppGarageDistance=", Check, "820（Formula 720）", "2026-12-19", "", "撮影用。ガレージのカメラの距離[cm]")
SIMAPP_VALUE(GarageFocal, double, "SimAppGarageFocal=", Check, "35", "2026-12-19", "", "撮影用。ガレージのカメラの焦点距離[mm]")
SIMAPP_VALUE(GarageFocus, double, "SimAppGarageFocus=", Check, "62（Formula 48）", "2026-12-19", "", "撮影用。ガレージのカメラが見る高さ")
SIMAPP_SWITCH(bGarageMenuTest, "SimAppGarageMenuTest", Check, "2026-12-19", "", "メニューから V キーでガレージに入る自動確認")
SIMAPP_LINE(GaragePhoto, "SimAppGaragePhoto=", Check, "なし", "2026-12-21", "", "撮影用。Road と Formula のガレージ写真のカメラ指定（Script= が必要）")
SIMAPP_SWITCH(bGaragePhotoBrake, "SimAppGaragePhotoBrake", Check, "2026-12-21", "", "ガレージ写真で尾灯を点ける")
SIMAPP_VALUE(GaragePhotoThrottle, float, "SimAppGaragePhotoThrottle=", Check, "0", "2026-12-25", "", "ガレージの撮影で使うアクセル開度（0〜1）。吸気口のフラップの確認用")
SIMAPP_VALUE(GaragePitch, double, "SimAppGaragePitch=", Check, "12", "2026-12-19", "", "撮影用。ガレージのカメラの上下角[度]")
SIMAPP_VALUE(GarageSeatPitch, double, "SimAppGarageSeatPitch=", Check, "0", "2026-12-20", "", "撮影用。ガレージの運転席視点の上下角[度]")
SIMAPP_VALUE(GarageYaw, double, "SimAppGarageYaw=", Check, "35", "2026-12-19", "", "撮影用。ガレージのカメラの水平角[度]")
SIMAPP_VALUE(GT3CockpitReport, FString, "SimAppGT3CockpitReport=", Check, "なし", "2026-12-12", "", "GT3 の運転席の記録の出力先")
SIMAPP_VALUE(GT3Report, FString, "SimAppGT3Report=", Check, "なし", "2026-12-12", "", "GT3 の車の報告の出力先")
SIMAPP_VALUE(HdrReport, FString, "SimAppHdrReport=", Check, "なし", "2026-12-17", "", "HDR の自己試験の出力先")
SIMAPP_SWITCH(bHdrTest, "SimAppHdrTest", Check, "2026-12-17", "", "HDR 出力の自己試験")
SIMAPP_VALUE(HudAutoHideReport, FString, "SimAppHudAutoHideReport=", Check, "なし", "2026-12-19", "", "操作バーの自己試験の出力先")
SIMAPP_SWITCH(bHudAutoHideTest, "SimAppHudAutoHideTest", Check, "2026-12-19", "", "操作バーの自動非表示の自己試験")
SIMAPP_VALUE(ImmersionReport, FString, "SimAppImmersionReport=", Check, "なし", "2026-12-13", "", "臨場感の項目の記録の出力先")
SIMAPP_VALUE(InstantReplayReport, FString, "SimAppInstantReplayReport=", Check, "なし", "2026-12-12", "", "即時リプレイの記録の出力先")
SIMAPP_SWITCH(bInstantReplayTest, "SimAppInstantReplayTest", Check, "2026-12-12", "", "即時リプレイの自己試験をして終わる")
SIMAPP_VALUE(LandscapeReport, FString, "SimAppLandscapeReport=", Check, "なし", "2026-12-12", "", "地形の記録の出力先")
SIMAPP_VALUE(LiveCameraReport, FString, "SimAppLiveCameraReport=", Check, "なし", "2026-12-13", "", "ライブカメラの記録の出力先")
SIMAPP_SWITCH(bLiveCameraTest, "SimAppLiveCameraTest", Check, "2026-12-13", "", "ライブカメラの自己試験をして終わる")
SIMAPP_VALUE(MenuRoundTrip, FString, "SimAppMenuRoundTrip=", Check, "なし", "2026-12-13", "", "メニュー→レース→メニューの往復確認の出力先")
SIMAPP_VALUE(ModelReport, FString, "SimAppModelReport=", Check, "なし", "2026-12-12", "", "車のモデルの記録の出力先")
SIMAPP_VALUE(Out, FString, "SimAppOut=", Check, "target/app1", "2026-12-08", "", "スクリーンショットなどの出力先（既定 target/app1）")
SIMAPP_VALUE(PitCompareReport, FString, "SimAppPitCompareReport=", Check, "なし", "2026-12-12", "", "ピット比較の記録の出力先")
SIMAPP_VALUE(PitCrewReport, FString, "SimAppPitCrewReport=", Check, "なし", "2026-12-12", "", "ピット作業員の記録の出力先")
SIMAPP_VALUE(R35CorrScale, double, "SimAppR35CorrScale=", Check, "0", "2026-12-20", "", "検査用。GT-R の形の補正の強さ")
SIMAPP_VALUE(RaceHudCapture, FString, "SimAppRaceHudCapture=", Check, "なし", "2026-12-12", "", "レース開始直後の画面の画像の出力先")
SIMAPP_VALUE(RaceMenuCapture, FString, "SimAppRaceMenuCapture=", Check, "なし", "2026-12-12", "", "開始メニューの画像の出力先")
SIMAPP_VALUE(RaceMenuReport, FString, "SimAppRaceMenuReport=", Check, "なし", "2026-12-12", "", "開始メニューの確認結果の出力先")
SIMAPP_VALUE(RaceMenuTest, FString, "SimAppRaceMenuTest=", Check, "なし", "2026-12-12", "", "開始メニューの自動確認（5-key、8-click、formula-click、road-key など）")
SIMAPP_SWITCH(bRaceMenuTestDamage, "SimAppRaceMenuTestDamage", Check, "2026-12-13", "", "開始メニューの確認で損傷ありを選ぶ")
SIMAPP_SWITCH(bRaceMenuTestRain, "SimAppRaceMenuTestRain", Check, "2026-12-13", "", "開始メニューの確認で雨を選ぶ")
SIMAPP_SWITCH(bRaceReport, "SimAppRaceReport", Check, "2026-12-12", "", "メニューを出さずに始め、フレーム時間を集計する。結果のファイルは `-SimAppRaceReport=` を付けたときだけ書く")
SIMAPP_VALUE(RaceReport, FString, "SimAppRaceReport=", Check, "なし", "2026-12-12", "", "レース結果の報告の出力先")
SIMAPP_VALUE(ResolutionReport, FString, "SimAppResolutionReport=", Check, "なし", "2026-12-12", "", "画面サイズの報告の出力先")
SIMAPP_SWITCH(bResolutionTestDesktop, "SimAppResolutionTestDesktop", Check, "2026-12-12", "", "画面なし実行で、画面を 3840x2160 とみなす")
SIMAPP_SWITCH(bRoadBounds, "SimAppRoadBounds", Check, "2026-12-20", "", "Road の車の寸法をログに出す")
SIMAPP_SWITCH(bRoadDetailTest, "SimAppRoadDetailTest", Check, "2026-12-12", "", "路面まわりの自己試験をして終わる")
SIMAPP_VALUE(RoadEdgeReport, FString, "SimAppRoadEdgeReport=", Check, "なし", "2026-12-12", "", "路肩の作り込みの記録の出力先")
SIMAPP_VALUE(RoadMeshDump, FString, "SimAppRoadMeshDump=", Check, "なし", "2026-12-23", "", "Road の車のメッシュと処理時間の出力先フォルダ")
SIMAPP_SWITCH(bRoadPhotoIsolate, "SimAppRoadPhotoIsolate", Check, "2026-12-18", "", "Road の車を単独で写す撮影用")
SIMAPP_LINE(Script, "SimAppScript=", Check, "なし", "2026-12-08", "", "再生の操作を並べた文字列（`;` 区切り。RunScript()）")
SIMAPP_VALUE(Seconds, double, "SimAppSeconds=", Check, "0", "2026-12-08", "", "N 秒分のレースを再生し、集計を記録して終わる（0 = 終わらない）")
SIMAPP_VALUE(SettingsCapture, FString, "SimAppSettingsCapture=", Check, "なし", "2026-12-12", "", "設定画面の画像の出力先")
SIMAPP_VALUE(SettingsReport, FString, "SimAppSettingsReport=", Check, "なし", "2026-12-12", "", "設定画面の確認結果の出力先")
SIMAPP_VALUE(QualifyingCapture, FString, "SimAppQualifyingCapture=", Check, "なし", "2026-12-29", "", "予選の結果の表の画像の出力先")
SIMAPP_VALUE(QualifyingEnter, FString, "SimAppQualifyingEnter=", Check, "なし", "2026-12-29", "", "compute か board: その場面で Enter が押されたことにする")
SIMAPP_VALUE(RaceSetupTest, FString, "SimAppRaceSetupTest=", Check, "なし", "2026-12-28", "", "レースの構成の値・保存・画面の自動確認。結果を書くファイル（.png を足した名前に画面も撮る）")
SIMAPP_VALUE(SettingsTest, FString, "SimAppSettingsTest=", Check, "なし", "2026-12-12", "", "設定画面の自動確認の種類")
SIMAPP_VALUE(SightReport, FString, "SimAppSightReport=", Check, "なし", "2026-12-19", "", "放送中のカメラの見通しをフレームごとに記録する先")
SIMAPP_SWITCH(bStopAtFinish, "SimAppStopAtFinish", Check, "2026-12-12", "", "全車のゴールで計算を止める")
SIMAPP_VALUE(StudioCd, float, "SimAppStudioCd=", Check, "300（撮影 5）", "2026-12-19", "", "撮影用。ガレージの照明の明るさ")
SIMAPP_SWITCH(bSurfaceIdView, "SimAppSurfaceIdView", Check, "2026-12-29", "", "地面を層ごとの単色で塗る（つぎはぎの出どころの検査用。Script= が必要。Shipping には無い）")
SIMAPP_VALUE(TimingReport, FString, "SimAppTimingReport=", Check, "なし", "2026-12-12", "", "フレーム時間の記録の出力先")
SIMAPP_SWITCH(bVenuePATest, "SimAppVenuePATest", Check, "2026-12-21", "", "場内放送の自己試験")
SIMAPP_VALUE(VenueProbe, FString, "SimAppVenueProbe=", Check, "なし", "2026-12-12", "", "会場を作る段階ごとの進み具合の出力先")
SIMAPP_VALUE(VenueScreenTrace, FString, "SimAppVenueScreenTrace=", Check, "なし", "2026-12-24", "", "会場の順位画面に描いた内容の記録（CSV）の出力先。`tools/check_venue_screens.py` で照合する")
SIMAPP_SWITCH(bVenueSightTest, "SimAppVenueSightTest", Check, "2026-12-12", "", "会場の見通しの自己試験をして終わる")
SIMAPP_VALUE(VoiceCastReport, FString, "SimAppVoiceCastReport=", Check, "なし", "2026-12-12", "", "実況・無線の再生記録の出力先")
SIMAPP_VALUE(WallArtReport, FString, "SimAppWallArtReport=", Check, "なし", "2026-12-12", "", "壁の装飾の記録の出力先")
SIMAPP_VALUE(WetVisualReport, FString, "SimAppWetVisualReport=", Check, "なし", "2026-12-13", "", "雨の見た目の記録の出力先")

// ---- Other
SIMAPP_SWITCH(bFacilityStaticPrototype, "SimAppFacilityStaticPrototype", Other, "2026-12-19", "", "試作。施設を静的メッシュで描く")
SIMAPP_VALUE(Preroll, double, "SimAppPreroll=", Other, "10", "2026-12-08", "", "再生を始める前に先に計算する秒数（既定 10）")
SIMAPP_SWITCH(bRoadStockFinish, "SimAppRoadStockFinish", Other, "2026-12-15", "", "Road の車の塗装と車内の色を元の仕上げにする")

// ---- Switches of the engine
SIMAPP_ENGINE(bRenderOffscreen, "RenderOffscreen", Other, "2026-12-08", "", "画面に出さずに描く（計測と撮影）")
SIMAPP_ENGINE(bNullRhi, "nullrhi", Other, "2026-12-08", "", "何も描かない（ダイジェスト）")
SIMAPP_ENGINE(bNoSound, "nosound", Other, "2026-12-12", "", "音の機器を使わない（書き出しと字幕は残る）")
SIMAPP_ENGINE(bUnattended, "unattended", Other, "2026-12-08", "", "人がいない実行。開始メニューを出さない")

// ---- The settings screen (F8). RaceSettings.cpp makes one control per row, in this order.
//   SIMAPP_PANEL_GROUP (Id, "heading", space above, space below)
//   SIMAPP_PANEL_CHOICE(Id, Group, Gap, "label", dot on the chosen button, "saved in")      one of several buttons
//   SIMAPP_PANEL_TOGGLE(Id, Group, Gap, "name", "key", "hint", "saved in")                  on / off
//   SIMAPP_PANEL_SLIDER(Id, Group, Gap, "name", highest value, value of the reset button, "saved in")
// To put a start option on the screen, add one of these for a row of class Product above. The choice is saved in
// [RaceSpectator.Options] and used from the next start; an option on the command line wins over it.
//   SIMAPP_PANEL_SWITCH(bMember, Group, Gap, "name")
//   SIMAPP_PANEL_FEATURE(bNoMember, Group, Gap, "name")   the other way round: ON while the bNo... option is not set
//   SIMAPP_PANEL_NUMBER(Member, Group, Gap, "name", lowest, highest, step)
// Gap = space above the line; -1 = on the same line as the row before. "saved in" = where GameUserSettings.ini keeps it.
SIMAPP_PANEL_GROUP(Display, "画面", 16, 4)
SIMAPP_PANEL_CHOICE(Resolution, Display, 0, "", true, "GameUserSettings + RaceSpectator.Display")
SIMAPP_PANEL_CHOICE(Window, Display, 6, "", true, "GameUserSettings")
SIMAPP_PANEL_TOGGLE(Hdr, Display, 4, "HDR出力", "", "BT.2020 / ST.2084 で出力します", "GameUserSettings")
SIMAPP_PANEL_CHOICE(HdrPaperWhite, Display, 2, "HDR 白点", false, "GameUserSettings")
SIMAPP_PANEL_GROUP(Sound, "音声・音量", 14, 6)
SIMAPP_PANEL_TOGGLE(MasterSound, Sound, 0, "全体の音声", "M", "", "RaceSpectator.Audio/Muted")
SIMAPP_PANEL_TOGGLE(TeamRadio, Sound, -1, "チーム無線", "J", "", "RaceSpectator.Speech/TeamRadio")
SIMAPP_PANEL_TOGGLE(Commentary, Sound, -1, "実況", "K", "", "RaceSpectator.Speech/Commentary")
SIMAPP_PANEL_TOGGLE(Surround, Sound, 4, "5.1ch サラウンド", "", "", "RaceSpectator.Audio/Surround51")
SIMAPP_PANEL_SLIDER(RadioVolume, Sound, 12, "無線", FRaceAudio::MaxUserVolume, 1.f, "RaceSpectator.Audio/RadioVolume")
SIMAPP_PANEL_SLIDER(CommentaryVolume, Sound, 4, "実況", FRaceAudio::MaxUserVolume, 1.f, "RaceSpectator.Audio/CommentaryVolume")
SIMAPP_PANEL_SLIDER(CabinVolume, Sound, 4, "車内", FRaceAudio::MaxUserVolume, 1.f, "RaceSpectator.Audio/CabinVolume")
SIMAPP_PANEL_SLIDER(LiveVolume, Sound, 4, "ライブカメラ", FRaceAudio::MaxUserVolume, 1.f, "RaceSpectator.Audio/LiveVolume")
SIMAPP_PANEL_GROUP(Subtitles, "字幕", 11, 4)
SIMAPP_PANEL_TOGGLE(SubtitleEnglish, Subtitles, 0, "英語字幕", "", "", "RaceSpectator.Subtitles/English")
SIMAPP_PANEL_TOGGLE(SubtitleJapanese, Subtitles, -1, "日本語字幕", "", "", "RaceSpectator.Subtitles/Japanese")
SIMAPP_PANEL_GROUP(Extras, "カメラ・操作表示", 11, 4)
SIMAPP_PANEL_TOGGLE(BattlePip, Extras, 0, "バトル小窓", "", "", "RaceSpectator.Immersion/BattlePip")
SIMAPP_PANEL_TOGGLE(ControlsAutoHide, Extras, 6, "操作バー自動非表示", "", "約 4 秒操作しないと隠れます", "RaceSpectator.Immersion/ControlsAutoHide")
SIMAPP_PANEL_SLIDER(CabinMotion, Extras, 8, "同乗視点の揺れ", 1.f, StandardCabinMotion, "RaceSpectator.Cockpit/MotionStrength")
SIMAPP_PANEL_FEATURE(bNoRoster, Extras, 6, "選手名の表示")
SIMAPP_PANEL_FEATURE(bNoInstantReplay, Extras, 6, "即時リプレイ")

#undef SIMAPP_SWITCH
#undef SIMAPP_VALUE
#undef SIMAPP_LINE
#undef SIMAPP_ENGINE
#undef SIMAPP_PANEL_GROUP
#undef SIMAPP_PANEL_CHOICE
#undef SIMAPP_PANEL_TOGGLE
#undef SIMAPP_PANEL_SLIDER
#undef SIMAPP_PANEL_SWITCH
#undef SIMAPP_PANEL_FEATURE
#undef SIMAPP_PANEL_NUMBER

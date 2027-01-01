# 観戦アプリの起動オプション（`-SimApp…`）

`py -I tools/list_simapp_options.py` が `ue/Source/RaceSpectator/SimAppOptionTable.inl` から作る。**この文書は手で直さない**（表の行を直して作り直す）。
名前の終わりに `=` が付くものは値、付かないものは有無だけのスイッチ。コマンドラインは起動時に 1 回だけ読む。
「画面」の列に印のあるものは設定画面（F8）にも出る。両方あるときはコマンドラインが勝つ。
`-SimAppVenueWalls` は、会場ありが既定になった 2026-12-23 から受け付けるだけで何もしない（古いショートカットのため）。

## 製品の設定（45）

| オプション | 既定 | 入れた日 | 画面 | 説明 |
|---|---|---|---|---|
| `-SimAppAbilities=` | 構成の保存値 | 2027-01-01 |  | on: ドライバーの得意・苦手を走りに入れる（個性が on のときだけ）／off: 入れない。この回だけで保存しない |
| `-SimAppBarAutoHide` | 切 | 2026-12-19 |  | 操作バーを自動で隠す |
| `-SimAppBarIdle=` | 4 | 2026-12-19 |  | 操作バーが隠れるまでの秒数（既定 4） |
| `-SimAppCloudShadowKm=` | 37.5 | 2026-12-24 |  | 雲の影を計算する範囲の半径（km、37.5〜150、既定 37.5。150 で以前の広さ） |
| `-SimAppContactDamage` | 切 | 2026-12-13 |  | 接触による損傷あり |
| `-SimAppDriverFigure=` | official | 2026-12-29 |  | Driver figure: official / legacy / v2 (legacy diagnostics) |
| `-SimAppExposureBias=` | -0.5 | 2026-12-13 |  | 露出の補正[EV]（-8〜8、既定 -0.5） |
| `-SimAppFollowGap=` | 1 | 2026-12-08 |  | 車間の調整 C-d1 + C-d2（0 / 1） |
| `-SimAppFormula` | 切 | 2026-12-14 |  | F1 で、メニューを出さずに始める |
| `-SimAppGarage=` | なし | 2026-12-19 |  | ガレージで始める。クラス（gt3 / formula / road） |
| `-SimAppGarageCar=` | 0 | 2026-12-19 |  | ガレージで最初に見せる車の番号 |
| `-SimAppHeatShimmerGain=` | 1 | 2026-12-26 |  | 陽炎の強さの倍率（既定 1、0〜20）。目で強さを決めるため |
| `-SimAppLaps=` | 5 | 2026-12-08 |  | 周回数（1〜50、既定 5）。メニューを出さずに始める |
| `-SimAppLightRain` | 切 | 2026-12-13 |  | 小雨 |
| `-SimAppMixed=` | 3（L_Expanded の外では 2） | 2026-12-08 |  | 車種の混ぜ方 |
| `-SimAppMixedGrid=` | qualifying | 2026-12-29 |  | 混走の予選のグリッド。qualifying: 速いクラスが前／slow_first: 遅いクラスが前。この回だけで保存しない |
| `-SimAppNoBarAutoHide` | 切 | 2026-12-19 |  | 操作バーを隠さない（BarAutoHide より優先） |
| `-SimAppNoDirector` | 切 | 2026-12-08 |  | 自動の中継カメラを切り、固定カメラにする |
| `-SimAppNoHud` | 切 | 2026-12-08 |  | 計時タワーと再生バーを出さない |
| `-SimAppNoInstantReplay` | 切 | 2026-12-12 | ● | 即時リプレイを切る |
| `-SimAppNoPip` | 切 | 2026-12-13 |  | 子画面（バトル・ピット）を切る |
| `-SimAppNoRaceAudio` | 切 | 2026-12-12 |  | レース音を全部切る |
| `-SimAppNoRearView` | 切 | 2026-12-12 |  | 運転席のバックミラー映像を切る |
| `-SimAppNoRoster` | 切 | 2026-12-13 | ● | 選手名を使わず車番だけにする |
| `-SimAppNoSurround51` | 切 | 2026-12-13 |  | 5.1ch を切る（Surround51 より優先） |
| `-SimAppNoVenueWalls` | 切 | 2026-12-23 |  | 会場（壁・退避路・景色・開始メニュー）を無しにする |
| `-SimAppOfficialAdult` | 切 | 2027-01-01 |  | Explicitly select official adult driver |
| `-SimAppPenalties` | 切 | 2026-12-28 |  | 接触記録・審判・公式結果を有効にする（既定は切、ABI9のレース構成による観戦のみ。スタートメニューの保存済み選択を優先し、ガレージ・試乗は自動OFF） |
| `-SimAppPersona` | 切 | 2026-12-28 |  | ドライバーの個性を走りに入れて、型の名前を英語で出す（スタートメニューの保存済み選択を優先、ガレージ・試乗は自動OFF） |
| `-SimAppPip` | 切 | 2026-12-13 |  | 子画面を出す。スクリプト実行中でも出す |
| `-SimAppPreset=` | SIM_PRESET_APP | 2026-12-08 |  | シミュレーションの設定 SIM_PRESET_* |
| `-SimAppQualifying=` | off | 2026-12-29 |  | on: レースの前に予選をしてグリッドを決める／off: しない。この回だけで保存しない |
| `-SimAppQualifyingBoard=` | 10 | 2026-12-29 |  | 予選の結果の表を出す秒数（0〜60、0 は出さずにグリッドへ） |
| `-SimAppRaceSetup=` | なし | 2026-12-28 |  | この JSON（Saved/RaceSetup.json と同じ形）の `last` のレースで、メニューを出さずに始める。読むだけ |
| `-SimAppResetHeardMemory` | 切 | 2026-12-21 |  | 前のレースで聞いた実況の文の記憶を消す |
| `-SimAppRoad` | 切 | 2026-12-14 |  | Road Sport で、メニューを出さずに始める |
| `-SimAppSeed=` | 起動のたびに別 | 2026-12-08 |  | レースの種（省略すると起動のたびに別） |
| `-SimAppSeries=` | Saved/Series.txt | 2026-12-25 |  | このファイルの成績を使ったシリーズの1レースにする（なければ新しく作る） |
| `-SimAppSmokeDeg=` | 10 | 2026-12-13 |  | 煙を出す横滑り角[度]（既定 10） |
| `-SimAppSmokeSlip=` | 0.20 | 2026-12-16 |  | 煙を出すタイヤの滑り（既定 0.20） |
| `-SimAppSunPath=` | default | 2026-12-18 |  | 太陽の時刻。morning / noon / sunset / default |
| `-SimAppSurround51` | 切 | 2026-12-13 |  | 5.1ch にする |
| `-SimAppTestDrive` | 切 | 2026-12-19 |  | ガレージの車で試乗を始める |
| `-SimAppTrack=` | aoyama_ring | 2027-01-01 |  | この起動だけコースを変える（レース構成を使う起動のみ。保存はしない） |
| `-SimAppVenueScreenBrightness=` | 3 | 2026-12-24 |  | 会場の順位画面の明るさ（既定 3） |

## 機能を切る（既定は入）（61）

| オプション | 既定 | 入れた日 | 画面 | 説明 |
|---|---|---|---|---|
| `-SimAppNoAbilities` | 切 | 2027-01-01 |  | 得意・苦手の表示を出さない（走りは変えない） |
| `-SimAppNoAoyamaStructure` | 切 | 2026-12-18 |  | 青山の構造物の材質を使わない |
| `-SimAppNoAoyamaSurface` | 切 | 2026-12-12 |  | 青山の路面の材質を使わない |
| `-SimAppNoAsides` | 切 | 2026-12-21 |  | 実況の余談を言わない |
| `-SimAppNoBackdropWoods` | 切 | 2026-12-24 |  | 奥の林と建物を出さない |
| `-SimAppNoBackgroundFill` | 切 | 2026-12-21 |  | 背景を埋める物を出さない |
| `-SimAppNoBrakeGlow` | 切 | 2026-12-13 |  | ブレーキの赤熱を切る |
| `-SimAppNoClassExhaust` | 切 | 2026-12-26 |  | フォーミュラと一般車の排気の揺らぎと、一般車の炎を出さない |
| `-SimAppNoCloudDrift` | 切 | 2026-12-23 |  | 雲の流れを止める |
| `-SimAppNoCornerCompare` | 切 | 2026-12-24 |  | 2台のコーナーごとの比較（2周続けて速い・遅い、直線の最高速、ブレーキの奥さ）を言わない |
| `-SimAppNoCrowdReaction` | 切 | 2026-12-16 |  | 観客の反応を切る |
| `-SimAppNoDust` | 切 | 2026-12-13 |  | 土煙・タイヤスモークを切る |
| `-SimAppNoEmblems` | 切 | 2026-12-20 |  | Road の車のエンブレムを付けない |
| `-SimAppNoFactMemory` | 切 | 2026-12-21 |  | 実況の事実の記憶（同じ差・同じ2台の休み）を使わない |
| `-SimAppNoGridShow` | 切 | 2026-12-24 |  | レース前の約25秒の場面を出さない |
| `-SimAppNoGridTalk` | 切 | 2026-12-24 |  | レース前の映像の間に実況が話さない（場内アナウンスだけになる） |
| `-SimAppNoGT3Afterfire` | 切 | 2026-12-12 |  | GT3 の排気の炎を切る |
| `-SimAppNoGT3Cockpit` | 切 | 2026-12-12 |  | GT3 の運転席を作らない |
| `-SimAppNoGT3Effects` | 切 | 2026-12-12 |  | GT3 の車の効果を全部切る（熱、排気の炎、尾灯、車体の汚れ、タイヤの跡） |
| `-SimAppNoGT3Heat` | 切 | 2026-12-12 |  | GT3 の熱のゆらぎを切る |
| `-SimAppNoHeardMemory` | 切 | 2026-12-21 |  | 前のレースで聞いた実況の文の記憶を使わない |
| `-SimAppNoHeatShimmer` | 切 | 2026-12-26 |  | 長い直線の陽炎を出さない |
| `-SimAppNoImpactFx` | 切 | 2026-12-13 |  | 接触の火花・ブレーキの赤熱を全部切る |
| `-SimAppNoIncidentReplay` | 切 | 2026-12-24 |  | スピン・接触・コースオフのリプレイと、リプレイの前後のひとことを使わない |
| `-SimAppNoIntensity` | 切 | 2026-12-24 |  | 同じ2台の争いを、落ち着いた・普通・熱いの3段階で話し分けるのをやめる |
| `-SimAppNoLensDrops` | 切 | 2026-12-26 |  | 雨のとき、コース脇のカメラのレンズに水滴を付けない |
| `-SimAppNoLivery` | 切 | 2026-12-09 |  | 車体のデザインを貼らない |
| `-SimAppNoMown` | 切 | 2026-12-15 |  | 芝の刈り目を出さない |
| `-SimAppNoPaddockActivity` | 切 | 2026-12-16 |  | パドックの係員と台車を出さない |
| `-SimAppNoPenalties` | 切 | 2026-12-28 |  | SimAppPenalties使用時に審議・警告・秒加算の表示と実況だけを隠す（記録・公式順位・得点は維持） |
| `-SimAppNoPersona` | 切 | 2026-12-28 |  | 個性の型の名前を出さない（走りは変えない） |
| `-SimAppNoPitCrew` | 切 | 2026-12-12 |  | ピット作業員を出さない |
| `-SimAppNoPitMarkings` | 切 | 2026-12-12 |  | ピットの路面表示を出さない |
| `-SimAppNoPostRace` | 切 | 2026-12-21 |  | レース後のまとめに足した文（ドライバー・オブ・ザ・デイ）を言わない |
| `-SimAppNoPredictions` | 切 | 2026-12-21 |  | 実況の予想と追いつく見通しを言わない |
| `-SimAppNoQualifyingCommentary` | 切 | 2026-12-29 |  | 予選の結果の表の実況の字幕を出さない |
| `-SimAppNoRadioStrategy` | 切 | 2026-12-21 |  | ピットインの無線の放送と、ドライバーが差を聞くやり取りを使わない |
| `-SimAppNoRidges` | 切 | 2026-12-12 |  | 遠景の山並みを出さない |
| `-SimAppNoRoadEdge` | 切 | 2026-12-12 |  | 路肩の作り込みを出さない |
| `-SimAppNoRubberLine` | 切 | 2026-12-12 |  | 走行ラインのゴムの跡を出さない |
| `-SimAppNoRunoffWear` | 切 | 2026-12-21 |  | 退避路の傷みを出さない |
| `-SimAppNoSeriesTalk` | 切 | 2026-12-25 |  | 実況がシリーズ（ランキング、前のレースでの接触など）を話さない。順位表と保存はそのまま |
| `-SimAppNoSparks` | 切 | 2026-12-13 |  | 火花を切る |
| `-SimAppNoSpectatorBanks` | 切 | 2026-12-20 |  | 観客席の土手を出さない |
| `-SimAppNoSponsorArt` | 切 | 2026-12-21 |  | 看板の絵を出さない |
| `-SimAppNoStorylines` | 切 | 2026-12-21 |  | 実況の物語の回収を使わない |
| `-SimAppNoStrategyTalk` | 切 | 2026-12-24 |  | 作戦の説明（アンダーカットなどのピットの結果、タイヤの新しさ、ペースの切り替え）を言わない |
| `-SimAppNoSurfaceWear` | 切 | 2026-12-12 |  | 車体の汚れと、路面のゴムの跡・タイヤかすを出さない |
| `-SimAppNoTireSpray` | 切 | 2026-12-13 |  | タイヤの水しぶきを切る |
| `-SimAppNoTracksideCrowd` | 切 | 2026-12-21 |  | コース脇の観客を出さない |
| `-SimAppNoTracksideFurniture` | 切 | 2026-12-19 |  | コース脇の設備（旗ポストなど）を出さない |
| `-SimAppNoTreeSway` | 切 | 2026-12-23 |  | 木の揺れを止める |
| `-SimAppNoVenueFlags` | 切 | 2026-12-21 |  | 会場の旗を出さない |
| `-SimAppNoVenuePA` | 切 | 2026-12-21 |  | 場内放送を切る |
| `-SimAppNoVenuePolish` | 切 | 2026-12-12 |  | 会場の細かい作り込みを省く |
| `-SimAppNoVenueScenery` | 切 | 2026-12-12 |  | 会場の景色だけを作らない（壁と路面は残る） |
| `-SimAppNoVenueScreens` | 切 | 2026-12-24 |  | 会場の順位画面4基を出さない |
| `-SimAppNoWallArt` | 切 | 2026-12-12 |  | 壁の装飾を出さない |
| `-SimAppNoWheelspinSmoke` | 切 | 2026-12-26 |  | 空転（発進・加速）の煙を出さない |
| `-SimAppNoWoodland` | 切 | 2026-12-12 |  | 森を出さない |
| `-SimAppNoYellowFlags` | 切 | 2026-12-13 |  | 黄旗の表示を切る |

## 前の動きに戻す（25）

| オプション | 既定 | 入れた日 | 消してよい条件 | 画面 | 説明 |
|---|---|---|---|---|---|
| `-SimAppLegacyCanopyTone` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 木ごとの色のばらつきをやめ、木の色を元に戻す |
| `-SimAppLegacyDayLight` | 切 | 2026-12-25 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 昼の太陽の色・空の明るさ・色調を、写真に合わせる前の暖色に戻す |
| `-SimAppLegacyDust` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 芝・砂利の土ぼこりと小石、横滑りの煙、接触のほこりを前の形に戻す |
| `-SimAppLegacyGroundSeams` | 切 | 2026-12-30 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 地面のつなぎ目（ヘアピンの塀の内側、ピットの地面、舗装の色、砂利の端）と雨のちらつきを、直す前の画に戻す |
| `-SimAppLegacyGroundTone` | 切 | 2026-12-25 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 芝・砂利・舗装のランオフの色を、写真に合わせる前に戻す |
| `-SimAppLegacyHaze` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 遠景のかすみを、写真に合わせる前の暗い青に戻す |
| `-SimAppLegacyLockSmoke` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | ロックアップの煙を前の形（灰色の玉）に戻す |
| `-SimAppLegacyRainSky` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 雨の空・霧・光を前の値に戻す |
| `-SimAppLegacyRainTrail` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 雨の間接光の設定を前に戻す（車の後ろに影が何本も残る） |
| `-SimAppLegacyRoadFinish` | 切 | 2026-12-25 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 路面と縁石の材質（まだら・走行方向の筋・タイヤの汚れ）を、写真に合わせる前に戻す |
| `-SimAppLegacyScreenWater` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 車内から見たフロントガラスの水滴を、景色が曲がって映る粒から、以前の縁取りの板に戻す |
| `-SimAppLegacySparks` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 火花を全クラス共通の前の形に戻し、フォーミュラの底の火花を出さない |
| `-SimAppLegacyWetGlass` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 雨のワイパーと水滴を、GT3 の車内だけに戻す（一般車と外からの眺めでは描かない） |
| `-SimAppLegacyWetRoad` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 雨の路面（水たまりの縁、波紋、濡れた芝と砂利）を前の形に戻す |
| `-SimAppNoClassBrakeGlow` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | ブレーキの光を前の形（GT3 だけの一様な輪）に戻す |
| `-SimAppNoClassTyreMarks` | 切 | 2026-12-25 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 走行中のタイヤの跡を元に戻す（GT3 だけ、縁の硬い跡） |
| `-SimAppNoCrowdSplit` | 切 | 2026-12-23 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | スタンドと土手の観客を区画に分けず1つにまとめる |
| `-SimAppNoCrowdThrottle` | 切 | 2026-12-22 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 観客の姿勢を 20 Hz 刻みではなく毎フレーム更新する |
| `-SimAppNoGroundVariation` | 切 | 2026-12-24 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 芝と砂利のむらを消し、元の均一な材質にする |
| `-SimAppNoReplayHold` | 切 | 2026-12-24 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | リプレイが実況の文の終わりを待たず、始まったあとも並走などで生中継に戻る（以前の動き） |
| `-SimAppNoReplayHoldPA` | 切 | 2026-12-24 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | リプレイが場内放送の文の終わりを待たない（2026-12-24 より前の動き） |
| `-SimAppNoRoosterTail` | 切 | 2026-12-26 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 雨の水の柱と水煙を出さず、前の低い霧に戻す |
| `-SimAppNoTopicScore` | 切 | 2026-12-21 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 実況の話題を点数で選ばず、旧い順番と間隔で選ぶ |
| `-SimAppNoVenuePAEcho` | 切 | 2026-12-25 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 場内放送を最寄りのスピーカー1か所だけにし、響きをつけない |
| `-SimAppNoVenuePALift` | 切 | 2026-12-24 | KJ が前の画や音と比べて、新しい方だけでよいと決めたら |  | 場内放送を大きくせず、周りの音も下げない（2026-12-24 より前の音量） |

## 検証・計測・撮影（131）

| オプション | 既定 | 入れた日 | 画面 | 説明 |
|---|---|---|---|---|
| `-SimAppAudioCapture=` | なし | 2026-12-12 |  | 音を WAV に書き出す先 |
| `-SimAppAudioCaptureNoDownshift` | 切 | 2026-12-12 |  | 書き出し時、シフトダウンの音を除く |
| `-SimAppAudioCaptureSeconds=` | 135 | 2026-12-24 |  | 書き出す長さ（秒、1〜1800、既定 135）。指定すると一時停止の間は書き出さない |
| `-SimAppAudioCaptureStems` | 切 | 2026-12-25 |  | WAV 書き出し時に同じ長さの機関音・接地と風・その他の3本も保存する |
| `-SimAppAudioReferenceAcoustics` | 切 | 2026-12-12 |  | 書き出し時、比較用の音響にする |
| `-SimAppAudioReferenceCabinContacts` | 切 | 2026-12-12 |  | 車内の接触音を比較用の旧い音にする |
| `-SimAppAudioSilentDeviceCheck` | 切 | 2026-12-12 |  | ごく小さい音量（0.8%）で出力機器を確かめる |
| `-SimAppAudioSolo=` | なし | 2026-12-12 |  | 書き出し時、この番号（1〜）の車の音だけを残す |
| `-SimAppBarLog=` | なし | 2026-12-19 |  | 操作バーの表示・非表示の記録の出力先 |
| `-SimAppBarReport=` | なし | 2026-12-19 |  | 操作バーの状態の出力先 |
| `-SimAppBoardReport=` | なし | 2026-12-12 |  | 計時タワーの記録の出力先 |
| `-SimAppBrakeSmokeReport=` | なし | 2026-12-13 |  | ブレーキ煙の記録の出力先 |
| `-SimAppBroadcastHudReport=` | なし | 2026-12-12 |  | 中継の画面表示の記録の出力先 |
| `-SimAppBroadcastIntroCapture=` | なし | 2026-12-13 |  | 導入画面の画像の出力先 |
| `-SimAppBroadcastIntroReport=` | なし | 2026-12-13 |  | 導入画面の記録の出力先 |
| `-SimAppBroadcastReport=` | なし | 2026-12-12 |  | 中継の内容の記録の出力先 |
| `-SimAppCC0CrestPaddleSource` | 切 | 2027-01-01 |  | Driver visual QA: CC0CrestPaddleSource |
| `-SimAppCC0CrestSample=` | none | 2027-01-01 |  | Driver visual QA: CC0CrestSample |
| `-SimAppCC0FormulaGripLODProof` | 切 | 2027-01-01 |  | Driver visual QA: CC0FormulaGripLODProof |
| `-SimAppCC0LODProof` | 切 | 2027-01-01 |  | Driver visual QA: CC0LODProof |
| `-SimAppCC0MaterialProof=` | none | 2027-01-01 |  | Driver visual QA: CC0MaterialProof |
| `-SimAppCockpitMouseReport=` | なし | 2026-12-12 |  | 運転席視点のマウス操作の記録の出力先 |
| `-SimAppDebugVenue` | 切 | 2026-12-12 |  | 会場の壁を検査用の色で描く |
| `-SimAppDirectorTest` | 切 | 2026-12-09 |  | 自動カメラの規則の自己試験をして終わる |
| `-SimAppDisplayPresetTest` | 切 | 2026-12-13 |  | 画面サイズの選択の自己試験 |
| `-SimAppDriveInput=` | なし | 2026-12-19 |  | 試乗の入力を固定する（throttle_brake_steer。例 1_0_-0.2） |
| `-SimAppDriveLog` | 切 | 2026-12-19 |  | 試乗の状態をログに出す |
| `-SimAppEmblemProfile` | 切 | 2026-12-20 |  | 前後の車体面の断面（エンブレムを付ける位置の検査用）をログに出す |
| `-SimAppEnableBroadcastIntro` | 切 | 2026-12-13 |  | 自動実行でも中継の導入画面を出す |
| `-SimAppEnableGridShow` | 切 | 2026-12-24 |  | 検査や撮影の起動でも、レース前の場面を出す（ふだんは開始メニューから選んだレースだけ） |
| `-SimAppEnableInstantReplay` | 切 | 2026-12-12 |  | 自動実行でも即時リプレイを使う |
| `-SimAppExportFacilityObj` | 切 | 2026-12-19 |  | 施設のメッシュを OBJ に書き出す |
| `-SimAppFacilityTest` | 切 | 2026-12-12 |  | 会場の施設の自己試験をして終わる |
| `-SimAppFieldFinishTest` | 切 | 2026-12-12 |  | 全車ゴールの判定の自己試験をして終わる |
| `-SimAppFinishReviewReport=` | なし | 2026-12-13 |  | ゴール後の振り返りの記録の出力先 |
| `-SimAppFixedPitProbe` | 切 | 2026-12-14 |  | 検査用のピット撮影カメラを、車に付けず作業場所に固定する |
| `-SimAppFlagPostReport=` | なし | 2026-12-19 |  | 旗ポストの配置の出力先 |
| `-SimAppFormulaAdditionalPreview` | 切 | 2027-01-01 |  | Driver visual QA: FormulaAdditionalPreview |
| `-SimAppFormulaCC0ApprovedGrip` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0ApprovedGrip |
| `-SimAppFormulaCC0AuthenticGripRecess` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0AuthenticGripRecess |
| `-SimAppFormulaCC0DiagnosticGasSweep` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0DiagnosticGasSweep |
| `-SimAppFormulaCC0FullGripRange` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0FullGripRange |
| `-SimAppFormulaCC0GripRearView` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0GripRearView |
| `-SimAppFormulaCC0HeadView` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0HeadView |
| `-SimAppFormulaCC0HeadYaw` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0HeadYaw |
| `-SimAppFormulaCC0OriginProof` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0OriginProof |
| `-SimAppFormulaCC0PedalCaptureFrames=` | none | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalCaptureFrames |
| `-SimAppFormulaCC0PedalFHR` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalFHR |
| `-SimAppFormulaCC0PedalInspectLight` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalInspectLight |
| `-SimAppFormulaCC0PedalScan` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalScan |
| `-SimAppFormulaCC0PedalScanMinFrames=` | none | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalScanMinFrames |
| `-SimAppFormulaCC0PedalView` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0PedalView |
| `-SimAppFormulaCC0PhotoWheel` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0PhotoWheel |
| `-SimAppFormulaCC0ProofWide` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0ProofWide |
| `-SimAppFormulaCC0RaisedSample=` | none | 2027-01-01 |  | Driver visual QA: FormulaCC0RaisedSample |
| `-SimAppFormulaCC0Sample=` | none | 2027-01-01 |  | Driver visual QA: FormulaCC0Sample |
| `-SimAppFormulaCC0ShadowStages` | 切 | 2027-01-01 |  | Driver visual QA: FormulaCC0ShadowStages |
| `-SimAppFormulaExtendedPreview` | 切 | 2027-01-01 |  | Driver visual QA: FormulaExtendedPreview |
| `-SimAppFormulaMCLPreview` | 切 | 2027-01-01 |  | Driver visual QA: FormulaMCLPreview |
| `-SimAppFormulaRBPreview` | 切 | 2027-01-01 |  | Driver visual QA: FormulaRBPreview |
| `-SimAppFormulaRBPreviewShadow` | 切 | 2027-01-01 |  | Driver visual QA: FormulaRBPreviewShadow |
| `-SimAppFormulaRBShadow` | 切 | 2027-01-01 |  | Driver visual QA: FormulaRBShadow |
| `-SimAppFreezeCrowd` | 切 | 2026-12-16 |  | 観客と係員の動きを止める |
| `-SimAppGarageDistance=` | 820（Formula 720） | 2026-12-19 |  | 撮影用。ガレージのカメラの距離[cm] |
| `-SimAppGarageFocal=` | 35 | 2026-12-19 |  | 撮影用。ガレージのカメラの焦点距離[mm] |
| `-SimAppGarageFocus=` | 62（Formula 48） | 2026-12-19 |  | 撮影用。ガレージのカメラが見る高さ |
| `-SimAppGarageMenuTest` | 切 | 2026-12-19 |  | メニューから V キーでガレージに入る自動確認 |
| `-SimAppGaragePhoto=` | なし | 2026-12-21 |  | 撮影用。Road と Formula のガレージ写真のカメラ指定（Script= が必要） |
| `-SimAppGaragePhotoBrake` | 切 | 2026-12-21 |  | ガレージ写真で尾灯を点ける |
| `-SimAppGaragePhotoThrottle=` | 0 | 2026-12-25 |  | ガレージの撮影で使うアクセル開度（0〜1）。吸気口のフラップの確認用 |
| `-SimAppGaragePitch=` | 12 | 2026-12-19 |  | 撮影用。ガレージのカメラの上下角[度] |
| `-SimAppGarageSeatPitch=` | 0 | 2026-12-20 |  | 撮影用。ガレージの運転席視点の上下角[度] |
| `-SimAppGarageYaw=` | 35 | 2026-12-19 |  | 撮影用。ガレージのカメラの水平角[度] |
| `-SimAppGT3CockpitReport=` | なし | 2026-12-12 |  | GT3 の運転席の記録の出力先 |
| `-SimAppGT3OfficialAdultPreview` | 切 | 2027-01-01 |  | Driver visual QA: GT3OfficialAdultPreview |
| `-SimAppGT3Report=` | なし | 2026-12-12 |  | GT3 の車の報告の出力先 |
| `-SimAppHdrReport=` | なし | 2026-12-17 |  | HDR の自己試験の出力先 |
| `-SimAppHdrTest` | 切 | 2026-12-17 |  | HDR 出力の自己試験 |
| `-SimAppHudAutoHideReport=` | なし | 2026-12-19 |  | 操作バーの自己試験の出力先 |
| `-SimAppHudAutoHideTest` | 切 | 2026-12-19 |  | 操作バーの自動非表示の自己試験 |
| `-SimAppImmersionReport=` | なし | 2026-12-13 |  | 臨場感の項目の記録の出力先 |
| `-SimAppInstantReplayReport=` | なし | 2026-12-12 |  | 即時リプレイの記録の出力先 |
| `-SimAppInstantReplayTest` | 切 | 2026-12-12 |  | 即時リプレイの自己試験をして終わる |
| `-SimAppLandscapeReport=` | なし | 2026-12-12 |  | 地形の記録の出力先 |
| `-SimAppLiveCameraReport=` | なし | 2026-12-13 |  | ライブカメラの記録の出力先 |
| `-SimAppLiveCameraTest` | 切 | 2026-12-13 |  | ライブカメラの自己試験をして終わる |
| `-SimAppMenuRoundTrip=` | なし | 2026-12-13 |  | メニュー→レース→メニューの往復確認の出力先 |
| `-SimAppModelReport=` | なし | 2026-12-12 |  | 車のモデルの記録の出力先 |
| `-SimAppOfficialCaptureSource` | 切 | 2027-01-01 |  | Driver visual QA: OfficialCaptureSource |
| `-SimAppOfficialDriverInspect` | 切 | 2027-01-01 |  | Driver visual QA: OfficialDriverInspect |
| `-SimAppOfficialReport` | 切 | 2027-01-01 |  | Driver visual QA: OfficialReport |
| `-SimAppOut=` | target/app1 | 2026-12-08 |  | スクリーンショットなどの出力先（既定 target/app1） |
| `-SimAppPitCompareReport=` | なし | 2026-12-12 |  | ピット比較の記録の出力先 |
| `-SimAppPitCrewReport=` | なし | 2026-12-12 |  | ピット作業員の記録の出力先 |
| `-SimAppQualifyingCapture=` | なし | 2026-12-29 |  | 予選の結果の表の画像の出力先 |
| `-SimAppQualifyingEnter=` | なし | 2026-12-29 |  | compute か board: その場面で Enter が押されたことにする |
| `-SimAppR35CorrScale=` | 0 | 2026-12-20 |  | 検査用。GT-R の形の補正の強さ |
| `-SimAppRaceHudCapture=` | なし | 2026-12-12 |  | レース開始直後の画面の画像の出力先 |
| `-SimAppRaceMenuCapture=` | なし | 2026-12-12 |  | 開始メニューの画像の出力先 |
| `-SimAppRaceMenuReport=` | なし | 2026-12-12 |  | 開始メニューの確認結果の出力先 |
| `-SimAppRaceMenuTest=` | なし | 2026-12-12 |  | 開始メニューの自動確認（5-key、8-click、formula-click、road-key など） |
| `-SimAppRaceMenuTestDamage` | 切 | 2026-12-13 |  | 開始メニューの確認で損傷ありを選ぶ |
| `-SimAppRaceMenuTestRain` | 切 | 2026-12-13 |  | 開始メニューの確認で雨を選ぶ |
| `-SimAppRaceReport` | 切 | 2026-12-12 |  | メニューを出さずに始め、フレーム時間を集計する。結果のファイルは `-SimAppRaceReport=` を付けたときだけ書く |
| `-SimAppRaceReport=` | なし | 2026-12-12 |  | レース結果の報告の出力先 |
| `-SimAppRaceSetupTest=` | なし | 2026-12-28 |  | レースの構成の値・保存・画面の自動確認。結果を書くファイル（.png を足した名前に画面も撮る） |
| `-SimAppResolutionReport=` | なし | 2026-12-12 |  | 画面サイズの報告の出力先 |
| `-SimAppResolutionTestDesktop` | 切 | 2026-12-12 |  | 画面なし実行で、画面を 3840x2160 とみなす |
| `-SimAppRoadBounds` | 切 | 2026-12-20 |  | Road の車の寸法をログに出す |
| `-SimAppRoadDetailTest` | 切 | 2026-12-12 |  | 路面まわりの自己試験をして終わる |
| `-SimAppRoadEdgeReport=` | なし | 2026-12-12 |  | 路肩の作り込みの記録の出力先 |
| `-SimAppRoadMeshDump=` | なし | 2026-12-23 |  | Road の車のメッシュと処理時間の出力先フォルダ |
| `-SimAppRoadOfficialAdultPreview` | 切 | 2027-01-01 |  | Driver visual QA: RoadOfficialAdultPreview |
| `-SimAppRoadPhotoIsolate` | 切 | 2026-12-18 |  | Road の車を単独で写す撮影用 |
| `-SimAppScript=` | なし | 2026-12-08 |  | 再生の操作を並べた文字列（`;` 区切り。RunScript()） |
| `-SimAppSeconds=` | 0 | 2026-12-08 |  | N 秒分のレースを再生し、集計を記録して終わる（0 = 終わらない） |
| `-SimAppSettingsCapture=` | なし | 2026-12-12 |  | 設定画面の画像の出力先 |
| `-SimAppSettingsReport=` | なし | 2026-12-12 |  | 設定画面の確認結果の出力先 |
| `-SimAppSettingsTest=` | なし | 2026-12-12 |  | 設定画面の自動確認の種類 |
| `-SimAppSightReport=` | なし | 2026-12-19 |  | 放送中のカメラの見通しをフレームごとに記録する先 |
| `-SimAppStopAtFinish` | 切 | 2026-12-12 |  | 全車のゴールで計算を止める |
| `-SimAppStudioCd=` | 300（撮影 5） | 2026-12-19 |  | 撮影用。ガレージの照明の明るさ |
| `-SimAppSurfaceIdView` | 切 | 2026-12-29 |  | 地面を層ごとの単色で塗る（つぎはぎの出どころの検査用。Script= が必要。Shipping には無い） |
| `-SimAppTimingReport=` | なし | 2026-12-12 |  | フレーム時間の記録の出力先 |
| `-SimAppVenuePATest` | 切 | 2026-12-21 |  | 場内放送の自己試験 |
| `-SimAppVenueProbe=` | なし | 2026-12-12 |  | 会場を作る段階ごとの進み具合の出力先 |
| `-SimAppVenueScreenTrace=` | なし | 2026-12-24 |  | 会場の順位画面に描いた内容の記録（CSV）の出力先。`tools/check_venue_screens.py` で照合する |
| `-SimAppVenueSightTest` | 切 | 2026-12-12 |  | 会場の見通しの自己試験をして終わる |
| `-SimAppVoiceCastReport=` | なし | 2026-12-12 |  | 実況・無線の再生記録の出力先 |
| `-SimAppWallArtReport=` | なし | 2026-12-12 |  | 壁の装飾の記録の出力先 |
| `-SimAppWetVisualReport=` | なし | 2026-12-13 |  | 雨の見た目の記録の出力先 |

## そのほか（7）

| オプション | 既定 | 入れた日 | 画面 | 説明 |
|---|---|---|---|---|
| `-nosound` |  | 2026-12-12 |  | 音の機器を使わない（書き出しと字幕は残る）（エンジンのオプション） |
| `-nullrhi` |  | 2026-12-08 |  | 何も描かない（ダイジェスト）（エンジンのオプション） |
| `-RenderOffscreen` |  | 2026-12-08 |  | 画面に出さずに描く（計測と撮影）（エンジンのオプション） |
| `-SimAppFacilityStaticPrototype` | 切 | 2026-12-19 |  | 試作。施設を静的メッシュで描く |
| `-SimAppPreroll=` | 10 | 2026-12-08 |  | 再生を始める前に先に計算する秒数（既定 10） |
| `-SimAppRoadStockFinish` | 切 | 2026-12-15 |  | Road の車の塗装と車内の色を元の仕上げにする |
| `-unattended` |  | 2026-12-08 |  | 人がいない実行。開始メニューを出さない（エンジンのオプション） |

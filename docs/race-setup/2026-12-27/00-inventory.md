# 第0段 棚卸し（レースの構成）

基準コミット: `c3c517b5`（作業フォルダ `build\wt-race-setup-20261227`、ブランチ `race-setup-20261227`）。行番号はこのコミットのもの。
この段では製品のコードを何も変えていない。

> この文書は 2026-12-27 の夜に書き直した。前に作った版は、書き込みのときに日本語がすべて `?` になっていて読めなかった（コミット `63949fb9`・`9cbfc2ad`・`de9535ea`）。

## 0. 準備の結果

### 0.1 ほかの作業（2026-12-27 22:30 ごろ）

| 作業 | 状態 | この作業との関係 |
|---|---|---|
| 最適化 #88 | master に入っている | 登録表（`SimAppOptionTable.inl`）と設定画面の行の形は確定。第1段はこれに合わせる |
| 走行の作り直し（`driving-v2-20261226`） | **まだ入っていない**（作業中） | 第2段の前で止まる条件。`lib.rs`・`world.rs`・`sim-driver`・`tools/check/digests.json` を変えている |
| 順位表の下のパネル #92 | origin/master に入った（`ef32d045`） | `sim-ffi` に読み取りを追加、`SimRecording.h`・`SimWorker.cpp`・HUD を変えた |
| 車の音（`sound-real-20261225`） | 本体の master（`703cb9a7`）に入った。origin には未反映 | 第5段の車ごとの音に関係。起動オプションが 1 行増えた |
| 個性 #93（`personality-20261227`） | 作業中（棚卸しの段） | レースの決まりの行が将来増える |
| 作戦 #94、セーフティカー #95、ペナルティ #96、途中から再開 #91、時間と天気 #97 | プロンプトのブランチだけ（未着手） | #97 が無いので `RaceConditions` はこの作業が小さく作る。夜の行は暗くする |

origin/master は基準から 11 コミット進んだ（#92 のみ）。`crates` の差は `sim-ffi` の読み取り関数の追加だけで、レースの計算は変わらない。

### 0.2 依頼文の「今のコード」との違い

- 基準は `04e0cb84` ではなく `c3c517b5`（#88 の設定画面の追加まで入っている）。
- `bRoadRace` / `bFormulaRace` は、今数えると 89 行（依頼文は 86 か所）。付録の表。
- そのほかの記述（プリセット、5・8 周の分かれ道、ピットの 3 つの形、FFI の形、ABI 4）は、読んだ範囲で一致した。

### 0.3 基準の記録

- `py -I tools/test-fast.py`: 1196 pass / 2 fail / 156 ignored、941.7 秒。失敗は `formula_runoff` の `formula_narrow_outward_wall_can_recover_when_clear` と `launch_shoulder` の `paired_handover_keeps_a_real_shoulder_open` で、2 件とも登録済みの既知の失敗。ログ `target/race-setup-20261227/test-fast.log`。
- 製品プリセットのダイジェスト 7 種（`9cbfc2ad`、製品コードは `c3c517b5` と同じ）: すべて `tools/check/digests.json` と一致。

| 型 | tick | ダイジェスト | 秒 |
|---|---:|---|---:|
| app5 | 30000 | `89e419731923fcdd` | 238 |
| gt3_5 | 30000 | `ba68f18d7591ea8b` | 187 |
| gt3_5_rain | 30000 | `59296da2ac3085b8` | 149 |
| gt3_8 | 48000 | `96f3d22bae90d867` | 301 |
| legacy | 9000 | `de2849f867ef4b10` | 47 |
| road | 30000 | `c4ce7b4b2b12b5e7` | 284 |
| road_rain | 30000 | `d12127783ee421b4` | 309 |

各回の記録は `target/race-setup-20261227/runs/`（`index.csv`、回ごとの `case.json`・`run.log`・`samples.csv`・`events.csv`）。ピットの理由は公開の API から取れないので、CSV では `not_exposed`。走行の作り直しが master に入ると期待値が変わるので、第2段の前に取り直す。

## 1. レースの形を決めているもの

| 何を | 誰が・どこで | いつ | 今のメニューで選べるか |
|---|---|---|---|
| クラス | UE `RaceStartMenu.cpp:375-404` → `RaceStartup.cpp:250-300`（`Plan.Mixed`・`Plan.Preset`） | スタート時 | GT3 / Formula / Road |
| 周回数 | メニュー → `RaceStartup.cpp:305-308`（Road・Formula は 8 以外を 5 にする） | スタート時 | 5 / 8 |
| 天気 | メニュー → `sim_race_create_with_weather`（`sim-ffi/src/lib.rs`） | レースの作成時 | 晴れ / 小雨 |
| 接触のダメージ | メニュー → 作成後に `sim_race_enable_contact_consequence` | レースの作成後 | 入り切り |
| 単発 / シリーズ | `RaceSeriesDesk.cpp:147-160`（ini）、成績は `Saved/Series.txt` | スタート時 | 選べる |
| 拡張の GT3 の場 | 地図の名前が `L_Expanded` で終わるか（`RaceStartup.cpp:261-262`） | スタート時 | 選べない |
| 乱数の種 | `-SimAppSeed=`。無ければ時計から（`RaceStartup.cpp:253-259`）。シリーズ中はシリーズの種 | スタート時 | 選べない |
| `Pb2Config` | `sim-session/src/lib.rs:747-829`、プリセット `923-983` | 作成時 | 上の項目から決まる |
| FFI の構造体 | `SimRaceSetup`（32 バイト）、`config_from_setup`（`sim-ffi/src/lib.rs:887-945`）、ABI 4 | 作成時 | — |
| ピットの形 | `with_desktop_pits`（5 周 `Disabled`、8 周 `Laps{3,5}`、ほか `Legacy`）、`PitCallPolicy`（`sim-race/src/pit.rs:184-197`） | 作成時 | 周回数で決まる |
| 8 周で入る周 | `sim-session/src/team_pit.rs` の `TeamPit`（車ごと） | レース中 | 選べない |
| 車の顔ぶれ | Road は `ROAD_GRID`（`lib.rs:60-78`）、GT3 は `spectator_gt3_grid_style`（`sim-core/src/variants.rs:75`）、ほかは渡した spec を全車 | 車を置くとき | クラスだけ |
| Formula かどうか | 渡した spec の中身が `formula_x.spec.json` と同じか | 作成時 | クラス |
| 場全体で 1 つの値 | `World` の路面（`world.rs:449`）、計画グリップ（`:704`）、消耗品（`:741`）、並びの準備（`:1047`・`:1064`）、短いピット作業（`:1466`） | 作成時 | 選べない |
| 雨の制限 | GT3、Road、`real_grid` と `start_lanes` のある Formula だけ（ほかは `WeatherNotSupported`） | 作成時 | — |
| 乱数の分け方 | 種から `field`・`road_seats`・`pits`・`strategy` とドライバーごと。力は `ABILITY_SEED = 0xB2` で固定 | 作成時 | — |
| 時間帯 | `ClearSkyAppearance.h` の `SunPresets`、`-SimAppSunPath=` だけ | BeginPlay で 1 回 | 選べない |

注: Road は `RaceSession` の作成時にも `app_road_laps` で設定を上書きする（`lib.rs:1255-1268`。車間の調整と路面だけは残す）。作戦の arm も Road は常に None。

## 2. 起動オプションの分け方の案

登録表 `SimAppOptionTable.inl` の製品（Product）の分類から、レースの形を変えるもの。

| 起動オプション | 案 | 備考 |
|---|---|---|
| `-SimAppFormula`、`-SimAppRoad`、`-SimAppMixed=` | 構成の「クラス・顔ぶれ」に対応させる（その回だけ優先） | `Mixed` は 0/1/2/3 の内部の値 |
| `-SimAppLaps=` | 構成の「周回数」 | 今は 1〜50。ただし Road・Formula は 8 以外が 5 になる |
| `-SimAppLightRain` | コンディションの天気 | |
| `-SimAppSunPath=` | コンディションの開始時刻 | 両方あるときは起動オプションが勝つ |
| `-SimAppContactDamage` | 「レースの決まり」 | |
| `-SimAppSeed=` | 「乱数の種」 | 0 は指定なしと同じ |
| `-SimAppSeries=` | 起動オプションのまま（成績ファイルの指定）。単発 / シリーズは構成の項目 | |
| `-SimAppPreset=`、`-SimAppFollowGap=` | 起動オプションのまま（検証用） | |
| `-SimAppGarage=`、`-SimAppGarageCar=`、`-SimAppTestDrive` | 起動オプションのまま | レースの構成ではない |
| 各 `…Test`、`-SimAppScript=`、`-SimAppSeconds=` ほか | 起動オプションのまま | `bAutomation`（`RaceStartup.cpp:203-210`）の起動は保存した構成を読まない |
| 前の絵・動きに戻すスイッチ | 起動オプションのまま | 見た目だけ |

新しく足すのは `-SimAppRaceSetup=<ファイル>` の 1 つ。

## 3. 今のメニューの組み合わせと Pb2Config

3 クラス × 2 周回 × 2 天気 × ダメージ 2 × 単発/シリーズ 2 = 48 通り。ダメージと単発/シリーズは `Pb2Config` を変えない（ダメージは作成後の呼び出し、シリーズは成績と種）。そのため `Pb2Config` は下の 12 通りで、各行が 4 通りに当たる。第2段の「1 ビットも違わない」試験はこの表を使う。

記号: G(n) = `app_gt3(expanded, n).with_desktop_pits()`、F(n) = `app(false, n).with_desktop_pits()`、R(n) = `app_road_laps(n).with_desktop_pits()`。雨は `surface_condition = LightRainWithWets`。

| # | クラス | 周 | 天気 | Pb2Config | ピット |
|---:|---|---:|---|---|---|
| 1 | GT3 | 5 | 晴れ | G(5) | Disabled |
| 2 | GT3 | 5 | 小雨 | G(5)＋雨 | Disabled |
| 3 | GT3 | 8 | 晴れ | G(8) | Laps 3〜5 |
| 4 | GT3 | 8 | 小雨 | G(8)＋雨 | Laps 3〜5 |
| 5 | Formula | 5 | 晴れ | F(5) | Disabled |
| 6 | Formula | 5 | 小雨 | F(5)＋雨 | Disabled |
| 7 | Formula | 8 | 晴れ | F(8) | Laps 3〜5 |
| 8 | Formula | 8 | 小雨 | F(8)＋雨 | Laps 3〜5 |
| 9 | Road | 5 | 晴れ | R(5) | Disabled |
| 10 | Road | 5 | 小雨 | R(5)＋雨 | Disabled |
| 11 | Road | 8 | 晴れ | R(8) | Laps 3〜5 |
| 12 | Road | 8 | 小雨 | R(8)＋雨 | Laps 3〜5 |

`expanded` は `L_Expanded` の地図で true。

クラスで違う項目（ほかは 3 クラス共通）:

| 項目 | GT3 | Formula | Road |
|---|---|---|---|
| `mixed` | true | false | false |
| `spectator_gt3` / `spectator_road` | true / false | false / false | false / true |
| `tow_look` | 3 | 0 | 3 |
| `mistake_press_size` | 1.0 | 1.0 | 0.40 |
| `late_brake_mode` / `hot_wide` | 1 / true | 1 / true | 0 / false |
| `flat_out_straights` | true | true | false |

## 4. 周回数を 3〜30 にするときに要る変更

| 場所 | 今の分かれ道 | 5・8 以外の案 | 危険・分かっていないこと |
|---|---|---|---|
| `lib.rs:1397-1402` `formula_grid` | 5・8 周だけ専用の線と並び（雨でも） | 全周回数で 5・8 と同じにする | ほかの周回数は別の線になる。理由の記録は見つからない（推測: 製品で確かめた長さに絞った） |
| `lib.rs:1403-1408` `road_grid` | 5・8 周の晴れだけ | 晴れは全周回数で有効。雨は今のまま | `road_grid` は並び以外に、ミスの式・車の向きの基準・車間の式にも効く（`docs/audit/2026-12-21/findings-2ab.md` A2-2ab-05、A2-2ab-10）。雨を外す理由は**分からない** |
| `lib.rs:1529-1536` | 拡張の GT3 の 5・8 周だけ green pass の準備、分離帯からの復帰、ランオフの横転リタイア | 全周回数で有効 | 長いレースで未確認 |
| `lib.rs:1550-1553` `brisk_pits` | 8 周だけ短い作業（9.5 秒） | 義務 1 回・任意の全周回数 | 30 周で燃料なしのタイヤ交換だけでよいかは設計で決める |
| `lib.rs:1556-1558` `formula_stop` | 8 周だけ（3 秒） | 同上 | 同上 |
| `lib.rs:1577-1580` `team_strategy` | 8 周だけ `TeamPit` | 窓のある全周回数 | `TeamPit` の式は 3〜5 周の窓で調整されている（`team_pit.rs:70-93`） |
| `lib.rs:957-961` `app_road_laps` | 8 以外は 5 | 丸めをやめる | 今の呼び出し元の期待 |
| `lib.rs:975-983` `with_desktop_pits` | 5・8 以外は `Legacy` | 周回数の式で窓を作る。5 と 8 は同じ値 | |
| `sim-ffi/src/lib.rs:927-930` | Road は 5・8 以外は誤り | 新しい関数だけ 3〜30 を通す | 今の関数は変えない |
| `RaceStartup.cpp:308` | Road・Formula は 8 以外を 5 | 構成の値を使う | 起動オプションの今の挙動が変わる |
| `RaceStartMenu.cpp` `SetLaps`、`RunInputCheck` | 5・8 だけ | 3〜30 | |

履歴: Road の 8 周は `5b98ad9b`（2026-12-25、義務のタイヤ交換つき）で追加。Formula の専用の並びは `7e396606`（2026-12-15）で追加。

## 5. ピットの「任意」の形

- `Legacy` は、レースの時計が 1500 秒を超えるまで呼ばない（2100 秒で締め切り、`lib.rs:236-244`、`pit.rs` の `PitCallPolicy::Legacy`）。車ごとの予定の周は 16〜20（`RACE_STOP_LAPS`）。GT3 の 1 周は約 87 秒なので、約 17 周より短いレースでは誰も入らない（計算。走らせていない）。
- `TeamPit` は、タイヤの摩耗・温度・前の混み方から「今」と「次の周」を比べ、窓の最後の周は必ず入る（`Deadline`）。任意の形には、最後の周の強制を外し、タイヤの得がある（`TyreBenefit`）ときだけ呼ぶ分岐が要る。今の式は「いつ入るか」を比べるもので、「入らない」と比べる式は無い。
- `StrategyAi`（`sim-race/src/strategy.rs`）は長いレースの作戦用で、`Laps` のときは使われない（`lib.rs:1632-1634`）。
- 案: `TeamPit` を使い、「入らない場合の残り周の損」と「ピットの所要時間」を比べる式を第1段で足す。短いレースでは所要時間のほうが大きくなりやすく、誰も呼ばない可能性がある。第2段の確かめでは、呼ぶ車と呼ばない車の両方が出る周回数を選ぶ必要がある。

## 6. 車の顔ぶれを変えるときに崩れうるもの

| 対象 | 今の前提 |
|---|---|
| `ROAD_GRID`（`lib.rs:60-78`） | 17 車種を 24 枠に、遅い順（先頭が GR86、最後尾が ZR1）。台数を変えるなら並べる順の決まりが要る |
| GT3 の `spectator_gt3_grid_style` | 3 車種を順に、拡張は 5 車種を 4/4/8/4/4 台 |
| `RaceField.cpp:173-205` | Road は 17 車種の全部が場にいないと失敗する（`RoadFamiliesInField` の確認）。台数指定ではこの確認を変える必要がある |
| `RaceField.cpp:250-292` | GT3 は cook 済みの地図の車の順と、計算の車種の順が同じであることを確認している。台数指定では素材の割り当てを起動時に組み直す必要がある |
| `RaceStartup.cpp:527-528` | 音は枠の番号から車種を決める |
| `RaceGarageRoom.cpp:143-277` | ガレージは枠ごとの車種と塗装 |
| `RaceSeriesDesk.cpp:213-227` と `SeriesStore.h` | 成績は車の番号（枠）だけで、車種を持たない。シリーズの途中で顔ぶれを変えると、同じ番号が別の車になる |
| ピットの枠（`lib.rs:1593-1602`） | Formula は出口側から割り当てる。台数指定でも 24 枠は同じ |

FFI で車種の割り当てを UE に返す関数は Road だけ（`sim_road_family_for_slot`）。台数指定には、枠ごとの車種を返す関数が GT3 にも要る。

## 7. 24 台より少ないレースの手間

| 所 | 数（`CARS` / `SimMaxCars` / `MaxCars` を含む行） |
|---|---|
| `sim-session/src/lib.rs` | 48（`[bool; CARS]` などの固定長の配列を含む） |
| `sim-session/src/pit_timing_tests.rs`、`team_pit.rs` | 11、5 |
| `sim-ffi/src/lib.rs` | 2（ほかに FFI の配列の約束） |
| UE の 28 ファイル | 約 230（`RaceAudio` 79、`CommentaryMemory.h` 15、`SeriesStore.h` 14、`SimRecording.h` 13、`SimWorker.cpp` 13 ほか） |

配列の長さは 24 のまま「有効な台数」を持つ形なら、Rust 2 クレートと UE の約 30 ファイルを直す。記録の形、順位表、演出、ピットの人、シリーズの保存の形（今は 24 台がそろわないと読めない）も対象になる。既定のとおり作らないことを勧める。

## 8. クラス混走の手間

| 対象 | 今 | 混走で要ること |
|---|---|---|
| 計画グリップ `world.rs:704`、消耗品 `:741` | 場全体で 1 つ | 車ごと |
| 並びの準備 `:1047`・`:1064` | 全車に 1 種類 | クラスごと |
| 短いピット作業 `:1466`、`PitRules.min_stationary_s` | 場全体 | 車ごと |
| 路面 `:449` | 場全体 | 場全体のまま（混走は晴れだけ） |
| 走行ライン | spec の名前ごと | 持てる。GT3＋Road の取り付けを 1 回で行う形が要る |
| Formula の判定（`lib.rs:1326` 付近） | 場全体で 1 つの bool | 車ごとのクラス |
| 青旗（`sim-race/src/blue_flag.rs`、`BLUE_FLAG_CONFIG`） | 周回遅れだけ | クラス違いにも出す |
| 道を譲る動き（`sim-driver` の `yielding.rs`・`traffic_gate.rs`） | 周回遅れ向け | 走行の作り直しが入ったあと。変える前に止まる |
| 順位（`classification()`、`CheckerResults`） | 1 クラス | 全体とクラスごと |
| 記録（`SimRecording.h`） | クラスなし | 車ごとのクラス |
| UE の `bRoadRace` / `bFormulaRace` 89 行 | 場全体 | 付録の分け方 |

速さの差（今回の記録の CSV の 2 周目以降の中央値）: GT3 86.6 秒、Road 117.3 秒で、1 周あたり約 31 秒。GT3 の先頭が Road の最後尾に追いつくのは、計算では 4 周目ごろ。Formula の 1 周は今回の記録に無い（`docs/formula-return-floor.md` の 8 周の優勝 602.82 秒から約 75 秒。古い版の値）。第4段で 1 台ずつ 1 周を測る。

## 9. 保存

| もの | 場所と書き方 |
|---|---|
| 表示・音など、シリーズの入り切り | `GGameUserSettingsIni`（`Saved\Config\Windows\GameUserSettings.ini`） |
| シリーズの成績 | `Saved\Series.txt`。`.tmp` に書いてから置き換える（`RaceSeriesDesk.cpp:133-145`） |
| 直近のレースの再現キー | `Saved\LastRaceSetup.txt`（同じ書き方。読み戻しはしない、`RaceStartup.cpp:551-580`） |

この PC のパッケージ版の `Saved` は `C:\Users\oh12k\AppData\Local\RaceSpectator\Saved`。Shipping と Development で同じかは、今回は起動して確かめていない（第3段で確かめる）。`-UserDir` を渡すと変わる（`tools/diagnostics/visual_check/app_checks.py`）。新しい `RaceSetup.json` と `LastRaceSetup.txt` は名前が似るので、第1段で役割を分けて書く。

## 10. 時間帯

- `SunPresets` は `ClearSkyAppearance.h` の morning（高度 15°・5200K）、noon（40°・5800K）、sunset と default（33°・5500K、同じ値）。`Apply` の中で、`-SimAppSunPath=` があるときだけ当てる。
- そのあと `CourseLook::DayLight()` が真なら（指定なし・noon・default）、太陽の色温度を切って白に近い色にし、空と環境光も昼の値にする。morning と sunset は暖色のまま。
- `DayLight()`（`CourseLook.h:12-22`）は結果を `static` に一度だけ持つ。レースごとに時間帯を変えるには、ここを読み直せる形にする。
- `-SimAppSunPath=` と画面の時間帯の両方があるとき、今は画面の選択そのものが無い。案は「起動オプションが勝つ」。
- 色温度の二重（`docs/audit/2026-12-21/SECTION6-RESULTS.md:113`）は残っている。昼は `SetUseTemperature(false)` で打ち消されるが、morning と sunset では地図の太陽の色温度とプリセットの色が重なる可能性がある（読んだだけで、画像では確かめていない）。「いつもどおり」は影響を受けない。第1段で、朝・夕方を今の値のまま使うかを決める。

## 11. 第1段で決めること

設計の中で決める（KJ には聞かない）:
- 5・8 周以外の並び・作業時間・green pass の式（4 章）。
- 任意のピットの式（5 章）。
- 台数指定のときの並べ方と、UE の素材の割り当て（6 章）。
- 朝・夕方の色の扱い（10 章）。

KJ に聞くことは段の報告に書く。

## 付録: `bRoadRace` / `bFormulaRace` の行

全 89 行、11 ファイル（ソースから生成）。

| ファイル | 行 | 何に使うか | 混走のとき（案） |
|---|---|---|---|
| `RaceCabinView.cpp` | 175 | 車載の揺れ | 見ている車ごと |
| `RaceCameraRig.cpp` | 467 | 検証の視点 | 1 クラス専用のまま |
| `RaceCameraRig.cpp` | 725, 726, 728 | 車載の視点 | 見ている車ごと |
| `RaceDirectorDesk.cpp` | 126 | QA（撮影） | 1 クラス専用のまま |
| `RaceField.cpp` | 138, 139, 173, 186, 194 | 車の形・素材 | 車ごと |
| `RaceField.cpp` | 218, 222, 227, 237, 238, 243, 244 | 効果・コックピット | 車ごと |
| `RaceField.cpp` | 254, 263, 276, 278, 282, 292, 468, 535, 548, 549, 563, 568, 594 | 車の形・毎フレーム | 車ごと |
| `RaceField.cpp` | 755, 757, 758 | ピットの人 | 車ごと |
| `RaceGarageRoom.cpp` | 143, 178, 179, 207, 227, 232, 250, 276, 277, 322, 377, 384, 479, 480, 501, 508 | ガレージ | 選んだ車ごと |
| `RaceMenuFlow.cpp` | 318, 324, 331, 337 | メニュー | 構成 1 件に置き換える |
| `RaceMenuFlow.cpp` | 399 | 開始の演出 | 場で 1 つ（速いクラス） |
| `RaceQaViews.cpp` | 80, 120 | QA | 1 クラス専用のまま |
| `RaceQaViews.h` | 16 | QA | 1 クラス専用のまま |
| `RaceRunConfig.h` | 16 | 状態の持ち主 | 車ごとのクラスを足す |
| `RaceSpectatorQa.cpp` | 277, 291, 297, 309, 310, 317, 318, 429 | QA | 検証用。混走の確認を足す |
| `RaceStartup.cpp` | 188, 189, 245, 274, 275, 280, 281, 285, 291, 298, 308, 327, 413, 420, 472, 473, 489, 565, 567, 568 | 起動・構成の決定 | 構成 1 件から読む |
| `RaceStartup.cpp` | 527, 528 | 音 | 車ごと（音の作業の後） |

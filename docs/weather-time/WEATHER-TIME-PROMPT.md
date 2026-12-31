# 時間と天気の移り変わりのプロンプト（夕方から夜へ暗くなる、途中で雨が降り出す・止む）

2026-12-26 作成。KJ の依頼「4,5のプロンプト作って」のうち 5（提案「時間と天気の移り変わり: 夕方から夜へ暗くなる、途中で雨が降り出すなど、レース中に条件が変わるようにします」）。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

同じ日に頼まれた 4（レースの構成を設定して保持する画面）は別のプロンプトになる。時間と天気の設定は、その画面がそのまま使えるよう、1 つの形（`RaceConditions`）にまとめる約束をこのプロンプトで決めておく（下の「ほかのプロンプトと共有するもの」）。

## これは何か
今の Racing では、**天気も光もレースの間ずっと同じ**。
- レースの計算: `SurfaceCondition`（`Dry` と `LightRainWithWets` の 2 つ）をレースを作るときに 1 回決める。`World` のコメントは「Immutable for a session」。走行ラインの速さの目安、`ProfileFamily`、`HandlingMap`、先読みの性能、車輪の接地（`TrackGround`）、Driver の 2 つの設定がこの 1 つの値で作られる。
- タイヤ: 雨のレースは全車が最初から雨のタイヤ（`gt_rain`）。ピットの交換も同じタイヤ（`sim-vehicle` の `ServiceRequest` にタイヤの種類の項目が無い）。Road Sport は雨でも `road_summer`。
- 画面: `bRaceRain` がレースの初めに決まり、雨の空・濡れた路面・雨粒・しぶき・窓の水・Lumen の設定をそのとき 1 回だけ組み立てる。太陽は `ClearSkyAppearance.h` の固定のプリセット（`-SimAppSunPath=` morning / noon / sunset / default）。**車のヘッドライトと尾灯の光は無い。** 音の `RaceAudio::SetWetness(0..1)` だけは途中で変えられる形。
- docs/wet-race-phase.md 自身が「乾いた線、水たまり、途中の切り替えは作っていない」と書いている。

このプロンプトは、KJPC の AI に次を作らせる。

1. 天気と光を読んでいる所を全部数え、途中で変えるのに何が要るか、速さの目安の作り直しの重さ、1 台だけの速さの差（乾き・小雨・濡れたスリック・乾いた雨のタイヤ）、画面の速さの見込みを出す（何も変えない）。→ 止まる
2. 設計: 時間と天気の予定表（seed から決まる）、濡れ具合の式、つかみの法則、タイヤの交換、時刻と太陽、設定の形、受け渡し、画面、合格の基準。独立した点検を受ける。→ 止まる
3. レースの計算: 予定表、濡れ具合、途中で変わるつかみと速さの目安（スイッチの後ろ。切れている間は製品プリセットのダイジェスト 7 種が 1 ビットも変わらない。ずっと乾き・ずっと雨なら今の晴れ・小雨と 1 ビットも違わない）。→ 止まる
4. タイヤとピット: 雨のタイヤへの交換と戻し。`sim-vehicle` に 1 項目を足す前に止まって KJ の「はい」を待つ。→ 止まる
5. 設定と受け渡し: 設定の形と保存の口、起動オプション、FFI、記録。→ 止まる
6. 画面 その1: 時刻で動く空、夜、車のライト、会場の明かり。→ 止まる
7. 画面 その2: 雨の降り始め・止み・乾きの見た目と音。→ 止まる
8. 順位表・帯の表示と実況。→ 止まる
9. 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。製品の設定で有効にするのは KJ が言ってから。→ 止まる

push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: `crates/sim-driver/**`、`crates/sim-core/src/world.rs`、走行ラインの速さの目安を「晴れと雨を同じ仕組みで」直している。このプロンプトの第2段は `world.rs`、`sim-line` の速さの目安、Driver の雨の設定を触るので、**同じ所を触る**。だから **走行の作業が master に入ってから貼る**のがよい（製品でそのスイッチが切れたままでも構わない）。早く貼った場合は、AI が準備で気づき、第0段と第1段（読むだけと文書だけ）まで進めて止まって聞く。
- **最適化（PR #88、KJPC で作業中）**: `RaceSpectatorGameMode` を分け、起動オプションの登録を作る。第4段の起動オプションと第5段からの画面は、最適化が master に入ってから行う。速さを測っている最中に UE のビルドやレースを回さない。
- **車の音（PR #85、KJPC で作業中）**: `RaceAudio.*` を変える。第6段の雨の音と第7段の実況は、音の作業が master に入ってから行う。入っていなければ止まる。
- **タイヤと燃料の作戦（PR #94）**: `ServiceRequest` に「替えるタイヤの種類」の 1 項目を足し、`StrategyAi` を変える。第3段は**作戦の作業が master に入ってから**が一番安い（同じ項目を使い、雨のタイヤへの交換をその仕組みの中に置ける）。先にこちらが走った場合は、同じ 1 項目をこちらが足し（KJ の「はい」のあと）、作戦の作業が引き取る。
- **順位表の下のパネルの作り直し（PR #92）**: タイヤの状態を表示する。第7段のタイヤの種類の表示はそれに合わせる。
- **途中から再開する仕組み（PR #91）**: 先に master に入っていれば、変わり目の少し前から確かめを始められ、予定表と濡れ具合とタイヤの種類を保存の対象に入れる。**できればこちらを先に**。
- **セーフティカー（PR #95）・ペナルティ（PR #96）**: 出来事の記録（`incidents.rs` の `IncidentLog`）が先にあれば、雨と交換の出来事を種類として足す。sim-session と world.rs を触るので、**レースの計算を触るプロンプトは KJPC で 1 つずつ**流す。
- **ドライバーの個性（PR #93）**: 既定で雨の型を入れない（`wet_skill` が使われていない）。このプロンプトも `wet_skill` を使わないので、ぶつからない。
- **レースの構成の設定画面（同じ日に書かれている別のプロンプト）**: 時間と天気の項目はこのプロンプトの `RaceConditions` を使ってもらう。先に設定画面が master に入っていれば、こちらがその保存に鍵を登録する。
- **F1（PR #71）**: 車の見た目だけなので、ぶつからない。ただし灯具の位置を足すので、F1 の車が先に入っていれば、その車の分も第5段で足す。

### ほかのプロンプトと共有するもの
- **時間と天気の設定**: Rust は `crates/sim-session/src/conditions.rs` の `RaceConditions`、UE は `ue/Source/RaceSpectator/RaceConditionsSettings.h` の `FRaceConditionsSettings`。同じ鍵（頭は `conditions.`）の文字の形で書き出し・読み込みでき、`Default` は今の製品（晴れ、今の固定の太陽）。先に設定画面の作業が保存の形を作っていれば、それに鍵を登録し、別の保存ファイルを作らない。
- **タイヤの種類**: `ServiceRequest` に足す 1 項目は作戦のプロンプトと同じもの。先に入った方を使う。
- **出来事の記録**: `incidents.rs` の `IncidentLog` があれば種類を足すだけ。無ければこのプロンプトは自分の記録だけを持ち、`IncidentLog` は作らない。

## このプロンプトが触るファイル
- 変える:
  - `crates/sim-track/src/surface.rs`（濡れ具合でつなぐつかみの式を足す。今の `grip()` はそのまま）
  - `crates/sim-core/src/`（`world.rs` の天気の持ち方、`ground.rs`、`racing_line.rs`、`consumables.rs`）、`crates/sim-line/`（途中の濡れ具合の速さの目安。今の作り方はそのまま）
  - `crates/sim-session/src/lib.rs`（配線とスイッチ）、新しく `crates/sim-session/src/conditions.rs`、team_pit（作戦の作業が無いときだけ）、`examples/`（drive_review のモード、短い場面の道具）
  - `crates/sim-vehicle/src/consumable.rs` の `ServiceRequest` に 1 項目（**KJ の「はい」のあと**、作戦の作業が先に足していなければ）
  - `crates/sim-driver/**`（**凍結クレート**。要るときだけ、途中で濡れ具合が変わるときだけ通る道。第1段の独立した点検のあと）
  - `crates/sim-ffi/src/lib.rs` と `include/sim_ffi.h`（新しい関数だけ。今ある形は変えない）
  - UE: `ClearSkyAppearance.h`、`RaceRainAppearance.h`、`RaceWetVisuals.*`、`RaceSurfaceEffects.*`、`CourseLook.h`、`CourseLensDrops.h`、`CourseSmoke.*`、`TrackMesh.*`、`VenueScene.*`、`VenueMotion.h`、車の灯具（`RoadCarGrid.*`、`GT3Effects.*`、`FormulaGrid.*`）、`SimWorker.*`、`SimRecording.*`、新しく `RaceConditionsSettings.h`、`RaceHud.*`、`RaceBroadcastIntro.*`、`RaceSpectatorGameMode*`（最適化のあとの分け方に合わせる）、`RaceAudio.*`、`RaceVenuePA.*`
  - `tools/ue_build/`（音声の生成と点検）、`docs/simapp-options.md`、`tools/list_simapp_options.py`、`DECISIONS.md`（ADR 1 つ）、`docs/weather-time/`、試験
- 触らない: タイヤの中身（`assets/tyres/*.tyre.json`）、車の諸元、コースと走行ラインの形、当たり判定の箱、今の固定の晴れと固定の小雨の値と決まり、開始メニューの晴れ・小雨、FFI の今ある形。

## 段の一覧
- 準備: 作業フォルダ `build\wt-weather-time-YYYYMMDD` とブランチ `weather-time-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと、今の速さの差の数（何も変えない） → **止まる**
- 第1段: Design Contract と ADR、独立した点検 → **止まる**
- 第2段: レースの計算（予定表、濡れ具合、つかみと速さの目安） → **止まる**
- 第3段: タイヤとピット（sim-vehicle の 1 項目の前にも止まる） → **止まる**
- 第4段: 設定と受け渡し（設定の形、起動オプション、FFI、記録） → **止まる**
- 第5段: 画面 その1（時刻、夜、ライト） → **止まる**
- 第6段: 画面 その2（雨の変わり目、音） → **止まる**
- 第7段: 順位表・帯の表示と実況 → **止まる**
- 第8段: 全体の確認 1 回 → **止まる**（製品で有効にするのは KJ が言ってから）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-weather-time-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（WEATHER-TIME-prompt.txt）は同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す（ほかの作業とぶつかる所と、sim-vehicle を変える前では、それでも止まる）。
4. 第5段〜第8段は UE のビルドと音声の生成が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **天気の型**: 晴れ（今のまま）、小雨（今のまま、ずっと雨）、変わる天気（seed から）、指定（「何周目から何周目まで雨」）。製品の既定は晴れのまま。
2. **変わる天気**: 雨が起きるレースは 40%。晴れから降り出すのが 70%、雨で始まって止むのが 30%。降り出しは首位がレースの距離の 30〜70% のあたり、降る長さは距離の 20〜50%、1 レースに雨は 1 回まで。強さの上は今の小雨（大雨・水たまり・アクアプレーニングは作らない）。雲は降り出しの 3 分前から増える。
3. **濡れと乾き**: 濡れ切るまで 90 秒、乾き切るまで 240 秒（レースの時間）。コース全体で同じ濡れ具合（走行ラインだけ先に乾く「乾いた線」は既定では作らない）。
4. **タイヤ**: GT3 と Formula はスリックと雨のタイヤ。濡れたスリックは仮の比（濡れ切りで乾きの 0.55 倍）、乾いた雨のタイヤは今の温度のモデルに任せる。替える境目は 1 台の走りで測って決める（目安 0.35）。判断は今の濡れ具合と予報から、乱数を使わない。Road Sport は替えない。小雨固定は今のまま。`ServiceRequest` の 1 項目は KJ の「はい」のあと。
5. **時刻**: 開始は朝 9:00 / 昼 13:00 / 夕方 17:00 / 夜 19:30。既定は「今の固定の太陽と同じ見た目の時刻」。時間の進み方は既定 10 倍（1 倍、5 倍、20 倍、止めるも選べる）。8 周（約 13 分）で約 2 時間進む。場所と日付は東京あたり（北緯 35.7 度）の 10 月 1 日（日の入り 17:30 ごろ）。
6. **夜**: 許す。車のライト、ピットと建物の明かり、コースの明かり（安い方法: 全体に弱い明かり 1 つと、柱の灯具が光るだけ）。夜でも走りは変えない。
7. **車のライト**: 自動（太陽が 5 度より低いか、濡れ具合が 0.2 より大きいと点ける。消すのは太陽が 7 度より高く、かつ濡れ具合が 0.1 より小さいとき）。GT3 と Road Sport は前照灯と尾灯、Formula は後ろの赤いランプだけ（雨は点滅）。光を投げるのはカメラに近い 6 台まで。
8. **雨の中の走り**: 速さは路面とタイヤから決まる（今の小雨と同じ考え）。`wet_skill` は使わない。
9. **画面と実況**: 帯と順位表に天気・時刻・濡れ具合・タイヤの種類。実況は「雨が降り始めました」「雨のタイヤに替える車が出てきました」「路面が乾いてきました」「ライトが点きました」を、記録に出来事があるときだけ。
10. **画面の速さの上限**: S1・コックピット・S4 小雨と、夜の場面、雨の降り始めの場面で、GPU と game の p95 が各 +0.5 ms まで（会場改修の超過 GPU +2.36 ms・game +4.20 ms は別に残っている）。
11. **止まる所**: 各段のあと（9 回）と、sim-vehicle を変える前。
12. **製品で有効にする時期**: 第8段のあと、KJ が言ったとき。それまではスイッチを切ったまま master に入れてよい。

## リポジトリで確かめた前提（2026-12-26、origin/master `04e0cb84`）
- **天気の型**: `crates/sim-track/src/surface.rs` の `SurfaceCondition` は `Dry` と `LightRainWithWets` の 2 つ。`grip(kind)` は小雨で asphalt 0.77、kerb 0.63、grass 0.68、gravel 0.94、pit lane 0.77 を乾きに掛ける（「全車が雨のタイヤ」の仮の値。実測ではない）。
- **レースの計算の固定**: `World::with_surface_condition` のコメント「Immutable for a session: wheel contacts, forecasts and loaded profiles share the same weather」。`world.rs` で `surface_condition` を読む所が 15 か所（`forecast_params`、走行ラインの速さの目安、`set_green_pass_preparation` の `set_clear_road_release` / `set_wet_return_room`、`TrackGround::with_condition` など）。`racing_line.rs` の `with_surface_condition` は `SpeedProfile::generate_with_condition` で作り直す。`sim-session` の `Pb2Config::surface_condition`、雨は GT3・Formula（実グリッド）・Road だけ（ほかは `SessionError::WeatherNotSupported`）。Road の実グリッドの線は晴れのときだけ。
- **タイヤ**: `ConsumablesConfig::race_rain()`（`gt_rain`、ID 2、開始 38 ℃）、`race_default()`（`gt_slick_medium`、ID 1、70 kg、60 ℃）、`road_summer()`（ID 3）。`gt_rain` は t_env 22 ℃、t_opt 72 ℃、熱い側の幅 21 ℃。`ServiceRequest` は `tyre_time_s`、`refuel_kg`、`fit_temp_c` だけ（種類が無い）。タイヤの周りの温度 `t_env_c` はタイヤの値で、外の気温の入力は無い。
- **Driver**: `driver.rs` の `set_clear_road_release`・`set_wet_return_room`（World がレースの初めに天気で決める）。能力値 `wet_skill` はどこにも使われていない（個性のプロンプトの調べ）。
- **FFI**: ABI 4。`sim_race_create_with_weather(…, weather: u32, …)`（0 乾き、1 小雨）と試験 `weather_api_*`。
- **画面**: `RaceSpectatorGameMode.cpp` の `bRaceRain`（開始メニューか `-SimAppLightRain`）を初めの 1 回で読み、`RaceRain::Configure`・`SetTrailFix`（Lumen の設定）・`WetVisuals.Bind`・`LensDrops.Bind`・`CourseSmoke.Bind`・`TrackMesh` の `RainWet`・`RaceBattlePip` の色・`RoadGrid.Bind` などに渡す。`ClearSkyAppearance.h` に `SunPresets`（morning の pitch -15°、noon -40°、sunset と default -33°、yaw 111°（pitch の大きさが太陽の高さ））、`FreezeCloudWind`（再生で雲が動かないよう風を 0）、`DayLight`。車の前照灯・尾灯の光は無い（`UPointLightComponent` はガレージの部屋だけ）。`RaceAudio::SetWetness(float)` は「0..1、物理は変えない」。
- **画面の速さ**: docs/perf/2026-12-24/apply-check.md（S1 自動中継 GPU p95 14.57 ms、コックピット 17.87 ms、S4 小雨 15.33 ms、交互に 1 分ずつの測り方）。docs/venue/notes.md で会場改修の超過（GPU +2.36 ms、game +4.20 ms）が KJ の判断待ちのまま。雲は GPU の上限ぎりぎり。
- **古い案**: `origin/tmp/weather-forecast-strategy-2026-09-27`・`origin/tmp/wet-weather-2026-09-21` は 9 月の iPhone 版（JavaScript）の変わる天気と予報。今のコードとは別物。
- **CI**: 既知の 2 件（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`）は手元の `cargo test --release` では失敗のまま。CI は PR #90 から、この 2 件を `tools/known-failing-tests.txt` で数えずに緑になる。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）で、レースの途中で時間と天気が移り変わるようにしてください。夕方に始まったレースがだんだん暗くなってライトが点く、途中で雨が降り出して路面が濡れ、各チームが雨のタイヤに替えるか決める、雨が止んで路面が乾いていく、という形です。この KJPC で作業し、対象は今の origin/master です。

今のコードでは、天気も光もレースの間ずっと同じです。レースの計算の側は、crates/sim-track/src/surface.rs の SurfaceCondition（Dry と LightRainWithWets の 2 つだけ）をレースを作るときに 1 回決め、World のコメントにも「Immutable for a session」とあります。走行ラインの速さの目安、操縦の見込み（HandlingMap）、先読みの性能、車輪の接地（TrackGround）、Driver のいくつかの設定（set_clear_road_release、set_wet_return_room）が、すべてその 1 つの値で作られます。雨のときは全車が最初から雨のタイヤ（gt_rain、ConsumablesConfig::race_rain）で、ピットの交換も同じタイヤです（sim-vehicle の ServiceRequest にタイヤの種類の項目が無い）。画面の側は、RaceSpectatorGameMode の bRaceRain がレースの初めに決まり、雨の空・濡れた路面・雨粒・水しぶき・窓の水・Lumen の設定をそのとき 1 回だけ組み立てます。太陽は ClearSkyAppearance.h の固定のプリセット（morning / noon / sunset / default、-SimAppSunPath=）で、時刻は進みません。車のヘッドライトと尾灯の光はありません。RaceAudio の SetWetness(0..1) だけは途中で変えられる形です。この作業では、今の固定の晴れと固定の小雨はそのまま残し、その上に「時間と天気の予定表」を足します。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第8段の報告まで続けます（止まる条件に当たったら、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸し（天気と光を読んでいる所を全部数える）と、今の速さの差の数（何も変えない）。→ 止まる
- 第1段: 設計（Design Contract）と ADR、独立した点検。→ 止まる
- 第2段: レースの計算。予定表、路面の濡れ具合、つかみと速さの目安が途中で変わる仕組み（スイッチの後ろ）。→ 止まる
- 第3段: タイヤとピット。濡れたスリック、乾いた路面の雨のタイヤ、雨のタイヤへの交換と戻し。→ 止まる（sim-vehicle を変える前にも止まる）
- 第4段: 設定と受け渡し。設定の形と保存、起動オプション、FFI、記録。→ 止まる
- 第5段: 画面 その1。時刻で動く太陽・空・霧・明るさ、夜、車のライト、会場の明かり。→ 止まる
- 第6段: 画面 その2。雨の降り始め・降り止み・乾きの見た目と音。→ 止まる
- 第7段: 順位表・帯の表示と実況。→ 止まる
- 第8段: 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。→ 止まる

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. 天気の型は 4 つ: 晴れ（今のまま）、小雨（今のまま、ずっと雨）、変わる天気（seed から予定表を作る）、指定（KJ が「何周目から何周目まで雨」のように決める）。製品の既定は晴れのまま。
2. 変わる天気の予定表（seed から決まる。同じ seed なら毎回同じ）:
   - 雨が起きるレースの割合: 40%。
   - 起きるとき、晴れから降り出すのが 70%、雨で始まって止むのが 30%。
   - 降り出しは、首位がレースの距離の 30〜70% を走ったあたり（周回数で決め、時刻は使わない）。降る長さはレースの距離の 20〜50%。止んだあとにもう一度降ることはない（1 レースに雨は 1 回まで）。
   - 雨の強さの上は、今の小雨（LightRainWithWets）と同じ。大雨・水たまり・アクアプレーニングは作らない。
   - 降り出す前の空の変化（雲が増える）は、降り出しの 3 分前（レースの時間）から。
3. 路面の濡れ具合（0 が乾き、1 が今の小雨と同じ）:
   - 降り出してから 1 になるまで、レースの時間で 90 秒。止んでから 0 に戻るまで 240 秒。
   - 既定はコース全体で同じ濡れ具合。走行ラインだけ先に乾く「乾いた線」は既定では作らない（KJ が言えば第2段に足す）。
   - 途中の濡れ具合のつかみは、乾きと今の小雨の値を濡れ具合でつなぐ（素材ごと。今の小雨の比 asphalt 0.77、kerb 0.63、grass 0.68、gravel 0.94、pit lane 0.77 を 1 の端に使う）。
4. タイヤ:
   - GT3 と Formula: スリック（今の gt_slick_medium）と雨のタイヤ（今の gt_rain）。濡れた路面のスリックは、今の雨のタイヤよりつかみが落ちる（第1段で決める仮の比。既定は濡れ具合 1 で asphalt 乾きの 0.55 倍）。乾いた路面の雨のタイヤは、今の温度のモデル（gt_rain の t_opt 72 ℃、熱くなりすぎると落ちる）のまま扱い、別のつかみの減らし方を重ねない。
   - 替える境目は、第0段の 1 台だけの走りで、スリックと雨のタイヤが同じ速さになる濡れ具合を測って決める（目安 0.35 前後）。チームの判断は、今の濡れ具合と予定表の読み（予報。各チームに同じものを渡す）から。乱数で判断を決めない。
   - Road Sport は今のまま 1 種類（road_summer）で替えない。
   - 小雨固定（今のまま）のレースは、今と同じく全車が雨のタイヤで始まり、交換も同じタイヤ。
   - 交換の決まりの数（替えるタイヤの種類を ServiceRequest に足す）は sim-vehicle を変えるので、KJ の「はい」が要る。作戦のプロンプト（PR #94）も同じ 1 項目を足す予定なので、先に入った方を使う。
5. 時刻:
   - 開始時刻の選択肢: 朝 9:00、昼 13:00、夕方 17:00、夜 19:30。既定は「今の固定の太陽と同じ見た目になる時刻」（第0段で決める。今のプリセットの太陽の高さと向きから逆算する）。
   - 時間の進み方: レースの時間 1 秒で、空の時刻が 10 秒進む（10 倍）。選択肢 1 倍、5 倍、10 倍、20 倍、止める。8 周のレース（約 13 分）なら約 2 時間進む。夕方 17:00 に始めれば、終わりごろには暗い。
   - 場所と日付は架空の青山リンクを東京あたり（北緯 35.7 度、東経 139.7 度、日本時間）、10 月 1 日（日の入り 17:30 ごろ）として、太陽の高さと向きを決まった式で出す。コースの北の向きは第0段で決める（今の太陽の向き yaw 111 度と昼の見た目が合うように）。
   - 時刻はレースの計算の時間（tick）から決める。画面の再生速度・一時停止・巻き戻し・seek に合わせて動き、壁時計は使わない。
6. 夜:
   - 夜を許す（既定）。夜は、車のライト、ピットと建物の明かり、コースの明かりで見えるようにする。コースの明かりは、既定では安い方法にする（コース全体にかかる弱い明かり 1 つと、柱の灯具が光るだけ。柱ごとに本物の光は置かない）。
   - 夜でも走り（ペダルとハンドル、速さ）は変えない。見えにくさは走りに入れない。
7. 車のライト:
   - 自動（既定）: 太陽の高さが 5 度より低いとき、または濡れ具合が 0.2 より大きいときに点ける。点けたまま、消すのは太陽が 7 度より高くなり、かつ濡れ具合が 0.1 より小さいとき（行ったり来たりしない）。選択肢 自動、いつも点ける、いつも消す。
   - GT3 と Road Sport は前照灯と尾灯。Formula は前照灯なし、後ろの赤いランプ（雨のときは点滅）だけ。
   - 本当に光を投げるのはカメラに近い 6 台まで（影なし）。残りは灯具が光るだけ。
8. 雨の中の走り: 速さは路面とタイヤから決まる（今の小雨と同じ考え）。Driver の能力値 wet_skill は今のまま使わない（今どこにも使われていない）。
9. 画面と実況: 上の帯と順位表に天気のアイコン・時刻・路面の濡れ具合（乾き・濡れ始め・濡れ・乾き始め）、車ごとのタイヤの種類。実況は「雨が降り始めました」「雨のタイヤに替える車が出てきました」「路面が乾いてきました」「ライトが点きました」のような一言を、レースの計算の記録にその出来事があるときだけ。
10. 製品で有効にする時期: 第8段のあと、KJ が言ったとき。それまでは製品のプリセットでスイッチを切ったまま master に入れてよい（ダイジェストは変わらない）。
11. 止まる所: 既定は各段のあと（9 回）と、sim-vehicle を変える前。

## 検証の決まり（KJ の指示。どの段もこれに従う）
**2026-12-28 の改訂（KJ「変更していない部分については検証の必要はない」「検証なんか数分で終わらない？」。この文書のほかのどの行よりも優先する）:**
- 確かめるのは、変えた所だけ。走らせる前に `git diff --stat origin/master...HEAD` を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（別の crate、UE、素材、音、画面）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、長い証明の組、`run_checks.py --level merge` の全部、画像の全部、速さの測定、受け入れの一式）は、走らせる前に止まり、何を・なぜ・見込みの時間を書いて KJ の「はい」を待つ。
- `cargo test --release` の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す。KJPC では変えた crate の試験だけ（`cargo test --release -p <crate>`、関わる試験の名前で絞る）。
- この文書の「段の最後」「全体の確認」「基準の記録」に並べた確認も、その段の差分が触れたものだけを回す。基準の値は `tools/check/digests.json` と CI の結果にあるので、取り直さない。
- ゲートの基準は緩めない。差分がダイジェスト（レースの計算、assets）や見た目（描き方、素材）に触れたら、そのゲートを 1 回回す。触れていなければ回さない。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由を書く。
CLAUDE.md の 9 節（AGENTS.md も同じ中身）を全部守る。要点:
1. 走らせる前に、何をどの値で確かめるか、どの長さで足りるかをメモに書く。決めずに走らせない。
2. 走らせた回は target\weather-time-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、CSV（tick ごとの雨の強さ・濡れ具合・空の時刻・太陽の高さ、各車の速さ・s・t・順位・タイヤの種類と温度・ピットの出入り）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。一部を見るためだけにレースを走らせ直さない。
3. 確かめはまず短い場面で行う。予定表は「指定」の型で、降り出しや止みをレースの初めのほう（たとえば 1 周目の途中）に置き、その前後 1〜2 周で打ち切る。途中から再開する仕組み（PR #91 のプロンプトが作るもの）が master に入っていれば、変わり目の少し前から始める。1 台だけの走り（ほかの車なし）で済む確かめは 1 台で行う。フルレースの一括の測定は、全部の段が終わって master に入れる前に 1 回だけ。長いので、見込みの時間を書いて KJ の「はい」のあと。
4. 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
5. 製品プリセットのダイジェスト 7 種（下の「言葉の意味」）は、その段の差分がレースの計算か assets に触れたときだけ、段の終わりに 1 回。cargo test --release の全部は KJPC で回さず、CI に任せる。
6. ゲートは緩めない。ダイジェストの完全一致、端の一致（下の合格の基準 1）、見た目の確認、耳での確認を省かない。
7. 画面の速さは、docs/perf/2026-12-24/apply-check.md と同じ測り方（基準と案を交互に 1 分ずつ、S1 自動中継・コックピット・S4 小雨）。同じ構成でも GPU は 1 ms ほどぶれるので、回数を事前に決め、最初の 1 回を外すかどうかも事前に決める。KJPC でほかのセッションが速さを測っている間は測らない。
8. 報告に、走らせた回数と時間（フルレース、短い場面、1 台、打ち切り、ログで済ませた回数）を書く。

## 言葉の意味
- 予定表: レースの時間（tick）ごとの雨の強さ（0〜1）と、開始時刻・時間の進み方。レースを作るときに 1 回だけ決まり、途中で乱数を引かない。
- 濡れ具合: 路面の水の量（0〜1）。雨の強さから決まった式で tick ごとに進む。
- 端の一致: 濡れ具合がずっと 0 のときは今の晴れと、ずっと 1（雨で始まり止まない）のときは今の小雨と、レースの計算が 1 ビットも違わないこと。
- 空の時刻: 開始時刻 + 時間の進み方 × レースの経過時間。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取る。この作業のスイッチが off の間は 1 ビットも違わないこと。写したファイルは終わったら消し、コミットしない。

## ほかの作業と共有するもの
- レースの構成の設定: 同じ日に、レースの構成（出る車、周回数、ピットの有無、天候、時間帯など）を設定して保持する画面のプロンプトが別に書かれている。時間と天気の設定は、その画面が使えるよう、次の 1 つの形にまとめる。
  - Rust: crates/sim-session/src/conditions.rs の RaceConditions（開始時刻 [分]、時間の進み方、天気の型と変わる天気・指定の中身、乾きの速さ、夜を許すか、車のライト）。Default は今の製品と同じ（晴れ、今の固定の太陽）。文字の形（key=value、鍵の頭は conditions.）に書き出し・読み込みでき、知らない鍵は無視して残す。
  - UE: ue/Source/RaceSpectator/RaceConditionsSettings.h の FRaceConditionsSettings（同じ鍵）。
  - 準備のとき、origin/master かほかの作業ブランチに設定画面の作業（race-setup*、setup* など）や、レースの構成をまとめた型と保存の形がもうあれば、それに合わせる: この作業の鍵をその型と保存に登録し、別の保存ファイルを作らない。名前の違う似たもの（天気や時刻の設定）が先にできていたら、作る前に止まって聞く。無ければこの作業が上の形を作り、保存は設定画面の作業に任せる（この作業では起動オプションと既存の開始メニューの晴れ・小雨だけで選べればよい）。
- タイヤの種類: 作戦のプロンプト（PR #94）が ServiceRequest に「替えるタイヤの種類」の 1 項目を足す予定。先にどちらかが master に入っていれば、その項目を使い、二重に作らない。作戦の側の StrategyAi には、読むだけの入力として「今の濡れ具合と予定表の読み」を渡す口を作る。作戦の作業が master にあれば、雨のタイヤへの交換の判断はその仕組みの中に置く。無ければ sim-session のピットの判断（team_pit）にスイッチの後ろで最小の決まりを置き、作戦の作業があとで引き取れるように書く。
- 出来事の記録: crates/sim-session/src/incidents.rs の IncidentLog（セーフティカー・ペナルティ・作戦のプロンプトが共有する約束）が master かほかのブランチにあれば、「雨が降り始めた・止んだ・ライトが点いた・タイヤを替えた」を種類として足す（今ある種類と順番は変えない）。無ければこの作業は自分の記録（conditions の出来事）を持ち、IncidentLog は作らない。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力（target\app1\package_*）にだけ使い、ショートカットを変えない。
- crates/sim-vehicle/** を、第3段で KJ の「はい」をもらう前に変えること。変えてよいのは ServiceRequest に替えるタイヤの種類を足す 1 項目だけ（作戦の作業が先に足していれば変えない）。タイヤの中身（assets/tyres/*.tyre.json）、車の諸元（assets/vehicles/*.spec.json）、コース、走行ラインの形、当たり判定の箱。
- crates/sim-driver/** を、第1段の Contract と独立した点検の前に変えること。変えるなら、濡れ具合が途中で変わるときだけ通る道で、今の晴れと小雨の計算は 1 文字も変えない。
- 今の固定の晴れと固定の小雨の値や決まり（SurfaceCondition の比、race_rain、雨の速さの目安、開始メニューの晴れ・小雨、雨の見た目の決まり）を変えること。使い回すのはよい。
- FFI の今ある関数と構造体（SimRaceSetup、SimCarStatus、sim_race_create_with_weather ほか）の形を変えること。足すのは新しい関数だけ。
- AI に Transform / Position / Velocity を直接書かせること（CLAUDE.md 5 節 1）。VehicleState を Vehicle::step() の外から書き換えること（5 節 8）。濡れ具合は路面の側の値として渡し、車の状態は書き換えない。
- 乱数で天気を途中に決めること、時刻（壁時計）に頼ること（5 節 3・5）。予定表は seed から、ほかの乱数の列とは別の決まった列（決まった塩を混ぜたもの）でレースを作るときに 1 回だけ決め、車の乱数の引き方を 1 つも変えない。
- 雨や夜を理由に、ラップタイムを直接変えること（5 節 2）。速さはつかみの変化から生まれるようにする。
- 実況で、記録に無い出来事を語ること。実在のシリーズや会社を思わせる表示。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-driver/、crates/sim-core/src/world.rs、crates/sim-line/ を変えている。このときは第0段と第1段（読むだけと文書だけ）まで進めて止まり、「走行の作業が master に入ってから第2段に進むか、今の master で進めて後で取り込み直すか」を聞く。
- 第3段の前に、作戦の作業（strategy*、tyre*）が master に入らずに ServiceRequest か team_pit・StrategyAi を変えている。第5段の前に、最適化（optimize-*）か順位表の下のパネルの作り直し（hud-*、panel-*）の作業ブランチが、master に入らずに同じ UE のファイルを変えている。第6段と第7段の実況の前に、車の音の作業（sound-*）が master に入らずに RaceAudio.* を変えている。
- 第3段で sim-vehicle に 1 項目を足す前（KJ の「はい」を待つ）。
- 設定の形について、名前の違う似たものが先にできている（上の「共有するもの」）。
- 自分の変更で、スイッチが off のままの製品プリセットのダイジェストが 1 つでも変わった、または端の一致が崩れた。すぐ戻し、原因を記録してから止まる。
- 第2段・第3段で、変わり目の前後で接触が増える、止まって動けない車が出る、車が変わり目で急に速さを変える（つかみの段差）、のどれかが、事前に決めた直し方を 2 回試しても直らない。合格の基準を緩めたくなったときも止まる。
- 第5段・第6段で、画面の速さが上限を超え、事前に決めた軽くする手を試しても届かない。
- 第1段の点検で REJECTED になり、直しても通らない。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-track/src/surface.rs、crates/sim-line/、crates/sim-core/src/（world.rs、ground.rs、consumables.rs、racing_line.rs）、crates/sim-session/、crates/sim-driver/、crates/sim-vehicle/、crates/sim-race/、crates/sim-ffi/、ue/Source/RaceSpectator/ の ClearSkyAppearance.h・RaceRainAppearance.h・RaceWetVisuals.*・RaceSurfaceEffects.*・CourseLook.h・CourseLensDrops.h・CourseSmoke.*・VenueScene.*・VenueMotion.h・TrackMesh.*・RoadCarGrid.*・GT3Effects.*・FormulaGrid.*・SimWorker.*・SimRecording.*・RaceHud.*・RaceStartMenu.*・RaceBroadcastIntro.*・RaceSpectatorGameMode*・RaceDirector*・RaceAudio.*・RaceVenuePA.*、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（hud-*、panel-*）、ドライバーの個性（personality-*）、作戦（strategy*、tyre*、fuel*）、セーフティカー（safety-car*）、ペナルティ（penalt*、contact*）、レースの構成の設定画面（race-setup*、setup*）。どれが master に入っているかを `git log origin/master --oneline` と HANDOFF.md で確かめて記録する。crates/sim-session/src/conditions.rs、crates/sim-session/src/incidents.rs、ServiceRequest のタイヤの種類の項目がどこかにあるかも調べる。結果は docs/weather-time/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-weather-time-YYYYMMDD -b weather-time-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第5段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-weather-time-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材（ue\Content、音声バンク）を書き換えるのは第5段の灯具の素材と第7段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin weather-time-prompt-2026-12-26` と `git checkout origin/weather-time-prompt-2026-12-26 -- docs/weather-time/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\weather-time-YYYYMMDD\（git の外。ログ、CSV、画像、映像、音声の確認用の束）。文書は docs\weather-time\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md、docs/environment-switches.md。
2. 今の雨: docs/wet-race-phase.md（全部。phase 1・2 と Desktop optional weather の節。「乾いた線、水たまり、途中の切り替えは作っていない」の所）、docs/spectator-all-class-weather.md、crates/sim-track/src/surface.rs（SurfaceCondition::grip）、crates/sim-core/src/world.rs（with_surface_condition、forecast_params、handling_of、surface_condition を読む 15 か所、set_green_pass_preparation）、crates/sim-core/src/ground.rs（TrackGround::with_condition）、crates/sim-core/src/racing_line.rs（with_surface_condition）、crates/sim-line/src/speed.rs（generate_with_condition）・family.rs（ProfileFamily）・handling.rs（HandlingMap）、crates/sim-core/src/consumables.rs（race_rain、race_default、road_summer）、crates/sim-vehicle/src/consumable.rs（温度のモデル、t_env_c、ServiceRequest）、assets/tyres/*.tyre.json、crates/sim-session/src/lib.rs の Pb2Config::surface_condition と雨の配線、SessionError::WeatherNotSupported、crates/sim-core/tests/wet_track_fixtures.rs、crates/sim-session/tests/wet_back_out.rs、examples/wet_field.rs と drive_review.rs（W5・W8）。
3. ピット: docs/phase-6b-pit-procedure.md、docs/pit-team-strategy.md、sim-session の team_pit と pit の配線、crates/sim-race/src/pit.rs、strategy.rs。
4. Driver の雨の扱い: crates/sim-driver/src/driver.rs の set_clear_road_release・set_wet_return_room と、それらを読む所（読むだけ）。docs/gt3-wet-side-queue.md。
5. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、sim_race_create_with_weather、weather_api_ の試験、SimCarStatus の compound_id）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*（CreateWetRace）、SimRecording.*（FSimFrame）、bRaceRain を使う所（全部。今の master では RaceSpectatorGameMode.cpp ではなく 8 つのファイルにある。下の「読む場所」）、RaceStartMenu.*（晴れ・小雨の選択）、RaceBroadcastIntro.*。
6. 光と空: ClearSkyAppearance.h（SunPresets、ApplySunPreset、Apply、FreezeCloudWind、DayLight）、RaceRainAppearance.h（Configure、SetTrailFix の Lumen の設定）、CourseLook.h、VenueScene.*、VenueMotion.h（雲）、docs/gt3-daylight.md、docs/spectator-aoyama-clear-day.md、docs/spectator-photoreal-grade.md の太陽の時刻の所、docs/audit/2026-12-21/SECTION6-RESULTS.md の太陽の色の項（色温度が二重にかかる可能性の注意）。
7. 雨の見た目と音: RaceWetVisuals.*、RaceSurfaceEffects.*、CourseLensDrops.h、CourseSmoke.*（雨のときの煙）、TrackMesh.*（RainWet の値）、RaceBattlePip.*（雨の色）、RaceAudio の SetWetness、docs/course-vfx/（あれば）。
8. 画面の速さ: docs/perf/2026-12-24/apply-check.md、docs/venue/notes.md の性能の節（会場改修の GPU +2.36 ms・game +4.20 ms が KJ の判断待ちで残っていること、雲が GPU 上限ぎりぎりのこと）、docs/trackside-furniture.md 3.3 の測り方。
9. 古い案: origin/tmp/weather-forecast-strategy-2026-09-27 と origin/tmp/wet-weather-2026-09-21 は、9 月の iPhone 版（JavaScript）の変わる天気と予報の試み。今のコードとは別物なので取り込まず、考え方だけ読んでよい（読んだら何を参考にしたか書く）。
10. 走行の作業、途中から再開、作戦の作業、設定画面の作業が master に入っていれば: docs/driving/、docs/snapshot/、docs/strategy/、設定画面の docs の Contract と結果。

## 読む場所（2026-12-31 に origin/master `5cbd5b10` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む。UE のパスは `ue/Source/RaceSpectator/` から）
- 路面の濡れ: `crates/sim-track/src/surface.rs` 75 行 `enum SurfaceCondition`、87 行 `grip`。`crates/sim-core/src/world.rs` 56 行 `forecast_params`、72 行 `handling_of`、276 行 `surface_condition` の項目（world.rs の中に 15 か所）、558 行 `with_surface_condition`、1359 行 `set_green_pass_preparation`。`crates/sim-core/src/ground.rs` 33 行 `TrackGround::with_condition`。`crates/sim-core/src/racing_line.rs` 154 行 `with_surface_condition`。
- 速さの目安（作り直しの重さ）: `crates/sim-line/src/speed.rs` 448 行 `generate_with_condition`、`family.rs` 25 行 `ProfileFamily`、`handling.rs` 30 行 `HandlingMap`。
- タイヤと温度: `crates/sim-core/src/consumables.rs` 49 行 `road_summer`、66 行 `race_rain`、81 行 `race_default`。`crates/sim-vehicle/src/consumable.rs` 38 行と 70 行 `t_env_c`、345 行 `ServiceRequest`。UE のタイヤの番号は `RaceRainAppearance.h` 19〜20 行 `SlickTyreId`・`WetTyreId`。
- sim-session の配線: `crates/sim-session/src/lib.rs` 993 行 `Pb2Config`（995 行 `surface_condition`）、1665 行（世界を作る所に渡す）、1883 行（雨の消耗品 `race_rain` を選ぶ）、898 行 `SessionError::WeatherNotSupported`（1807 行で返す）。構成の共有の形は `crates/sim-session/src/race_setup.rs` 74 行 `RaceConditions`（`rain`、`start_minute`）と 104 行 `conditions`。ピットは `lib.rs` 615 行 `PitWiring`、`team_pit.rs` 159 行 `TeamPit`、`team_strategy_v2.rs`（作戦 #94 は master にある）。
- 走りの雨の扱い（読むだけ）: `crates/sim-driver/src/driver.rs` 3678 行 `set_clear_road_release`、3683 行 `set_wet_return_room`。
- FFI: `crates/sim-ffi/src/lib.rs` 777 行 `SIM_FFI_ABI_VERSION`（今は 11）、1892 行 `sim_race_create_with_weather`、4395 行と 4446 行 `weather_api_*` の試験、1151 行 `compound_id`。`include/sim_ffi.h` 548〜565 行 `SimRaceConditions`。
- UE の雨の受け取り: `bRaceRain` は今は `RaceSpectatorGameMode.cpp` ではなく、8 つのファイルの 32 か所にある（`RaceRunConfig.h` 17 行が置き場、`RaceMenuFlow.cpp` 323 行と 379 行で決める、`RaceField.cpp` 10 か所、`RaceStartup.cpp` 9 か所、`RaceMenuFlow.cpp` 4、`RaceSpectatorQa.cpp` 3、`RacePipWindow.cpp` 3、`RaceHudDesk.cpp` 1、`RaceVenueStage.cpp` 1）。`git grep -n bRaceRain ue/Source/RaceSpectator` で全部出る。ワーカーは `SimWorker.cpp` 448 行（`CreateWetRace`）。時刻は `RaceSetup.cpp` 115 行 `FRaceSetup::Times`、236 行（`start_minute` を渡す）と `RaceSetup.h` 48 行。
- 光と空: `ClearSkyAppearance.h` 21 行 `FSunPreset`、28 行 `SunPresets`、44 行 `FreezeCloudWind`、82 行 `ApplySunPreset`、100 行 `Apply`（112 行で `DayLight`）。`CourseLook.h` 20 行 `DayLight`。雨の光は `RaceRainAppearance.h` 33 行 `SetTrailFix`、66 行 `Configure`、126 行 `Draw`。
- 雨の見た目と音: 濡れた舗装の材料は `TrackMesh.cpp` 380 行 `WetPavingMaterials`、382 行 `SpawnTrackMesh`（`bWet`）、839 行 `Soaked`。`RaceWetVisuals.cpp` 84 行 `Draw`。`RaceAudio.h` 74 行 `SetWetness`。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「複数サブシステムの契約を変える変更」（sim-track、sim-line、sim-core、sim-session、sim-ffi、UE、実況）に当たり、sim-vehicle の 1 項目と、ことによると sim-driver の意味的変更も含むので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の結果を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。第2段と第3段は実装と確かめのあとに、1 回の限られた点検（CLAUDE.md 3 節）も受ける。第4段〜第7段の報告の前にも、同じ形で点検を受ける。
- 不合格のときは CLAUDE.md 4 節の stop rule に従う（原因の evidence を取り、次の直し方を事前に書いてから再実行。同じ契約で 2 回不合格なら設計全体を見直す）。合格の基準を緩めるとき、明示された要件を変えるときは止まって KJ に聞く。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 棚卸しと、今の速さの差の数（何も変えない）
結果は docs/weather-time/YYYY-MM-DD/00-inventory.md と、表の CSV。数字は grep やスクリプトで出し、出し方も書く。
1. 天気を読んでいる所を全部、レースの計算（sim-track、sim-line、sim-core、sim-session、sim-driver、sim-ffi）と画面（UE の bRaceRain、CourseLook、各 Bind、Lumen の設定、音）に分けて表にする。それぞれ「レースを作るときに 1 回だけ読む」「tick ごとに読む」のどちらか、途中で変えるには何が要るか（作り直しの重さ、メモリ、時間）を書く。
2. 速さの目安の作り直しの重さ: 乾きと小雨の走行ライン・ProfileFamily・HandlingMap を作る時間とメモリを、クラスごと（Formula、GT3 の 5 体、Road の 17 台）に測る（1 回ずつ、ログに残す）。途中の濡れ具合を何段の表で持つか（例 0、0.25、0.5、0.75、1 の 5 段か、両端だけでつなぐか）の候補と重さを書く。
3. 1 台だけの走り: 各クラスで、乾きと小雨の 1 周のタイム（ほかの車なし、2 周目）。GT3 と Formula は「乾きのスリック」「小雨の雨のタイヤ」に加えて、仮の比で「濡れたスリック」「乾きの雨のタイヤ（温度のモデルのまま）」を、本体は変えずに試験の中だけで作れるなら測る（作れなければそう書き、第2段で測る）。スリックと雨のタイヤが同じ速さになる濡れ具合の見込み。すでにあるログ（docs/wet-race-phase.md の表、drive_review の W5・W8 の CSV、走行の作業の 1 台の記録）で足りれば走らせない。
4. 光と空: 今のプリセットの太陽の高さと向き、色、空と霧と空の光の値を表にする。どの時刻と同じ見た目か（KJ が決めることの 5 の既定の開始時刻）を、北緯 35.7 度・10 月 1 日の太陽の式から逆算する。コースの北の向きの決め方。夜に要るもの（車の灯具のメッシュの位置、ピットと建物の明かり、マーシャルの柱）と、今の雨の見た目のうち途中で強さを変えられるもの・変えられないもの。
5. 画面の速さの見込み: 今の S1・コックピット・S4 小雨の GPU と game の値（docs/perf/2026-12-24 の数字。新しく測らない）、会場改修の超過が残っていること、雲と雨と夜の明かりで増えそうなもの。この作業の上限の候補（既定の考え: S1・コックピット・S4 の GPU p95 と game p95 が、それぞれ +0.5 ms まで。夜の場面と雨の降り始めの場面は別に測る）。
6. 短い場面の材料を選ぶ: 1 周目の途中で降り出す、雨で始まって 2 周目で止む、夕方から夜の終わり、ピットの窓の中で降り出す（8 周）、など。途中から再開する仕組みが master にあれば、それで始められる場面も。
7. 第1段で決めることの候補と、気になる点を書く。
8. ここで報告して止まる。報告: 途中で変えるのに要る変更の範囲、作り直しの重さ、1 台の速さの差、境目の見込み、画面の速さの見込み。

## 第1段: 設計（Design Contract）
docs/weather-time/YYYY-MM-DD/DESIGN-CONTRACT.md に書き、DECISIONS.md に ADR を 1 つ足す。書いたら独立した点検を受け、報告して止まる。決めること:
1. 予定表の形: 雨の強さの折れ線（tick と値の組）、開始時刻、時間の進み方。seed からの決め方（ほかの乱数の列と別の列。レースを作るときに 1 回）。「変わる天気」「指定」「小雨固定」「晴れ」のそれぞれがどの予定表になるか。予定表のハッシュを状態のハッシュに入れるか（スイッチ on のときだけ入れる）。
2. 濡れ具合の式: 雨の強さから tick ごとに進む式（DetMath を使い、ネイティブと WASM で同じ値）。乾きの速さ。乾いた線を作らないこと（既定）と、作るならどこに足すか。
3. つかみの法則: 素材ごとに、乾きと今の小雨の比を濡れ具合でつなぐ式。濡れ具合 0 と 1 で今の値と 1 ビットも違わない書き方（端では今の道をそのまま通る）。タイヤの種類による違い（濡れたスリックの仮の比、乾いた雨のタイヤは温度のモデルに任せる）をどこで掛けるか（sim-core の TrackGround か車輪ごとの接地か。sim-vehicle を変えずに済む道を優先する）。二重に掛けないこと（docs/wet-race-phase.md の「1 回だけ」の決まり）。
4. 速さの目安と先読み: 途中の濡れ具合で使う走行ラインの速さ・ProfileFamily・HandlingMap・forecast_params の持ち方（段の表で持ってつなぐか、両端だけか）。tick ごとに作り直さないこと。作るときの重さとメモリの上限。Driver の設定（set_clear_road_release、set_wet_return_room）をいつ切り替えるか（境目と、行ったり来たりしない決まり）。sim-driver の中を変えるかどうか、変えるならその範囲。
5. タイヤとピット: 替える判断（今の濡れ具合と予報、境目、各チームの決まり、乱数を使わない）、ServiceRequest に足す 1 項目の形（作戦の作業と同じもの）、ピットで替えるときの温度、Road Sport は替えない、小雨固定は今のまま。ピットの窓（8 周の義務のピット）と雨の交換の関係（雨の交換で義務を果たしたことにするか。既定: する）。作戦の側に渡す読むだけの入力の形。
6. 時刻: 空の時刻の式、太陽の式（高さと向き。北緯・経度・日付・北の向き）、レースの計算に入れるか（既定: 入れない。予定表の開始時刻と進み方だけを記録に残し、太陽は画面が計算する）。再生・一時停止・巻き戻し・seek で同じ時刻になること。
7. 設定の形と保存: RaceConditions と FRaceConditionsSettings（上の「共有するもの」）。起動オプション（-SimAppWeatherPlan=clear|rain|changeable|scripted、-SimAppRainLaps=3-6、-SimAppStartTime=17:00、-SimAppTimeScale=10、-SimAppNight=0|1、-SimAppHeadlights=auto|on|off、-SimAppDryingScale=1.0。最適化の作業の起動オプションの登録があればそこに登録）。今の -SimAppLightRain と -SimAppSunPath= との関係（両方あれば今のものを優先し、記録に書く）。
8. FFI と記録: 新しい関数（例 sim_race_create_with_conditions(..., *const SimRaceConditions, out) と、tick ごとの sim_race_conditions(race, *out)：雨の強さ・濡れ具合・空の時刻・次の変わり目までの予報）。ABI の版を上げるか（足すだけなので既定は 5 に上げ、UE は 4 の DLL でも今のとおり動く）。SimRecording のフレームに残すもの（巻き戻しと seek でずれないこと）。途中から再開する仕組みが master にあれば、その保存の形式に予定表・濡れ具合・タイヤの種類を入れる。
9. 画面: 時刻で太陽・空・霧・空の光・露出を動かす方法（今の固定の値を昼の点として、ほかの時刻の点を足してつなぐ）、夜の明かり（車のライトの数の上限、会場の明かりの安い方法）、雨の見た目を途中で強めたり弱めたりする方法（今 1 回だけ組み立てるものを、最初に全部組み立てて強さを 0〜1 で動かすのか、境目で組み立てるのか）、Lumen の設定の切り替え（境目と、行ったり来たりしない決まり）。会場改修の超過が残っている中での速さの上限と、軽くする手の順番。
10. 実況と表示: 出来事の種類と、話す条件。
11. 合格の基準（下の「合格の基準」を具体的な値にする）。
12. 段ごとの確かめの計画: どの場面を何 tick、どのログで、何回。フルレースは段の最後の 1 回だけ。

## 合格の基準（第1段で具体的な値にする。既定の考え方）
1. スイッチ off: 製品プリセットのダイジェスト 7 種が基準と 1 ビットも違わない。端の一致: 予定表が「ずっと乾き」なら今の晴れと、「雨で始まり止まない」なら今の小雨（gt3_5_rain、road_rain、Formula の雨）と、レースの計算が 1 ビットも違わない。
2. 決まっていること: 同じ seed と設定で 2 回、状態のハッシュが同じ。ネイティブと WASM で同じ。
3. 変わり目の滑らかさ: 濡れ具合の変化で、1 台の速さの目安に段差が無い（隣の tick で決めた割合より大きく変わらない）。
4. 速さの差: 乾きと小雨の間の 1 周のタイムが濡れ具合に沿って順に並ぶ（逆転しない）。濡れたスリックは境目より濡れた所で雨のタイヤより遅く、乾いた雨のタイヤは境目より乾いた所でスリックより遅い。
5. 安全: 変わり目の前後 1 周の接触（1 kN 以上の接触の tick、別々の接触の数）、止まって動けない車、コース外に出た車が、同じ seed の晴れと小雨の両端の間に収まる（第1段で値にする）。
6. ピット: 雨が降り出したレースで、ほとんどのチームが雨のタイヤに替える（境目を越えて 2 周以内）。止んだレースで、乾いたあとスリックに戻すかは予報と残りの周回で決まり、その理由が記録に残る。ピットの入口・作業・出口がこれまでと同じ決まりで終わる。
7. 時刻: 再生・一時停止・巻き戻し・seek で空の時刻と太陽が同じになる。夜でも順位表・帯・車番が読め、車が見分けられる（画像で確かめ、KJ が見る）。
8. 画面の速さ: S1・コックピット・S4 と、夜の場面、雨の降り始めの場面で、上限の内（既定 +0.5 ms）。33 ms を超えるフレームが増えない。
9. 音と実況: 雨の音が濡れ具合に沿って強まり弱まる。実況は記録の出来事にだけ合う。

## 第2段: レースの計算（スイッチの後ろ）
1. 予定表と濡れ具合（Contract 1・2）。Pb2Config か RaceConditions にスイッチを足し、off のときは今の道を 1 つも変えない。
2. つかみの法則（Contract 3）と、途中の濡れ具合の速さの目安・先読み・Driver の設定の切り替え（Contract 4）。タイヤは全車そのまま（交換は第3段）。
3. 試験: 端の一致、決まっていること、滑らかさ、つかみの法則の値の表（素材ごと・濡れ具合ごと）。短い場面（1 周目で降り出す、2 周目で止む）を 1 台と全車で。フルの一括は段の最後に 1 回（GT3・Formula・Road の 5 周を各 4 seed、変わる天気で雨の起きる seed を選ぶ）。
4. drive_review に、予定表を付けられる形（例 モード G5C・G8C・F5C・R5C と -- --rain-laps 2-4）を足す。今のモードの出力は変えない。
5. 実装と確かめのあとに点検を受け、報告して止まる。

## 第3段: タイヤとピット
1. まず、作戦の作業が ServiceRequest にタイヤの種類を足していないか確かめる。足していなければ、足す 1 項目の形と理由と影響（ダイジェストが変わらない理由）を報告して止まり、KJ の「はい」を待つ。
2. 濡れたスリックと乾いた雨のタイヤの扱い（Contract 3・5）、チームの交換の判断（作戦の作業が master にあればその中に、無ければ team_pit にスイッチの後ろで最小に）、ピットで替えるときの温度。
3. 試験: 境目を挟んで、替えた車と替えなかった車の速さの差。8 周で降り出す場面（ピットの窓の中と外）、止む場面。義務のピットとの関係。
4. フルの一括は段の最後に 1 回（GT3 と Formula の 8 周を各 4 seed、雨の起きる seed）。合格の基準 4〜6 の表。
5. 点検を受け、報告して止まる。

## 第4段: 設定と受け渡し
1. RaceConditions と FRaceConditionsSettings（上の「共有するもの」）、文字の形の書き出し・読み込みと試験（知らない鍵を残す、壊れた値は既定に戻して記録する）。
2. 起動オプション（Contract 7）。docs/simapp-options.md と tools/list_simapp_options.py に足す。
3. FFI（Contract 8）と、UE の SimWorker・SimRecording の受け取り（フレームごとに雨の強さ・濡れ具合・空の時刻・車ごとのタイヤの種類）。今の開始メニューの晴れ・小雨はそのまま動くこと。
4. 設定画面の作業が master にあれば、その画面に時間と天気の項目を出し、その保存に入れる。無ければ画面は作らず、設定画面の作業に渡すメモ（鍵の一覧、選択肢、既定、説明の文）を docs/weather-time/YYYY-MM-DD/SETTINGS-HANDOFF.md に書く。
5. 点検を受け、報告して止まる。

## 第5段: 画面 その1（時刻、夜、ライト）
1. 時刻で太陽・空・霧・空の光・露出を動かす（Contract 6・9）。今の固定の見た目（-SimAppSunPath の無い既定）は、スイッチ off のときと、時間の進み方が「止める」で開始時刻が既定のとき、今と同じ画素になること（同じ場面の画像で比べる）。色温度が二重にかからないこと（SECTION6-RESULTS.md の注意）。
2. 夜: 空の暗さ、星は作らない、ピットと建物の明かり、コースの明かり（安い方法）。順位表と帯が読めること。
3. 車のライト: クラスごとの灯具の位置（第0段の表）、自動の点け消し（KJ が決めることの 7）、光を投げる台数の上限。
4. 雲の風を止めた今の決まり（FreezeCloudWind、再生で雲が動かない）を守る。空の変化はレースの時間で決まる。
5. 確かめ: 朝・昼・夕方・夜の開始、10 倍で夕方から夜の 1 本（短く）、seek と巻き戻し。画像を target\weather-time-YYYYMMDD\shots\ に（S1 自動中継、コックピット、ピット、順位表）。画面の速さを測る（検証の決まり 7）。
6. 点検を受け、報告して止まる。KJ に見てほしい画像を報告に並べる。

## 第6段: 画面 その2（雨の変わり目、音）
1. 雨の見た目を濡れ具合と雨の強さで動かす（雲の量、雨粒、路面の濡れた色と映り込み、水しぶき、窓の水とワイパー、レンズの水滴、雨のときの煙）。降り出す前の雲の増え方（KJ が決めることの 2）。
2. Lumen の設定の切り替え（RaceRainAppearance.h の SetTrailFix）を、境目と行ったり来たりしない決まりで（Contract 9）。切り替えの瞬間に画面がちらつかないこと。
3. 音: RaceAudio の SetWetness を濡れ具合に、雨の音を雨の強さに沿わせる（車の音の作業が master に入っていなければ、ここは止まって聞く）。
4. 確かめ: 1 周目で降り出す・2 周目で止む場面を、S1・コックピット（GT3 の窓、Road の窓、Formula の開いた操縦席）・ピットで。seek と巻き戻しで雨の見た目が飛ばないこと。画面の速さ（雨の降り始めの場面）。
5. 点検を受け、報告して止まる。

## 第7段: 順位表・帯の表示と実況
1. 上の帯に天気のアイコン・空の時刻・路面の濡れ具合、順位表に車ごとのタイヤの種類（順位表の下のパネルの作り直し PR #92 が master にあればそのタイヤの表示に合わせる）。字幕の設定で日本語も。表示だけを消す起動オプション -SimAppNoConditionsHud。
2. 実況と場内放送: 出来事（雨が降り始めた、雨のタイヤに替える車が出た、路面が乾いてきた、スリックに戻す車が出た、ライトが点いた）ごとに一言（英語の声と日本語字幕）。記録にその出来事があるときだけ。tools/ue_build/ の render_race_speech.py・render_venue_pa.py・check_voice_semantics.py の決まりに合わせ、BANNED を緩めるときは必要な語だけを BANNED_ALLOWED に足す。車の音の作業が master に入っていなければ、文の表と音声の生成までにして止まる。
3. 確かめ: 耳で聞く束（target\weather-time-YYYYMMDD\listen\）と、言った出来事と記録の照合の表。
4. 点検を受け、報告して止まる。

## 第8段: 全体の確認
1. このうち差分が触れたものだけ（cargo test --release の全部・clippy・fmt は CI）: ダイジェスト 7 種（off）、端の一致、cargo test --release の全部、clippy、fmt、WASM とネイティブの一致を 1 回。
2. on の一括の測定を 1 回: Formula・GT3・Road の 5 周を各 8 seed と、GT3 と Formula の 8 周を各 4 seed を「変わる天気」で（雨の起きなかったレースも数える）、「指定」で 1 周目に降り出す・止むを各クラス 2 seed。合格の基準 2〜6 の表。走行の作業のスイッチが master にあれば、製品と同じ設定で。
3. UE のビルドと、作業フォルダ用のパッケージ（target\app1\package_*。ショートカットは変えない）で、夕方 17:00・10 倍・途中で降り出す 8 周を 1 本、画面と音と実況を確かめる。画面の速さを 1 回。
4. 結果の文書 docs/weather-time/YYYY-MM-DD/RESULTS.md、HANDOFF.md の節、TODO.md（残り、KJ が決めること）、docs/wet-race-phase.md の「途中の切り替えは作っていない」の所に「この作業で引き受けた」と書く。
5. 報告して止まる。製品のプリセットで on にするか、どの型を既定にするかは KJ が決める（on にすると、製品のダイジェストは設計どおりに変わる。その値も報告に書く）。

## 各段の報告の書き方
- 最初に、その段で分かったこと・できたことを 2〜3 行。次に、合格の基準の表（値と合否）、走らせた回数と時間、変えたファイル、残りの気になる点、KJ に決めてほしいこと（あれば、選択肢と既定）。
- 不合格や緩めた基準があれば、はっきり書く。
- 報告は docs/weather-time/YYYY-MM-DD/ の段ごとのファイルにも残し、作業ブランチにコミットする。
```

## 作ったときの調べ
- 調べたのは origin/master `04e0cb84`（2026-12-26）。天気は `surface.rs`、`world.rs`、`racing_line.rs`、`consumables.rs`、`sim-vehicle` の `consumable.rs`、`sim-session` の雨の配線、`sim-ffi` の `sim_race_create_with_weather`。画面は `RaceSpectatorGameMode.cpp` の `bRaceRain`、`ClearSkyAppearance.h`、`RaceRainAppearance.h`、`RaceWetVisuals.*`、`CourseLook.h`。文書は docs/wet-race-phase.md、docs/spectator-all-class-weather.md、docs/perf/2026-12-24/apply-check.md、docs/venue/notes.md、docs/audit/2026-12-21/SECTION6-RESULTS.md。
- 書き方は、同じ日のセーフティカー（`safety-car-prompt-2026-12-26`）・作戦（`strategy-prompt-2026-12-26`）・個性（`personality-prompt-2026-12-26`）のプロンプトに合わせた。
- 同じ日の「レースの構成の設定画面」のプロンプトを書いているセッションには、このプロンプトから直接連絡できなかった。設定の形の名前（`RaceConditions`、`FRaceConditionsSettings`、鍵の頭 `conditions.`）はこのプロンプトの中で決め、先に設定画面が保存の形を作っていれば、それに合わせる決まりにしてある。

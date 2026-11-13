# Phase 6D — ピットと戦略をアプリで見せる（設計契約）

状態: Opus 設計、APPROVED（2026-11-13）。実装は Sonnet。
対象: Phase 6B（ピット、DNF、[契約](phase-6b-pit-procedure.md)）と 6C（戦略、[契約](phase-6c-strategy.md)）を、
見られるアプリ（ブラウザの Engineering View、`view-engineering/`）と `sim-ffi`（UE 用 C ABI）に出す。

## 1. 現状と問題

- ピット・戦略・DNF・青旗・レースコントロールの組み立て（配線）は **テストにしかない**
  （`crates/sim-core/tests/phase6b/mod.rs`、`blue_flag_stage_c/wiring.rs`、`pb2_scratch/runner.rs` の
  `run` の tick ループ）。
- `sim-ffi` / `sim-wasm` は `World::step_sim_tick()` を呼ぶだけ。レースコントロール、消耗品、ピット、戦略、青旗がない。
- UE 側は C++ ツールチェーンがなく、ベイクのスパイクだけ（ADR-0007 §4）。**今見られるアプリは Engineering View**。

## 2. 方針

新しいクレート **`crates/sim-session`**（配線層）を作る。依存は sim-math / sim-track / sim-vehicle / sim-line /
sim-driver（`default-features = false`）/ sim-core / sim-race。sim-race と sim-core の相互依存は作らない
（両方を知るのはこの層だけ。これまでテストが担っていた役目）。

- `sim-session` は受け入れ済みのテスト配線（`PitWiring`、`StrategyWiring`、`StrategyArm`、`StageCWiring`、
  `race_rules`、`RACE_STOP_LAPS`、`PACE_BIAS_*`、runner の `race_config`、グリッドと能力値、1 tick の順序）を
  **そのまま写す**。挙動を変えない。テスト側のコードは触らない（受け入れ済みのレースの digest を動かさないため）。
- 写しが元と同じことは §6 の等価テストで証明する。以後どちらかを変えるときは、そのテストを通す。
- `sim-core/src`・`sim-driver`・`sim-vehicle`・`sim-race/src` は変更しない。よってどのレースの digest も動かない。
- 原則 4: Simulation Core は描画を知らない。`sim-session` も描画を知らない（読み出し専用のスナップショットを返すだけ）。
  境界は一方向: 描画側 → `step` と読み出しだけ。AI 出力・VehicleState への書き込み経路は足さない（原則 1, 8）。

## 3. `sim-session` の API

```text
RaceSession::new(track_json, spec_json, pit_json, seed: u64, arm: StrategyArm) -> Result<RaceSession, SessionError>
  pb2 runner と同じ組み立て: Aoyama + RacingLine、consumables = ConsumablesConfig::race_default()、
  enable_pit_lane、build_grid（d_lat 2.117）、能力値 = stage_c::abilities() と同じ値、
  RaceControl（race_config、Gridded→Countdown）、StageC 配線、PitWiring（race_rules、PitPlan::for_field(seed.derive("pits"))、
  戦略車の stop_lap = u32::MAX）、StrategyWiring（arm != None のとき）。台数は 24 固定。
RaceSession::set_step_pool(Option<Arc<StepPool>>)   // 速度だけ。結果のビットは同じ
RaceSession::step(n)        // runner の 1 tick の順序をそのまま: rc.update → green 記録 → Beached→retire
                            // → strategy.update → pit.update → pit.race_control → 青旗（ピット中の車を除く）
                            // → held の override で step_sim_tick_with_overrides
RaceSession::world() -> &World            // 読み出し専用
RaceSession::last_blue_flags() -> &[Option<BlueFlagSignal>]   // 等価テスト用
RaceSession::sim_tick(), green_tick() -> Option<u64>, pit_window_s() -> (open, close)
RaceSession::car_status() -> Vec<CarStatus>
RaceSession::classification() -> Vec<usize>   // 表示順
RaceSession::pit_lane_strip(step_m) / pit_boxes()  // 描画用の幾何（ワールド座標）、sim-track の定義から
```

`CarStatus`（1 台、すべて読み出し）:

| 項目 | 型 | 意味 |
|---|---|---|
| `car` | u32 | VehicleId |
| `position` | u32 | 表示順位（1 始まり、`classification` の位置） |
| `laps` | u32 | 完了ラップ |
| `s`, `t`, `speed_mps` | f64 | |
| `pit_phase` | u32 | 0 Racing、1 Boxing（コール済み、まだコース上）、2 InLane（ピット路面を走行中）、3 Stationary（ボックスで停止、`speed < 0.5`）、4 Released（リリース後、ピット路面上）|
| `stops` | u32 | `PitControl::stops` |
| `compound_id`, `stint_laps` | u32 | ダッシュの値（なければ compound はセッションの consumables、stint は 0）|
| `fuel_kg`, `tyre_temp_c[2]` | f64 | ダッシュの値（なければ NaN）|
| `pace_mode` | u32 | 0 Normal、1 Push、2 Save、3 戦略なし |
| `run_state` | u32 | 0 Running、1 Retired（その場に停車、表示する）、2 Withdrawn（`World::is_withdrawn`、表示しない）|
| `dnf_reason` | u32 | 0 なし、1 Beached、2 ピット手続きで退場（`wants_retire`）、3 その他（stall など RaceControl） |
| `gap_to_leader_s`, `interval_s`, `last_lap_s` | f64 | S/F 線の通過 tick から（同じ周回の先頭車との差）。不明は NaN。周回遅れは `laps` から描画側が出す |

表示順（`classification`）: 退場していない車を `(laps, s)` の辞書順（原則 7）、その後ろに退場車を `(laps, s)` 順。
ワールド距離は使わない。ピット中もコース `s` のまま並ぶので、ストップで順位が正しく落ち、戻る。

## 4. FFI（`crates/sim-ffi`）

- 既存の `sim_world_*` はそのまま（互換）。
- 追加: `SIM_FFI_ABI_VERSION = 2`（定数）と `sim_ffi_abi_version() -> u32`。旧ヘッダは暗黙の 1。
- 追加: オペーク `SimRace` と `sim_race_create(track, spec, pit, seed, arm, out)`、`sim_race_step`、
  `sim_race_vehicle_count`、`sim_race_clock(out *SimRaceClock)`（sim_tick、green_tick（なしは u64::MAX）、
  pit window open/close [s]）、`sim_race_body_poses`、`sim_race_wheel_poses`、`sim_race_car_status(out *SimCarStatus, cap, written)`、
  `sim_race_classification(out *u32, cap, written)`、`sim_race_destroy`。`arm`: 0 None、1 All、2 Odd、3 Even。
- `SimCarStatus` は §3 の `CarStatus` と 1:1 の `#[repr(C)]`。enum は u32 の定数（`SIM_PIT_*`、`SIM_PACE_*`、`SIM_RUN_*`、`SIM_DNF_*`）。
- `include/sim_ffi.h` を再生成し、`tests/header.rs` を通す。版の確認テスト（`sim_ffi_abi_version() == SIM_FFI_ABI_VERSION`）を足す。

## 5. WASM と表示

`sim-wasm` に `WasmRace` を足す（`WasmWorld` は残す）。`new(track, spec, pit, seed, arm)`、`step_sim(n)`、
Engineering View が `WasmWorld` から読むもの（`body_poses`、`wheel_poses`、`telemetry`、`driver_telemetry`、
`sample_racing_line`、`sample_target_speed`、`standings`、`sim_tick`、`tick`、`vehicle_count`）と同じ形、
加えて `car_status()`（`car_status_stride()` 要素 × 台数の f64）、`classification()`、`green_tick()`（なしは -1）、
`pit_window_s()`、`pit_lane_strip(step_m)`、`pit_boxes()`。

Engineering View（既定でレースを出す。従来の自由走行は `?world=free`）:
- **タイミングタワー**（左上、HTML オーバーレイ）: 順位、車番、色、差（Leader / +x.x / +N L）、タイヤ（コンパウンド文字と周回数）、
  ストップ回数、状態バッジ（BOX、PIT、STOP、OUT=Released、DNF）、ペース（▲ Push、– Normal、▼ Save）。退場車は下に灰色で。
  ヘッダ: レース時間（グリーンから）、先頭の周回、ピットウィンドウ（開く前、開、閉）。
- **ピットレーン**: 路面の帯とボックスの印を描く。ピット中の車はそのまま走って見える。
- **退場車**: Retired は暗い色でその場に停車、Withdrawn は非表示。
- **再生速度**: `+` / `-` で ×1〜×64（1 フレームの sim tick 上限も比例）。HUD に表示。`?seed=`、`?arm=` で選べる。
- README の「UI の装飾をしない」は保つ。タワーは数値の読み出しとして置く（影・アニメーションなし）。

## 6. 受け入れ

1. `python -I tools/test-fast.py` が全部合格（header テスト、sim-session の単体テストを含む）。
2. **等価テスト**（`#[ignore]`、1 回実行）: 同じ seed・arm All・同じ tick 数で、`pb2_scratch::runner::run` の digest と、
   `RaceSession` を同じ規則（`fold_trace` + 青旗 batch + yield status）で hash した値が一致する。
   tick 数は最初のストップが済むところまで（グリーン後 1800 s 以上）。
3. sim-core/src・凍結クレート・sim-race/src は無変更（`git diff --stat` で確認）。よって digest 確認は不要。
4. アプリで実際に見る: ストップ（BOX → PIT → STOP → OUT）、タワーのタイヤ周回のリセットとストップ回数、ペースモード、
   順位がストップで落ちて戻ること、DNF があれば灰色。スクリーンショットを残す。

非目標: UE の C++ アダプタ、カメラ演出、ラップタイム表示の作り込み、seed ごとのレース差の保証以外の調整。

## 7. 早送りと途中から見る（6D-2、Opus 判断 2026-11-13）

測定（この機械、Aoyama 24 台、seed 0x6C0A_0051、先頭 6000 tick）:

| 経路 | tick/s | 25 分地点（90 120 tick）まで |
|---|---|---|
| WASM、描画なし（Node） | 240 | 約 375 s |
| ネイティブ 1 スレッド | 321 | 約 280 s |
| ネイティブ 8 スレッド（step pool） | 1904 | 約 47 s |

原因は描画ではなくシミュレーション本体（[sim-speedup §8](sim-speedup.md): Driver 61 %、車両物理 20 %、ビット一致での速度向上の上限は 1.2-1.3 倍）。
**ブラウザ内の計算で 25 分地点へ 30 s 以内に着くことはできない。** WASM のスレッド化（nightly、COOP/COEP が要る）でも上限は 8 スレッドの値で、30 s を超える。

決定:
- 計算は Web Worker（`view-engineering/src/race_worker.js`）が、ページを開いた時から描画と別に最大速度で進める。
  進め方は `step_sim` を積むだけ。状態を作り直す・飛ばす経路は作らない（原則 5）。
- 記録（姿勢 10 Hz、タイミング・テレメトリ 2 Hz、1 時間で約 170 MB）を描画側（`race_replay.js`）へ送り、描画側は記録のどこを見るかだけを動かす。
  計算済みの範囲は、前にも後ろにもすぐ移動できる。まだ計算していない時刻への移動は、計算の先端を見せながら進み具合（%、残り秒）を出し、着いたら止まる。
- 操作（`Timeline`）: 一時停止（Space）、±1 分、ピットウィンドウへ、次のピットストップへ（計算済みの記録から探し、その 5 s 前へ）、レース時間 X 分へ、計算の先端へ、タイムラインのクリック。再生速度 `+` / `-`。
- 移動と通常再生のビット一致: 画面は同じ 1 本の計算を見るので構造上一致する。`WasmRace::state_digest`（姿勢・テレメトリ・状態の全ビット）で、
  大きな塊の step と 1 フレーム分の小さな step の一致をネイティブのテスト（`chunked_stepping_matches_frame_stepping`）と、
  ブラウザ内（Worker と、通常再生の刻みで進めた別インスタンス、`__engview.digestCheck(t)`）で確かめる。
- 1 スレッドでは 25 分地点まで約 6 分かかる。§8 でブラウザ内をマルチスレッドにした（ユーザーが案 (b) を選択、事前計算の記録を読む案 (a) は不採用）。

## 8. ブラウザ内のマルチスレッド（6D-3、Opus 判断 2026-11-13）

- 並列にするのは `sim_core::pool::StepPool` が既に並列にしている車ごとの処理だけ（Driver フェーズと車両の step）。車をまとめる処理は直列で index 順。
  よって結果のビットはスレッド数に依らない（ネイティブで 18 本の digest が一致済み、sim-speedup §9）。凍結クレートは無変更。
- `StepPool::with_spawner(threads, spawn)` を追加した。ワーカーの起動を呼び出し側に任せるだけで、スケジューリングは `new` と同じ。
  `new`（ネイティブ、`std::thread`）は無変更。wasm32 では `std::thread::spawn` が使えないので、レース Worker（`race_worker.js`）が
  同じモジュールと共有メモリで初期化した Web Worker（`pool_worker.js`）を起動し、`pool_worker_entry(ptr)` でプールのループに入る。
  最初の step は全ワーカーの起動を待ってから出す（dispatch は全ワーカーを待つため）。
- ビルド: `tools/build-wasm-mt.sh` → `view-engineering/pkg-mt`。共有メモリと atomics には std の再ビルドが要るので、
  **nightly ツールチェーン（rust-src 付き）と `-Z build-std=panic_abort,std`、`+atomics,+bulk-memory,+mutable-globals`、
  共有・import メモリ（最大 1 GiB）** を使う。必要性: stable では wasm32 のスレッドを作れない。影響: このビルドだけで、
  `rust-toolchain.toml`（stable）と他のすべてのビルド・テストは変わらない。ターゲットディレクトリも別（`target/wasm-mt`）。
- 配信: SharedArrayBuffer は cross-origin isolated なページにしか出ない。`tools/serve_view.py`（COOP `same-origin`、COEP `require-corp`）で配る。
  ヘッダがない・SharedArrayBuffer がない・`pkg-mt` がない・起動に失敗した場合は、1 スレッドのビルド（`pkg`）に戻す（理由をタイムラインに出す）。
- スレッド数: 既定はコア数 - 1（最大 16）、`?threads=N` で指定。

測定（この PC、16 論理スレッド、ページを開いて直ちに「ピットウィンドウへ」、25:00 に着くまで）:

| スレッド | 時間 |
|---|---|
| 1（6D-2） | 約 375-580 s（計算 150-240 tick/s） |
| 8 | 99.7 s、99.0 s |
| 15 | 81.8 s（計算は終盤 約 1200 tick/s） |

目安の約 1 分には届かない。残りは並列にしていない直列部分（車をまとめる処理、レース配線、記録の取り出し）。

**ネイティブと WASM は同じビットではない（発見、未対処）**: 同じ seed・tick 3600 の `state_digest` が、ネイティブ `b80a2cbb331657e8`、
WASM `7b29238da1cc1b2f`（`crates/sim-wasm/examples/race_digest.rs`）。ブラウザのレースは、受け入れたネイティブのレースと少し違う。
原因の候補は浮動小数の数学関数（sin、atan2 など）の実装の違い（未確認）。ブラウザ内では、スレッドの有無・早送り・移動に依らず同じビット。

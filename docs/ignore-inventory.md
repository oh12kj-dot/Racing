# `#[ignore]` 棚卸し（2026-12-10）

`crates/` 配下の `#[ignore]` は約154件。以下の4分類に仕分ける。
通常の `cargo test --release` では実行されないため、回帰検出の対象は
「常設テスト（ignore でないもの）」と CI の明示ステップに限られる。

## A. 焼き込み・書き込みツール（明示実行のみ）

| ファイル | テスト | 書き込み先 | 備考 |
|---|---|---|---|
| `crates/sim-core/tests/bake_lines.rs` | `bake`, `polish`, `mask_local` | `src/baked_lines.rs` | `BAKE_WRITE=1` の明示指定時のみ書き込む。既定は出力のみ（2026-12-10 変更） |
| `crates/sim-core/tests/bake_lines.rs` | `report` | なし（読み取り専用計測） | S3 行3・5の計測 |
| `crates/sim-core/tests/bake_dive_limits.rs` | `bake` | `src/baked_dive_limits.rs` | 同上、`BAKE_WRITE=1` 必須 |
| `crates/sim-ffi/tests/header.rs` | `write_header` | `include/sim_ffi.h` | 比較テスト `header_matches_checked_in_file` は常設 |

`--include-ignored` の一括実行は、焼き込みツールがソースを書き換える
（`BAKE_WRITE=1` 指定時）ため行わない。CI の長時間ゲートはテスト名を
明示指定する（`.github/workflows/ci.yml`）。

## B. 長時間ゲート（CI スケジュール実行）

- `crates/sim-core/tests/perf_budget.rs`: `t_perf_tick_budget_24_cars`,
  `t_race_60min_no_nan_bounded_memory`
- `crates/sim-core/tests/grid_spawn.rs`: `t_core_grid_b2_ten_laps_avoidance_enabled`
  （`t_core_grid_b2_ten_laps_varied_abilities_...` は旧ゲートとして残置）
- `crates/sim-core/tests/world_ai.rs`: `t_core_ai_12_endurance_20_laps`

CI では週次スケジュール（`long-gates` ジョブ）で上記のうち
perf_budget 2件と grid_spawn 1件を実行する。

## C. 事前登録済みの一回限り受け入れフィクスチャ

結果は各 `docs/phase-*.md` に記録済み。再実行は登録条件を満たす場合のみ。

- `crates/sim-core/tests/pb2_acceptance.rs`（PB-2 / 6A / 6B / 6C 受け入れレース群）
- `crates/sim-core/tests/phase6a_fixtures.rs`, `phase6a_calibration.rs`
- `crates/sim-core/tests/phase6b_fixtures.rs`, `phase6b_procedure.rs`
- `crates/sim-core/tests/phase6c_fixtures.rs`
- `crates/sim-core/tests/phase5_p5b_fixtures.rs`（S-03〜S-13）
- `crates/sim-core/tests/blue_flag_b2_fixtures_v13.rs`（`fixture_08` は既知の FAIL を記録）
- `crates/sim-core/tests/rejoin_fix_fixtures.rs`
- `crates/sim-core/tests/predictive_safety_fixture.rs`
- `crates/sim-core/tests/task4_6_aero_wake_s02.rs`, `task4_7_s08.rs`（マトリクス）
- `crates/sim-core/tests/grip_belief_world.rs`（S1 計器）
- `crates/sim-core/tests/controller_high_speed_stability.rs`（x0.8 / x0.6 は情報提供として不合格を記録）
- `crates/sim-driver/src/lateral_control.rs`（7状態ロバストネスは情報提供）

## D. 診断・プローブ・計測（合否ゲートではない）

- `crates/sim-core/tests/overtaking_placed.rs`（v3 計測群）
- `crates/sim-core/tests/overtaking_follow.rs`, `s3_lines.rs`, `pl_scan.rs`
- `crates/sim-core/tests/phase5_variants.rs`（probe）
- `crates/sim-line/tests/envelope_vs_vehicle.rs`（S0 計測2件）
- `diag_*` / `probe_*` 関数（`task4_7_s08.rs`, `phase6b_fixtures.rs`,
  `rejoin_fix_fixtures.rs`, `task4_5_grid_widen.rs` 等）

## 運用ルール（今後）

1. 新規テストは原則として常設（ignore なし）とする。
2. 長時間（数分超）のゲートは `#[ignore]` とし、B に登録して CI スケジュールへ追加する。
3. 一回限りの事前登録フィクスチャは C に登録し、結果文書への参照を必須とする。
4. ソースを書き換えるツールは、明示的な書き込みフラグ（`BAKE_WRITE=1` 等）なしに
   書き込んではならない。
5. `--include-ignored` の一括実行は行わない（A の書き込みと C/D の環境変数依存のため）。

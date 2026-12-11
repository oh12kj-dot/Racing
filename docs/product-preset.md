# 製品プリセット（単一の正）

## 正：`Pb2Config::app(mixed, total_laps)`

UE5 観戦アプリ（APP1）が出荷時に使うレース設定は
[`Pb2Config::app()`](../crates/sim-session/src/lib.rs) のみを正とする。
FFI 経由では `SIM_PRESET_APP`（`sim_race_create_with_setup`）が同じ設定を構築する。

- 基礎: `pb2_current(mixed)`（foundation、attack+ownership、AO1/AA2/MM1/MJ1 ほか）
- 追従ギャップ補正: `follow_gap_dr = true`, `follow_gap_geom = true`
- スタート: `real_grid = true`（8 m グリッド）, `start_lanes = true`（S10b 2列レーン）
- `incident_flags = true`, `seeded_field = true`
- `start_yield_crossing = false`（Y1 は不合格のため既定オフのまま）
- `total_laps`: アプリ既定は 5（引数で変更可）

## 既定：`Pb2Config::default()`

全スイッチオフ。`RaceSession::new` とビット一致するレガシー経路であり、
製品の出荷設定ではない。回帰テストの基準としてのみ使う。

## 担保

- FFI 経由とセッション経由の一致（短時間・常設）:
  `app_setup_passes_match_session_short`（`crates/sim-ffi/src/lib.rs`、6000 tick）
- 長時間版: `pb2_current_passes_match_session_race12`（`#[ignore]`、93600 tick）
- 既定経路のビット一致: `pb2_session_equivalence`（`#[ignore]`、受け入れ時に実行）

設定を変更する場合は、`app()` と FFI の `SIM_PRESET_APP` 構築の両方を
同じ変更で更新し、上記テストで一致を確認すること。

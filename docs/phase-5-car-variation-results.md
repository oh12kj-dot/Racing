# 車種差（ADR-0010）検証結果

2026-10-26。契約: [phase-5-car-variation.md](phase-5-car-variation.md)。実装 `b0a6d68`
（spec `gt_proto_b/c/d`、`World` の spec 別 `RacingLine` cache、混合フィールド helper）。
fixture P5-2c は事前登録 `1f4155e`（spec のみ単独 commit）後に 1 回だけ実行した。
spec の値・挙動は結果を見て変更していない。

## 1. 実装と不変の確認

- spec: `assets/vehicles/gt_proto_{b,c,d}.spec.json`（契約表どおり: トルク曲線の値・`cd`・
  `cl_front`/`cl_rear` を係数倍、`mass.total_kg` は表の値、ほかは A と同一）。各 spec が
  読み込めて validate を通り、係数どおりであることを `sim_core::variants` の単体テストで確認。
- World: `attach_spec_racing_line(name, line)`（`VehicleParams::name` がキー）、
  `attach_variant_racing_lines`（A→B→C→D の順に生成。既定の走行計画は A）、
  `racing_line_of(id)`。`spawn_with_driver` は名前が cache にある車種ならその計画を Driver に
  使い、無ければ従来の `attach_racing_line` の計画。cache は既定で空なので、単一 spec の
  World は従来とビット同一。混合フィールド helper は `variants::mixed_field_params(i)`
  （`i mod 4` → A, B, C, D）。テスト `tests/phase5_variants.rs`。
- **既存 digest / golden は全て不変**: `cargo test --release --workspace` は 622 passed /
  0 failed / 167 ignored（task4_4 (a)(b)(c)、B2 baseline など非 ignore の digest 検査を含む）。
  60 分 24 台 R2（seed `0x4900_0001`、全 `gt_proto_a`）を実装後のコードで scratch runner により
  再実行し、digest `0xa001cf04f9e6cb7a` が登録値（P5-2b 後）と一致した（下記 R1 も参照）。

## 2. Free-air 表

Aoyama、単独走行、停止状態から 4 回目の S/F 通過まで走り、S/F 通過間の 3 周のうち best。
能力値は P5 fixture と同じ（pace 0 は lead の値: aggression 0.5、pace 1 は attacker の値:
aggression 1、`braking_skill` = `cornering_skill` = 1、`error_rate` = 0、ほか `balanced()`）。
最長直線は曲率 |κ| < 5e-4 の連続区間で s 240〜982 m（742 m）。ヘアピンは最大曲率の s 3310 m
（R 13.2 m）で、s ±100 m の最低速度。

| spec | pace | best lap [s] | 直線の最高速 [m/s] (km/h) | 直線終端 [m/s] | ヘアピン最低 [m/s] |
|---|---|---|---|---|---|
| A | 0 | 103.166 | 52.37 (188.5) | 52.37 | 13.23 |
| A | 1 | 97.519 | 55.54 (200.0) | 55.52 | 14.08 |
| B | 0 | 102.590 | 53.41 (192.3) | 53.38 | 13.16 |
| B | 1 | 96.999 | 56.59 (203.7) | 56.49 | 14.02 |
| C | 0 | 103.313 | 51.70 (186.1) | 51.70 | 13.18 |
| C | 1 | 97.750 | 54.90 (197.6) | 54.89 | 14.13 |
| D | 0 | 103.206 | 52.13 (187.7) | 52.13 | 13.22 |
| D | 1 | 97.584 | 55.33 (199.2) | 55.32 | 14.09 |

B は A より最高速 +1.0〜1.1 m/s（約 4 km/h）、周回 −0.55〜−0.58 s。C は A より −0.7 m/s、
周回 +0.15〜+0.23 s。B pace 1 対 C pace 0 の直線最高速差は 4.9 m/s。どの spec でも
周回順は pace 0・pace 1 とも B < A < D < C。

## 3. 混合 24 台 60 分レース

seed `0x4900_0001`（TASK-4-9 R2 と同一）、24 台標準グリッド、能力は R2 と同一、
car `i` が A/B/C/D（`i mod 4`）、既定の wake / 回避、青旗配線は scratch の TASK-4-9 runner
（未追跡コピー、commit 前に削除）。比較のため同じ runner の全 A（R2 baseline）も併記。

| 項目 | 混合 | 全 A baseline（R2） |
|---|---|---|
| digest | `0x232424010dfc9076` | `0xa001cf04f9e6cb7a`（登録値と一致） |
| 基準 1（integrity） | PASS | PASS |
| 基準 2（rear-end 除外窓外） | PASS（0 tick） | PASS（0 tick） |
| 基準 3（旧 bumper 定義） | FAIL: 区間 36（最長 166 tick） | FAIL: 33（最長 138 tick） |
| 基準 3（補正済み centre 定義） | 0 違反（最長 0 tick） | 0 違反 |
| 基準 4 | PASS（青旗 0、episode 0） | PASS |
| overtake（追い抜き） | 0（start phase 0、以降 0） | 0 |
| 接触 | start-phase 722 tick / 49 run のみ。rear-end・side・other 0 | start-phase 666 tick / 50 run のみ |
| 完走周回 | 36〜37、リタイア 0 | — |

しきい値は基準 1 と 2 のみ（どちらも PASS）。基準 3 は補正済み centre 定義（TASK-4-9 で
採用済み）で 0 違反。旧 bumper 定義の FAIL は TASK-4-9 でも保持されている既知の定義で、
混合でも同程度。

Engagement（24 台の合計。Pressure/commit/abort/completed）:

| counter | 混合 | 全 A |
|---|---|---|
| Pressure 進入 | 31 | 35 |
| Pressure tick | 2,518,306 | — |
| Setup 進入 | 3012 | — |
| Commit | **0** | 0 |
| abort / aborts_late / 完了 | 0 / 0 / 0 | 0 / 0 / 0 |
| Commit 評価 | 1,512,665 | 1,746,067 |
| 評価のうち tow 外（gap > g_close + 5 m） | 1,482,380（98.0%） | 1,713,340（98.1%） |
| gain 不足 / 距離不足 | 7188 / 23,097 | 6739 / 25,988 |

gap 分布（Follow、bumper gap / 追従車速度 [s]、非除外 tick、速度帯別の p50）: 10–20 m/s 0.596、
20–30 0.598、30–40 0.615、40–50 0.697、50–60 0.766（baseline: 0.648 / 0.615 / 0.638 /
0.701 / 0.760）。Follow 区間 3913（baseline 4394）、継続時間 p50 1.45 s・p95 9.09 s。ヘアピン
出口（s≈3318）の car 22 → 21 の centre gap は平均約 13.3 m / 約 14.4 m/s で baseline と同じ。
車種差の Follow 分布への影響は小さい。

所見: spec 差 1〜2 % 程度の速度差だけでは、24 台の列は Follow law で車間 0.6〜0.77 s に保たれたまま
入れ替わらず、追い抜き 0、Commit 0（tow 外が 98 %）という Phase 5 の結果は変わらなかった。

TASK-4-9 R1（seed `0x5C00_0001`、全 A）も同じ scratch runner で再実行し、digest `0x22ad887f9d5015b2` が登録値（P5-2b 後）と一致した。

## 4. Fixture P5-2c

事前登録 `1f4155e`（`tests/phase5_p5_2c/spec.rs`）。P5-2b と同一の条件・述語で、attacker を
`gt_proto_b` pace 1、lead を `gt_proto_c` pace 0 にした 2 台 fixture。実行は 1 回
（内部で P6 のため同一 run を 2 回）。evidence: `target/phase5-p5-2c/fixture.log`。

**判定: FAIL（P1 / P2）。** P3〜P6 は PASS。

| 述語 | 結果 |
|---|---|
| P1 PassCompleted | **FAIL**: attempt 0、完了 0。Commit 0 回 |
| P2 SlipstreamAtCommit | **FAIL**: Commit tick が 0 |
| P3 LateralOnlyThroughPath | PASS（heading_add 最大 0.0463 rad ≤ 0.15、tick 13205。per-tick offset 変化最大 0.055 m） |
| P4 NoContact | PASS |
| P5 NoAbortLate | PASS（aborts_late 0） |
| P6 Repeatable | PASS（digest `0xe590aae8ce72d7d9`） |

attempt ごとの timeline: **なし**（Commit が 1 回も起きなかったため attempt が存在しない）。
attacker の phase 経過（360 s、phase run 58）:

- 2.25 s Assess（gap 9.9 m）→ 6.23 s Pressure（gap 30.8 m）→ 9.10 s Setup（gap 32.5 m、s 138.7）。
- 以降は 1 周約 104 s ごとに Setup 約 7 回: 直線の頭 gap 約 27 m（s 138）→ 主直線終端 gap 約 41 m
  （s 1015、attacker 50.9 m/s・lead 49.9〜50.0 m/s）→ s 1543/1571 gap 約 22 m → s 2017 gap 約 18.5 m →
  s 2873 gap 約 36.4 m → ヘアピン s 3354 gap 約 8.2〜8.6 m（13.7〜14.3 m/s、lead 14.4〜14.6）→
  s 3603 gap 約 14.8 m。2 秒間隔サンプルの Pressure/Setup 中の gap は最小 8.20、中央値 28.38、最大 41.31 m。
- 周回ごとに同じパターンの繰り返し（Setup 28 回、Pressure 進入は 1 回、belief 破棄 0）。

counters（attacker）: commit_evaluations 12,762 のうち not_in_tow 12,326（96.6 %）、gain_short 229、
too_late 207、no_closing 0、gate G/T・path_busy・no_side はいずれも Commit 評価では 0。
Setup の lateral_requests 22、gate_g_blocked 65。

自車 free-air 速度（自 spec）との比（Pressure tick、直線 / コーナー）: attacker 0.935 / 0.949、
lead 0.999 / 0.997（P5-2b は attacker 0.943 / 0.931、lead 0.9995）。attacker は B の
free-air 能力（直線 56.6 m/s）の約 0.935 でしか走らず、直線で lead に追いつかない
（Setup 進入サンプルの attacker − lead 速度は −0.7〜+2.4 m/s で、主直線では gap が 27 → 41 m に拡大）。すなわち spec による速度能力差（§2: 4.9 m/s）は
存在するが、Pressure 中の attacker の目標速度（Following 項由来の cap）がそれを使わせておらず、
Commit の tow 条件（gap ≤ g_close + 5 m）に到達しなかった。再試行・調整なし。

## 5. 検証コマンド

`cargo test --release --workspace`、`cargo test --release -p sim-driver --features observation`、
`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`（+ observation）、
`git diff --check`。結果（最終実行）: workspace 622 passed / 0 failed / 168 ignored、sim-driver observation 269 passed / 6 ignored、fmt・clippy（通常 + observation）・diff check いずれも警告なしで PASS。

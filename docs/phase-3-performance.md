# Phase 3 — 性能実測（TASK-3-9）

契約: `TODO.md`「## TASK-3-9」。`PLAN.md` の「24 台 60 分レース … Simulation 予算
4.0 ms 以内」という Phase 0.5 Acceptance を実測で検証する。**測定・プロファイリング
専用**——プロダクションコード（`crates/**/src/**`）は無変更。予算超過が判明しても
アルゴリズムは変えず、測定値をそのまま報告するのが本タスクのスコープ。

テストコード: `crates/sim-core/tests/perf_budget.rs`（新規）。

実行:

```
cargo test --release -p sim-core --test perf_budget -- --ignored --nocapture \
  t_perf_tick_budget_24_cars
cargo test --release -p sim-core --test perf_budget \
  t_perf_racing_line_generate_practical_at_24_car_scale
cargo test --release -p sim-core --test perf_budget -- --ignored --nocapture \
  t_race_60min_no_nan_bounded_memory
```

## 総合判定: **PASS**

24 台構成での 1 Simulation Tick 実測値は `PLAN.md` の 4.0 ms 予算・`TODO.md`
内部目標の 3.5 ms のいずれも大幅に下回る（中央値 0.88 ms）。60 分（216,000 tick）
レースは NaN/Inf ゼロで完走し、メモリは定常（線形増加なし）。`RacingLine::generate`
は 24 台構成でも構造的に 1 回しか呼ばれない。

## §1 — 24 台・1 Simulation Tick の実測

計測環境: release ビルド（`cargo test --release`）・Windows・素の
`std::time::Instant`（新規クレート依存を追加しない）。ウォームアップ 300 tick
→ 500 tick を個別計測。24 台・能力値ばらつきあり（`grid_spawn.rs` の B2 構成と
同一）の Aoyama Ring 実グリッドスタート。

| フェーズ | min [ms] | median [ms] | p95 [ms] | max [ms] |
|---|---|---|---|---|
| **Total**（Driver + Physics + Contact） | 0.8665 | **0.8821** | 0.9230 | 1.1679 |
| Physics + Contact のみ | 0.7795 | 0.7982 | 0.8400 | 1.1605 |
| Driver フェーズ（差分推定） | — | **0.0839** | — | — |
| sim-race フェーズ | 該当なし（下記参照） | | | |

**予算判定**:

- `PLAN.md` Phase 0.5 予算 **4.0 ms** に対し、中央値 **0.8821 ms**（余裕 ×4.5）。**PASS**。
- `TODO.md` 内部目標 **3.5 ms**（T-CORE-AI-09）に対しても中央値 0.8821 ms。**PASS**（参考情報）。
- `TODO.md` T-CORE-AI-09 の Driver フェーズ内部目標 **0.6 ms** に対し、差分推定
  0.0839 ms。**PASS**（参考情報）。

### 内訳の取り方と限界（`crates/**/src/**` 無変更の制約下）

- **Total** は実 API `World::step_sim_tick()` をそのまま計測した直接値。
- **Physics + Contact のみ** は `World::step_sim_tick_with_overrides()` に
  24 台ぶん `Some(STATIONARY_HOLD)` を渡した測定。override がある車は
  Driver フェーズ（`Driver::update`）を丸ごとスキップする契約が
  `crates/sim-core/src/world.rs` の doc に明記されているため、この呼び出しは
  物理フェーズ（内部で呼ぶ `contact::compute_external_forces` を含む）だけを
  実行する直接値。
- **Physics と Contact はこれ以上分離できない。** `contact` モジュールは
  `sim-core` 内 `private`（`mod contact;`、`pub mod` ではない）であり、
  `World::step()` 内で `compute_external_forces` → 各車 `Vehicle::step` が
  不可分に呼ばれる（`crates/sim-core/src/world.rs::step` 本体を参照）。
  `src/**` に触れずにこれ以上細分化する方法はない。
- **Driver フェーズ**は Total の中央値 − Physics+Contact の中央値という
  **差分推定**であり、直接計測ではない（2 本の別ワールドインスタンスを
  同一 seed・同一ウォームアップ tick 数で走らせ、そこから分岐させた測定の差）。
  両辺とも実測値であり数値を捏造してはいないが、直接計測に比べ精度は劣る。
  **注記（Architect 監査 2026-09-23）**: `STATIONARY_HOLD`（`brake=1, clutch=1,
  gear=1`）を全車に適用する「Physics+Contact のみ」計測は、500 サンプル
  （約 8.3 秒ぶん）の大半で実際には**停止済みの隊列**を計測している
  （ブレーキで数秒のうちに停止するため）。物理フェーズは固定回数の
  サブステップ（`WHEEL_SUBSTEPS`）で速度非依存・接触フェーズは近接性駆動
  （停止した密集隊列はむしろ近接度が高い）であるため、この差分推定の
  健全性は保たれると判断するが、Total 直接計測（4.0 ms 予算の判定根拠）
  自体はこの影響を受けない。また `world.rs` の `neighbours` 構築は override
  経路でも実行されるため、Driver フェーズの差分推定はわずかに過小評価
  （保守的な方向）になる。
- **sim-race フェーズは「該当なし」**。`sim-race`（`build_grid` / `GridSpec`）は
  起動時のグリッド組み立て（1 回・スポーン前）にのみ使われ、`step_sim_tick` の
  経路には一切現れない。`crates/sim-core/Cargo.toml` の依存も `sim-race` を
  `[dev-dependencies]` にしか持たず、本体コード `src/**` は `sim-race` を
  知らない（コード検査で確認済み）。したがって「sim-race フェーズの per-tick
  コスト」はゼロ・測定対象自体が存在しない。

## §2 — `RacingLine::generate` の 24 台構成での前計算コスト

**実測**: `RacingLine::generate`（1 回・24 台ぶんの走行計画）= **172.92 ms**
（release ビルド。`TODO.md` 内部目標 200 ms 以内・停止報告閾値 300 ms も
大幅に下回る）。**PASS**。

### 「1 回しか生成されない」ことの明示検証（`TODO.md` §10464 の申し送り事項）

`TODO.md` 10464 行台の申し送りは「1 台の QP が 3 回解かれることは既に実測済み。
24 台が同一のレーシングラインを共有しているなら前計算は 1 回で済むはずであり、
その事実を明示的に確認すること」というものだった。**結論: 事実である。24 台
（あるいは何台でも）で `RacingLine::generate` は構造的に 1 回しか呼ばれ得ない。**

根拠（コード検査、`crates/sim-core/src/world.rs` / `racing_line.rs`）:

1. `World` は `racing_line: Option<RacingLine>` を**単一フィールド**として持つ
   （`Vec<RacingLine>` ではなく、車ごとに複数保持できる構造になっていない）。
2. `World::spawn_with_driver` のシグネチャは
   `(params, start_s, start_t, model, rng) -> Result<VehicleId, WorldError>` のみで、
   `RacingLine` を生成・受理する経路が存在しない。
3. `World::step_sim_tick_with_overrides` の Driver フェーズは、AI 付きの車ごとに
   `racing_line.as_ref().expect(...)` で**既存の単一インスタンス**を毎 tick
   参照するだけで、生成コード（`RacingLine::generate`）を一度も呼ばない
   （`crates/sim-core/src/racing_line.rs` 冒頭の doc コメントにも明記:
   「`RacingLine::generate` は `World::step_sim_tick` の経路からは呼ばれない」）。
4. リポジトリ全体を `grep -rn "RacingLine::generate"` した結果、実際に呼んでいる
   のは `crates/sim-wasm/src/lib.rs`（セッション開始時に 1 回）と各テストの
   `world_with_line()` 相当関数（世界構築につき 1 回）のみで、ループ内・
   車ごとの呼び出しは存在しない。

上記は型シグネチャと呼び出しグラフから導かれる**構造的な事実**（何台でも該当）
であり、24 台という数字に依存しない。テスト
`t_perf_racing_line_generate_practical_at_24_car_scale` はこれを実行時にも
裏付ける——`World` インスタンスを一度も移動させずに 24 台をスポーンし、
`Corridor` / `Trajectory` の実体アドレスがスポーン前後で不変であることを
確認する（再生成が起きていればアドレスが変わるはずの構成）。

## §3 — 60 分（216,000 tick）レース: NaN ゼロ・メモリ非線形増加の確認

24 台・能力値ばらつきあり（`grid_spawn.rs` B2 構成と同一シード）で
216,000 tick（= 60 分 @ 60 Hz）を実走行させた。

- **NaN/Inf チェック**: 全 tick・全 24 台の `position` / `velocity` /
  `angular_velocity` / `orientation`（クォータニオン 4 成分）を悉皆チェック
  （サンプリングではない）。**結果: 216,000 tick を通じて NaN/Inf ゼロ。**
- **メモリ**: Windows のプロセス Working Set を 10,000 tick ごとに
  `powershell (Get-Process -Id <pid>).WorkingSet64` でサンプリング（新規クレート
  依存を追加しない・`unsafe` を使わない）。

**実測結果**（`cargo test --release -p sim-core --test perf_budget -- --ignored
--nocapture t_race_60min_no_nan_bounded_memory`、所要 763.32 秒 = 約 12.7 分）:

- **NaN/Inf: 0 件**（`216000 ticks completed, 0 NaN/Inf across all 24 cars.`）。
- **メモリ: 定常（線形増加なし）。** 開始時 ~7.6 MB から終了時 ~7.6〜7.7 MB まで、
  60 分間（216,000 tick）を通じてほぼ一定。10,000 tick ごとの全サンプル:

  | tick | 経過（sim 分） | Working Set [MB] |
  |---|---|---|
  | 0 | 0.0 | (計測開始時、初期化直後) |
  | 10,000 | 2.8 | 7.6 |
  | 20,000 | 5.6 | 7.6 |
  | 30,000 | 8.3 | 7.6 |
  | 40,000 | 11.1 | 7.6 |
  | 50,000 | 13.9 | 7.6 |
  | 60,000 | 16.7 | 7.6 |
  | 70,000 | 19.4 | 7.6 |
  | 80,000 | 22.2 | 7.6 |
  | 90,000 | 25.0 | 7.6 |
  | 100,000 | 27.8 | 7.6 |
  | 110,000 | 30.6 | 7.6 |
  | 120,000 | 33.3 | 7.7 |
  | 130,000 | 36.1 | 7.7 |
  | 140,000 | 38.9 | 7.6 |
  | 150,000 | 41.7 | 7.6 |
  | 160,000 | 44.4 | 7.6 |
  | 170,000 | 47.2 | 7.6 |
  | 180,000 | 50.0 | 7.7 |
  | 190,000 | 52.8 | 7.6 |
  | 200,000 | 55.6 | 7.6 |
  | 210,000 | 58.3 | 7.6 |

  前半の増分 = 0.1 MB、後半の増分 = 0.1 MB（テストの自動判定ログ:
  `T-PERF-9-3 memory growth: first half=0.1 MB, second half=0.1 MB`）——
  ノイズレベルの変動であり、per-tick の無制限な割り当てを示唆する増加傾向は
  一切見られない。**PASS**(メモリ非線形増加の確認)。
  **注記(Architect 監査 2026-09-23)**: この判定を支える一次証拠は上表の
  実測値(開始〜終了まで 7.6〜7.7 MB でフラット)そのものであり、テスト内の
  相対増分アサーション(前半増分の 5 倍+50 MB を後半増分が超えないこと)は
  閾値が緩く、緩やかな線形リーク(例: 1 tick あたり数百バイト規模)を
  検出できない場合がある。アサーションは「著しい逸脱がないこと」の
  最終防波堤であり、非線形増加なしの主張の根拠は上表の実測値である。

**総合**: 60 分・24 台レースは破綻なく完走し、NaN ゼロ・メモリ定常という
`PLAN.md` Phase 0.5 Acceptance の該当項目を満たす。

### 測定できたこと・できなかったこと（正直な注記）

- NaN/Inf の悉皆チェックは全 tick・全車で行っており、サンプリングによる見落としはない。
- メモリは Working Set（実際の物理メモリ使用量に近い指標）を 10,000 tick
  間隔でサンプルした。tick 間の瞬間的なスパイクは捉えられない
  （粗いサンプリングであり、連続監視ではない）。
- Working Set は OS のページング・GC 相当の遅延解放の影響を受けるため、
  「完全にフラット」でなくとも直ちに線形リークを意味しない。本テストは
  「前半の増分」対「後半の増分」の**相対比**で判定しており、絶対量のみに
  依拠していない。
- PowerShell 呼び出しに失敗する環境（本プロジェクトは Windows 前提のため通常は
  発生しない）では欠測として `N/A` を報告し、その場合は NaN ゼロの確認のみで
  判定する（テストコードのフォールバックとして実装済み・今回の実行では発生せず）。

## 検証コマンド実行結果（TASK-3-9 完了確認）

```
cargo test --release --workspace   # 全緑
cargo clippy --workspace --all-targets --release   # 0 warnings
cargo fmt --check                  # clean
```

`crates/**/src/**` は無変更。変更ファイルは `crates/sim-core/tests/perf_budget.rs`
（新規）と本ドキュメントのみ（`git diff --stat` で確認済み）。

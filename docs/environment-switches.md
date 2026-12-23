# 結果や動作を変えるスイッチ（2026-12-21 監査で記録、2026-12-23 に設定へ移行）

**sim-session のライブラリは環境変数を読まない**（監査 A3-3ab-02、2026-12-23）。以前は環境変数だった 3 つは `Pb2Config` の項目になり、
どのプリセット（`default`・`pb2_current`・`app`・`app_gt3`・`app_road`）でも既定は `true`（以前の「変数が無いとき」と同じ）。
FFI と WASM の設定構造体には項目を足していないので、製品の経路では常に既定値で動く。

| `Pb2Config` の項目 | 以前の環境変数 | 効く条件と効き方 |
|---|---|---|
| `green_pass_preparation` | `RACING_EXPERIMENTAL_GREEN_PREP` | GT3 拡張・`incident_flags` オン・5 周か 8 周のセッションで、グリーン前の追い抜き準備（`World::set_green_pass_preparation`）を有効にする。 |
| `brisk_pit` | `RACING_BRISK_PIT` | GT3 拡張・8 周・`PitCallPolicy::Laps` のとき、タイヤだけの短いピット作業（最低停止 9.5 s）にする。`false` で従来の作業時間。 |
| `team_pits` | `RACING_TEAM_PITS` | GT3（または Formula の 8 周ストップ）・8 周・`PitCallPolicy::Laps` のとき、チーム戦略のピット判断にする。`false` で従来の時差呼び出し。説明は [pit-team-strategy.md](pit-team-strategy.md)。 |

診断で環境変数から切り替えたいテスト・example は、自分で
`config.with_diagnostic_switches(|k| std::env::var(k).ok())` を呼ぶ（値がちょうど `0` の変数だけが項目を `false` にする）。
今これを呼ぶのは `#[ignore]` の `gt3_pit_timing_matrix`（`crates/sim-session/src/pit_timing_tests.rs`）だけ。製品の経路からは呼ばない。

## まだ環境変数を読む所

| 変数 | 読む場所 | 効き方 |
|---|---|---|
| `RACING_EXPERIMENTAL_GREEN_PREP` | `crates/sim-driver/src/green_preparation.rs`（凍結クレート、`GreenPreparation::new`） | 値がちょうど `1` のときだけ、`Driver::new` で作られる**全ドライバー**（セッションが触らない Formula・ROAD・旧 GT、`Pb2Config::default` の回帰基準、sim-core のテスト）でグリーン前準備が有効になる。プロセス内で最初の 1 回だけ読む（`OnceLock`）。上の条件に当たる GT3 セッションでは `Pb2Config` の値が上書きする。外すには凍結解除が要る。 |
| `SIM_POOL_SPIN` | `crates/sim-session/examples/tickrate.rs`（計測用の example だけ） | ワーカースレッドが眠る前にスピンする回数（整数、既定 `sim_core::pool::SPIN_DEFAULT` = 1000）。結果は変えず、待ち方だけを変える性能用のつまみ。ライブラリは `StepPool::with_spin` の引数で受け取る。並列化の他の切り替え（`SIM_THREADS` など）は [sim-speedup.md](sim-speedup.md)。 |

不具合報告や計測では、`RACING_EXPERIMENTAL_GREEN_PREP` が設定されていないことを確かめること（KJPC の環境変数も含む）。

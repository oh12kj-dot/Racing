# 結果や動作を変える環境変数（2026-12-21 監査で記録）

製品の経路（sim-ffi → sim-session）で読まれる環境変数のうち、文書に無かったものを記録する。
どれも `Pb2Config`・FFI の設定構造体・リプレイ・ダイジェストには現れないので、**設定されていると同じ seed・同じ設定でも結果が変わり、記録からは再現できない**。
不具合報告や計測では、これらが設定されていないことを確かめること（KJPC の環境変数も含む）。
環境変数を設定から外して `Pb2Config` に移すかどうかは設計判断で、未決（監査 A3-3ab-02）。**2026-12-23 更新**: sim-session 側の3変数は `Pb2Config` の `experimental_green_prep` / `brisk_pit` / `team_pits`（`Option<bool>`）へ移した。`None` は従来どおり環境変数へフォールバックし（未設定なら有効）、`Some(v)` は環境より優先して結果を記録可能にする。凍結クレート sim-driver 側は従来のまま（凍結解除時に合わせて直す）。

| 変数 | 読む場所 | 効き方 |
|---|---|---|
| `RACING_EXPERIMENTAL_GREEN_PREP` | `crates/sim-session/src/lib.rs`（`RaceSession::new_with_config`） | GT3 拡張・`incident_flags` オン・5 周か 8 周のセッションで、グリーン前の追い抜き準備（`World::set_green_pass_preparation`）を**既定で有効**にする。値がちょうど `0` のときだけ無効。 |
| 同上 | `crates/sim-driver/src/green_preparation.rs`（凍結クレート、`GreenPreparation::new`） | 上とは**逆の既定**。値がちょうど `1` のときだけ、`Driver::new` で作られる**全ドライバー**（セッションが触らない Formula・ROAD・旧 GT、`Pb2Config::default` の回帰基準、sim-core のテスト）でグリーン前準備が有効になる。プロセス内で最初の 1 回だけ読む（`OnceLock`）ので、途中で変えても効かない。 |
| `RACING_BRISK_PIT` | `crates/sim-session/src/lib.rs` | GT3 拡張・8 周・`PitCallPolicy::Laps` のとき、タイヤだけの短いピット作業（最低停止 9.5 s）を**既定で有効**にする。値がちょうど `0` のときだけ従来の作業時間。 |
| `RACING_TEAM_PITS` | `crates/sim-session/src/lib.rs` | GT3（または Formula の 8 周ストップ）・8 周・`PitCallPolicy::Laps` のとき、チーム戦略のピット判断を**既定で有効**にする。`0` で従来の時差呼び出し。説明は [pit-team-strategy.md](pit-team-strategy.md)。 |
| `SIM_POOL_SPIN` | `crates/sim-session/examples/tickrate.rs`（計測用の example だけ） | ワーカースレッドが眠る前にスピンする回数（整数、既定 `sim_core::pool::SPIN_DEFAULT` = 1000）。結果は変えず、待ち方だけを変える性能用のつまみ。監査 2026-12-21 までは製品ライブラリ（`StepPool`）が直接読んでいたが、今は `StepPool::with_spin` の引数で、ライブラリは環境変数を読まない。並列化の他の切り替え（`SIM_THREADS` など）は [sim-speedup.md](sim-speedup.md)。 |

`=0` と未設定とで GT3 製品経路の挙動が逆になる点（1 行目と 2 行目）に注意。`RACING_EXPERIMENTAL_GREEN_PREP=1` は製品の GT3 経路では未設定と同じだが、それ以外の全経路を変える。

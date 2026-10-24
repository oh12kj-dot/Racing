# TODO.md — 現在実行するタスク

更新: 2026-10-24。まず[HANDOFF](HANDOFF.md)を読む。
現在: Phase4 / TASK-4-8 B2。A/B1実装済み。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2未凍結/未実装、reserved-C2-ownershipは未証明。[限定判断](docs/phase-4-blue-flag-forward-settling-judgment.md)を次の設計入口とする。
過去の全文・裁定はGit ced4d8e:TODO.mdに保存。

## TASK-4-8 — 次の作業

- [x] 端点・非逆転・範囲を境界接触まで証明できるoffset表現と実評価器の契約を設計 → [R5B契約](docs/phase-4-blue-flag-offset-representation.md)。
- [x] R5B test-only実装と合成検証（crates/sim-driver/src/blue_flag_r5b.rs、cfg(test, observation)）。
- [x] R5B algebra観測の事前登録 → [登録](docs/phase-4-blue-flag-r5b-observation.md)。
- [x] R5B algebra観測の実装・実行・結果文書 → [結果](docs/phase-4-blue-flag-r5b-results.md)。profile 3,084/7,392・候補1,042,920/2,503,008がR5B_PASS、全156,438探索に通過あり、乖離0。幾何証明ではない。
- [x] 合成scalar enclosure契約＋事前登録 → [契約](docs/phase-4-blue-flag-scalar-enclosure.md)。D3でbody gateを「footprint包含（tube bound）」と「production投影はreference/車輪接地点のみ」に再定義。
- [x] scalar enclosure実装・Opus D1監査（APPROVED WITH NOTES、是正53ac54a）・観測 → [結果](docs/phase-4-blue-flag-scalar-results.md)。R5B_PASS 1,042,920中SCALAR_CERTIFIED 403,023 / PROVEN_FAIL 639,875 / UNCERTIFIED 22、86,638探索に証明あり、未改変replay一致。
- [x] footprint包含契約＋事前登録 → [契約](docs/phase-4-blue-flag-footprint-containment.md)。F3: production投影整合性はB2閉ループのper-tick runtime monitorへ割当。
- [x] footprint包含の実装・合成検証（crates/sim-driver/src/blue_flag_scalar/body*.rs、cfg(test, observation)。FrameMap区間拡張、F2手順1〜4、観測ハーネス `blue_flag_body_observation` は#[ignore]）。
- [ ] Opus F2監査（手順1〜3の健全性）→ 403,023候補観測（NEXT SONNET TASK）。
- [x] B2閉ループ契約（ハイブリッド、ADR-0008）→ [契約](docs/phase-4-blue-flag-b2-hybrid.md)。
- [x] B2-1 planner/path層（owner-aware `LateralPath`、production R5B `r5b.rs`、割り込みsettling、gate G、no-signal golden）。`lateral.rs`/`r5b.rs`/`tests/no_signal_golden.rs`。
- [ ] B2-2 完全遅延traffic snapshot・gate G/T・world_to_track_checked。
- [ ] B2-3 状態機械・速度cap・配線・authority値・monitor → シナリオfixture11 → Opus review。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

Opus判断（B2-1報告 2026-10-24）: (1) G用knotはsim-trackにread-onlyの公開`Track::geometry_knots()`（既存observation版と同一内容、cfg無し）を追加してGeometryCtxへ渡す。既存APIはbitwise不変。(2) d==0かつe==0の未完了pathへのAvoidance割り込みは現在yの定数offset path（owner Avoidance）へ置換する（B2-3で実装）。(3) driverのowner tag配線は承認。

[B2ハイブリッド契約](docs/phase-4-blue-flag-b2-hybrid.md)のB2-2（完全遅延traffic snapshot・gate T・`world_to_track_checked`）を実装する。Sonnet high。
B2-1の成果を再利用する: `lateral.rs`（`LateralPath`/`PathOwner`/`SettlingPath`、`GeometryCtx`・`check_geometry`＝gate G、`plan_settling`）、`r5b.rs`。

IMPORTANT IMPLEMENTATION CONTRACT:
- 別個の完全snapshot: 自車をIDで除く全他車、既存perception delayだけ遅延、exact sample tick付き、race car countで上限。欠落・重複・無効・overflowはincompleteとし、理由別にdefer。
- 既存のavoidance perception（`TrafficPerception`/`Perception`/gap）には一切触れない。no-signal時のDriver出力はHEADとbitwise一致（`tests/no_signal_golden.rs`＋既存suite）。新規RNG禁止。
- 値は契約どおり固定: 予測はconstant s-speed・constant t-rate、horizon τ=(残りmaneuver長)/v+reaction_time、不確実性は縦±½·9.81·τ²・横±½·2.0·τ²、conflictは「投影半長和+10m（縦）・投影半幅和+1m（横）」以内でego planned pathと同時刻に重なること。passer例外はpasserが自身のpass corridor内かつego pathがcorridor外にあるときのみ。Tは毎tick再検証。結果で定数を調整しない。
- gate GはB2-1の`check_geometry`をそのまま再利用（outward/hold/returnの検査）。幾何ゲートの定義を変えない。
- `Track::world_to_track_checked`は新規関数で(coord, converged, iterations)を返す（収束は`|g|≤1e-9`）。既存`world_to_track`は逐語でビット不変（同一性試験を追加）。
- 状態機械・速度cap・配線・authority値・monitorはB2-3（本タスク外）。`crates/sim-vehicle/**`は触らない。

検証: `cargo test --release`（workspace全体）、`-p sim-driver --features observation`、fmt、`clippy --workspace --all-targets -D warnings`（sim-driver observation含む）、`git diff --check`。

## M-B / F-4-7-15 再評価

REJECTED。回避無効の回帰/比較構成限定の既知制約。製品既定の回避有効では是正根拠なし。
再オープンは、回避有効でcontactが発生し、以下3条件すべてを満たす場合のみ:

1. egoのmodeがFollowingでない、またはF-1 gapがNone。
2. 前走車がtrajectory座標系で同一レーン内。
3. いずれの4-x hazardも立っていない。

H′とS-08の回避有効行列が監視役。perception再設計や回避無効側hash再基準化をBlue Flagへ混入させない。
詳細・却下案・48エピソード証拠はGit履歴の2026-09-29再評価記録を参照。

## 持ち越し

- S-02は[円形条件限定PASS](docs/phase-4-aero-wake-s02.md)。旧Aoyama診断は保持。
- TASK-05-1暫定受け入れ。[証拠](docs/phase-0.5-results.md)。M2/M5描画判定はPhase8。
- F1/F2/F4/バリア等はPhase4R。M-C/M-Dは非再現・除外。
- Phase5以降は[PLAN](PLAN.md)。未凍結Blue Flagを飛ばしてphase完了としない。

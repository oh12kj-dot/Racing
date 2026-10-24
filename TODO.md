# TODO.md — 現在実行するタスク

更新: 2026-10-24。まず[HANDOFF](HANDOFF.md)を読む。
現在: Phase4 / TASK-4-8 B2。A/B1実装済み。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2は[ハイブリッド契約](docs/phase-4-blue-flag-b2-hybrid.md)で凍結（ADR-0008）、B2-1〜B2-3実装済み。fixture初回結果は4/11 PASS（[結果](docs/phase-4-blue-flag-b2-fixture-results.md)）。reserved-C2-ownershipは未証明。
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
- [x] B2-2 完全遅延traffic snapshot・gate T・G knot配線・`Track::geometry_knots`/`world_to_track_checked`。`snapshot.rs`/`traffic_gate.rs`/`Driver::traffic_snapshot()`、no-signal golden不変。
- [x] B2-3 状態機械（`crates/sim-driver/src/yielding.rs`）・速度cap・配線とauthority値const・monitor（`crates/sim-core/tests/blue_flag_b2/`）。実装245d9cb。gate Tは各予測時刻でuncertainty（契約Amendment）。
- [ ] B2 fixture 11種: 事前登録590c940、初回実行は4 PASS（#2,#4,#9,#11 `ACCEPTED_BY_TEST (ADR-0008)`）/ 7 FAIL（再試行・調整なし）→ [結果](docs/phase-4-blue-flag-b2-fixture-results.md)。7失敗の扱いはOpus判断。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

Opus判断待ち（Sonnet作業なし）。B2-3実装（245d9cb）とfixture初回結果（[結果](docs/phase-4-blue-flag-b2-fixture-results.md)）が揃った。

1. Opusの境界付き独立review（interruption・traffic・priority）と、失敗7 fixtureの扱い（シナリオ再設計＝事前登録の変更か、契約へのHold規則追加か）を判断する。
   主な論点: (a) passerが15 s以上抜けずHoldが最初のコーナーまで続き、定数offsetのHoldでPlanner `clamp_limits`により車輪がlimitsを出る（`HoldGeometryLimited`は速度capを下げるだけ）。(b) 停止発進直後の定数速度予測でgate Tが通り、v=1.8 m/sでOutwardが始まる。(c) 実装解釈: corridor margin 0.1 m、corridorを毎tick passerのsnapshot `t`から再構成、gate Tのego時刻を`[0, tau]`へ拡張しsnapshot ageだけego位置を進める、release知覚にperception delay、fixtureのstart_laps（mid-race開始）。
2. fixtureが通った後にStage C事前登録（24台・60分・identity固定）。それまでStage Cへ進まない。

不変: no-signal出力のbitwise（golden/`frozen_pre_b1_trace`/fixture #11はHEAD 03b6504と一致）、新規RNG禁止、契約定数（authority値・gate G/T・0.90/0.80・2.0 m/s²）は結果で調整しない、fixtureのseed・位置・述語は変更しない。

検証: `cargo test --release`（失敗7 fixtureは`#[ignore]`、`-- --include-ignored`で再現）、`-p sim-driver --features observation`、`-p sim-track --features observation`、fmt、`clippy --workspace --all-targets -D warnings`（observation含む）、`git diff --check`。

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

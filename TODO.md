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
- [x] B2-2 完全遅延traffic snapshot・gate T・G knot配線・`Track::geometry_knots`/`world_to_track_checked`。`snapshot.rs`/`traffic_gate.rs`/`Driver::traffic_snapshot()`、no-signal golden不変。
- [ ] B2-3 状態機械・速度cap・配線・authority値・monitor → シナリオfixture11 → Opus review。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

Opus判断（B2-2報告）: gate Tの不確実性は各予測時刻t（sample tick起点）で±½·9.81·t²/±½·2.0·t²とする（契約Amendment 2026-10-24）。B2-3の最初にtraffic_gateを修正し境界testを更新。passer免除のper-sample解釈・開始時刻・InvalidInput扱いは承認。

[B2ハイブリッド契約](docs/phase-4-blue-flag-b2-hybrid.md)のB2-3（状態機械・速度cap・配線・authority値・monitor）と、その後の11シナリオfixtureを実装する。Sonnet high。
Opus判断（B2-1報告 2026-10-24）(2): d==0かつe==0の未完了pathへのAvoidance割り込みは、現在yの定数offset path（owner Avoidance）へ置換する（本タスクで実装）。
B2-1/B2-2の成果を再利用する: `lateral.rs`（`LateralPath`/`PathOwner`/`SettlingPath`、`GeometryCtx::with_track_knots`・`check_geometry`＝gate G、`plan_settling`、`Planner::interrupt_with_settling`/`lateral_path`）、`traffic_gate.rs`（`check_traffic`＝gate T、`TrafficQuery`/`PassCorridor`/`TrafficReason`）、`snapshot.rs`＋`Driver::traffic_snapshot()`（完全遅延snapshot）、`Track::world_to_track_checked`。`DriverObservation`は`ego_id`/`race_car_count`を持つ。

実装順（各段階で下記verificationを通す）:
1. 状態機械（Driver所有・ラッチ）: `Idle → Pending(reason) → Outward → Hold → Return → Idle`、分岐`Interrupted → Settling → Hold`、`Deferred(reason)`。契約の規則1〜7（側と目標、初期化gate、Outward、速度削減、Hold、Return、Avoidance割り込み）を契約どおりに実装する。側・passer・episodeは開始から復帰完了までラッチし、実現性喪失はdefer/interruptでありside切替ではない。全deferral理由（blocked, coverage, geometry, stale, avoidance, ReturnBlocked, HoldGeometryLimited, SettlingUnavailable）を列挙型で外へ読める。
2. 速度cap: `min(既存制限, 0.90·v_profile(s))`。perceived achieved separation（egoのtがpass corridor外）の後にだけ開始し、cap低下は2.0 m/s²以下のramp。Return開始後は同じrampで解除。HoldGeometryLimitedでは`0.80·v_profile`へ同じrampで下げる。盲目的なtimeoutは置かない。
3. 優先順位: active Avoidance > BlueFlag > Scenario。`Driver`の調停（owner tag配線は承認済み）へBlueFlagを接続する。
4. 配線とauthority値（app/test orchestrationのみ。sim-coreはsim-raceの型を知らない）: `approach_m=300`、`retention_m=400`、`release_clearance_m=20`、`max_progress_m=100`。
5. runtime monitor（observation feature・test。挙動は変えない）: flagged/yielding車について、毎tick、reference/車輪接地点射影の収束（`world_to_track_checked`、`|g|<=1e-9`）、全輪limits内、全車と非接触、非有限・recovery・teleportなし。
6. fixture 11種（契約「Scenario fixtures」の一覧どおり）。**seed・開始位置を記したfixture fileを最初の実行より前にcommitする。seedの再試行は禁止**。各fixtureは120 sim秒以内・240/60 Hz・Aoyama/gt_proto_a・既定wake/avoidance。正のfixtureは検査付きreturnを含む≥1 genuine episodeを完了する。blocked系は名指しのdeferral/interruptionを示す。接触・非有限・recovery/teleport・monitor違反で停止。結果に`ACCEPTED_BY_TEST (ADR-0008)`を付す。
7. fixture通過後、Opusの境界付き独立review（interruption・traffic・priority）を依頼する。Stage C事前登録はその後（本タスク外）。

B2-2実装上の解釈（変更しない。閉ループ不成立は設計変更であり定数調整ではない）:
- gate Tの不確実性boxは契約どおり1つのhorizon τ=残り長/v+reaction_timeで固定し、全sample時刻に同じ±½·9.81·τ²/±½·2.0·τ²を使う（保守的）。予測はsnapshotのsample tickからの経過（age+ego時刻）で進める。
- passer免除は時刻ごと: passerの予測tがcorridor（閉区間）内、かつ同時刻のego tがcorridorの開区間外のときだけ。
- 速度が1 m/s未満、非有限入力、sample数過大は`Incomplete(InvalidInput)`（defer）。snapshotはノイズ無しの遅延真値（RNG無し）。

IMPORTANT IMPLEMENTATION CONTRACT:
- no-signal（`blue_flag: None`）のDriver出力・RNG streamは全既存test/seedでHEADとbitwise一致（`tests/no_signal_golden.rs`＋`blue_flag_transport.rs`＋既存suite）。新規RNG禁止。固定タイムステップ・`wrap_s`/`signed_delta_s`一本化・AIはsteering/throttle/brake/gear/clutch/drsのみ。
- 優先順位はAvoidance > BlueFlag > Scenario。既存のAvoidance/Following/F-1/wake/envelope/rate-limit/pedal制約を弱めない。avoidance perception（`TrafficPerception`/`Perception`/gap）に触れない。
- 契約の定数（authority値、gate G/T、0.90/0.80、2.0 m/s² ramp）は結果を見て調整しない。fixtureのseed・開始位置を結果に合わせて変更しない。
- `crates/sim-vehicle/**`は触らない。`sim-core`はsim-raceの型を知らない。旗翻訳は配線層。

検証: `cargo test --release`（workspace全体）、`-p sim-driver --features observation`、`-p sim-track --features observation`、fmt、`clippy --workspace --all-targets -D warnings`（observation含む）、`git diff --check`。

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

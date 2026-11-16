# TODO.md — 現在実行するタスク
更新: 2026-11-14。まず[HANDOFF](HANDOFF.md)を読む。
現在: **Phase 4 完了（ACCEPTED WITH NOTE, ACCEPTED_BY_TEST, ADR-0008）**。以下のTASK-4-8/B2記述は履歴（Phase 4内で完了）。Phase 5は P5-1〜P5-1g 実装済み（P5-1g は gap述語 PASS・P3のみ FAIL）、Amendment 7（周回遅れ除外・world_to_track Newton fallback・最小車間確認）実装・検証済み。P5-2（実装9f7f57c）・Amendment 1（実装3f94120）実装済み、fixture P5-2a/P5-2b は2回ともFAIL（下記）。次は Opus の再設計提案（stop rule）。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2は[ハイブリッド契約](docs/phase-4-blue-flag-b2-hybrid.md)で凍結（ADR-0008）、B2-1〜B2-3、Amendment 2（448ea2d）、Amendment 3（cdae4d0）、Amendment 4（ea9a1ef）、Amendment 5（c642e98: 通過回廊=基準trajectory周り）実装済み。fixture v1は4/11 PASS、v2は1/11、v3は4/11、v4は8/11、v5（事前登録2caefa6、event-relative trigger）は8/11 PASS・3 FAIL、v6（事前登録7b81b60、Amendment 6）は9/11 PASS・2 FAIL、v7（事前登録777660d、Amendment 7）は10/11 PASS・1 FAIL（[結果v7](docs/phase-4-blue-flag-b2-fixture-results-v7.md)、[結果v6](docs/phase-4-blue-flag-b2-fixture-results-v6.md)、[v5](docs/phase-4-blue-flag-b2-fixture-results-v5.md)、[v4](docs/phase-4-blue-flag-b2-fixture-results-v4.md)、[v3](docs/phase-4-blue-flag-b2-fixture-results-v3.md)、v1/v2は[v1](docs/phase-4-blue-flag-b2-fixture-results.md)・[v2](docs/phase-4-blue-flag-b2-fixture-results-v2.md)に保持）。reserved-C2-ownershipは未証明。
過去の全文・裁定はGit ced4d8e:TODO.mdに保存。

## Phase 6C — 次（2026-11-11）

- [x] Opus 設計見直し: 予測器を M1+M2+M3 の一つのモデルにした（[strategy §17](docs/phase-6c-strategy.md)）。確認1-4は合格。3件の再生で接触は 16 件から 1 件。
- [x] 確認5の不合格（6B T10）: §17.1 で「現在の横重なり」を 0.5 s 以内に届く車に限定した。T10 は合格。
- [x] 基準案 P1 はユーザーが採用（2026-11-13）。7回目から適用（§19）。
- [x] 6A R2 は (B): §18 で「ブレーキ中に見えた前車は 1 s ブレーキを続ける」と予測するようにした。6B の18本は全部合格。
- [x] 7回目の受け入れ（§19、e415407）: 基準4の対（戦略 3、対照 0、上限 +2）だけが不合格。ほかの行はすべて合格（得になるか +0.347）。
- [x] ユーザーが7回目を注記付きで受け入れた（2026-11-13、ACCEPTED WITH NOTES、独立監査の前）。基準4の対の行は不合格のまま受け入れ。
- [x] 独立 Opus 監査（2026-11-13）: **APPROVED WITH NOTES**、ブロッキングなし。注記 N1-N8 は results の Open 8-14。
- [ ] **次のフェーズはユーザーが決める**（ここで停止）。
- [ ] Open（ユーザー判断が必要）: 今後の受け入れで基準4を青旗1本あたりの率で対照と比べる案。
- 今後の受け入れは案 A（`docs/acceptance-design-a.md`、`tools/accept-run.sh DESIGN=A`）。
- [ ] 合格したら独立 Opus audit を1回行う（Hold の変更を含む）。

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
- [x] B2 Amendment 2実装（448ea2d: LowSpeed/PasserNotClosing・time-to-contact・hold窓・return deadline・exemption telemetry）。no-signal bitwise維持。
- [ ] B2 fixture 11種: v7 run 2（Amendment 9実装b3626c4後、未改変1回、[結果](docs/phase-4-blue-flag-b2-fixture-results-v7-run2.md)）は10/11 PASS・#8のみFAIL（run 1と同原因）。以下は履歴。 v1（590c940）4 PASS/7 FAIL、v2（e089303）1 PASS/10 FAIL、v3（d0ca176）4 PASS/7 FAIL（いずれも保持）。Amendment 4（速度cap=v_sep基準の絶対速度、停止窓=episode結論）を ea9a1ef で実装、v4（事前登録f58f6a5、v3＋窓定義＋#3/#4 hazard再配置）を1回実行: #1/#2/#4/#7/#8/#9/#10/#11 PASS（`ACCEPTED_BY_TEST (ADR-0008)`）、#3/#5/#6 FAIL → [結果v4](docs/phase-4-blue-flag-b2-fixture-results-v4.md)。窓内monitor違反0・接触0。capは効く（yielder 47→38.5 m/s）が、passerがFollowingでyielderを先行車として追従し続け（passer t≈−6、yielder Hold t≈−6.4、|Δt|<2.5）、追い越し完了は#6（hairpin）/#3（hazard制動）のみ。他はdeadline Returnで後方27〜35m。#3はhazardのAvoidance開始がHold内（較正がyielderの横位置を考慮せず）、#5はpasserが前に出ず、#6はGeometry deferral未観測。再試行・調整なし。扱いはOpus判断。
  v7（事前登録777660d、1回実行、[結果v7](docs/phase-4-blue-flag-b2-fixture-results-v7.md)）: #1〜#7/#9/#10/#11 PASS、#8 FAIL（outcomeのみ、窓内monitor違反0・接触0）。#3は絶対t配置でAvoidance割込1・settling 1でPASS。#8は配信は意図通り（tick 1218, s 3739.6）だがGeometry/NoSide deferralがseamを跨いで続きOutwardがs 222.3（seam後）、wrap_crossed false。最小limit clearance 1.24m（#5）。再試行・調整なし。
  v6（事前登録7b81b60、1回実行、[結果v6](docs/phase-4-blue-flag-b2-fixture-results-v6.md)）: #1/#2/#4/#5/#6/#7/#9/#10/#11 PASS、#3/#8 FAIL（outcomeのみ、窓内monitor違反0・接触0）。#3はspecのYielderLane（基準trajectory相対offset維持）がOutward開始30tick時のq≈+0.5mを保存しhazardがt −5.55（走行線付近、yielderはt −1.54→−2.6）に出現、Avoidance不発（Amendment文言は「その時点のt」）。#8は配信は意図通り（tick 805, s 3539、L 4139.1）だがepisodeがs 3938で完結しseam手前約200m、wrap_crossed false。#6は改訂述語でPASS（hairpin出口s 3400まで開始なし、NoSide 238）。窓内最小limit clearance: #3 1.13m、#5 1.24m、#4 1.50m、#6 1.60m、#2 1.62m、#1/#7/#8 2.6m超。再試行・調整なし。
  v5（c642e98、事前登録2caefa6、1回実行、[結果v5](docs/phase-4-blue-flag-b2-fixture-results-v5.md)）: #1/#2/#4/#5/#7/#9/#10/#11 PASS、#3/#6/#8 FAIL（outcomeのみ、窓内monitor違反0・接触0）。passerは#1/#2/#5/#6/#7/#8でHold中FreeAirのまま追い越し（v4はFollowing固着）。#3はhazardがline上でyielderは既に1〜4m左のためAvoidance不発、#6はNoSide/LowSpeedがGeometryより先（Geometry 0 tick）、#8はGeometry deferralがseam前に続きOutwardがseam後でwrapせず。再試行・調整なし。
- [ ] B2 production退避・旗生成配線実装と検証。
- [x] Stage C事前登録・長時間受け入れ → PASS（ACCEPTED_BY_TEST）。
- [x] 前輪lock release（[契約](docs/phase-4-lock-release.md)、[結果](docs/phase-4-lock-release-results.md)）: car5 60分replicaでdeparture消失、前輪lock onset 291→52、excursion 2→0、contact 46→46。変更digest 9件を再凍結。
- [x] TASK-4-9統合受け入れ（[結果](docs/phase-4-task-4-9-results.md)）: 判定1/2/5/6 PASS、判定3は補正定義（centre gap）でR1・R2とも0違反PASS（bumper定義の旧結果は保持。digest登録値と一致）、判定4 R1はNO_EXPOSURE（Opus裁定でnote付き受け入れ）。Phase 4 ACCEPTED WITH NOTE。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

## Phase 5

- [x] P5-1: EngagementBelief/EngagementLog、Attacker Assess/Setup（cc8ef36）。2台直線fixture（事前登録7460ee0、1回実行）PASS。digest再凍結なし。→ [結果](docs/phase-5-p5-1-results.md)。
  自然な追従ではgainが正にならずSetupに入れなかった（10構成の最大 -18.7〜-29.1 m、TASK-4-9 R1/R2の60分でSetup 0回）→ Amendment 1。
- [x] P5-1b（Amendment 1 項目1・2、実装fab5523、fixture事前登録e942175・1回実行）: Assess=潜在pace差、Setup中の目標車間=min(通常,g_setup=MIN_GAP_M+0.30s·v)。**fixture FAIL**（P2/P3: Setup中の最小車間20.48 m > 通常目標19.40 m。P1/P4/P5/P6 PASS）。Setup進入はfixture 7回・R1 106回・R2 103回。再凍結: B2 fixture11（v1・v2〜v7）、task4_4(b)、TASK-4-9 R1/R2のdigest。→ [結果](docs/phase-5-p5-1b-results.md)。**要Opus判断**。
- [x] P5-1c（Amendment 2、実装8ea33ef、fixture事前登録4cc6494・1回実行）: Setup全区間のclose-up（目標車間min(通常,g_setup)）＋Assess closing=held-up deficit。**fixture FAIL**（P2/P3。Setup 445 tickは全て直線、最小車間20.46 m）。→ [結果](docs/phase-5-p5-1c-results.md)。
- [x] P5-1d（Amendment 3 項目1〜4、実装1cef86a、fixture事前登録c3d21aa・1回実行）: gainを「次の制動点の後の次の完全な直線」で評価しSetup進入時にlatch、Setupはコーナーを通して継続しlatch直線の開始でのみ再評価。**fixture FAIL**（P2/P3。P1/P4/P5/P6/P7 PASS）。Setup 5 phase・1413 tick（コーナー9 tick）、latch直線の開始に到達0回、全phaseで車間拡大、最小Setup車間20.05 m（g_setup 12.5 m）。R1 Setup 122回・R2 107回、rear-end 0、criterion 3（centre）0。再凍結: B2 fixture11（v1・v2〜v7）、task4_4(b)、TASK-4-9 R1/R2。→ [結果](docs/phase-5-p5-1d-results.md)。**次は物理的到達可能性の診断（下記）**。

- [x] P5-1e（Amendment 4 項目1、実装f9d3f1f、fixture事前登録0b46f80・1回実行）: Setup中のみFollowing項を v_target=min(v_free, F-1 cap, v_hold)（v_hold=v_lead+0.6·(gap−g_setup)、gap≤g_setup+5mのみ）へ置換、0.30s capは廃止。**fixture FAIL**（P2/P3。P1/P4/P5/P6/P7 PASS）。Setup 5 phase・1409 tick（コーナー9）、最小Setup車間20.06 m（g_setup 12.5 m）、全phaseで車間拡大。v_hold は一度も効かず、v_target は攻撃車速度を8〜12 m/s上回る（目標は律速でない）。各Setup進入で先行車が攻撃車より2.6〜4.0 m/s速い。R1 Setup 122回・R2 107回、rear-end 0、criterion 3（centre）0、overtake 0。再凍結: task4_4(b)、TASK-4-9 R1/R2（B2 fixture 11は不変）。→ [結果](docs/phase-5-p5-1e-results.md)。

- [x] P5-1f（Amendment 5 項目1〜4、実装ba61214、fixture事前登録0e3e813・1回実行）: Setupはopponentをlatchしfull snapshotから中心車間≤120mの間追跡（Following mode喪失では終了しない）、Setup縦則は全区間・全mode（opponentのv_lead/gap）、Assessも120m以内なら10sまで保持。**fixture FAIL**（P2/P3。P1/P4/P5/P6/P7 PASS）。Setup 1 phase・819 tick（コーナー17）、latch直線の終端で終了、最小Setup車間20.17 m（g_setup 12.6 m）、車間20→36 m。自車free-air速度比（Setup、直線/コーナー）: 攻撃車 0.948/0.931、先行車 0.999/1.000。R1 Setup 104回・R2 115回、rear-end 0、criterion 3（centre）0、overtake 0。再凍結: task4_4(b)、B2 fixture 11 v2–v7、TASK-4-9 R1/R2。→ [結果](docs/phase-5-p5-1f-results.md)。
- [x] P5-1g（Amendment 6 項目1〜3、実装b5039dc、fixture事前登録2a376d4・1回実行・360 s）: 新Attacker phase `Pressure`（held-up証拠＝直近5sでFollowing項binding≥50%で進入、gain予測なし、全区間でv_target=min(v_free, F-1 cap, v_hold)、g_close=MIN_GAP_M+(0.20+0.20(1−aggression))s·v、Pressure中はcounterfactual Following lawでheld-upを測る）、Setupは直線上のPressure sub-state（gate G/T）、gain gate削除（見積りはtelemetry）。**fixture FAIL（P3のみ）**: P1/P2/P4/P5/P6 PASS。P2: 進入から47.5 s・1996 m（0.48周）でgap 17.25 m ≤ g_close+5 m（余裕0.008 m）、Pressure最小gap 8.43 m、ただし直線ごとに30〜44 mへ再拡大（攻撃車は直線で自車free-air速度の0.942、v_used=v_free）。P3: 事前登録の操作的定義（hold帯外のPressureコーナーtick）で平均0.9485 < 0.95、全Pressureコーナーtickの平均（Amendment文言どおり）は0.9521。R1 Pressure 29回/R2 32回、rear-end 0、criterion 3（centre）0、overtake 0。再凍結: task4_4(b)、B2 fixture 11 v1・v2–v7、TASK-4-9 R1/R2。**回帰**: B2 fixture 4（v5/v6/v7）が停止条件（hairpinの既知world_to_track非収束がmonitor窓内に入る）で FAIL。→ [結果](docs/phase-5-p5-1g-results.md)。

- [x] Phase 5 Amendment 7（実装f9ef608・e64fe9d、[結果](docs/phase-5-amendment-7-results.md)）: (1) 確定周回が自車より少ない相手にはEngagementしない（`DriverObservation::laps_completed`＋`World::set_lap_credit`）、単独でB2 fixtures v5–v7 #4がPASSへ復帰。(2) `world_to_track` は固定点8回で未収束のときだけdamped Newton最大8回（収束済みはbitwise不変、ヘアピンのコース外点が収束）。(3) TASK-4-9 R1/R2最終コード: rear-end 0、criterion 3（centre）0、overtake 0、Pressure最小中心車間4.14/3.66mは横offset 4.6〜5.3m・bumper clearance 1.4〜1.7mで**重なりなし（blocking 0）**、整列かつ中心車間<車長はスタート30 s内の既知接触のみ。再凍結: task4_4 (a)(b)(c)、B2 fixture 11 v1 `0x2ac1702d75660de0` / v2–v7 `0x82d473146badbe1b`、R1 `0x14a68666975649cd` / R2 `0x4ca28e6b5f97c22d`。

- [x] P5-2（straight-line pass、実装9f7f57c、fixture事前登録8a1b2be・1回実行、[結果](docs/phase-5-p5-2a-results.md)）: pass straight・exit setup（g_exit=g_close+c_corner·t_corner）・Commit（実測closing_1s＋slipstream、gate G/T lead非免除）・Alongside・Resolve・Abort/AbortLate・telemetry・単体テスト実装。**P5-2a FAIL（P1/P2）**: 2台fixtureでCommit 0回（評価13249 tickの97%が gain不足、gate T 20、path busy 178）。P3〜P6 PASS（heading_add最大0.0456、接触0、AbortLate 0、再現一致）。R1/R2: Commit 66/67、完走0・Alongside 0・全てabort（AbortLate 0、接触・rear-end 0、criterion 3 centre 0）。トレースではCommit後に車間が31.8→52.6 mへ開く（コーナー脱出の一過性closing 3.4 m/sをCommit時に測定、pull-out後はwake外でリードより1〜2 m/s遅い）。再凍結: task4_4 (b) `0xc03bb4d375078d5c`、R1 `0xdc6c8f84e1cc04cd` / R2 `0x29e6a160cb6fd16f`（B2 fixture 11は不変）。**2回目の不合格でOpus再設計（ユーザー指示）。**
- [x] P5-2 Amendment 1（実装3f94120、fixture P5-2b事前登録39e3041・1回実行、[結果](docs/phase-5-p5-2b-results.md)）: Commitにtow条件（gap≤g_close+5m）、gainはclosing_1sのみ、latched leadのgate T（縦Σ半長・横Σ半幅+s_min）、abort stationをd_drop前倒し・lift v_lead−5。**P5-2b FAIL（P1/P2、2回目）**: 2台fixtureでCommit 0回（評価13249 tickの96.8%がtow外、gain不足226、距離不足203、gate Tへ到達0）。P3〜P6 PASS（heading_add最大0.0456、接触0、AbortLate 0、再現一致）。R1/R2もCommit 0（tow外98.1%）、overtake 0、接触はstart-phaseのみ、criterion 3 centre 0。再凍結: task4_4 (b) `0x8239a4f7919a7db3`、R1 `0x22ad887f9d5015b2` / R2 `0xa001cf04f9e6cb7a`（B2 fixture 11は不変）。**stop ruleによりOpus再設計提案へ。**

- [x] 車種差（ADR-0010、実装b0a6d68、[結果](docs/phase-5-car-variation-results.md)）: spec gt_proto_b/c/d、World内spec別RacingLine cache、混合フィールドhelper。単一specのWorld・既存digest/goldenは不変（全workspace PASS、R2 0xa001cf04f9e6cb7a一致）。free-air: B pace1の直線最高速 +1.0 m/s、B pace1対C pace0は4.9 m/s差。混合24台60分（seed 0x4900_0001）: 基準1・2 PASS、基準3 centre 0違反、overtake 0、Commit 0（tow外98.0%）。**fixture P5-2c（事前登録1f4155e・1回実行）FAIL（P1/P2）**: Commit 0回、評価12,762 tickの96.6%がtow外、attackerは自車free-air比0.935で走り直線のgapが拡大（27→41 m）。P3〜P6 PASS。再試行・調整なし。

# NEXT SONNET TASK

Phase 6A は ACCEPTED WITH NOTES（ユーザー判断 2026-11-04、[結果](docs/phase-6a-fixtures-results-run2.md)）。以下を1つずつ進める（レース挙動が重なるので同時に進めない）。

- [x] 6A の Opus audit: APPROVED WITH NOTES、低い指摘6件は修正済み（a85c417）。
- [x] REJOIN 修正（[契約](docs/rejoin-fix.md) §12、[結果](docs/rejoin-fix-results.md)）: ACCEPTED WITH NOTES（ユーザー判断 2026-11-05）。最終コード 80ca278。S1 と F-DENSE は不合格のまま、F-OFF の窓と Beached の `d_in` は緩めたまま。
- [ ] 候補: REJOIN の深い低速スライド（全ロックで約 9.4 m/s を保ったまま外へ滑る。新旧でほぼ同じ、R2 car 21 で 25.4 m。F-BEACH の基準走行の car 3 は 120 s 後も t -254 m の芝の上）。別タスク。
- [x] 6B（ピット、DNF）: ACCEPTED WITH NOTES（ユーザー判断 2026-11-06、Opus audit APPROVED WITH NOTES）。[現行契約](docs/phase-6b-pit-procedure.md)、[結果](docs/phase-6b-results.md)。T8 の基準 2 は不合格のまま記録。
- [x] 6B の重い注記 3 件の修正（契約 §16、e631065、run 5 全合格、監査 APPROVED WITH NOTES、ユーザーが受け入れ 2026-11-06）。
- [x] 6C（戦略）: ACCEPTED WITH NOTES（2026-11-13、監査 APPROVED WITH NOTES）。
- [x] 6D（アプリ表示）: 完了（2026-11-13、[契約](docs/phase-6d-viewer-wiring.md)）。タワー・ピットレーン・退場車・再生操作・Worker 先行計算・ブラウザ内マルチスレッド（25 分地点まで約 80 秒）。リタイア車の表示は画面で未確認（20 本でリタイア 0）。
- [x] 案 B（全プラットフォームで libm）と易しい注記 B1/B2/B4: 実施（2026-11-13、06c4610 ほか）。ネイティブと WASM は同じビット。
- [x] 8 回目の受け入れ（strategy §20）: ACCEPTED WITH NOTES（ユーザー判断 2026-11-13）。6B R2 と T12 の基準 4 は不合格のまま受け入れ（N1/N2 系）。
- [x] N1/N2（予測器）: 裁定 A（f4838a3、[契約](docs/overtaking-v2.md) §2）。9 回目の受け入れ（§5.1）はレース・プール・REG・C8・perf・fixtures が全合格。
- [x] 9 回目の受け入れ: ACCEPTED WITH NOTES（ユーザー判断 2026-11-14）。ワークスペースの行（負荷下の時間テスト 2 件）は不合格のまま受け入れ。空いた状態の再実行は 886/0、仕組みは 8ac0906 で修正。
- [ ] 追い抜き v2（契約 [docs/overtaking-v2.md](docs/overtaking-v2.md) §6.12-6.13）: ユーザー判断 (b)、目標 4-40 回は保つ。段階 1-4 は探索で不合格（0.5-1.25 回）。入っているもの: C1・R1、プレッシャー下のミス（既定オフ）、S2（攻撃スイッチの裏）。段階 0 で、後続は 1.5 s 以内でちょうど自分の差の分を失うと判明。**§6.15: 制限は「快適な車間」の制御と判明。S4（車間制御は先行車より遅い速度を求めない）、S5（攻撃の中止は実際にラインが交わる時だけ）を入れた（攻撃スイッチの裏）。探索は 1 レース平均 2.0 回、事故系の基準が 4 本とも不合格（攻撃 500 回/レース）。R2（実際の助走がある時だけ攻撃）も探索で不合格（平均 1.75 回、事故系 3/4 本）。§6.17: Fable 案 (c)（仕掛けを減らして質を上げる＋実際のペース差）を Opus が条件つき承認。§6.18: 手順 1 の ledger（攻撃 849 回）で、Q に届く攻撃を commit 時点で選べる条件が見つからず、事前登録の関門で (c) は棄却。§6.18 の結論は (b)。§6.19: Fable の再検討は (a) を推奨（Opus 条件つき承認）。安い確認（後続を前の車の真後ろ 2.5 m に置く）で 1.0/1.5 s/周とも 10 回中 Q 0 回。近づいても今の攻撃では並べず、(a) のコーナー部分（自分のブレーキ点を持つイン側ライン、ターンインの場所）が本体。ユーザーが (a) に着手を指示（2026-11-14）。§6.21 契約を事前登録し、T（Pressure 中のスリップストリーム車間）と P（遅めに横へ出る）を実装（スイッチの裏）。確認は 2 回不合格（T2 は差し戻し）。§6.23 の全体見直し: 単独の列では前の車に抑えられるのは現実どおりで、ダイブを止めているのは衝突境界 v_X。§6.24: V と V2（攻撃中は限界まで攻める）は置いた状態のチェックで 10 回中 M 0 回、§6.23 の 2 回目の不合格で停止。V・V2 は差し戻し、T・P・M の場所空け・A はスイッチの裏に残す（レース未検証）。同じ車どうしでは、ブレーキで約 10 m を稼げない。§6.25-6.26: Fable 案 W（直線の勢いを使う）を承認。W1（v_X の衝突地点の付け直し）は効果あり・残す。W2・W3 は不合格で差し戻し。並走までは届くが M に約 1.7 m 足りず、前の車がターンインすると引く（6.20 どおり）。同じ性能の車どうしでは抜けない。§6.27-6.28: 車種の差と立ち上がりのミスは不合格で停止。§6.29: Pro/Am（ばらつきの行 4.5 %、ユーザー承認）を Fable が設計し Opus が承認。最初の確認（Stage 0、ブレーキの腕 0.35 対 0.75）で 2.0/2.5/3.0 s/周とも抜けず、事前登録どおり停止。3 s/周速くても抜けないので、原因は差の大きさではなく仕組み（ブレーキ区間の安全上限、頂点で押し戻される平行移動の攻撃ライン、ミラー条件での後退）。§6.30: 外から内側に置いた台本の確認で、ブレーキの腕 0.75 対 0.35 なら 10 回中 10 回 M に届き接触なしで抜けた（同じ腕の対照は 0 回）。足りないのは攻撃の仕組み（ブレーキ点の前にイン側へ移る I と、M を取れたら v_X を外す V）。I・V は凍結クレートの大きな実装なので作らずに停止。§6.31: ユーザー指示で I・V を作り、自然な決闘（Stage 0、Pro/Am のブレーキ差）で確認。抜けず M 0、2.5 s/周で中止後のスピン 1 回。I・V は差し戻して停止。§6.32: Fable の全体見直しで、根本原因は F1（P と遷移長の条件が両立せず、ブレーキ点の前に仕掛けられない）と F2（同じブレーキの腕では差が出ない）。台本の確認では、先に外へ出ていれば 14 m 後ろからでも M に届くが、一列から 3.5 s 前に引き出すと届かない（遷移 2.4 s と車間制御のため）。§6.33-6.34: 案 A（Fable 承認、ユーザーが (ii) を承知）。手順 1 の速い横移動は首振り試験で不合格（1.8・2.2 とも行き過ぎ）、2.5 のまま。S0 で M 0/10、手順 1 不合格。一列から出る間に in-path 上限で減速し、追いつけない。§6.35-6.48: 手順 1 は合格、手順 2 の手がかりは廃止、手順 3a は 3 回不合格で案 A は終了（§6.48）。§6.49-6.50 の切り分けでは 1 つの原因に絞れず（M は前の車のターンイン後にしか取れない）。次の方向はユーザー判断待ち。** 探索で目標に入ったら sim-session / sim-wasm に攻撃スイッチを付け、pkg を作り直し、デモ手順を報告（連携セッションの依頼）。
- [x] 受け入れの仕組み: 時間を測るテストはレースの後に単独で走らせる（8ac0906）。
- [ ] 今後の受け入れは案②（26 本: 6C 案 A の 25 本 + REG、C8 は短い 2 本）。実装は sim-speedup のセッション。
- [ ] ツール: `tools/accept-run.sh` の C8 が全体を `cmp` する（契約は最初のコール前だけ）。
- [ ] 残りの注記: B3（6B Open 8、ラッチの時間上限）、B5（N4、Hold cap の時間上限）は設計が要る。
- [ ] 次のフェーズはユーザーが決める。
- [ ] 6B の残りの注記（[結果の Open](docs/phase-6b-results.md)）: 薄いマージン 2 件、小さな残り、バイパス解除後の戻り、出口道路の並走ラッチ、期限とレース状態。

追い抜き v2（study §3）は 2026-11-14 に開始（[契約](docs/overtaking-v2.md)）。

## 別件（B2外）

- [x] 既知の欠陥: REJOIN が小さなはみ出しを長いコース外滞在に広げる（2026-11-04 記録）。REJOIN 修正の進入条件で解消（F-TOUCH 合格、mixed の car 22 は 27.3 s → 0.7 s）。

- [ ] Phase 7前提: グリップ不一致への頑健性（横剛性×0.8で30ケース中6件が僅差不合格、×0.6で右4–6m車線変更がコース外）。ドライバーのグリップ知覚とplannerの遷移長・速度のグリップ依存化が必要（docs/phase-5-overtaking.md 第3裁定）。

- [ ] sim-race BlueFlagAuthority: 停止車がS/F線上で4µm後退するとexact highwater規則（travel>=highwater）で恒久的に対象外になる（ADR-0011 S2でblue_flag_transportの実時間fixtureにtick1500再anchorを追加して回避）。Stage A凍結契約の再検討が必要（Opus）。

- 診断済み（7b1f4e7, e67998d, e18e67b）: Stage C窓外のteleport/wheel out/非収束はcar5の縁石上前輪lockによるヘアピン逸脱86sが原因、B2以前から。lock releaseで対処済み（逸脱消失、Stage Cの再実行はTASK-4-9）。world_to_trackはoff-track |κt|>1で固定点反復が2周期発散（damped Newton fallback候補、未実装）。

- [ ] Stage C窓外でteleport 117件・wheel out 18,790 car-tick・投影非収束多数（青旗非帰属）。上記ヘアピン非収束と合わせevidence-firstで調査。

- [ ] 青旗なしでもヘアピン（s≈3,300m、v≈17m/s）で車輪接地点のworld_to_trackが8反復で非収束（v2 fixture証拠）。sim-core ground/sim-trackの既存挙動。evidence-firstで別途調査。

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

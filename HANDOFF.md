# HANDOFF.md — 現在状態

更新: 2026-10-25。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: 6886799。文書自身のcommitは git log -1 で確認。

## 再開点

Phase4 / TASK-4-8。A旗判定とB1信号伝達は固定・実装済み。
B2退避はハイブリッド契約で凍結（ADR-0008）、B2-3とAmendment 2〜5まで実装済み。fixtures v1〜v7は4/11・1/11・4/11・8/11・8/11・9/11・10/11 PASS（いずれも未調整）でOpus裁定待ち。
[前向きC2収束の有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は全件照合・未改変再現まで完了。
2,897開始点×18構成×3位相×16候補 = 2,503,008候補。探索条件・閾値は不変。
元の開始点集合を保持し、サンプルには実際の補間stationと±1m-heading/frame/section/seam境界を含める。

1. ユーザー方針（2026-10-24 完成優先の中間案）→ [ADR-0008](DECISIONS.md)と[B2ハイブリッド契約](docs/phase-4-blue-flag-b2-hybrid.md): algebraは実行時R5B厳密、幾何は実行時sampled＋オフライン証明（D3 400,440）、閉ループは試験＋runtime monitor。B2-1/B2-2/B2-3実装済み（B2-3は245d9cb: `yielding.rs`の状態機械・速度cap・authority値const＋配線・monitor）。gate Tは各予測時刻でuncertainty。fixture v1は事前登録590c940、初回4 PASS / 7 FAIL → [結果](docs/phase-4-blue-flag-b2-fixture-results.md)（保持）。Amendment 2（閉速度≥0.5・time-to-contact・hold窓・速度域15m/s・return deadline・免除toggle計測）を448ea2dで実装、fixtures v2を事前登録e089303（warm-up25s）→1回実行: #11のみPASS、10 FAIL（episode開始0件。7件はhairpinのwheel投影未収束monitorで停止、flag-freeでも再現）→ [結果v2](docs/phase-4-blue-flag-b2-fixture-results-v2.md)。要点: time-to-contact条件とgate Tの不確実性は閉速度<約10m/sで両立しない。Amendment 3（trigger=Following範囲、s_r/s_dead、gate T縦reach ±t²）を cdae4d0 で実装し、fixtures v3（事前登録d0ca176、#8のみ再配置）を1回実行: #6/#8/#9/#11 PASS、#1/#2/#3/#4/#5/#7/#10 FAIL → [結果v3](docs/phase-4-blue-flag-b2-fixture-results-v3.md)。episodeは開始・完了したが、監視停止窓が閉じず（旗保持中はIdle＋cap解除に到達しない）完了後のhairpin投影非収束で6件停止、被追越車が並ばず#4/#5の場面に未到達。Amendment 4（速度cap=v_sep基準の絶対速度、停止窓=episode結論）を ea9a1ef で実装、fixtures v4（事前登録f58f6a5、#3/#4再配置）を1回実行: #1/#2/#4/#7/#8/#9/#10/#11 PASS、#3/#5/#6 FAIL → [結果v4](docs/phase-4-blue-flag-b2-fixture-results-v4.md)。窓内monitor違反0・接触0、capは効く（yielder 47→38.5 m/s）が、passerがFollowingでyielderを追従し続け（corridorは初tickのpasser t基準、passerは後で同じ走行線t≈−6へ）追い越しは#6/#3のみ。#3はhazardのAvoidance開始がHold内、#5はpasserが前に出ず、#6はGeometry deferral未観測。全PASSでないためStage C事前登録へ進まずOpus裁定待ち。調整・再試行はしない。Amendment 5（通過回廊=基準trajectory±(Σ半幅+1m)、target=外側最寄り+0.1m、gate T免除も同回廊）を c642e98 で実装し、fixtures v5（事前登録2caefa6、#3/#4/#5/#6はevent-relative trigger）を1回実行: #1/#2/#4/#5/#7/#9/#10/#11 PASS、#3/#6/#8 FAIL → [結果v5](docs/phase-4-blue-flag-b2-fixture-results-v5.md)。窓内monitor違反0・接触0。passerはHold中FreeAirのまま追い越し（#1/#2/#5/#6/#7/#8、v4はFollowing固着）。FAILはoutcomeのみ（#3 yielderにAvoidance不発、#6 NoSide/LowSpeedがGeometryより先、#8 Outwardがseam後でwrapせず）。Opus裁定待ち、調整・再試行なし。Amendment 6（fixture処置のみ）の fixtures v6（事前登録7b81b60、1回実行）: #1/#2/#4/#5/#6/#7/#9/#10/#11 PASS、#3/#8 FAIL → [結果v6](docs/phase-4-blue-flag-b2-fixture-results-v6.md)。窓内monitor違反0・接触0。#3はspecがhazardをtrajectory相対offsetで置いた結果（Outward開始30tick時q≈+0.5m）走行線付近(t −5.55)に出てyielder(t −1.5〜−2.6)のAvoidance不発、#8は配信は意図通りだがepisodeがseam手前約200mで完結。窓内最小limit clearance 1.13m(#3)〜2.7m。#3/#8はOpus裁定待ち、調整・再試行なし。 fixture v7（事前登録777660d、1回実行、[結果v7](docs/phase-4-blue-flag-b2-fixture-results-v7.md)）は10/11 PASS、#8のみFAIL（deferralがseamを跨ぎOutwardがseam後、wrap_crossed false）。最小limit clearance 1.24m。Opus裁定待ち、全PASSなら独立review→Stage C事前登録。 Opus独立reviewでblocking 1件（s_rでの無条件forced Returnが並走車へ横Returnし得る）→ Amendment 9を b3626c4 で実装（Return条件=縦overlapなし＋G/T、overlap中はoffset保持＋cap 0.60→0.50、HoldBeyondWindow計数、全ReturnでgateT settling、窓<L/2、overlap時0.80 cap）。fixtures v7 run 2（未改変、1回、[結果](docs/phase-4-blue-flag-b2-fixture-results-v7-run2.md)）: 10/11 PASS、#8のみFAIL（run 1と同原因）、窓内monitor違反0・接触0、最小clearance 1.21m、HoldBeyondWindow/SettlingUnavailable/interrupts_traffic全0。次: blocking finding 1の有界Opus再確認→Stage C事前登録。
2. 試験受け入れ項目はACCEPTED_BY_TEST (ADR-0008)と明記。no-signal bitwise・CRITICAL不変条件は維持。
3. 幾何の後に完全遅延traffic/coverage、到達可能不確実性、reservation/revalidation、有限hold/return、authority数値、B2閉ループ契約。Stage Cの長時間受け入れはさらに後。

## 証拠と限界

- [証拠manifest](docs/evidence/blue-flag-forward-settling/manifest.json)・[全件照合](docs/evidence/blue-flag-forward-settling/verification.json)・[再現一致](docs/evidence/blue-flag-forward-settling/replay.json)。2,503,008行/156,438探索を両runで照合、全6出力SHA256一致。raw/厳密証明表/first-completeはtarget/blue-flag-forward-settling。
- Fraction/Sturmで7,392種類の入力を厳密検証。候補単位で理想非逆転1,280,460、理想＋数値screen472,976、厳密ALGEBRA/全幾何証明0。uniform評価誤差enclosureの境界接触未解決と、実際の丸め多項式terminal逆転を区別。負勾配をepsilonでPASSにしない。
- [R5B証拠](docs/evidence/blue-flag-r5b/manifest.json)・独立Fraction照合PASS・未改変再現SHA256一致。R5B_PASS: profile 3,084/7,392、候補1,042,920/2,503,008（全て旧ideal非逆転に含まれ乖離0）、POLYGON_REJECT 1,460,088（うち旧ideal真237,540は位相0.75の保守的棄却）、JUMP/SPAN reject 0、全156,438探索に通過あり。評価器整合違反0。geometry証明ではない。
- 閉じた観測ではSCALAR_UNCERTIFIED / BODY_UNCERTIFIEDを全候補で保持。合成scalar/envelopeのinterval extensionはtest-only実装済み（asset未観測）、whole-footprint world_to_trackは未実装。全幾何証明は出せない。
- offset C2と基準/world経路C2を区別する。基準はC1、Planner合成曲率はworld曲線の微分幾何曲率そのものではない。終端5mプローブはpassing/hold policyではない。
- 棄却試行はtargetのroot-duplication-aborted/partition-abortedにNOT ACCEPTEDとして保存。元SHA256一致の拒否ソース・入力・途中rawを保持。[詳細とhash](docs/evidence/blue-flag-forward-settling/manifest.json)。
- 根重複P2・station演算順・prefix極値点の是正と回帰確認済み。探索条件は不変。詳細な修正履歴は結果文書/棄却証拠へ分離。
- requested gpt-6.1-sol / Medium。runtime実モデル/effort情報は非公開。実モデル確認済みSolレビューとは記録しない。
- driver observation release 86 PASS/ignored 6（scalar新規32＋body新規24 PASS、各ignored1）、sim-line/sim-track observation PASS。対象clippy warnings denied、fmt、diff check PASS。body合成: SCALAR_CERTIFIED相当の合成115候補で平均26ms/中央値6ms（asset未実行）。長時間ゲート未実行。

## 保持する境界

- production Driver/RNG/物理/順位/確定周回/wake/回避ゲートは変更しない。診断はcfg(test, observation)、Track accessorはopt-in read-only。
- sim-raceはsim-math/sim-trackのみへ依存。sim-raceとsim-coreの相互依存を追加しない。旗翻訳は配線層。
- [Blue Flag契約](docs/phase-4-blue-flag.md)、[初回観測](docs/phase-4-blue-flag-feasibility.md)、[前回判断](docs/phase-4-blue-flag-feasibility-judgment.md)。A/B1だけでTASK-4-8完了としない。
- [S-02](docs/phase-4-aero-wake-s02.md)のPASSは円形条件限定。旧Aoyama診断は未成立のまま保持。全車体/連続時間/実コース一般安全性は未証明。
- M-B/F-4-7-15は回避無効限定の既知制約・REJECTED。再オープン条件はTODO。M-C/M-Dは非再現・除外。
- TASK-05-1は2026-09-24後続判定で暫定受け入れ。M2/M5はPhase8。[証拠](docs/phase-0.5-results.md)。F1/F2/F4/バリア等はPhase4R。

## Git

開始時master、clean、origin/masterにahead119/behind698。fetchなし。push/mergeなし。
既存分岐をreset/rebaseしない。再開時git status --short --branchとgit log -3 --onelineを確認。
古いHANDOFF/TODO全文と設計/裁定履歴はGit ced4d8e以前に保存。現在状態へ再追記しない。

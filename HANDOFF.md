# HANDOFF.md — 現在状態

更新: 2026-10-28。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: a909097。文書自身のcommitは git log -1 で確認。

## 再開点

**Phase 4 完了（ACCEPTED WITH NOTE, ACCEPTED_BY_TEST, ADR-0008）。** Phase 5 は P5-1g＋Amendment 7、P5-2＋Amendment 1、車種差（ADR-0010）まで実装・検証済みで、fixture P5-2a/b/c は全てFAIL。**次は下記1の追い抜きスライスのOpus再設計提案（TODO の NEXT）**。

1. **ADR-0011 相互作用モデル（[docs/interaction-model.md](docs/interaction-model.md)）: ACCEPTED_BY_TEST（R1 criterion 4 の NO_EXPOSURE は note 付き）、独立監査 APPROVED WITH NOTES、監査修正 N1〜N5・N7 を実装・検証済み（コード 7d1d8e8）。** [検証結果](docs/interaction-model-results.md)（末尾）: workspace全PASS、単独走行digestはbitwise不変、5つのdigestを再凍結。B2 fixtures は v11（10/11、#5を再配置、#8は既知のfixture限界）で、v10は削除。R1/R2/混合60分は完全性・rear-end・bunching（centre）・デッドロック・Pressure条件（最小Pressure車間9.4〜12.1 m）すべてPASS、接触はスタート局面のみ、overtake 0、青旗は旗27〜34でOutward 0。
   **P5-A前提は完了（2175d5b）。P5-B（attack/alongside/complete/abort）は73b5392、Amendment 1（実現経路でgate G、制動点abort）は4c41554で実装。run 1・run 2とも fixture S-03/S-04（事前登録20fb7d9）とR1/R2/mixedがFAIL（stop rule到達、[結果](docs/phase-5-overtaking-results.md)末尾）。** run 2: 攻撃は始まる（S-03 12回、S-04 8回、R1/R2/mixed 24/40/61回）がAlongside 0・完走0・全Abort。トリガ時の中心車間30〜56 mで引き出し後も縮まらず、abort stationまでに半車身オーバーラップに届かない。レースでR1 criterion 1（攻撃外の被追い越し車がコース外）とmixed criteria 2〜4（21/22のヘアピン接触、攻撃phase外）が劣化、R2のみPASS。ワークスペース緑、solo bitwise、multi-car digest再凍結なし、B2 v11 10/11。**その後 ADR-0012（[予測ベース安全](docs/predictive-safety.md)）を承認・PB-1実装（4937420）。受け入れは事前登録項目すべてPASS、ただしPressure最小車間がR1/R2で縮まらず（10.9 m）、anomalyが通常の制動で約20万回成立する所見あり（[結果](docs/predictive-safety-results.md)）。**Amendment 1（予測窓W、19c89ec・項目5撤回）を実装・受け入れ実行済み（[結果](docs/predictive-safety-results.md)末尾）: 接触は全種0、最小Pressure車間 5.2〜5.6 m（従来10.9）、異常fixture PASS、grid_spawn/S-08 PASS。ただし異常latch は観測者tickの72〜77%（decel基準が83%）、B2 fixtures v12 は 8/11（#4/#5 は追従者が閉じず不開始、v11 は残置）、青旗は60分で0本。Amendment 2: 項目1（最小二乗減速度）は証拠ゲートで撤回、項目2（周回遅れにh_press、6d397d8）を実装。受け入れ（[結果](docs/predictive-safety-results.md)末尾）: 基準1〜3 PASS、rear-end 0、接触全種0、R1/R2/mixed digest不変（周回遅れなし・青旗0）、最小Pressure車間5.55/5.20/4.90 m、grid_spawn/S-08/anomaly fixture PASS。**B2 v12 run 2は5/11**（#1/#3/#4/#5/#7がNO_DELIVERY: passerが27〜37 mまで詰め、登録済みgap 40〜80 mを外れる）。v11残置。次は Opus 裁定（B2 delivery範囲・青旗露出）、その後PB-2（攻撃機構復元・run 3）。定数は調整しない。**
2. note: 青旗は B2 fixtures と Stage C で受け入れ済み。24台R1ではNO_EXPOSURE（PasserNotClosing支配、旗31・開始0）。時間ベースtrigger（`yielding.rs`）は将来案、authority値は事前登録のため未適用。
3. Phase 5 材料: drop-off候補はヘアピンs≈3280に集中、overtake 0、car22→21 ヘアピン出口は centre gap 約9-15m / 約13m/s（S3時点）。スタート局面の接触ticksは側方クリアランスで344/273/278 tick→0になった。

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

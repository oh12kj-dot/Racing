# HANDOFF.md — 現在状態

更新: 2026-10-26。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: 6886799。文書自身のcommitは git log -1 で確認。

## 再開点

**Phase 4 完了（ACCEPTED WITH NOTE, ACCEPTED_BY_TEST, ADR-0008）。** Phase 5 は P5-1g＋Amendment 7、P5-2＋Amendment 1 まで実装・検証済み。fixture P5-2a・P5-2b・P5-2c は全てFAIL。**次は混合24台ヘアピン接触のOpus裁定（TODO の NEXT）、その後に独立Opus audit**。

1. **横制御再設計（Amendment 2、bb19dd0）＋F-1 lead減速・Commit span gate（8941d41）はcommit済み**（[結果](docs/lateral-controller-redesign-results.md) §10）。hash再凍結済み・workspace 657 PASS。R1/R2は基準1〜4 PASS、混合24台は基準2のみFAIL: ヘアピン（tick 60239、car 16-17、s 3292、depth 0.028 m）の後追い接触。**原因診断済み（修正なし）**: Pressure/Setupの0.46 s車間followerがleadと同地点・同減速度で0.4 s遅れて制動、車間27.4→4.7 m。`c_corner t_corner`=21.6 mの追加車間は`engagement.rs:1720`の`leads_to_pass_straight`ゲートと`corner_run`の開始位置（制動後）で要求されない。B2 fixtures v9は9/11 PASS（#3 hazard配置、#8 seam delivery が未達、[v9結果](docs/phase-4-blue-flag-b2-fixture-results-v9.md)）。**次は Opus 裁定（TODO の NEXT）→ 実装・再受け入れ → 独立Opus audit**。S-08はN-2停止（参照木も同じ）、P5-2c run 2はP1のみFAIL。
   前: 車種差（ADR-0010、実装b0a6d68、[結果](docs/phase-5-car-variation-results.md)）: spec gt_proto_b/c/d と World のspec別走行計画。fixture P5-2a/2b/2c は FAIL（[P5-2b結果](docs/phase-5-p5-2b-results.md)）。
2. note: 判定4 R1 は NO_EXPOSURE（旗0、周回遅れなし）。青旗は B2 fixtures と Stage C で受け入れ済み。周回遅れが発生するようになったら Stage C を再実行。
3. Phase 5 材料: drop-off候補148/161（ヘアピンs≈3280に集中）、overtake 0、car22→21 ヘアピン出口は centre gap 約9-15m / 約13m/s。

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

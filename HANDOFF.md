# HANDOFF.md — 現在状態

更新: 2026-10-26。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: 6886799。文書自身のcommitは git log -1 で確認。

## 再開点

**Phase 4 完了（ACCEPTED WITH NOTE, ACCEPTED_BY_TEST, ADR-0008）。** Phase 5 は P5-1g＋Amendment 7、P5-2＋Amendment 1 まで実装・検証済み。**fixture P5-2a・P5-2b・P5-2c は全てFAIL。次は Opus の裁定（braking-zone pass 提案）**（[P5-2b結果](docs/phase-5-p5-2b-results.md)、TODO の NEXT）。

1. 車種差（ADR-0010、実装b0a6d68、[結果](docs/phase-5-car-variation-results.md)）: spec gt_proto_b/c/d と World のspec別走行計画を実装。単一specの既存digestは全て不変。混合24台60分（seed 0x4900_0001）は基準1・2 PASS・追い抜き0・Commit 0。**fixture P5-2c（attacker B pace1 / lead C pace0、事前登録1f4155e）はCommit 0回でFAIL（P1/P2）**: spec差はあるが攻撃車は自車free-air比0.935で走りtow外のまま。次はOpusの裁定と次スライス（braking-zone pass）。
   前: Phase 5 P5-2 Amendment 1（実装3f94120、fixture事前登録39e3041、[結果](docs/phase-5-p5-2b-results.md)）: 2台fixtureはCommit 0回でFAIL（P1/P2、P3〜P6はPASS）。評価13249 tickの96.8%がtow外（gap>g_close+5m）、gain不足226、距離不足203。攻撃車は直線で自車free-air速度の0.943でleadに離され、直線ではtowを保てない。24台R1/R2もCommit 0（tow外98.1%）、overtake 0、接触はstart-phaseのみ。gate Tのlead専用margin・前倒しabort stationは実走で未発動（単体テストのみ）。再凍結: task4_4 (b) 0x8239a4f7919a7db3、R1 0x22ad887f9d5015b2 / R2 0xa001cf04f9e6cb7a。2回目の不合格のため、amendせずOpus再設計提案を待つ。
   前（P5-2a, 実装9f7f57c, [結果](docs/phase-5-p5-2a-results.md)）: 2台fixtureCommit 0回、R1/R2はCommit 66/67で全てabort（Commitはtow外の約34 mで一過性closingによる）。
   前: Phase 5: P5-1g（実装b5039dc、[結果](docs/phase-5-p5-1g-results.md)）は gap述語PASS・P3のみFAIL（Opusが事前登録の読みでFAIL確定、直線の脱出速度欠損はP5-2へ）。Amendment 7（実装 f9ef608 周回遅れ除外 / e64fe9d world_to_track Newton fallback、[結果](docs/phase-5-amendment-7-results.md)）: 周回遅れ相手にはEngagementしない（観測 `laps_completed`＋`World::set_lap_credit`）でB2 fixtures v5–v7 #4がPASS復帰、`world_to_track` は未収束時のみdamped Newton（収束済みbitwise不変）。TASK-4-9 R1/R2最終コード: rear-end 0、criterion 3（centre）0、overtake 0、Pressure最小中心車間4.14/3.66mは横offset 4.6〜5.3m・clearance 1.4〜1.7mで重なりなし（blocking 0）。再凍結: task4_4 (a) 0x95f230247865c568 / (b) 0x86072814de767b47 / (c) 0x584b9010c234f1be、B2 fixture 11 v1 0x2ac1702d75660de0 / v2–v7 0x82d473146badbe1b、R1 0x14a68666975649cd / R2 0x4ca28e6b5f97c22d。
   旧: TASK-4-9（[結果](docs/phase-4-task-4-9-results.md)）は判定1/2/5/6 PASS、判定3は補正定義（centre gap < MIN_GAP_M が1.0s超）で R1・R2とも0違反。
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

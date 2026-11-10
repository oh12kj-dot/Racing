# HANDOFF.md — 現在状態

更新: 2026-11-11。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: 9e7ad6b。文書自身のcommitは git log -1 で確認。

## 再開点

**Phase 4 完了。Phase 5 追い抜きは保留（攻撃 commit は既定で停止）。Phase 6A（タイヤ＋燃料）に着手する。契約: [docs/phase-6-tyres-fuel.md](docs/phase-6-tyres-fuel.md)（ADR-0013、Opus APPROVED WITH NOTES）。**

- 完了（2026-11-03）
  - S-13b の時間基準: ADR-0012 fixture と同じく知覚遅れ 15 tick を差し引く定義に修正（18a9ff6）。21 tick = 15 + 6 で、ADR-0012 の受け入れ値と同じ。安全コードの変更なし。
  - 攻撃 commit の一時停止: `World::set_attack_commits_enabled`、**既定 false**（1c01bd5）。Assess/Pressure・場所を空ける義務・REJOIN・安全層は残す。GT fixture（`phase5_p5b_fixtures.rs`）は true。workspace 全 PASS、golden はビット同一。24台 R1/R2/mixed は基準1〜4すべて PASS（コース外 0、ペア外接触 0、追い抜き 0）。結果: `docs/phase-5-overtaking-results.md` 末尾。
  - Phase 6 契約と ADR-0013（8ab9b2b）。
- 停止による古い digest: TASK-4-9 R1/R2 の登録 digest は一致しない（実行も source hash でロック中）。分離の証拠（スイッチ on で旧 digest、off で新 digest）なしに再凍結しない。
- 既存の clippy エラー（今回の変更とは無関係）: `crates/sim-driver/src/predictive.rs:528`（引数が多すぎる）、`crates/sim-driver/src/attack/tests.rs:501`（boolean の簡略化）。
- **Phase 6A は ACCEPTED WITH NOTES（ユーザー判断 2026-11-04）。** 1人走行 fixture と R2 は合格。R1（32分以降に数台が繰り返しコース外、3台取り残し、143.8 C）と mixed（1台がコース外に 1355 s）は条件付きで、再調整しない。結果: `docs/phase-6a-fixtures-results-run2.md`。
- 既知の欠陥（TODO 別件）: REJOIN が数 cm のはみ出しを長いコース外滞在に広げる。今は直さない。
- **REJOIN 修正は ACCEPTED WITH NOTES（ユーザー判断 2026-11-05「確定して6Bへ」、S1 と F-DENSE の不合格を含めて確定）。** 最終コード 80ca278、Opus audit は APPROVED WITH NOTES。結果: `docs/rejoin-fix-results.md` 末尾、契約 §12。
  - レース（各 1 seed）: 取り残された車は旧 4台 → 0台、R1/R2/mixed とも全基準 PASS。Crawl と Beached は発動せず、砂利からの脱出は未実証。
  - 不合格のまま（ユーザー判断の対象。合格に書き換えない）: S1、F-DENSE（D1 姿勢から脱出なし、41 s で Beached）。
  - 緩めた基準: F-OFF の採点範囲（結果を見た後、35 s は FAIL、20 s は PASS）、Beached の `d_in` 条件（race 行）。F-EDGE は判定なし（配置が収束しない）。
  - §4: R2 は最初の進入の不一致（tick 133428）までハッシュ一致。TASK-4-9 登録 run は古い source hash で実行不可、代替 probe の digest は旧と最終で一致。task4_4 (b) は通常テストで合格（以前の「一致しない見込み」は誤り）。
- **Phase 6B（ピット、DNF）は ACCEPTED WITH NOTES（ユーザー判断 2026-11-06「注記付きで受け入れ」、独立 Opus audit は APPROVED WITH NOTES）。** 現行契約 [docs/phase-6b-pit-procedure.md](docs/phase-6b-pit-procedure.md)（[docs/phase-6b-pits.md](docs/phase-6b-pits.md) の一部を置換）、結果 [docs/phase-6b-results.md](docs/phase-6b-results.md)。コード c0b9348。
  - 312 ストップ全部 Served on mark、ピット接触 0、速度超過 0、全ボックス掃引合格、`0x6B0E_0021` の退場 0、C8、F4、perf 1.013 合格。
  - c0b9348 の run 3 では T8 の基準 2 が不合格（追突 5 tick、双方走行継続）。記録はそのまま。下の修正後は合格。
  - **監査の重い注記 3 件を修正（ユーザー「3件を修正」、契約 §16、コード e631065、未 push）。ユーザーが受け入れ（2026-11-06「受け入れる」）。** run 5: ワークスペース 826 合格、基準 187 行全合格、T8 の基準 2 合格、360 ストップのプール全 0、C8、F4、perf 0.993。監査と再確認は APPROVED WITH NOTES。緩めた基準なし。効果をレースで確認できたのは §16.1 だけ。§16.2、§16.3 はフィクスチャのみ。アプリ未確認。
  - 残りの注記は結果文書の Open。新規は、バイパス解除後の戻りが相手を確認しない（未再現）、出口道路で並走する車のラッチに時間の上限がない、期限がレース状態を見ない。ピットはまだテスト配線のみで `sim-ffi` / `sim-wasm` に届いていない。
- **Phase 6C（戦略）は未受け入れ（2026-11-07、3回の受け入れがすべて不合格）。** 契約 [docs/phase-6c-strategy.md](docs/phase-6c-strategy.md) §10-12、Hold の契約 [docs/phase-6c-hold-bound.md](docs/phase-6c-hold-bound.md)、結果 [docs/phase-6c-results.md](docs/phase-6c-results.md)。コード 40aa46e、3回目の固定 cd92b35。未 push。
  - 修正済み: Hold の速度上限を30 sで解除、ウィンドウを過ぎた Hold のオフセットを狭める（凍結クレート、Opus ゲート）、75 C未満で Push しない、`first_window_lap`、最終コールの前に必ず判断。6B の17レースの digest は run 5 と一致（基準値は動いていない）。
  - ユーザー判断の緩和（ラベル付き）: 基準4は率、「得になるか」は「小さな優位、未証明」。3回目は両方合格（+0.257、se 0.156）。速いことは示していない。
  - 3回目の不合格: 基準11（10 all、多重接触1件）、基準12（6 even）、基準2（12 odd）、合流接触 5/36（上限3、対照も 2/12）、接触回数 33 対 9（24行が1件の多重接触）。
- **6C の受け入れは6回、すべて不合格（各回の基準で）。** 4回目は「得になるか」+0.181 だけが不合格。5回目は、2台が並んでウィンドウを過ぎて Hold した事故1件（Hold 契約 §10-11 で修正、f587e3d。6B の17本中16本の digest は不変で、T9 は動いたが合格、ラベル付きで再凍結）。
  - 6回目（f587e3d、シード `0x6C0A_0051..5C`、証拠 `docs/evidence/phase-6c/run6/`）の不合格行は次のとおり。288ストップのプール、ハード基準、perf 0.954 は合格。5回目の事故の型は再発していない。
    - 60 s 超の1件（8 all）
    - 基準 2/11/12 のペア比較（2 対 0）
    - 基準 4 の比較（4 対 1）
    - ピーク > 8 m（8 対 1）
    - 接触インシデント（22 対 9）
    - 「得になるか」（+0.028）
  - 原因（再生で確認、strategy §16）: 戦略側の接触22件中14件は 4 all・6 all・8 all の3レースに集中している。3件とも、ライン上を来た後続車が、ラインのすぐ脇にいる遅い車を接触の 5-15 m 手前まで「進路外」と判定していた。`PathCtx::relation`（`crates/sim-driver/src/interaction.rs`）は、相手の**現在の**ステーションと**現在の** t で比べる。そのため、ラインが 3-7 m 動く区間で判定が遅れる。全アームに効き、戦略アームは遅い車（アウトラップ、Hold、Save）が多いぶん目立つ。
  - 試した修正は反証され、元に戻した（差分は `run6/path-predictor-m1m2-refuted.diff`）。M1（自車が追いつく地点で比べる）+ M2（ライン上の自車はラインに沿うと予測）。
    - M1+M2: blue-flag fixture 5 が不合格（パサーが、譲る車を抜かずに追従する）。
    - M2 だけ: fixture 7 が不合格（ホイールがリミット外）。
  - コードは f587e3d のまま。
- **次の作業**: Opus の設計見直し。M1 と組にする「相手車の横予測」を決める。
  - 満たすべき条件: ラインからのオフセットを保つ車（fixture 5）と、ラインが動く中でオフセットに遅れる車・t を保つ車（3件の再生）の両方を正しく扱う。
  - 候補: (a) ライン相対オフセットと実測 `t_dot` の混合、(b) 相手は旧ステーションのまま、横マージンを接近時間に応じて広げる。
  - 確認: fixture 5/7、3件の再生（`target/replay6c6/` の方法、`PB2_TRACE`）、6B の17本、新シード `0x6C0A_0061..6C` で7回目。
  - 「得になるか」の行だけが落ちた場合は再実行せず、ユーザーへ戻す（合意済み）。
- レース受け入れ runner: `crates/sim-core/tests/pb2_acceptance.rs`（実行方法は study §5、約 24 分）。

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

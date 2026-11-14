# HANDOFF.md — 現在状態

更新: 2026-11-14。作業場所: C:\AI\App_Dev\Racing。
更新開始HEAD: 12e4b32。文書自身のcommitは git log -1 で確認。

## 再開点

**追い抜き v2 開始（2026-11-14、契約 [docs/overtaking-v2.md](docs/overtaking-v2.md)）。** 予測器 N1/N2 は裁定 A で修正済み（f4838a3）。**9 回目の受け入れは ACCEPTED WITH NOTES（ユーザー判断 2026-11-14）**: レースの全行が合格。ワークスペースの行は、レーシングライン生成の時間テスト 2 件がレース中の負荷で不合格のまま、ユーザーが受け入れた（空いた状態の再実行は 886 合格・0 不合格。受け入れの仕組みは 8ac0906 で修正、時間テストはレースのあとに単独）。追い抜き v2 は段階 1-4 が探索で目標（1 レース 4-40 回）に届かず。ユーザー判断 (b)（2026-11-14）: 目標は保ち、ペースの逆転を生む原因を足す。計画は Fable 設計の段階 0-5（契約 §6.12）。 2026-11-14 現在: §6.15-6.16 の S4/S5/R2 は探索で不合格、§6.17 の案 (c) も ledger の関門（§6.18）で棄却。すべて攻撃スイッチの裏で、標準レースはビット同一。ledger はハーネスの `PB2_LEDGER=1`。§6.19: 真後ろ 2.5 m に置いても Q 0/10（`overtaking_placed.rs`）。ユーザーが (a) を指示。§6.21-6.23: T・P は入った（スイッチの裏）。§6.26-6.29: W1 を残す。車種の差・立ち上がりのミス・Pro/Am（3 s/周差でも抜けない）すべて不合格で停止。§6.30: 台本でイン側に置くと Pro/Am のブレーキ差で 10/10 抜ける（`scripted_inside_dive`）。§6.31: I・V を作ったが自然な決闘で抜けず（M 0、スピン 1 回）、差し戻して停止。 §6.32: 根本原因 F1（ブレーキ点前に commit できない）・F2（同等ブレーキでは不可）。台本で確認済み、次は凍結クレートなので停止。 §6.33-6.42（2026-11-15、Fable が設計権限）: 案 A の手順 1 は R2（実際の Pressure から引き出す）で合格（M 9/10/10、早い M の後の接触 0）。P（予測で in-path にしない）はスイッチの裏に入っているが、合格の理由ではない。手順 2 の技量の手がかりは 2 回不合格で廃止（§6.42）。**次は手順 3**: SU（Pressure・重いブレーキ区間・中心差 21 m 以下・イン側・3.5 v 以内で引き出す commit）、V（M 予測で v_X を外す。6.33 の Mirror 予測）、TI（s_d=3260 で M がなければ中止、ABORT_DROP_TURN_IN 3 m/s）、A（既存）、テスト用フック `force_setup_attack_for_tests`。確認 3a は `overtaking_placed.rs` の R2（`SCRIPT_LIVE=1 SCRIPT_SWITCH_ON=1 SCRIPT_STEADY=1 SCRIPT_INLINE=1 SCRIPT_SPAWN_AT_TRIGGER=1 SCRIPT_T_BEFORE=… SCRIPT_GAP=10`）に hook を使う形で、§6.42 の表どおり。ユーザーの未決: C1 の接触 0 の条件を手順 3 に移すこと。ハーネス: `PLACED_SPECS`、`STAGE0_PMISTAKE`。ハーネス: `overtaking_placed.rs`（`PLACED_TRACE=delta:k`）、Stage 0 の `STAGE0_DELTA` と `BZ` 行。
- 入っているもの（攻撃は既定でオフ、標準レースはビット不変、test-fast 887/0）: C1・R1（776821c、2 台 fixture S-04 が初めて合格）、プレッシャー下のミス（専用スイッチ、既定オフ）、S2（異常検知で遅いドライバーのコーナー前ブレーキを異常としない、攻撃スイッチの裏）。
- 段階 0（`crates/sim-core/tests/overtaking_stage0.rs`、§6.13）: 追い抜ける最小のペース差は約 2.5 s/周。原因候補だった dirty air・confidence・§18・予測窓・反応時間はどれも主因でない（診断で確認、差し戻し）。**後続は 1.5 s 以内にいる間、ソロのラップに対してちょうど自分の差の分だけ失う**（ブレーキ区間と直線）。その tick は v_safe も車間制御も効いていない。次はそれを決めている制限を 1 回のログで特定する（§6.13 末尾）。
- この会話は長くなったので、新しい文脈で §6.13 末尾の判別から再開すること。

- **裁定 A（N1/N2）**: `PathCtx::relation` で、自車の車体と今横に重なる車（投影半幅の和、マージンなし）は距離によらず速度の制約。先行車（lead）の定義は変えない。再生で R2 car 22・T12 car 6 が真前の車を外したまま全開にしていたのが原因と確認。R2・T12 は全基準合格。再凍結 3 件（fixture 11 flag-free 0x7c6e1ec346ba7172、blue_flag_transport 0xe5deb2a0ba5efafd、task4_4 (b) 0x6e780c1041b740cd）。N2 の局所傾き自体は未変更（今重なっている車には効かない）。
- **追い抜きの探索**: 現行の攻撃機械も B1（v_X なし、Pressure 車間で commit）も 1 レースの追い抜き 0（B1 は棄却・差し戻し）。平行移動した攻撃ラインでは並べない。次はイン側ライン（遅いブレーキ・タイトなエイペックス・遅い立ち上がり）とターンインでの場所の権利。基準値: 1 レースあたりの追い抜き 戦略 0.33、対照 0.17。
- 試験用スイッチ: `PB2_ATTACK=1`（攻撃 commit を有効）、`PB2_EXPLORE_TAG`。追い抜き検出はピット手続き中の車を除外。

（以下は 2026-11-13 までの状態）Phase 4 完了、Phase 5 追い抜きは保留（攻撃 commit は既定で停止）、6A/6B/6C は ACCEPTED WITH NOTES。

- **Phase 6D の状態**（契約 [docs/phase-6d-viewer-wiring.md](docs/phase-6d-viewer-wiring.md)）
  - できたこと: `crates/sim-session`（`RaceSession`、pb2 runner のレース組み立ての写し、読み出し専用の `CarStatus` / 表示順 / ピット幾何）、`sim-ffi` ABI 版 2（`SimRace`、`sim_race_*`）、`sim-wasm` の `WasmRace`。Engineering View が既定でこのレースを描く: タイミングタワー（順位、差、タイヤ、ストップ回数、ペース、BOX/PIT/STOP/OUT/DNF）、ピットレーン、退場車、再生操作（一時停止、±1 分、ピットウィンドウへ、次のピットストップへ、X 分へ、計算の先端へ、タイムライン、`+`/`-`）。
  - 計算は Web Worker が開いた時から先行し、画面は記録を再生する（§7）。ブラウザ内マルチスレッド（§8: `StepPool::with_spawner`、`pkg-mt`、`tools/build-wasm-mt.sh`、`tools/serve_view.py`、使えなければ 1 スレッド）。**ページを開いてから 25 分地点まで約 80 秒**（15 スレッド 81.8 s、8 スレッド 99 s）。
  - 起動: `.claude/launch.json` の `engineering-view`（port 8080、`tools/serve_view.py`）、<http://localhost:8080/view-engineering/>。
  - 確認: runner と session の digest 一致（`pb2_session_equivalence`、0xe464f34bb119e614）、ブラウザ内で移動・スレッド有無に依らず同じビット（tick 96000 で 7f2507d14c69dc34）、test-fast 881 合格、アプリでピットストップの流れを確認。
  - **未確認: リタイア車（DNF）の表示は画面で見ていない。** 60 分レース 20 本（arm All 0x6D0A0001-0C、arm None 0x6D0B0001-08、example `scan_dnf`）でリタイア 0 件。
  - 写しの配線（sim-session）とテストの配線（tests/phase6b、blue_flag_stage_c、runner）は二重。どちらかを変えたら等価テストを通す。UE は C++ アダプタ未着手（`sim_race_*` は使える）。
- **案 B 実施済み（2026-11-13、06c4610、[詳細](docs/phase-6d-native-wasm-bits.md)）**: `sim_math::DetMath`（libm =0.2.16）、267 か所、`clippy.toml` の disallowed-methods で漏れ 0。**ネイティブと WASM が同じビット**（tick 0/3600/96000）。速度は 1 スレッド −1.2 %。digest 固定 10 個を再凍結（表は詳細文書）。新しい数学関数は必ず `DetMath` を使う。
- **注記の消化（2026-11-13）**: (a) 挙動を変えないもの 743f25a（N7、N8、doc、`psi_true`、停止リタイアの記録）。(b) B1 `released_tick`、B2 レース停止中は期限を数えない（851f9f0）、B4 N5 狭め幅 0.15 m（ff9e4cb）。B3（6B Open 8）、B5（N4）は設計が要るので未着手。
- **8 回目の受け入れ（案 B + B1/B2/B4 の再受け入れ、strategy §20、2941648）は ACCEPTED WITH NOTES（ユーザー判断 2026-11-13）**。不合格の 2 行は不合格のまま、ユーザーが受け入れた:
  - 6B R2 の基準 4: ヘアピン手前の追突 0.097 m。前の車を「前の車」と見るのが約 12 tick 遅れた（N1/N2 系）。
  - 6B T12 の基準 4: アウトラップ車の真後ろで約 2.4 s、かすり接触 7 回（最大 0.019 m）。同じ系統 × アウトラップ（6B Open 13）。ff9e4cb の T12 は以前の合格版とビット同一・接触 0 → 案 B の新しいビットで表に出たもの。
  - ほかは全部合格（6B 16 本、6C 25 本と 6C プール全行、6B プール、workspace 885、fixtures、perf 0.996）。C8 は契約の定義（最初のコール前は一致）で合格。証拠 `docs/evidence/phase-6c/run8/`。
- **今後の受け入れの形（ユーザー判断 2026-11-13）: 見直し案の案②、26 本（6C 案 A の 25 本 + REG）、C8 は短い 2 本で見る。実装は sim-speedup のセッション。**
- Open: N1/N2 は裁定 A で修正（上）。B3、B5、そのほかの重い注記は未着手。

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
  - 残りの注記は結果文書の Open。新規は、バイパス解除後の戻りが相手を確認しない（未再現）、出口道路で並走する車のラッチに時間の上限がない、期限がレース状態を見ない。ピットの表示は Phase 6D で配線済み。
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
  - 第17節（全体の見直し、Opus）で予測器を一つのモデルにした。M1（出会う地点で比べる）+ M2（自車は計画に沿う）+ M3（相手車はレーシングラインに沿い、ラインからのずれは実測の率で外挿。上限は「オフセットを保つ」と「t を保つ」の間に ±1 m）。`PathCtx` に `line_t` を追加。
    - 確認1-4は合格。fixture 5/7 は合格。ワークスペースは digest 固定を3件、ラベル付きで再凍結して合格（fixture 11、`blue_flag_transport`、`task4_4_inactivity` (b)）。3件の再生では接触が 16 件から 1 件に減り、最初の接触はすべて消えた。証拠は `docs/evidence/phase-6c/predictor-m3/`。
    - **確認5が不合格**: 6B の T10 が基準4で落ちた（車9-18、tick 102919、深さ 0.017 m のかすり接触1件）。他の17本は全基準合格。digest は全部動いた。C8 は合格。
    - T10 の原因（診断出力付きの再生で確認。診断は外した）: M3 は車18 を正しく「進路外」と判定している。しかし Avoidance の進入条件の「現在の横重なり」（`entry_qualifies`、マージン 0.3 m）が、26 m 前を 2.43 m 横にいる車で成立した。車9 はカーブで制動し、ラインから 1.5 m 外へ流れて接触した。「Avoidance の横目標が相手側へ寄せた」という仮説は反証済み（その場面の横目標は None）。
  - コードは §17・§17.1・§18 の変更が入った状態。7回目は §19 で固定済み。
- §17.1（Opus）: 「現在の横重なり」は、0.5 s 以内に届く車（バンパー間隔 ≤ 0.5 s × 接近速度）にだけ効かせる。確認1-4は合格（sim-driver 343、ワークスペース 860、再生の接触は合計1件）。T10 は合格になった。
- **確認5が再び不合格**: 6A R2（6B セットの pits-off R2）が基準 11/12/4 で落ちた。ヘアピン手前（s 3150-3285）の縦の連鎖制動が原因。車13 が前の車12 に対して緊急制動しているのに、「異常」と判定されて v_S が効くのが遅い。後続の車14（59 m/s）が減速しきれず接触し、そのあとコース外へ出た。横の予測器とは関係なく、この区間の接触は過去の evidence にも100件以上ある（strategy §17 末尾）。
- **6A R2 は (B) で解決（§18）**: 前車の観測減速を 0.1 s 平均で持ち、Normal モードの予測で 1 s 続ける。6B の18本は全基準合格。7回目（§19、e415407）は基準4の対（戦略 3、対照 0、上限 +2）だけが不合格で、ほかはすべて合格（得になるか +0.347、se 0.145）。原因は欠陥ではなく露出と読む：戦略側の青旗は 417、対照は 132。**ユーザーが注記付きで受け入れた（2026-11-13、ACCEPTED WITH NOTES、独立監査の前）**。不合格の行は不合格のまま。過去6回の判定は変えない。独立 Opus 監査は **APPROVED WITH NOTES**（ブロッキングなし。注記は results の Open 8-14。12 all の未帰属の事故 N6 と、Hold cap の時間上限 N4 を含む）。**次のフェーズはユーザー判断待ち**。今後の受け入れは案 A（`docs/acceptance-design-a.md`、`tools/accept-run.sh DESIGN=A`）。Open: 基準4を青旗1本あたりで比べる案（使う前にユーザーへ）。
  - 「得になるか」の行だけが落ちた場合は再実行せず、ユーザーへ戻す（合意済み）。
- **基準案 P1 はユーザーが採用（2026-11-13）**: [strategy Proposal P1](docs/phase-6c-strategy.md)。7回目から、結果を見たあとに選んだ緩和としてラベル付きで適用（§19）。モデル上、正しいコードが行を全部通る確率は 42 % → 65 %、2倍の悪いコードを見逃す確率は 4.7 % → 8.6 %。過去6回の判定はどれも変わらない。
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

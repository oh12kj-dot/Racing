# 段階 3c の指摘（crates/sim-core/tests と crates/sim-session/examples）

対象コミット: abd3c6a0（クラウドのクローン /home/user/audit/repo）。読むだけ。cargo は回していない（grep と目視のみ）。

### [HIGH] 製品セッションのストール退場が受け入れ runner と違う（3600 tick と 7200 tick）（ID: A3-3c-01）
- 場所: crates/sim-session/src/lib.rs:208-209, 234 ／ crates/sim-core/tests/pb2_scratch/runner.rs:101-113
- 該当箇所:
  - session `/// \`pb2_scratch/runner.rs::race_config\`, with the race length ...` → `retire_stall_ticks: 3600,`
  - runner `// It must not fire before the gravel law's own end ... At 60 s the fallback retired two cars tangled in a gravel trap first, which froze them without a Beached record` → `retire_stall_ticks: 7200,`
- 何が問題か: セッション（UE/FFI/WASM が使う製品の配線）は「runner の race_config の写し」と書いてあるのに、ストール退場の閾値が 60 s のまま。runner は 2026-11-21（34d1f591）に「砂利で絡んだ 2 台が Beached 記録なしで 60 s で退場させられた」不具合を直すため 120 s に変えたが、セッション（2026-11-13 の c9a6299d で作成）は追随していない。
- 根拠: git log -L で runner 111 行は 34d1f591（11-21）、session 234 行は c9a6299d（11-13）以来変わっていない。両者を比べる唯一の試験 `pb2_session_equivalence`（pb2_acceptance.rs:1796）は `#[ignore]` で、しかも 1 種（0x6C0A_0051）1900 s の既定経路だけなので、その種でストール退場が起きなければ差は出ない（docs/overtaking-v3-g2-result.md では 11-21 以後も ok と記録）。
- 確度: 可能性高（値の食い違いは確実。製品レースで実際に 60〜120 s の間に退場が起きるかは要確認）
- 直し方の提案: セッションの `race_config` を runner と同じ 7200 にするか、意図して 3600 にしたなら session のコメントと runner 側の根拠を一致させる。両方の値を共通の定数（sim-session に置き、runner がそれを読む）にして写しをなくす。
- ビット一致への影響: 変わる（ストール退場が 60〜120 s に起きるレースだけ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（製品プリセット 5/8 周で退場タイミングが変わらないか）
- 修正の可否: 設計判断が要る（製品レースの結果が変わりうる。どちらの値が正しいか KJ の判断が要る）

### [HIGH] 製品配線と runner の一致を見る唯一の試験が #[ignore] で、しかも製品プリセットを通らない（ID: A3-3c-02）
- 場所: crates/sim-core/tests/pb2_acceptance.rs:1795-1876 ／ crates/sim-session/src/lib.rs:16-18 ／ .github/workflows/ci.yml:52-66
- 該当箇所:
  - `#[ignore = "Phase 6D: session wiring equals the pb2 runner (run once explicitly)"]` `fn pb2_session_equivalence()`
  - `let mut session = sim_session::RaceSession::new_with_overtaking(... std::env::var("PB2_FOUNDATION").as_deref() == Ok("1"), runner::attack_options_from_env(),)`
  - lib.rs `//! The copy is proven equal to the test runner by the ignored test ... Whenever either side changes, that test must pass again.`
- 何が問題か: 「写しの配線」が本物と同じであることの保証が、手で 15 分ほど回す ignore 試験 1 本だけ。CI の週次ジョブ（long-gates）もこの試験を名指ししていない。さらに比べるのは `new_with_overtaking`（Pb2Config::default 相当の旧経路）だけで、出荷する `Pb2Config::app` / `app_gt3` / `app_road`（real_grid・start_lanes・seeded_field・follow_gap・tow_look・team pit・brisk pit など）の経路は runner に対応物がなく比較されない。
- 根拠: ci.yml の long-gates は perf_budget と grid_spawn の 3 試験だけを名指し。セッション側には runner にない処理が既にある（lib.rs:1598-1607 `d.beached().is_some() || d.overturned_at_rest()` で退場、1583 `update_with_queue_wait`、1635-1641 `set_blue_flags` の失敗を握りつぶす、1648-1653 track hazards）。A3-3c-01 の値のずれも検出されなかった。
- 確度: 確実（ignore と CI の内容はファイルで確認。試験そのものは回していない）
- 直し方の提案: 短い版（例 PB2_TICKS 相当の 1〜2 分ぶん）を ignore なしで常時回す、または週次ジョブに `pb2_session_equivalence` を名指しで加える。製品プリセットについては、セッション自身のダイジェストを固定値で持つ回帰試験（sim-session/tests）を足す。
- ビット一致への影響: 変わらない（試験の追加だけ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない（ただし固定ダイジェストの記録は KJPC で回した値が要る）
- 修正の可否: 設計判断が要る（CI 時間の配分と、どのプリセットのダイジェストを固定するかの判断）

### [MEDIUM] 市販車プリセットの `flat_out_straights: false` が効いていない（矛盾するフラグ）（ID: A3-3c-03）
- 場所: crates/sim-session/src/lib.rs:885-887, 1225-1226, 954-956 ／ crates/sim-core/src/world.rs:1085-1091
- 該当箇所:
  - `// Drivers need road-tyre braking and turn-in margin instead of carrying the theoretical limit into every corner.` `flat_out_straights: false,`
  - `if let Some(ref specs) = road_specs { world.enable_overtaking_foundation(); ...`
  - world.rs `pub fn enable_overtaking_foundation(&mut self) { ... self.set_flat_out_straights_enabled(true); self.set_pit_return_check_enabled(true); }`
  - `if self.flat_out_straights { world.set_flat_out_straights_enabled(true); }`（false のときは何もしない）
- 何が問題か: 市販車フィールドは必ず `enable_overtaking_foundation()` を通り、そこで flat-out が true になる。`apply_world_settings` は true のときしか setter を呼ばないので、`app_road()` の `false` とコメントの意図は実行されない。同じ形で `pit_return_check: false`（pb2_current）も foundation 経路では効かない（runner も同じ動きなので比較は一致するが、フィールド名と doc が誤解を招く）。
- 根拠: 上の 3 か所の呼び出し順（1225 の foundation → 1279 付近の apply_world_settings）。ほかに `set_flat_out_straights_enabled(false)` を呼ぶ所はない（grep で world.rs 1386/1389/1635 と session 955 のみ）。
- 確度: 可能性高（コードの流れで確定。実際の挙動差は回していない）
- 直し方の提案: Pb2Config の bool を「true/false を必ず書く」形（`world.set_flat_out_straights_enabled(self.flat_out_straights)`）にするか、市販車で本当に切りたいなら foundation の後で明示的に false にする。切らないのが正しいなら app_road の行とコメントを消す。
- ビット一致への影響: 変わる（直して false を効かせると市販車レースが変わる。消すだけなら変わらない）
- 凍結クレート: 触れない
- KJPC での確認: 要る（市販車の走りを見て、どちらが意図か）
- 修正の可否: 設計判断が要る（市販車の走りが変わる。3b の担当範囲とも重なる）

### [MEDIUM] 事前登録のハッシュ照合は「毎回確かめる」と書いてあるが、どこからも呼ばれず、対象ファイルも消えている（ID: A3-3c-04）
- 場所: crates/sim-core/tests/pb2_scratch/identity.rs:6-8, 172-225, 234-257 ／ crates/sim-core/tests/blue_flag_stage_c/identity.rs:354, 376
- 該当箇所:
  - `//! The harness (a later commit, \`#[ignore]\`d long tests) checks these hashes before every run, so the runs are demonstrably made on the registered sources.`
  - `"crates/sim-core/tests/blue_flag_b2/wiring_v5.rs"`, `"crates/sim-core/tests/blue_flag_b2/spec_v7.rs"`, `"crates/sim-core/tests/blue_flag_b2_fixtures_v7.rs"`
  - `pub fn registered_hash_mismatches() -> Vec<String> {`
- 何が問題か: `registered_hash_mismatches` / `current_hash_listing` は 2 つの identity.rs のどちらでも定義だけで、`git grep` で呼び出し元が 0 件（`#![allow(dead_code)]` で警告も出ない）。doc は「毎回の実行前に照合する」と書くので、読む人は受け入れ実行が登録ソースで行われたと誤解する。FILE_HASHES の 3 ファイルは既にリポジトリに無い。
- 根拠: `git grep -n "registered_hash_mismatches\|current_hash_listing" -- crates` は定義行の 4 件のみ。`ls crates/sim-core/tests/blue_flag_b2/` に wiring_v5.rs・spec_v7.rs は無く、blue_flag_b2_fixtures_v7.rs も無い。
- 確度: 確実（grep と ls で確認）
- 直し方の提案: doc を「照合は今は行っていない（記録のため残す）」に直すか、使わない関数を消す。照合を本当に効かせるなら、受け入れの各 run の頭で呼び、失敗で止める（ただし今のソースでは必ず不一致になる）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（doc の訂正、または未使用関数の削除。テストコードだけで、ビルドで確かめられる）

### [MEDIUM] 基準 3（詰まり）の合格判定が登録時の「バンパー間 6 m」から「中心間 6 m」に変わり、実質バンパー間 1.3 m 程度まで緩んでいる（ID: A3-3c-05）
- 場所: crates/sim-core/tests/pb2_scratch/runner.rs:3716-3730 ／ crates/sim-core/tests/pb2_scratch/identity.rs:64-67 ／ crates/sim-core/tests/pb2_scratch/metrics.rs:367-370
- 該当箇所:
  - runner `name: "no unnatural bunching (centre gap)", pass: agg.centre_bunches.is_empty(),`
  - identity `/// Criterion 3: a Follow interval fails if its bumper gap stays below this for longer than \`BUNCHING_MAX_S\``
  - metrics `pub fn centre_below_min_gap(centre_gap_m: f64) -> bool { centre_gap_m < id::MIN_GAP_M }`
- 何が問題か: 事前登録（identity.rs）は「バンパー間の隙間が 6 m 未満で 1 s 超」を失格としているが、runner の合格判定は中心間 6 m 未満だけを見る。gt_proto_a は全長約 4.7 m なので、中心間 6 m はバンパー間で約 1.3 m。バンパー間の判定（agg.bunches）は報告に出るだけで合否に入らない。
- 根拠: runner 3719 の pass 式。metrics の単体テスト `a_bumper_violation_is_not_a_centre_violation_when_the_centre_gap_is_large`（バンパー 5 m は合格）が意図を示す。docs/phase-5-overtaking.md:379 などで「centre-gap predicate」に変えた経緯は文書化されているが、identity.rs の定義文は直っていない。
- 確度: 確実（コードで確認。変更は文書化された判断）
- 直し方の提案: identity.rs の定義文を今の判定（中心間）に合わせて書き直す。緩さが意図どおりかは、バンパー間の閾値を別に持つ（例 2 m）かどうかを決める。
- ビット一致への影響: 変わらない（判定だけ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（合格基準の値は受け入れの判断。doc の書き直しだけなら安全）

### [LOW] 単体テストの 2 つ目の配置が 1 つ目と同じで、コメントの場合を試していない（ID: A3-3c-06）
- 場所: crates/sim-core/tests/pb2_scratch/metrics.rs:1214, 1220-1223
- 該当箇所: `let beside = car(10.0, 1.9, Vec2::X);` … `// Offset by half a car length and a little sideways ...` `let beside_late = car(10.0, 1.9, Vec2::X);`
- 何が問題か: 「半車長ずらした」場合を試すはずの `beside_late` が `beside` と同じ座標で、同じ assert の繰り返しになっている。
- 根拠: 2 行の引数が完全に同じ。
- 確度: 確実
- 直し方の提案: x を 10.0 - 2.3 などに変えて、コメントの場合を実際に試す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（テストだけ。ただし新しい座標で assert が成り立つかはテスト実行で確かめる）

### [MEDIUM] 受け入れ runner に環境変数の診断スイッチが約 40 個、毎 tick 読む env も残る（つぎはぎ）（ID: A3-3c-07）
- 場所: crates/sim-core/tests/pb2_scratch/runner.rs:1703-1857, 2088-2112, 2568, 2641, 2711, 2747, 2805, 2331（例）
- 該当箇所:
  - `if let Ok(spec) = std::env::var("PB2_6B_DIAG") {`（tick ループ内）
  - `if std::env::var("PB2_PHASELOG").as_deref() == Ok("1") {`（tick ループ内）
  - `if std::env::var("PB2_BIND_ALL").is_err() && !(250.0..=1010.0).contains(&e.coord.s) {`（車ごと・tick ごと）
  - `d2_car: 16, d2_lo: 3879, d2_hi: 3999,`（Diag6a の決め打ち）、`"centre-gap detail of the Follow intervals of car 22 behind 21 with s in [3300, 3350]:"`
  - `if std::env::var("PB2_ABIL").as_deref() == Ok("1") { ... std::process::exit(0); }`
- 何が問題か: 受け入れの本体（4,600 行）に、過去の 1 回きりの調査（特定の車番・tick・s 区間の決め打ち）が観測器として積み重なっている。読み取りだけで結果は変えないが、PB2_PAIR・PB2_TRACE などは `x.parse().unwrap()` で不正値なら panic し、`PB2_ABIL` はテストプロセスごと exit(0) する（同じバイナリの他のテストも成功扱いで終わる）。tick ループ内で毎回 `std::env::var` を読むのは 11 万 tick × 数回の無駄。runner 内に `rank_order`（1523）と同じ並べ替えがもう 1 つ（ConsumableWatch::observe 1390-1398）ある。また 3828 行付近で `if let Some(p) = pit_wiring.as_ref()` が同じ条件の中に入れ子で重なり、3837-3838 に `let start = 0i64; let _ = start;` の死にコードがある。PB2_ABIL は 1878-1886。
- 根拠: 該当行。`std::process::exit(0)` は libtest の集計を飛ばす。
- 確度: 確実（コードで確認）
- 直し方の提案: 診断観測器を別モジュール（pb2_scratch/diag.rs）へ出し、env はループ前に 1 回読む。決め打ちの車番・区間は env の引数にするか消す。`PB2_ABIL` は exit をやめて panic か戻り値にする。重複の並べ替えは `rank_order` に寄せる。
- ビット一致への影響: 変わらない（観測だけ。ダイジェストは World の状態から作る）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（env の読み出しをループの外へ移す・重複関数の統合・死にコード削除はテストコードだけでビルド確認可。観測器の削除は設計判断）

### [MEDIUM] 6C の合否集計が runner の要約文（人向けの文章）を文字列で読み戻し、見つからなければ 0 として合格側に倒れる（ID: A3-3c-08）
- 場所: crates/sim-core/tests/pb2_acceptance.rs:1271-1278, 1380-1418
- 該当箇所:
  - `r.episodes = c6_num_after(l, "-- episodes ").unwrap_or(0.0);`
  - `r.rear_runs = c6_num_after(l, "(runs ").unwrap_or(0.0);`
  - `r.big = c6_num_after(l, "episodes with a peak > 8 m ").unwrap_or(0.0);`
  - `r.bf_contact_ticks = c6_num_after(l, "attributable contact ticks ").unwrap_or(0.0);`
- 何が問題か: 基準 2（追突）・4（青旗接触）・11・12 の数を、runner が書いた summary.txt の `detail` 文から部分文字列で拾っている。runner 側の文言を少し変えるだけで数が 0 になり、「at-fault contacts」「peak > 8 m」などのプール判定が黙って合格する。構造化した値（runner は .abr や .pitrow を別に書いている）を使っていない。
- 根拠: 今の runner の文言（runner.rs:3711-3713 `"rear-end contact ticks outside the excluded windows {} (runs {}); ..."`、3596-3601、3687-3690）とは一致するので現時点では動くが、照合する試験は無い。
- 確度: 可能性高（今は一致。将来の文言変更で壊れる筋）
- 直し方の提案: runner の `Criterion` に数値フィールドを持たせ、`.abr` と同じ key=value 形式で書き出して読む。少なくとも `unwrap_or(0.0)` を `expect` にして、見つからなければ失敗させる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（ただし過去の記録ファイルを読み直す場合は形式が変わる）
- 修正の可否: 安全に直せる（`unwrap_or(0.0)` を `expect` に替えるだけならテストコードの変更でビルド確認可。形式の変更は設計判断）

### [MEDIUM] 「早期 FAIL」判定とプール判定が同じ行を 2 回書いており、両者の一致を確かめる試験が消えている（ID: A3-3c-09）
- 場所: crates/sim-core/tests/pb2_acceptance.rs:894-912（`c6_certain_fails_d`）、1442-1735（`c6_pool_rows_d`）
- 該当箇所: `/// ... With every race finished the result is exactly the FAIL rows of \`c6_pool_rows\` among the judged rows (checked by /// \`pb2_6c_interim_backtest\`).`
- 何が問題か: 同じプールの行（hard criteria、merge contact、pit-entry、backstop、criterion 4、pit rows、rerun digest、1b、peaks、incidents、largest share、distinct laps）が 2 関数に別々に書かれている（写し）。doc が名指しする一致試験 `pb2_6c_interim_backtest` はリポジトリに無い（`git grep` は doc の言及だけ）。片方だけ直すと、途中打ち切り（FAILFAST）と最終判定がずれる。実際に `c6_real_rows` に渡す planned が片方は固定 24、片方は `every.len()` と書き方が違う。
- 根拠: `git grep -n interim_backtest` は pb2_acceptance.rs:912 と docs 2 件だけ。
- 確度: 確実（試験の不在は grep で確認。2 関数の重複は目視）
- 直し方の提案: 行ごとに「判定関数（全レース時）」と「単調性（途中で確定できるか）」を 1 か所に書く表にし、2 関数ともそこから作る。消えた backtest を復活させるか、doc から消す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（受け入れ判定の作り直し。doc から消すだけなら安全）

### [LOW] 必ず合格する（assert の無い）ignore 試験と、誤ったファイル冒頭コメント（ID: A3-3c-10）
- 場所: crates/sim-core/tests/pb2_acceptance.rs:1-2, 17-41, 199-224, 733-768
- 該当箇所:
  - `//! PB-2 acceptance runs (scratch; deleted before commit): ...`（実際は commit されて 1,904 行あり、製品配線の一致試験も入っている）
  - `fn go(...)` は criteria を println するだけで assert しない（`pb2_r1` / `pb2_r2` / `pb2_mixed`）
  - `pb2_6b_perf` は `"(gate <= 1.10)"` と表示するだけで assert しない（同じ形の `pb2_6c_perf` は `assert!(ratio <= 1.10)` する）
  - `pb2_6c_run` も表示だけ（合否はプールで見る設計）
- 何が問題か: 名前が「acceptance」なのに、手で回しても FAIL を返さない試験がある。結果は出力を人が読むか、後のプールが読むことに依存する。
- 根拠: 該当関数に assert が無い。
- 確度: 確実
- 直し方の提案: 冒頭コメントを今の役割に直す。`pb2_6b_perf` に `assert!` を足すか「報告だけ」と ignore 理由に書く。`go` 系は「プール用の記録だけ」と doc に書く。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントと ignore 理由の文言。assert の追加は判断が要る）

### [MEDIUM] Stage C の runner（1,014 行）がどこからも呼ばれない死にコードのままコンパイルされている（ID: A3-3c-11）
- 場所: crates/sim-core/tests/blue_flag_stage_c/runner.rs:1-1014 ／ crates/sim-core/tests/blue_flag_stage_c/mod.rs:2, 5 ／ crates/sim-core/tests/pb2_acceptance.rs:6-7
- 該当箇所: mod.rs `#![allow(dead_code)]` `pub mod runner;`、runner.rs `pub fn run(opts: &RunOptions) -> RunResult {`
- 何が問題か: `blue_flag_stage_c::runner::run` を呼ぶ試験は無い（Stage C を回す試験ファイル `blue_flag_stage_c.rs` は既に無い）。pb2_acceptance が mod として取り込むので毎回コンパイルされるが、`allow(dead_code)` で警告が消えている。中身は pb2_scratch/runner.rs の旧版の写し（Monitors、finite_car、monitor_car、limit_clearance、Window、Stats、reason_names、status_of、build_real_grid、spawn_grid_varied）で、読み手はどちらが現役か迷う。
- 根拠: `git grep -n "blue_flag_stage_c::runner\|stage_c::runner"` が 0 件。`blue_flag_stage_c` を mod 宣言するのは pb2_acceptance.rs:6-7 だけで、使うのは identity と wiring のみ。
- 確度: 確実（grep で確認）
- 直し方の提案: runner.rs を消し、mod.rs から `pub mod runner;` を外す（記録は git 履歴に残る）。identity.rs の doc の「runner が照合する」も直す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（呼ばれないテストコードの削除。`cargo test --no-run` で確認できる）

### [MEDIUM] 製品のレース配線が試験側に 3〜4 重に写されている（前回監査の指摘 6 の残り）（ID: A3-3c-12）
- 場所: crates/sim-session/src/lib.rs:261-281（abilities）, 328-395（StageCWiring）, 395 以降（PitWiring）, 195-203（race_rules） ／ crates/sim-core/tests/blue_flag_stage_c/wiring.rs:26-91 ／ crates/sim-core/tests/phase6b/mod.rs:16-258 ／ crates/sim-core/tests/blue_flag_stage_c/identity.rs:105-128 ／ crates/sim-core/tests/grid_spawn.rs・perf_budget.rs・task4_7_s08.rs の varied_models
- 該当箇所:
  - session `/// \`phase6b/mod.rs::race_rules\`.` `pub fn race_rules() -> PitRules {`（値は試験側と同じ手書き）
  - session `fn abilities()` は `Rng::from_seed(ABILITY_SEED).derive("varied_models")` からの 14 行を試験側 varied_models と同じに手書き
  - session `StageCWiring::signals` は試験側と同一で、passer の `u32::try_from(...).expect` だけが `.ok()` に変わっている
  - session `PitWiring` は試験側に `call_policy`・`team_strategy`・`cross` 引数が足された別物
- 何が問題か: 「受け入れた runner と同じ」ことを、値と処理を手で写して保っている。PitWiring と race_config（A3-3c-01）はすでに分かれた。sim-core の dev-dependency に sim-session が入っている（Cargo.toml の `sim-session = { path = "../sim-session" }`）のに、試験は製品の配線を使わず自前の写しを使う。
- 根拠: 上の各行。HANDOFF.md:350 も「写しの配線（sim-session と tests/phase6b、blue_flag_stage_c、runner）は二重」と認めている。
- 確度: 確実（コードで確認）
- 直し方の提案: sim-session の StageCWiring・race_rules・abilities・race_config を `#[doc(hidden)] pub` にし、試験側はそれを使う（写しを消す）。PitWiring は製品版に寄せ、試験側の拡張（ログ）は外から観測する形にする。
- ビット一致への影響: 不明（同一の写しを置き換えるだけなら変わらない。PitWiring を寄せると試験 runner の結果が変わる）
- 凍結クレート: 触れない
- KJPC での確認: 要らない（クラウドでビルドと短い試験が回る）
- 修正の可否: 設計判断が要る（事前登録の runner を作り替えるかの判断。同一な StageCWiring と race_rules の共通化だけなら安全に近いが、受け入れ記録の「登録ソース」が変わる）

### [MEDIUM] 「1 m より外へ出た」の判定が試験ごとに 4 通りあり、同じ基準名で別の量を測っている（ID: A3-3c-13）
- 場所: crates/sim-core/tests/pb2_scratch/metrics.rs:875-882（`wheel_beyond_limits`）／ crates/sim-core/tests/phase6b/mod.rs:293-318（`wheels_vs_limits`）／ crates/sim-core/tests/rejoin_fix_fixtures.rs:226-239（`wheel_beyond`、corridor の `limit_bounds`）／ crates/sim-core/tests/phase5_incidents/mod.rs:98-107（`wheel_beyond`、未検査の `world_to_track`）
- 該当箇所:
  - metrics: `if track.is_within_limits(coord) { return None; } let cl = limit_clearance(track, coord); (cl < -id::WHEEL_BEYOND_LIMITS_M).then_some(cl)`（路面種別の境界を二分探索）
  - phase6b: `let past = (coord.t - w_left).max(-coord.t - w_right) - 1.5; if past > 1.0 { beyond = true; }`（白線から一律 1.5 m の縁石幅を仮定）
  - rejoin_fix: `let (right, left) = limits(w, c.s); worst = worst.max((right - c.t).max(c.t - left));`（走行ラインの corridor の limit_bounds）
  - phase5_incidents: `let coord = track.world_to_track(contact, Some(e.coord.s)); !track.is_within_limits(coord) && limit_clearance(track, coord) < -WHEEL_BEYOND_M`
- 何が問題か: 1b（逸脱エピソード）や「major incident」の判定に使う「車輪が 1 m 超外」が、24 台レース（runner）と小レース P6（phase6b、`Episodes` も別実装）とで別の幾何で計算される。縁石幅は区間で違う（`Track::is_within_limits` は路面種別で決まる、sim-track/src/track.rs:514-516）ので、phase6b の一律 1.5 m は場所によって緩くも厳しくもなる。
- 根拠: 4 関数の本体。runner の 1b は `CarEpisodes`（runner.rs:210-249）、phase6b は `Episodes`（mod.rs:322-369）で、同じ 60 tick / 300 tick の規則を別々に書いている。
- 確度: 可能性高（定義の違いはコードで確定。どの区間でどれだけ差が出るかは未計測）
- 直し方の提案: `limit_clearance` / `wheel_beyond_limits` と `Episodes` を 1 つの共有テストモジュール（例 tests/common/limits.rs）にまとめ、全試験がそれを使う。事前登録の数値を動かさないなら、少なくとも phase6b の doc に「近似」と明記する。
- ビット一致への影響: 変わらない（判定だけ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（判定を統一すると過去の受け入れ結果と比べられなくなる）

### [LOW] F-EDGE は前提（姿勢の置き直し）が崩れると黙って return し、試験としては合格になる（ID: A3-3c-14）
- 場所: crates/sim-core/tests/rejoin_fix_fixtures.rs:1525-1532
- 該当箇所: `if !(on_gravel && edge_d_in <= BEACH_D_IN_M && v0.abs() < EDGE_V_MAX_MPS && moved < EDGE_MOVED_MAX_M) { println!("F-EDGE SET-UP FAILED: no verdict, no stop-rule count (12.5)"); return; }`
- 何が問題か: 「判定なし」を意図しているが、libtest 上は `ok` と出る。phase5_p5b_fixtures の同種の INVALID は `panic!("INVALID: ...")` で区別しており（phase5_p5b_fixtures.rs の `fn invalid`）、扱いが揃っていない。同じファイルの `side_any`（669-675）は引数を捨てて常に -1.0 を返す（コメントで右側固定と説明）、`state_for_g` は未使用。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: INVALID は panic（メッセージで区別）にそろえるか、試験名に `_report` を付ける。`side_any` は定数にし、未使用関数は消す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（ignore 試験の扱いと死にコード。ビルドで確認可）

### [HIGH] CI が回す長時間ゲートと 24 台走行の常時試験は、製品の構成（APP プリセット）を一度も通らない（ID: A3-3c-15）
- 場所: .github/workflows/ci.yml:57-66 ／ crates/sim-core/tests/grid_spawn.rs:41-47, 464-474, 793-805 ／ crates/sim-core/tests/perf_budget.rs:42-48, 120-127, 346-352
- 該当箇所:
  - ci.yml `cargo test --release -p sim-core --test perf_budget -- --ignored --nocapture t_perf_tick_budget_24_cars t_race_60min_no_nan_bounded_memory` と `... --test grid_spawn -- --ignored --nocapture t_core_grid_b2_ten_laps_avoidance_enabled`
  - grid_spawn.rs `/// **役割（回避既定有効化の裁定・2026-09-27）: 製品の既定（回避有効）のゲート。**` `fn t_core_grid_b2_ten_laps_avoidance_enabled() { run_b2_scenario(7, true, false); }`
  - `fn run_b2_scenario(seed: u64, avoidance: bool, wake_enabled: bool)` → `world.set_aero_wake_enabled(wake_enabled);`（false = 後流オフ。World の既定は true、world.rs:458）
  - `fn world_with_line() -> World { ... RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M); world.attach_racing_line(line); }`（foundation なし・旧ライン、grid は d_lat 2.117 の旧 2 車長グリッド、消耗品なし、ピットなし）
- 何が問題か: CI（週次）が回す 3 本の長時間ゲートは、いずれも Phase 3 時点の旧構成（gt_proto_a 1 車種、`RacingLine::generate`、foundation・攻撃・所有権・flat-out・follow_gap・real_grid・start_lanes・seeded_field・消耗品・ピットすべてなし、grid_spawn は後流もオフ）で走る。出荷する `Pb2Config::app` / `app_gt3` / `app_road` の配線で 24 台レースを最後まで回し、接触・NaN・停止・予算を判定する試験は、常時にも週次にも無い（製品経路の大きな試験は ignore の `pb2_session_equivalence` だけで、それも既定経路。A3-3c-02）。そのため「製品既定のゲート」と書かれた試験が緑でも、製品の走りの退行は捕まらない。perf の 4.0 ms 予算も旧構成で測っている。
- 根拠: 上の各行と ci.yml。sim-session/tests にある 4 本（aoyama_launch・formula_runoff・launch_shoulder・wet_back_out）は短い場面試験（3b の担当。本担当では中身を確かめていない）。
- 確度: 可能性高（構成の違いはコードで確定。製品構成で退行が実際に隠れているかは未確認）
- 直し方の提案: `RaceSession::new_with_config(..., &Pb2Config::app(true, 5))` など出荷プリセットを 1〜2 本、短め（例 5 周）で最後まで回し、NaN・クリーン接触・停止・完走・ダイジェスト一定を見る試験を週次ジョブに加える。grid_spawn の doc の「製品の既定のゲート」は「Phase 3 構成のゲート」に直す。
- ビット一致への影響: 変わらない（試験の追加）
- 凍結クレート: 触れない
- KJPC での確認: 要る（追加試験の所要時間と、固定するダイジェスト値の記録）
- 修正の可否: 設計判断が要る（CI 時間と基準値の決め方。doc の直しだけなら安全）

### [LOW] perf_budget のメモリ判定は Windows の `powershell` 前提で、Linux の CI では黙って省かれうる。基準も緩い（ID: A3-3c-16）
- 場所: crates/sim-core/tests/perf_budget.rs:311-326, 351, 398-426, 223
- 該当箇所: `std::process::Command::new("powershell")` …、`if valid.len() >= 4 { ... assert!(second_half_growth < first_half_growth.max(5.0) * 5.0 + 50.0, ...) } else { eprintln!("... 増加傾向の判定はスキップした ...") }`
- 何が問題か: CI は ubuntu-latest で回る（ci.yml:47-48）。`powershell` という名前の実行ファイルが無ければ全サンプルが None になり、メモリの判定は skip されて試験は合格する。判定が走った場合も、前半 5 MB 以下なら後半 75 MB 未満まで許す。コメント「既定が無効になったので明示する」（351 行）と「default-off-but-tested path」（223 行）は、回避が既定で有効になった今（world.rs:464）と食い違う。
- 根拠: 該当行。
- 確度: 要確認（GitHub の ubuntu ランナーに `powershell` 名があるかは未確認。`pwsh` は標準で入っている）
- 直し方の提案: Linux では `/proc/self/statm` を読む（依存追加なし）。判定を skip したら panic か明示の警告を CI ログに出す。古いコメントを直す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（テストの計測方法とコメント。ビルドで確認可。ignore 試験なので常時の CI には影響しない）


### [MEDIUM] overtaking_placed.rs は 2,990 行・15 試験のうち 13 本が ignore で、assert がほぼ無い（受け入れ条件を print するだけ）（ID: A3-3c-17）
- 場所: crates/sim-core/tests/overtaking_placed.rs:1-6, 1052, 2695-2700, 2797-2803（全体）
- 該当箇所:
  - 2697-2699 `// it. Acceptance (a) ahead within 600 m of the failure in >= 90 % of runs, (b) no contact, (c) no follower track-limit exit.`
  - 2802 `println!("BROKEN (a) ahead within 600 m {a}/{n} (>= 90 %) | (b) contacts {contacts} (0) | (c) follower exits {exits} (0)");`（assert なし）
  - 1052 `if real_meet.is_none() && d.abs() < len + 3.0 && lat < wid + 0.6 + (wid - wid) {`
- 何が問題か: 「Acceptance」と書いた条件を数えて表示するだけで、満たさなくても試験は合格する（broken_lead, two_car_ownership, two_car_realistic ほか）。ファイル全体で assert は 6 個（うち 2 本の常時試験と spawn の id 確認）。環境変数スイッチは異なる名前で 82 個（OWN_*, TC_*, CEIL_*, LB_* など）あり、`g_run_cfg` は 1 関数で数百行の分岐とトレース出力を抱える。`(wid - wid)` や `let _ = inside;` `let _ = lap;` `let _ = (ts, d);` のような継ぎはぎの跡も残る。測定道具としては有用でも、試験ファイルとしては「合否を持たない ignore 試験の山」で、どれが現役の測定かが読み取れない。
- 根拠: `grep -c assert` = 6、`#[test]` 15、`#[ignore` 13、環境変数名の重複除去 82（grep で集計）。
- 確度: 確実
- 直し方の提案: 現役の測定（docs から呼ばれるもの）だけを残し、それ以外は削除か archive へ。受け入れ条件を持つもの（broken_lead の (a)(b)(c) など）は assert にするか、少なくとも「報告専用」と名前・ignore 理由に書く。`(wid - wid)` などの残骸は消す。
- ビット一致への影響: 変わらない（試験コードのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（どの測定が現役かは作者の判断。`(wid - wid)` などの残骸の削除だけなら安全に直せる）

### [MEDIUM] world_ai.rs に中身を消した診断節の見出しが約 20 個、空の mod が 2 個、存在しない関数への参照が残っている（ID: A3-3c-18）
- 場所: crates/sim-core/tests/world_ai.rs:579-667, 1378-1394, 1443-1615, 1021-1029
- 該当箇所:
  - 1589-1591 `/// \`controller.rs\` の private 定数の逐語複製（読み取りのみ許可・凍結）。` `mod task232_ctrl_consts {` `}`
  - 1613-1615 `/// \`planner.rs:58/60/64\` の逐語複製...` `mod task233_planner_consts {` `}`
  - 1552 `` `run_task229_cell` は改変せず逐語再利用する``、1527 `` `diag_tick_line`（既存・TASK-2-11 系列が依存）``、1629 `` `t_core_ai_diag_task4_4_p4_window_scan` で全周確認``
  - 1026-1027 `// K-7 未解決のため 1 周も完走できないので、ラップタイムではなく` …（同じファイルの t_core_ai_10_full は ignore を外され全周を走り、t_ai_05r はラップタイムを測っている）
- 何が問題か: TASK-2-4〜2-33・3-1b〜3-1f の診断コードを消したあと、節の見出しコメントと空のモジュールだけが残っている。見出しは「このテストは〜を実行する」「実行: cargo test ... task224」と書くが、該当の関数はどこにも無い（git grep で 0 件）。読者は存在しない診断を探すことになる。`GridSpawnDiagSummary` の label・first_breach_s・merge_s・a_lat_req_max・a_lat_max_at_req も読まれていない。
- 根拠: `git grep "fn run_task229_cell"` などが 0 件。空の mod は 1590-1591, 1614-1615 を直接確認。
- 確度: 確実
- 直し方の提案: 中身の無い見出しと空 mod を削除し、K-7 未解決などの古い説明を現状に合わせる。使っていない構造体フィールドも削る。
- ビット一致への影響: 変わらない（コメントと未使用コードのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントと読まれないフィールドの削除だけで、走る試験の中身は変わらない）

### [MEDIUM] 「pristine src と一致」「pre-B1 の凍結トレース」と名乗る試験が、実際は何十回も再凍結された回帰ダイジェストになっている（ID: A3-3c-19）
- 場所: crates/sim-core/tests/task4_4_inactivity.rs:1-12, 191-258 ／ crates/sim-core/tests/blue_flag_transport.rs:77-88, 113-114, 153-157
- 該当箇所:
  - task4_4 1-4 `//! ... 全車の \`ControlInput\` と \`VehicleState\`（position/velocity）が変更前の src と ビット単位で一致することを FNV-1a ハッシュで確認する。`
  - task4_4 209 `const EXPECTED_A: u64 = 0xd59d_9b90_e232_1ca2; // re-frozen 2026-12-13: 30d5fb3a sideslip catch ... was 0x0a03_...; re-frozen 2026-12-09 ...`（以下 248・249 行まで再凍結の履歴が 1 行・40 行に及ぶ）
  - task4_4 256 `assert_eq!(a, EXPECTED_A, "scenario (a) diverged from pristine src");`
  - blue_flag_transport 85-87 `// Captured on HEAD 8d49779 before production transport code was edited.` `// Re-frozen ...` `assert_eq!(hash, 0x921a70233f3265a3); // Phase 6C strategy section 17 ...`
- 何が問題か: 本来は「オフセット経路が動かないこと」「青旗の伝送が他の出力を変えないこと」を、変更前の実装と比べて示す試験だった。今は挙動を変える変更のたびに期待値を書き換えており（task4_4 の (b) は 25 回以上）、比べている相手は「直前の HEAD」でしかない。失敗メッセージ「diverged from pristine src」は事実と違い、失敗しても「意図した変更か」を判別する手がかりにならない。再凍結の履歴を 1 行のコメントに積み上げており読めない。
- 根拠: 各行のコメントに記録された再凍結の回数と理由（ファイルを直接確認）。
- 確度: 確実
- 直し方の提案: 試験名・説明・失敗メッセージを「回帰ダイジェスト（意図した変更のたびに更新）」に改め、再凍結の履歴は git log か docs に移す。本来の「不活性」の証明が要るなら、同じ run をオフセット経路の有無だけ変えて 2 回回し、互いに一致することを見る形にする（凍結値に頼らない）。
- ビット一致への影響: 変わらない（文言の変更のみ。比較方式を変える場合も試験側だけ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（説明・失敗メッセージ・コメントの整理のみ。比較方式の変更は設計判断が要る）

### [MEDIUM] 試験用の補助関数が多数のファイルに写されている（接触判定・能力値の抽選・スリップ角・限界外距離・並列実行）（ID: A3-3c-20）
- 場所: crates/sim-core/tests/task4_6_aero_wake_s02.rs:31, 100-145 ／ task4_7_s08.rs:41-61, 126-129, 173-213, 293-302 ／ green_preparation_fixture.rs:31-56 ／ overtaking_placed.rs:736-756, 1085-1105, 1218-1275 ／ bake_dive_limits.rs:75-101, 172-194 ／ crates/sim-session/examples/diag_lap1_contacts.rs:14-43 ほか
- 該当箇所:
  - task4_6 100-101 `/// \`sim-core::contact::Obb\`/\`sat_overlap\` と同一定義（貫入深度のみ）。` `/// \`grid_spawn.rs\` の \`ContactObb\`/\`sat_depth\` と同型——片方を変えたらもう片方も変えること。`
  - task4_6 31 `const FOLLOW_MIN_GAP_M: f64 = 6.0; // \`sim-driver::planner::FOLLOW_MIN_GAP_M\` と同値。`
  - task4_7_s08 126-129 `/// \`sim-driver/src/controller.rs\` の \`A_BRAKE_UTIL\`（非公開）と同値・同根拠` `const HZ_BRAKE_UTIL: f64 = 0.95;`
  - overtaking_placed 736 `/// The abilities of the race's drivers (\`varied_models\`), one draw.` `fn draw_model(...)`（session の varied_models の写し）
- 何が問題か: 車体の重なり判定（SAT）は sat_depth/sat_overlap/obb_separation/overlap の名前で、tests と examples の少なくとも 11 ファイルに定義がある（A3-3c-13 で見た metrics.rs 等の別名の写しは別）。写しごとに細部が違う（`overlap <= 0.0` か `o.is_nan() || o <= 0.0` か、OVERLAP_MARGIN_TEST を挟むか）。能力値の抽選（varied_models）、スリップ角 beta、壁外距離の二分探索、parallel()、track()/params()/world_with_line() も同様。製品側の非公開定数（FOLLOW_MIN_GAP_M, A_BRAKE_UTIL）を数値で写しており、製品が変わっても試験は気づかない。
- 根拠: `git grep -ln "fn sat_depth\|fn sat_overlap\|fn obb_separation\|fn overlap(a: &Foot"` で 11 ファイル。各写しを読んで差を確認。
- 確度: 確実
- 直し方の提案: tests/common（または sim-core の `#[cfg(test)]`/test-support フィーチャ）に 1 つの実装を置き、製品の `contact::Obb` と非公開定数は pub(crate) から試験用に公開して直接使う。写しをやめるときは、細部の違いで既存のダイジェストが変わらないか 1 本ずつ確かめる。
- ビット一致への影響: 変わらない（シミュレーション本体は不変。試験の判定が微妙に変わる可能性はある）
- 凍結クレート: 触れる（A_BRAKE_UTIL・FOLLOW_MIN_GAP_M は sim-driver の定数。公開するなら凍結クレートの変更）
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（共通化の置き場所と、凍結クレートの定数を公開するかの判断）

### [MEDIUM] S-08 の主ゲートに有効件数の下限が無く、スピン確認の猶予は到達しないコードになっている（ID: A3-3c-21）
- 場所: crates/sim-core/tests/task4_7_s08.rs:758, 778-787, 876-881, 1310-1316, 1742-1792
- 該当箇所:
  - 1742 `let secondary_rate = secondary as f64 / total_valid.max(1) as f64;` → 1788-1789 `assert!(secondary_rate < 0.10, ...)`
  - 779-786 `while w_tick < window_end + SPIN_BURST_TICKS.max(SPIN_CONFIRM_TICKS) {` `if w_tick >= window_end {` … `if w_tick >= window_end { break; }`
  - 876 `let _ = spin_started_at;`、758 `let first_avoiding_v_minus_vcap: Option<f64> = None;`（以後代入なし）
  - 1310-1314 `// TASK-4-7c Step 2 監査（Opus 裁定 3）: N-2 非空虚性の分子は「二次事故 または blocked」に改めた。`
- 何が問題か: (1) 回避あり側の主ゲートは「有効エピソードのうち二次事故 < 10%」だが、有効件数の下限が無い。オンセットが無効・スピン未確認・遅延侵入で除外されるほど分母が減り、極端には 0 件でも `max(1)` で 0% になり合格する。(2) ループ条件は窓のあとにスピン確認の猶予を取るよう書かれているが、窓に達した瞬間に break するので猶予は使われない（同じ if が二重、878 の continue にも来ない）。スピン型のハザードが窓の終わり近くでスピンしても確認されない。(3) 非空虚性の分子は結果を見たあとに定義を広げている（記録は残っているが、緩める向きの変更）。
- 根拠: 該当行を直接確認。試験は `#[ignore]`（長時間）なので CI では回らない。
- 確度: 確実（下限が無いこと、猶予が届かないこと）。実際に有効件数が少なくなるかは要確認
- 直し方の提案: 主ゲートの前に `total_valid` の下限（例: 108 のうち N 件以上）を assert する。猶予ループは意図どおりにする（窓の後はスピン確認だけ行って二次事故判定はしない）か、使わないなら条件と定数を消す。`spin_started_at`・`first_avoiding_v_minus_vcap` の残骸も消す。
- ビット一致への影響: 変わらない（試験の判定のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（下限を足した版を一度回して、今の有効件数を確かめる）
- 修正の可否: 設計判断が要る（下限の値は事前登録の考え方に関わる。残骸の削除だけなら安全に直せる）

### [LOW] 理由の無い #[ignore] が 2 件、理由が古くなった ignore が 1 件（ID: A3-3c-22）
- 場所: crates/sim-core/tests/overtaking_placed.rs:2436-2438 ／ crates/sim-core/tests/setup_apex_end.rs:71-73 ／ crates/sim-core/tests/grip_belief_world.rs:43-47, 298-302
- 該当箇所:
  - overtaking_placed `#[test]` `#[ignore]` `fn inside_room_at_the_zones() {`（doc コメントに「Diagnostic ... Prints only.」とはある）
  - setup_apex_end `#[test]` `#[ignore]` `fn dump_zones() {`
  - grip_belief_world 43-45 `/// ... the tyre model's \`eta_heat\` and \`k_wear\` are still the uncalibrated placeholders (6A-5)` と 301 `#[ignore = "run after the Amendment 2 calibration is accepted; --ignored --nocapture"]`
- 何が問題か: 理由なしの ignore は、意図して外したのか一時的なのかが分からない（139 個ある ignore のうち理由が無いのはこの 2 件だけ）。grip_belief_world は docs/phase-6-tyres-fuel.md の表で eta_heat・k_wear が「calibrated」になっており、コメントと ignore 理由が古い。較正後に回すはずの試験が今も回らないまま。
- 根拠: `grep -n "#\[ignore\]$"` で 2 件。docs/phase-6-tyres-fuel.md:117, 121 に `eta_heat | 0.5 (**calibrated**)`・`k_wear | 8e-8 /J (**calibrated**)`。
- 確度: 確実（理由の有無）／可能性高（S1 試験が今の資産で通るかは未実行）
- 直し方の提案: 2 件に `#[ignore = "diagnostic: prints only"]` を付ける。grip_belief のコメントを現状に直し、S1 試験は一度回して通るなら ignore を外すか、外さない理由を書き直す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（S1 試験を回すかの判断に、一度実行が要る）
- 修正の可否: 安全に直せる（ignore の理由文とコメントのみ。S1 の ignore を外すのは実行結果を見てから）

### [LOW] 結果を変えられない操作で「変えないこと」を確かめる、名前どおりでない試験（ID: A3-3c-23）
- 場所: crates/sim-core/tests/blue_flag_traffic_snapshot.rs:103-138 ／ crates/sim-core/tests/world_ai.rs:153-160, 359-369
- 該当箇所:
  - `fn reading_the_snapshot_does_not_alter_outputs()` … `let _ = d.traffic_snapshot();`（`pub fn traffic_snapshot(&self) -> TrafficSnapshot`、sim-driver/src/driver.rs:2852。snapshot.rs に内部可変は無い）
  - world_ai `let _r1 = sim_core::rng::driver_rng(&race, VehicleId(1));`（`pub fn driver_rng(race: &Rng, id: VehicleId) -> Rng`）で親が変わらないことを確認
  - world_ai `fn t_core_ai_06_racing_line_generated_once()` の本文は「ライン無しで spawn すると NoRacingLine」だけ
- 何が問題か: 共有参照（&self / &Rng）しか取らない関数は型の上で状態を変えられないので、最初の 2 つは常に合格する（守っている性質は Rust のコンパイラが既に保証）。3 つ目は名前と中身が違う（「一度だけ生成される」ことは見ていない）。
- 根拠: 関数の型を直接確認。sim-driver/src/snapshot.rs に Cell/RefCell が無い（grep）。
- 確度: 確実
- 直し方の提案: 前 2 つは削除するか、将来内部可変を入れたときの見張りであることをコメントで明記。t_core_ai_06 は名前を中身に合わせる（`spawn_without_line_errors`）。phase5_variants.rs:85-97 に同じ確認が既にある。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（試験名・コメントの変更、重複試験の削除のみ）

### [LOW] 試験・docs が存在しないファイルや動かないスイッチを参照している（ID: A3-3c-24）
- 場所: crates/sim-core/tests/setup_apex_end.rs:60-62 ／ task4_7_s08.rs:5, 65, 1797 ／ overtaking_follow.rs:6 ／ HANDOFF.md:231 ／ docs/app1-results.md:383 ／ docs/attack-defence-contract.md:103
- 該当箇所:
  - setup_apex_end `// ... (22.8 < 25, \`gf/dbg_head.txt\`) ... pinned by the F1 rows (\`gf/f1_T3.stdout\`), not here.`（gf/ は無い）
  - task4_7_s08 5 `` `crates/sim-core/tests/task4_7_s08_geometry_scan.rs` の走査結果に基づく``、1797 `` `task4_7_q3_diag_b2_trace.rs` の (b) と同じ``（どちらも無い）
  - overtaking_follow 6 `//! Switches of the world under test: FOLLOW_WAKE=0, FOLLOW_TOW=x, FOLLOW_FLAT=0; FOLLOW_SEEDS.`（FOLLOW_WAKE は本文で読まれない）
  - HANDOFF.md 231 `- 計測の道具: \`crates/sim-session/examples/battle_attr.rs\``（今は examples/archive/ にあり、README.md のとおりビルドできない）
  - docs/app1-results.md 383 `` 評価ツール（診断用、`crates/sim-session/examples/`）: `start_eval` ``（archive に移動済み）
  - docs/attack-defence-contract.md 103 `` `crates/sim-core/tests/defence_cover.rs`（新規）``（無い）
- 何が問題か: 「ここを見よ」と書いた先が無いので、結論の根拠や再現手順を追えない。FOLLOW_WAKE=0 と書いてもウェイクは切れず、測定者が誤った条件で数字を読む恐れがある。
- 根拠: `ls` と `git grep` で各ファイル・スイッチの不在を確認。
- 確度: 確実
- 直し方の提案: 参照を今の場所に直すか、「削除済み（git <hash> 参照）」と書く。FOLLOW_WAKE は実装するか説明から消す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメント・文書のみ）

### [LOW] examples の重複と食い違い（archive の README 2 つが矛盾、ほぼ同じファイルが 2 組、参照の無い例）（ID: A3-3c-25）
- 場所: crates/sim-session/examples/archive/README.md:1-7, README.txt:1-3 ／ archive/diag_lap1_p3grid.rs:1-3 と archive/start_eval.rs ／ examples/gt3_drive_audit.rs と examples/drive_stage_check.rs ／ examples/line_t.rs, passes.rs, track_err.rs, variety.rs ／ examples/wet_field.rs:11, gt3_closed_loop.rs:45-58
- 該当箇所:
  - README.md `... their switches were removed on 2026-12-13, so these files no longer build.`
  - README.txt `Archived one-off diagnostic examples (zero references in HANDOFF/TODO/docs at archive time).` `... copy back to examples/ to reuse.`
  - diag_lap1_p3grid.rs 1-2 `//! Evaluation only (APP1 fix S5 ...)` `//! \`cargo run --release -p sim-session --example start_eval -- ...\``（start_eval.rs との差は 5 行だけ）
  - gt3_drive_audit.rs 1 `//! Historical three-model GT3 audit. For the current five-model grid use drive_stage_check.`（本文 50-150 行は drive_stage_check.rs 51-166 行とほぼ同じ）
  - wet_field.rs 11 `std::path::Path::new("assets").join(file)`（他の例は include_str! で場所に依らない）
- 何が問題か: README が 2 つあり、片方は「戻せば使える・参照ゼロ」、もう片方は「もうビルドできない」と言う。実際 battle_attr.rs は削除済みの Pb2Config フィールド（a2_gap_law, defence_cover）を使っていてビルドできず、HANDOFF・docs からは参照されている（A3-3c-24）。p3grid と start_eval、gt3_drive_audit と drive_stage_check は写しで、片方だけ直される恐れがある。line_t・passes・track_err・variety は README・docs・スクリプトのどこからも呼ばれない（ファイル名の grep は別語の一致のみ）。wet_field・gt3_closed_loop・drive_* は repo 直下から実行しないと資産が読めない。
- 根拠: 両 README を直接確認。`diff diag_lap1_p3grid.rs start_eval.rs` で 5 行差。`git grep` で参照を確認。トップレベルの例で使う session の API（race_6c, passes, car_status, green_tick, checker_crossing, pit_entry_laps, into_diagnostic_world, Pb2Config の各フィールド）はすべて現行の lib.rs にあり、cargo test --workspace でビルドされるのでビルドは壊れていない見込み（cargo は回していない）。
- 確度: 確実（README の矛盾と重複）。トップレベルの例がビルドできることは可能性高
- 直し方の提案: README を 1 つにまとめ「ビルドできない／記録用」に統一。p3grid は start_eval に統合して削除、gt3_drive_audit は drive_stage_check に引数を足して統合するか、historical を archive へ。参照の無い 4 例は使うなら docs に書き、使わないなら archive へ。資産の読み込みは CARGO_MANIFEST_DIR 起点にそろえる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（README の統合と、archive 内の重複削除。トップレベルの例の削除・統合は使う人の確認が要るので設計判断）

### [LOW] bake_lines.rs の焼き込み道具に何もしないループと捨てる引数が残っている（ID: A3-3c-26）
- 場所: crates/sim-core/tests/bake_lines.rs:168-170, 418-424, 464-465
- 該当箇所:
  - 168-170 `fn driven(track: &Track, k: usize, line: RacingLine, pace: f64) -> (f64, f64, usize) {` `let _ = track;` `let mut w = World::new(self::track());`
  - 421-424 `while let Some(i) = rest.find("(950.0, ").or_else(...) {` `let _ = i;` `break;` `}`
  - 464-465 `rest = "";` `let _ = rest;`
- 何が問題か: 引数の track を捨てて毎回読み直し、検索ループは 1 回目で break するだけ、変数 rest は使われない。継ぎはぎの跡で、ソースを書き換える道具（BAKE_WRITE=1）だけに読み違えが怖い。
- 根拠: 該当行を直接確認。
- 確度: 確実
- 直し方の提案: 何もしないループと rest を消し、driven は引数の track を使う（`World::new(track.clone())` 相当）か引数を外す。
- ビット一致への影響: 変わらない（焼き込みの出力は同じ。track は同じ資産から作られる）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（ignore の道具の中の未使用コードだけ）

### [LOW] 市販車の並び順の合否が例（example）の中にしか無く、CI で回らない（ID: A3-3c-27）
- 場所: crates/sim-session/examples/road_clean_pace.rs:84-90 ／ crates/sim-session/src/pit_timing.rs:216-221
- 該当箇所:
  - road_clean_pace 90 `assert_eq!(mapped, order, "ROAD SPORT order must match measured clean-air pace");`
  - pit_timing 216 `assert_eq!(road_family_for_slot(slot), Some(family));`（固定表との照合のみ）
- 何が問題か: 「グリッドの並び＝実測のクリーンラップ順」という性質は、13 車種を 3 周ずつ走らせるこの例を手で回したときだけ確かめられる。車種の仕様や運転が変わって順位が入れ替わっても、CI は表どおりかしか見ないので気づかない。
- 根拠: `git grep road_family_for_slot` の結果（試験は固定表の照合だけ）。
- 確度: 確実
- 直し方の提案: 同じ測定を ignore 試験にして週次の long-gates に入れるか、例を回す手順を docs のリリース前確認に書く。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（週次ジョブに入れるならクラウドで回る）
- 修正の可否: 設計判断が要る（CI 時間の配分）

### [INFO] 数と CI の範囲（ID: A3-3c-28）
- 場所: crates/sim-core/tests（全体）／ tools/test-fast.py ／ .github/workflows/ci.yml
- 該当箇所: `#[test]` 323 個、`#[ignore` 139 個（sim-core/tests）。理由なしは A3-3c-22 の 2 件だけ。ignore の多くは「measurement」「diagnostic」「long-running」「scratch」で、合否 assert を持たないものが多い（A3-3c-10, -17）。
- 何が問題か: 情報。CI の push ジョブは ignore 以外をすべて回し（test-fast.py、release ビルド）、例（トップレベル）はビルドだけされる。週次は perf_budget 2 本と grid_spawn 1 本だけ（A3-3c-15）。controller_high_speed_stability.rs は World を通さず Driver と Vehicle を自前で回す（意図どおり、モジュール冒頭に記載あり）。
- 根拠: grep による集計。
- 確度: 確実
- 直し方の提案: なし（他の指摘の前提として記録）
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（直す対象なし。記録のみ）

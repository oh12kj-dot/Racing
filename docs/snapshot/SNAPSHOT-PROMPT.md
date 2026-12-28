# レースを途中から再開する仕組みを作るプロンプト（シミュレーションの状態の保存と復元）

2026-12-26 作成。KJ の依頼「１のプロンプトを作成して」（提案 1「レースの状態を保存して途中から始められる仕組み」）を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

## これは何か
今は、レースの一部分（たとえば 7 周目のピットの入口）を確かめるだけでも、レースを頭から走らせている。CLAUDE.md 9 節（KJ の検証の方針、2026-12-26）は「途中から再開できるならそうする」と書いているが、今の master には途中の状態を保存して復元する仕組みが無い。このプロンプトは、KJPC の AI に次を作らせる。

1. レースの途中の状態がどこに何があるかを全部数える（何も変えない）。→ 止まる
2. 設計（何を保存するか、どう復元するか、不変条件をどう守るか）を書き、独立した点検を受ける。→ 止まる
3. メモリの中で保存・復元し、「頭から止めずに走らせた結果」と「途中で保存して新しく始めた結果」が 1 ビットも違わないことを、毎 tick の比較で証明する。→ 止まる
4. ファイルに保存し、別のプロセスで読み込んでも同じになることを証明する。コードや素材が違う保存は断る。→ 止まる
5. 「N 周目から K 秒」「T 秒から K 秒」を走らせる道具、場面の型（スタート、追い抜き、ピットの入口、壁からの復帰）、1 回のレースから周ごとの保存をまとめて作る仕組み、使い方の文書。CLAUDE.md 9 節の「仕組みは見当たらない」の行を、使い方の案内に直す。→ 止まる

レースの計算の振る舞い、UE のアプリ、ネイティブの ABI、製品プリセットのダイジェスト 7 種は変えない。push もマージもしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: 変えているのは `crates/sim-driver/`、`crates/sim-core/src/world.rs`、`crates/sim-session/src/lib.rs`、`drive_review`。このプロンプトは、保存のための部品を同じ型（Driver、World、RaceSession）に足すので、**同じファイルにぶつかる**。しかも走行の作業が足す新しい判断の記憶も保存に入れる必要がある。だから **走行の作業が master に入ってから貼る** のが確実。早く貼った場合は、AI が準備で気づき、第0段（読むだけ）まで進めて止まって聞く。
- **最適化（PR #88）・F1（PR #71）・車の音（PR #85）**: どれも `crates/**` に触らないので、ファイルはぶつからない。並べて動かしてよい。ただし最適化の作業が速さを測っている間に cargo を回すと、その測定が汚れた回になる（最適化の側が自動で測り直す）。このプロンプトは cargo を長く回す前に、測定中らしければ待つ。
- この作業が master に入ると、走行・音・F1・最適化のどの検証でも「場面の少し前から数十秒」で確かめられるようになる。走行の作業の残り（製品でスイッチを入れる段など）の前に入っていると効果が大きい。

## このプロンプトが触るファイル
- 変える（読み出し・入れる部品を足すだけ。計算は変えない）: `crates/sim-session/src/lib.rs` と同じクレートのほかのファイル、`crates/sim-core/src/`（world.rs ほか）、`crates/sim-race/src/`、`crates/sim-driver/src/`・`crates/sim-vehicle/src/`（凍結クレート。derive や保存用の部品の追加だけで、点検を受けてから）、必要なら `crates/sim-line/`・`crates/sim-track/`・`crates/sim-math/`。
- 新しく作る: 保存の形の小さなクレート（例 `crates/sim-snapshot`、Contract で決める）、`crates/sim-session/tests/snapshot_resume.rs`、`crates/sim-session/examples/snapshot.rs`、`docs/snapshot/`、DECISIONS.md の ADR 1 つ。
- 第4段で少し直す: `drive_review.rs`・`collision_eval.rs`（`--from` と `--for`。走行の作業が master に入っていなければ作らない）、CLAUDE.md 9 節と AGENTS.md の 1 行。
- 触らない: `ue/**`、`crates/sim-ffi` の ABI、`crates/sim-wasm` の公開の形、`assets/**`。

## 段の一覧
- 準備: 作業フォルダ `build\wt-snapshot-YYYYMMDD` とブランチ `snapshot-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 状態の棚卸し → **止まる**
- 第1段: Design Contract と ADR、独立した点検 → **止まる**
- 第2段: メモリの中での保存と復元、ビット一致の証明 → **止まる**
- 第3段: ファイルへの保存、別のプロセスでの証明、合わない保存を断る → **止まる**
- 第4段: 道具、場面の型、周ごとの保存、測る道具とのつなぎ、文書、時間の比較、最後の全部の確認 → **止まる**

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-snapshot-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイルは同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す。
4. UE は使わないので、GPU やアプリのビルドは要らない。時間がかかるのは、各段の最後の長い証明の組（製品プリセット 7 種をそれぞれレースの終わりまで、止めない走りと比べる）。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **止まる所**: 既定は各段のあと（5 回）。減らしたいなら「第1段と第4段のあとだけ止まって」などと書き足す。
2. **保存の形**: 既定は外部のクレートを足さない自前の小さな形（f64 はビットのまま）。serde などを足してよいなら書き足す（足すには KJ の OK が要る）。
3. **合わない保存の扱い**: 既定は、コード・素材・設定が保存のときと違えば読み込みを断る。`--carry-over` を付けたときだけ読み込み（持ち込み）、結果に「ゲートに使わない」の印を付ける。持ち込みも使わせたくなければ「持ち込みは作らない」と書く。
4. **場面の型**: 既定は start、overtake、pit-entry、wall-recovery の 4 つは必ず、余裕があれば rain と finish。
5. **周ごとの保存**: 既定は先頭の車が周に入るたびに 1 つ。秒ごと（例 60 秒ごと）にしたいなら書き足す。
6. **置き場所**: 既定は `target\snapshots\`（git に入れない）。
7. **プレイヤーが運転する試乗のセッション**: 既定は保存の対象にしない（保存しようとしたら断る）。
8. **UE のアプリから途中の状態で始める**: 既定は作らない（ABI とアプリを変えるので、報告に案として書くだけ）。
9. **製品プリセットのダイジェスト 7 種の道具**: 既定は今までどおり audit_digest.rs.txt を一時的に写して使い、コミットしない。正式な道具（examples/preset_digest.rs など）として入れてよいなら書き足す。
10. **測る道具とのつなぎ**: 既定は、走行の作業が master に入っていれば drive_review・collision_eval に `--from`・`--for` を足す。入っていなければ案として書くだけ。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- **途中の保存・復元は無い**: `RaceSession`（crates/sim-session/src/lib.rs、2,889 行）、`World`（crates/sim-core/src/world.rs、2,562 行、70 ほどのフィールド）、`Driver`（crates/sim-driver/src/driver.rs）、`RaceControl`（crates/sim-race/src/state.rs）はどれも Clone を持たない。sim の型（sim-wasm・sim-ffi を除く）約 400 のうち、Clone の無いものが約 110（sim-driver 69、sim-core 9、sim-track 8、sim-race 7、sim-session 6、sim-line 6、sim-vehicle 5。derive の行を数えた概算）。`Vehicle` と sim-math の `Rng` は Clone で、Rng は状態ごと写せる。
- **乱数**: World は乱数を持たない。乱数は各 Driver が自分の系列を持つ（world.rs のコメント）。
- **プロセス全体の値**: crates/sim-driver/src/lateral_control.rs に static の `CACHE`（`OnceLock<Mutex<HashMap<[u64; 14], Arc<LateralGains>>>>`、計算の結果の使い回し）、sim-core/src/prof.rs に計測用の thread_local（`sim-profile` の機能のときだけ）、pool.rs の StepPool（どのスレッド数でもビット一致、step_pool_equivalence.rs）。
- **ダイジェスト**: sim-wasm の `RaceView::state_digest` は外から見える値（姿勢、テレメトリ、car_status、sim tick）の FNV-1a で、中の状態は入らない。製品プリセットの 7 種は docs/audit/2026-12-21/audit_digest.rs.txt（app5、gt3_5、gt3_5_rain、gt3_8、legacy、road、road_rain）。早送りと通常再生の一致の試験（sim-wasm の chunked_stepping_matches_frame_stepping）と、2 本を毎ステップのビットで比べる試験（step_pool_equivalence.rs）が先例。
- **今の「途中から」に近いもの**: `World::set_lap_credit`（周回の数を前から足しておくだけ）、sim-wasm の早送り、アプリの SeekSeconds（ワーカーが先に計算して記録した所の中を再生で移動するだけ。SimWorker・SimRecording）。どれも状態の復元ではない。
- **測る道具**: drive_review（tag、F5〜R8、seed、秒の既定 1200、CSV の間隔、assets）、collision_eval（`<gt3|road|formula> <seed> <本数>`、5 周、最大 900 秒）。どちらも tick 0 から自分の集計を積む。
- **不変条件**: CLAUDE.md 5 節 8 番「VehicleState を Vehicle::step() 以外から書き換えない」。復元は構築の途中の初期化としてだけ値を入れる形にし、点検で確かめる。sim-vehicle と sim-driver は凍結クレート（CLAUDE.md 2 節）。
- **CI**: master は既知の 2 件（paired_handover、formula_narrow_outward_wall）で赤。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のレースの計算（Rust の crates/）に、「レースの途中の状態を保存して、そこから続きを走らせる」仕組みを作ってください。目的は検証を速くすることです。今は 7 周目のピットの入口を確かめたいだけでも、レースを頭から走らせています。保存した状態から始めれば、その場面の少し前から数十秒だけ走らせて済みます。この KJPC で作業し、対象は今の origin/master です。UE のアプリ（ue/）、レースの結果、製品プリセットのダイジェストは変えません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第4段の報告まで続けます（止まる条件に当たったら、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 状態の棚卸し（何も変えない）。レースの途中の状態がどこに何があるかを全部数える。→ 止まる
- 第1段: 設計（Design Contract）と独立した点検。→ 止まる
- 第2段: メモリの中での保存と復元。続きがビット単位で同じになることの証明。→ 止まる
- 第3段: ファイルへの保存と、別のプロセスでの復元。→ 止まる
- 第4段: 「N 周目から K 秒」「T 秒から K 秒」を走らせる道具、短い場面の型（スタート、追い抜き、ピットの入口、壁からの復帰）、1 回のレースから途中の状態をまとめて作る仕組み、使い方の文書。最後に全部の確認を 1 回。→ 止まる

## 検証の決まり（KJ の指示。どの段もこれに従う）
**2026-12-28 の改訂（KJ「変更していない部分については検証の必要はない」「検証なんか数分で終わらない？」。この文書のほかのどの行よりも優先する）:**
- 確かめるのは、変えた所だけ。走らせる前に `git diff --stat origin/master...HEAD` を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（別の crate、UE、素材、音、画面）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、長い証明の組、`run_checks.py --level merge` の全部、画像の全部、速さの測定、受け入れの一式）は、走らせる前に止まり、何を・なぜ・見込みの時間を書いて KJ の「はい」を待つ。
- `cargo test --release` の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す。KJPC では変えた crate の試験だけ（`cargo test --release -p <crate>`、関わる試験の名前で絞る）。
- この文書の「段の最後」「全体の確認」「基準の記録」に並べた確認も、その段の差分が触れたものだけを回す。基準の値は `tools/check/digests.json` と CI の結果にあるので、取り直さない。
- ゲートの基準は緩めない。差分がダイジェスト（レースの計算、assets）や見た目（描き方、素材）に触れたら、そのゲートを 1 回回す。触れていなければ回さない。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由を書く。
CLAUDE.md の 9 節（AGENTS.md も同じ中身）を全部守る。要点:
1. 走らせる前に、何をどの値で確かめるか、どの長さで足りるかをメモに書く。決めずに走らせない。
2. 走らせた回は target\snapshot-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、入力のハッシュ、ログ、決めた間隔ごとの状態の指紋（下の「言葉の意味」）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。一部を見るためだけにレースを走らせ直さない。
3. 比べるのは短い区間から。証明の試験は、まず数百〜数千 tick の短い組で通し、長い組は段の最後にまとめて 1 回だけ（10 分を超えるなら、見込みの時間を書いて KJ の「はい」のあと）。
4. 早めに打ち切る: 2 本の走りを比べるときは決めた間隔ごとに指紋を比べ、最初に違った区間で止めて、その区間を 1 tick ごとに比べ直して最初に違った tick と値を探す。残りは走らせない。
5. 製品プリセットのダイジェスト 7 種は、その段の差分がレースの計算か assets に触れたときだけ、段の終わりに 1 回。長い証明の組は 10 分を超えるなら、見込みの時間を書いて KJ の「はい」のあと。cargo test --release の全部は KJPC で回さず、CI に任せる。
6. ゲートは緩めない: ダイジェストの完全一致を省いたり、「ほとんど同じ」で合格にしたりしない。
7. 報告に、走らせた回数と時間（フルレースの回数、打ち切った回数、ログで済ませた回数）を書く。

## 言葉の意味
- 状態の保存（スナップショット）: ある sim tick の終わりの、レースの続きを決める値の全部。構築のあとに変わらないもの（コース、車の諸元、走行ライン、ピットの定義など）は、保存せずに同じ設定から作り直してよい。その場合は、作り直したものが保存のときと同じであることを、ハッシュで確かめる。
- 復元: 同じ設定で新しいセッションを作り、保存した値を入れて、その tick から続けられる形にすること。動いているセッションの途中に値を書き戻すことではない。
- 続きが同じ（ビット単位で同じ）: 頭から止めずに走らせた走り A と、tick T で保存して新しいセッションに復元し、そこから走らせた走り B が、T から T+K まで、毎 tick の全車の状態・入力・レースの状態で 1 ビットも違わないこと。T+K の時点で A と B を保存し直したものが、バイト単位で同じであることも含む。
- 状態の指紋: 決めた間隔ごとに取る、比べるための値。少なくとも次の 2 つ。(1) 外から見える値の指紋（sim-wasm の RaceView::state_digest と同じ作り。車体と車輪の姿勢、テレメトリ、car_status、sim tick）。(2) 中身の指紋（保存の形にした全部の値のハッシュ）。(1) だけでは中の状態（ドライバーの判断、乱数、ピットの段取り）の違いを見逃すので、(2) を必ず使う。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取り、1 ビットも違わないこと。写したファイルは終わったら消し、コミットしない（第4段で正式な道具にするかは KJ が決める。下の既定 9）。
- 同じコードの復元と、違うコードへの持ち込み: 保存したときと同じコード・同じ素材で復元するのが「同じコードの復元」で、証明とゲートに使えるのはこれだけ。走行ロジックを変えたあとのコードに古い保存を読み込むのは「持ち込み」で、「この場面で新しい判断がどう動くか」を早く見るためのもの。持ち込みの結果は、新しいコードで頭から走らせた結果とは違う（その tick までの走りが違うはずだから）。持ち込みの結果を、ダイジェストや合否の証拠に使わない。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。
- ue/**（UE のアプリ）と crates/sim-ffi の ABI（sim_ffi.h、SimRaceSetup の形）、crates/sim-wasm の公開の形。この作業は Rust の中だけで完結させる。アプリから途中の状態で始める案は、報告に書くだけにする。
- レースの計算の振る舞いを変えること。保存と復元のために足すのは、値を読み出す・入れる・比べるための部品だけ。既存の計算の式、順番、乱数の使い方、既定のスイッチは変えない。
- assets/**（コース、車の諸元、音声など）の変更。
- CLAUDE.md 5 節の CRITICAL の不変条件に反すること。特に 8 番（VehicleState を Vehicle::step() 以外から書き換えない）と 1 番（AI は位置や速度を直接書き換えない）。復元は、新しいセッションを作るときの初期化（spawn と同じ立場）としてだけ値を入れる。動いているセッションの途中で状態を書き戻す経路、AI やドライバーが使える経路は作らない。どう守るかは第1段の Design Contract に書き、点検を受ける。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートを入れること（Cargo.toml に crates.io の依存を足すこと）、ソフトやツールを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（PR #87 のプロンプトの作業ブランチ driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-driver/、crates/sim-core/src/world.rs、crates/sim-session/src/lib.rs、crates/sim-session/examples/drive_review.rs のどれかを変えている。このときは第0段（読むだけ）まで進めて止まり、「走行の作業が master に入ってから第1段に進むか、今の master で進めて後で取り込み直すか」を聞く。
- 基準を同じ条件で 2 回取って、ダイジェストか指紋が違った（決定性が崩れている）。
- 自分の変更で製品プリセットのダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 続きが同じにならず、原因を 2 回直しても合わない。合格の基準を緩めたくなったときも止まる。
- 凍結クレート（crates/sim-vehicle/**、crates/sim-driver/**）で、値を読み出す・入れるための部品を足す以上の変更が要る。第1段の点検で REJECTED になった。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち crates/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、最適化（optimize-*）、F1（f1-*）、車の音（sound-*）。走行の作業が master に入っているか（`git log origin/master --oneline -- crates/sim-driver` と HANDOFF.md の記述）を記録する。結果は docs/snapshot/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、第0段まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - `git worktree add build\wt-snapshot-YYYYMMDD -b snapshot-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - この作業は Rust だけなので、ue\Content のジャンクションは要らない。tools/worktree/new_worktree.ps1 が origin/master にあれば、それで作ってよい（最適化の作業 PR #88 が作る予定のもの）。
   - 続けて `git fetch origin snapshot-prompt-2026-12-26` と `git checkout origin/snapshot-prompt-2026-12-26 -- docs/snapshot/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中（build\wt-snapshot-YYYYMMDD\target）にする。本体の target を共有しない（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo を回すと、その測定が「汚れた回」になる（最適化の作業の bench.py が自動で止めて測り直す）。cargo を長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い試験だけを先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\snapshot-YYYYMMDD\（git の外。ログ、保存したファイル、CSV）。文書は docs\snapshot\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（とくに 2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md。
2. 状態を持つ所: crates/sim-session/src/lib.rs（RaceSession、Pb2Config、StageCWiring・PitWiring・StrategyWiring、CheckerResults、team_pit.rs、player.rs）、crates/sim-core/src/world.rs（World と VehicleEntry）と sim-core/src/ のほかのファイル（contact、consumables、engagement、wake、venue_wall、pool、prof）、crates/sim-driver/src/driver.rs ほか（Driver と、その中の判断・記憶・乱数）、crates/sim-vehicle/src/（Vehicle、VehicleState、タイヤ・燃料などの消耗）、crates/sim-race/src/（RaceControl、PitControl、LapTimer、StrategyAi、Classification、RaceTiming）、crates/sim-math/src/rng.rs（Rng は Clone で状態ごと写せる）。
3. 決定性と比べ方の先例: crates/sim-session/tests/step_pool_equivalence.rs（2 本の走りを毎ステップのビットで比べる形）、crates/sim-wasm/src/lib.rs の state_digest と chunked_stepping_matches_frame_stepping（早送りと通常再生のビット一致）、crates/sim-wasm/examples/race_digest.rs と tools/race_digest_wasm.mjs、crates/sim-core/tests/pb2_acceptance.rs と pb2_scratch/runner.rs、docs/audit/2026-12-21/audit_digest.rs.txt。
4. 測る道具: crates/sim-session/examples/drive_review.rs（引数は tag、F5/F8/G5/G8/W5/W8/R5/R8、seed、秒（既定 1200）、CSV の間隔、assets）、collision_eval.rs（`<gt3|road|formula> <最初の seed> <本数>`、5 周、最大 900 秒）、diag_lap1_contacts.rs、passes.rs、battle_diag.rs、incident_eval.rs。どれも tick 0 から自分の集計を積むので、途中から始めたときに何が変わるかを読む。
5. アプリの「移動」: ue/Source/RaceSpectator/SimWorker.* と SimRecording.*、RaceSpectatorGameMode.cpp の SeekSeconds と RunScript の seek:。アプリはワーカーがレースを先に計算して記録し、記録済みの所の中を再生で移動している。状態の復元ではない（読むだけ。変えない）。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「correctness / determinism / simulation integrity を左右する重大変更」と「凍結クレート」に当たるので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の棚卸しを渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。REJECTED なら直して点検を受け直す。第2段〜第4段の報告の前にも、同じ形で点検を受ける。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。「読み出し・入れる部品を足すだけ」のコミットと「道具や試験を足す」コミットを混ぜない。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 状態の棚卸し（何も変えない）
結果は docs/snapshot/YYYY-MM-DD/00-inventory.md と state-fields.csv。数字は grep やスクリプトで出し、出し方も書く。
1. RaceSession から下へ、持っているものを全部たどる（RaceSession → World → VehicleEntry・Driver・Vehicle → その中の型、RaceControl ほか）。型ごと・フィールドごとに、state-fields.csv に 1 行（crate、ファイル、型、フィールド、型の名前、Clone・Debug・PartialEq があるか、下の分類、根拠）を書く。
2. 分類:
   - A 構築のあとに変わらない（コース、諸元、ライン、ピットの定義、焼いた表、スイッチの値）。保存せず作り直す候補。本当に変わらないか、書き換える関数（set_…、attach_…）がレース中に呼ばれていないかで確かめる。
   - B レースの途中で変わる状態（車の状態、ドライバーの判断と記憶、乱数、ピットの段取り、計時、順位、旗、天気・路面、リタイアの予定、ラップの記録、追い抜きの記録など）。保存する。
   - C 毎 tick 作り直す作業用の入れ物（input_buf、neighbour_scratch などの scratch）。読む前に必ず全部書かれるなら保存しなくてよいが、その根拠（どの関数がいつ全部書くか）を書く。少しでも前の tick の値が残って読まれるなら B に入れる。
   - D 読み出しだけの記録（passes、engagement の記録、decision_prev、診断の値）。レースの計算に戻らなくても、外に見える値やダイジェストに入るなら保存する。
   - E プロセス全体の値（crates/sim-driver/src/lateral_control.rs の static CACHE、prof.rs の thread_local、pool.rs の StepPool と原子変数、そのほか static・OnceLock・thread_local）。結果に効かないことの根拠を書く（例: キャッシュの中身が入力だけで決まり、空のときと入っているときで同じ値を返す）。第3段の「別のプロセスでの復元」でも確かめる。
   - F 参照の形（Arc、&'static str、借用、関数ポインタ）。保存の形をどうするか（作り直す、番号にする、など）を書く。
3. 数える: 型の数、Clone が無い型の数（crate ごと）、B の値の大きさの見込み（24 台の 1 回の保存で何 KB か）。
4. 今の速さを測る（短く）: 製品プリセット（GT3 5 周、Road 5 周、Formula 5 周）で、1 秒分のレースの計算にかかる時間（例: 先頭の 60 秒を 1 回）。フルレース 1 本の時間の見込みを出し、「7 周目のピットの入口の前 10 秒から 30 秒だけ」を確かめるときに何倍速くなるかの見込みを書く。
5. 今の「途中から」に近いもの: World::set_lap_credit（周回の数を前から足しておく入力）、sim-wasm の早送り、アプリの seek。それぞれが状態の復元とどう違うかを 1 行ずつ書く。
6. 道具の集計: drive_review・collision_eval ほかが tick 0 から積んでいる集計（発進の時刻、接触の数、最良ラップ、周回の合計など）のうち、途中から始めると意味が変わるものの表。
7. ここで報告して止まる。報告: 状態の地図（分類ごとの数と主な例）、Clone の無い型の数、保存の大きさの見込み、速くなる見込み、気になる点（とくに E と C）。

## 第1段: 設計（Design Contract）
docs/snapshot/YYYY-MM-DD/DESIGN-CONTRACT.md に書き、DECISIONS.md に ADR を 1 つ足す（書き方は DECISIONS.md のとおり）。書いたら独立した点検を受け、報告して止まる。決めること:
1. 保存の中身: 第0段の B・D をどう持つか。A を作り直すときに確かめるハッシュ（コースの JSON、諸元の JSON、ピット、会場の JSON、Pb2Config の全部の値、seed、arm、スイッチ、configure_venue_walls・configure_contact_consequence・schedule_retire・set_step_pool の有無）。
2. 復元の入口: 例として `RaceSession::save_state(&self) -> SessionState` と、`RaceSession::resume(track, spec, pit, seed, arm, &config, &SessionState) -> Result<RaceSession, …>`（作ってから値を入れ、返すまで外からは触れない）。名前と形は棚卸しから決める。不変条件 5 節 1 番・8 番との関係: 値を入れるのは構築の途中だけで、VehicleState を入れるのは sim-vehicle の中の初期化の関数だけ（spawn と同じ立場）にし、レース中に呼べる経路を型で作れないようにする方法を書く。
3. 凍結クレート（sim-vehicle、sim-driver）で足すもの: 値を読み出す・入れるための部品（derive の追加、または保存用の trait の実装）だけ。計算の式・順番・既定は変えない。足す行の見込みを書く。
4. 保存の形（第3段）: 既定は、外部のクレートを足さない小さな自前の形（新しいクレート crates/sim-snapshot か sim-math の中の小さな部品。f64 はビットのまま、NaN の中身も保つ）。JSON は NaN と無限大を持てないので、中身には使わない（見出しだけなら可）。見出しに、形の版、作ったコミット（git rev-parse HEAD と、作業ツリーに変更があったか）、crates/ と assets/ の中身のハッシュ、設定の全部、sim tick を入れる。
5. 合わないときの扱い: 形の版、コード、素材、設定のどれかが違えば、既定では読み込みを断る（何が違うかを出す）。`--carry-over`（持ち込み）を付けたときだけ読み込み、結果のすべての出力とログの先頭に「持ち込み。ゲートに使わない」と書く。新しいコードで足された値は、構築のときの値のままにし、どの値がそうなったかを出す。
6. 証明の作り（第2段・第3段）: 走り A（止めない）と走り B（T で保存、新しいセッションに復元、T+K まで）を、毎 tick の中身の指紋と外の指紋で比べる。T+K で両方を保存し直してバイト単位で比べる。保存→復元→すぐ保存が同じバイトになること（往復）。比べる組（下の「証明の組」）。
7. 抜けを見つける仕組み: 保存の形に入れ忘れた値があっても、短い組では違いが出ないことがある。そこで、(a) 型ごとに「保存の形に入れたフィールドの一覧」と「型のフィールドの一覧」を比べ、足りなければ試験が落ちる仕組み（例: 構造体を分解して全部のフィールドに名前で触れる書き方にして、フィールドを足すとコンパイルが通らなくなる形）を入れる。(b) 復元したあと、B のフィールドを 1 つずつわざと初期値に戻すと指紋が違ってくることを、主なフィールドで確かめる（試験の感度の確認。全部でなくてよい。どれで確かめたかを書く）。
8. 走行ロジックの作業との関係: 走行の作業が足した状態（新しい判断の記憶、スイッチ）も保存に入れること。取り込み直したときに (a) の仕組みで入れ忘れが分かること。
9. 使い方の形（第4段）: 道具の名前と引数、場面の型、途中の状態の置き場所と、古くなったものの見分け方。
10. 変えないもの: レースの計算、ue/、sim-ffi の ABI、sim-wasm の公開の形、製品プリセットのダイジェスト 7 種、WASM とネイティブの一致。
11. 合格の基準と、段ごとの止まる所（このプロンプトのとおり）。

## 第2段: メモリの中での保存と復元
1. Contract のとおりに、読み出し・入れる部品を足す。足すたびに `cargo build --release` と、短い試験（下の 3 の短い組）を回す。
2. 製品プリセットのダイジェスト 7 種を、段の最後に 1 回取る（部品を足しただけで変わらないことの確かめ）。
3. 証明の試験を crates/sim-session/tests/snapshot_resume.rs（名前は Contract で決める）に足す。
   - 短い組（毎回の cargo test に入れる。全部で数十秒以内）: GT3 製品プリセット（app_gt3(true, 5).with_desktop_pits()、seed 0x6C0A_0051）で、カウントダウンの途中・青信号の直後・発進の混戦の中の 3 点で保存し、それぞれ 600 tick 先まで毎 tick 比べる。Road（app_road_laps(5)）と Formula（app(false, 5).with_desktop_pits()）で 1 点ずつ。往復の試験。わざと 1 tick ずらすと違うことの確かめ（感度）。
   - 長い組（`#[ignore]`。段の最後に 1 回）: 下の「証明の組」。
4. 証明の組（長い組）: 製品プリセット 7 種と同じ設定（雨と 8 周を含む）の各々で、次の場面の少し前で保存し、そこから 60 秒（3600 tick）と、レースの終わり（チェッカーのあと、結果が決まるまで）まで比べる。場面は、道具で見つけた実際の時刻から選ぶ: 青信号の 2 秒前、1 周目の最初の接触、追い抜きの最中（passes の記録）、ピットに入る車がピットの入口の 5 秒前（ピットのある組）、ピットの作業の最中、壁に当たって戻る最中（rejoin が動いている車がいる tick）、雨の組の途中、最後の周、チェッカーの直後。どの組でも、最初の tick から最後まで、中身の指紋と外の指紋が全部一致し、終わりの保存がバイト単位で同じこと。レースの終わりまで比べるのは、各プリセットで青信号の 2 秒前の点と、ピットの前の点（ピットの無い組は 1 周目の接触の点）の 2 つだけにし、ほかの点は 60 秒にする。終わりまで比べるのは、遅れて効く値（ピットの戦略、タイヤの摩耗、リタイアの予定、結果の集計）の入れ忘れを見つけるため。手間を減らすため、止めない走り A はプリセットごとに 1 回だけ走らせ、そのときに全部の点の保存と毎 tick の指紋をファイルに残す。保存から始めた走り B は、そのファイルと比べる（A を何度も走らせない）。
5. 決まった時間で終わらないときは、最初に違った tick と、違った値（どの車のどのフィールドか）を出す小さな比べる道具を作り、それで直す。原因と直し方を notes.md に書く。
6. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release（既存の失敗は master と同じ 2 件 paired_handover と formula_narrow_outward_wall だけで、ほかに新しい失敗が無いこと）、clippy、fmt、ダイジェスト 7 種、長い組 1 回、WASM とネイティブの一致（tools/race_digest_wasm.mjs と race_digest。wasm のビルドが KJPC でできないときは、そう書く）。独立した点検を受け、報告して止まる。

## 第3段: ファイルへの保存と、別のプロセスでの復元
1. Contract の形で、保存をファイルに書き、読む部品を作る。見出しと中身を分け、見出しだけを人が読める形で出せるようにする（`--info`）。
2. 別のプロセスでの証明: プロセス 1 で T まで走らせて保存し、プロセス 2（新しく起動したもの。キャッシュが空の状態）で読み込んで T+K まで走らせ、止めずに走らせたプロセス 3 と比べる。プロセス全体の値（第0段の E）が結果に効かないことの確かめになる。短い組と長い組の両方。
3. 断る試験: 形の版・コミット・素材のハッシュ・設定のどれかを変えた保存を読むと、何が違うかを出して断ること。`--carry-over` では読み込み、出力に印が付くこと。
4. 大きさと時間を測る: 1 回の保存の大きさ、書く・読む時間（製品プリセットの 24 台）。
5. 段の最後の確認は第2段の 6 と同じ。独立した点検を受け、報告して止まる。

## 第4段: 使う道具と場面の型
1. 道具: crates/sim-session/examples/snapshot.rs（名前は Contract で決める）。
   - `save <case> --seed <seed> --at <場所> --out <ファイル>`: <case> は製品プリセットの 7 種と同じ名前、F5/G5/R5 などの drive_review の名前も受ける。<場所> は `tick:<n>`、`t:<秒>`（青信号からの秒）、`lap:<N>`（先頭の車が N 周目に入った tick）、`lap:<N>:car=<番号>`、どれにも `-<秒>` で少し前を付けられる（例 `lap:7-10s`）。
   - `run <ファイル> --for <秒> [--log <CSV>] [--fp-every <tick>]`: そこから K 秒走らせ、決めた間隔の指紋と、drive_review と同じ列の CSV（全車の s、速度、ペダル、原因の列など）を出す。
   - `verify <case> --seed <seed> --at <場所> --for <秒>`: 止めない走りと保存から始めた走りを比べ、最初に違った tick と値を出す（第2段の比べる道具）。
   - `checkpoints <case> --seed <seed> --every lap|<秒> --out <フォルダ>`: 1 回のレースを走らせながら、先頭の車の周ごと（既定）の保存をまとめて作る。あとから「何周目から」をすぐ選べる。
   - `scenario <型> <case> --seed <seed> [--index <k>]`: 下の場面の型の保存を作る。
2. 場面の型（実際のレースの記録から時刻を見つけて、少し前で保存する。見つけ方は記録の値から決め、Contract に書く）:
   - start: 青信号の 2 秒前から 40 秒（発進と 1 コーナー）。
   - overtake: passes の記録の追い抜きの 8 秒前から 15 秒。
   - pit-entry: ピットに入る車がピットの入口の 10 秒前から、ピットを出て 5 秒まで。
   - wall-recovery: 壁に当たって rejoin が動き始める 3 秒前から、走りに戻るまで（Formula の組。走行の作業が直した復帰の確認に使う）。
   - 余裕があれば: rain（雨の組の途中のピット）、finish（最後の周からチェッカーのあと）。
   各型の保存を、どの case・seed・tick から作ったかを target\snapshots\scenarios.json に書く（case、seed、コミット、tick、理由、長さ）。
3. 置き場所と古さ: 保存は target\snapshots\<コミットの短いハッシュ>\<case>-<seed>\ に置く（git に入れない）。道具は、今のコードのハッシュと見出しが合わない保存を、持ち込みとして扱うか断る（第3段の 3）。
4. 測る道具とのつなぎ: drive_review と collision_eval に `--from <ファイル>` と `--for <秒>` を足し、途中から始めた区間だけの集計を出す（tick 0 から積む集計は、区間の集計だと分かる名前にする。第0段の 6）。走行の作業がこの 2 つを変えていて、まだ master に入っていないときは、ここは作らずに案として書く。
5. 文書: docs/snapshot/README.md（3 行で始め方、場面の型の一覧、持ち込みの注意、ゲートには同じコードの復元だけを使うこと）。CLAUDE.md 9 節と AGENTS.md の「2026-12-26 時点で RaceSession に途中状態の保存・復元の仕組みは見当たらない。ない間は…」の行を、「保存から再開する道具は docs/snapshot/README.md。確かめたい場面の少し前から走らせる」に直す（2 つは同じ中身に保つ）。
6. 効果を測る: 例として「GT3 5 周の 4 周目のピットの入口を 30 秒だけ確かめる」を、頭から走らせる場合と保存から走らせる場合で時間を比べ、表にする。製品プリセット 3 種で同じことをする。
7. 最後の確認を 1 回（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release、clippy、fmt、ダイジェスト 7 種、長い証明の組、別のプロセスでの証明、WASM とネイティブの一致。独立した点検を受け、報告して止まる。

## 報告（各段の終わり）
KJ が読むので、短く、日本語の普通の言葉で。最初の 3 行で「何ができたか」「レースの結果（ダイジェスト）は変わっていないか」「KJ に決めてほしいこと」が分かるようにする。そのあとに、段に応じて:
- 第0段: 状態の地図、Clone の無い型の数、保存の大きさと速くなる見込み、気になる点。
- 第1段: Contract の要点（保存の中身、復元の入口と不変条件の守り方、凍結クレートで足す行の見込み、保存の形、合わないときの扱い）と点検の結論。
- 第2段・第3段: 証明の組の表（組ごとに、保存した tick、比べた長さ、一致したか）、見つけた入れ忘れと直し方、大きさと時間。
- 第4段: 道具の使い方の例（コピーして使える 3〜5 行）、場面の型の一覧、時間の比較の表。
- どの段も: 走らせた回数と時間、不合格・未解決・試していないもの（理由つき）、ほかの作業との関係（どのファイルを避けたか、取り込み直しが要るか）、KJ に決めてほしいこと（番号つき）。
最後に、準備 3 で記録したもの（本体のブランチ、master、ほかの作業ツリー）が変わっていないことを確かめて書く。
```

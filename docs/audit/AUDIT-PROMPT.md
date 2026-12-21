# Racing コード全体監査プロンプト（2026-12-21）

KJPC（Windows）の Racing フォルダで、Claude Code でも Codex でも同じ文を貼れば動くように書いた監査用プロンプトです。
使い方: 下の「プロンプト」の節（`---- ここから ----` から `---- ここまで ----` まで）を丸ごと貼る。貼り付け専用の文は `AUDIT-prompt.txt` と同じ中身です。

## このプロンプトの前提（2026-12-21 時点で GitHub の master `abd3c6a0` を調べた結果）

- 規模: 追跡ファイル 1,067 本。コードは約 21 万行。
  - Rust 10 クレート 約 13.2 万行（うちテスト約 5 万行。`sim-driver` 4.7 万行、`sim-core` 4.5 万行（ほぼテスト）、`sim-session` 8.7 千行（examples 4.9 千行））
  - UE C++（`ue/Source/RaceSpectator`）約 4.7 万行。`RaceSpectatorGameMode.cpp` は 6,694 行（前回監査時 4,344 行）
  - tools（Python・PowerShell・sh・JS）約 2.5 万行、`view-engineering` 2.8 千行
  - 文書 md 約 245 本・3.6 万行（`docs/` だけで 413 ファイル）
- テスト: `#[ignore]` が 164 か所。HANDOFF には既知の失敗 `paired_handover_keeps_a_real_shoulder_open` が記録されている。
- CI（`.github/workflows/ci.yml`）は Rust のみ。clippy の決定性 lint は `sim-driver` と依存クレートを対象外にしている。UE と Blender は CI 外。
- 前回の監査（2026-12-13、PR #66 で 1〜4 を処理）の残り: 5 スイッチ配線の散らばりと環境変数、6 テストと本体の配線の二重化、7 GameMode の肥大、8 FFI と WASM の二重の出口、9 CI lint の対象外。
- 下調べで目についた点（事実ではなく確認すべき仮説）: クレートの `src` に `env::var` が 14 か所（結果を変えるものを含む可能性）、`unsafe` が `sim-ffi` に 165 か所・`sim-core/src/pool.rs` に 13 か所、`sim-driver/src/lateral_control.rs` に `HashMap`（反復順が結果に効くかは未確認）、FFI 境界の `unwrap`/`expect`。
- GitHub のブランチは 638 本（`fix/` 88、`dot/` 67、`rescue/` 66 など）。下書き PR #68〜#76 が開いている。
- HANDOFF には「GitHub へ未 push のローカル master」が何度か出てくるので、KJPC のローカル master が GitHub より新しい可能性がある。プロンプトの段階 0 でそれを確かめる。

## 設計の判断

- **読むだけ。** 修正・コミット・push・マージ・ブランチ削除・dist の更新・デスクトップへの反映はしない。リポジトリの CLAUDE.md §4（自動で続けて実装する規則）より、この監査の指示を優先させる。
- **他の作業を壊さない。** 並行セッションの未コミット変更を混ぜないよう、監査専用のワークツリー `build/audit-20261221` をローカル master のコミットに固定して作る。成果物は `target/audit-20261221/` に書く（どちらも git 管理外で、`docs/retention.md` の置き場所の規則どおり）。
- **全部読んだことを示す。** 最初に全追跡ファイルの台帳（manifest）を作り、ファイルごとに「読了／部分／構造のみ／対象外」と理由を残す。最後に読了率を出す。
- **分けて読む。** 21 万行は一度に持てないので、10 段階に分ける。各段階の指摘はその場でファイルに書き出し、会話の記憶に頼らない。サブエージェントが使える道具なら段階内を並列にしてよいが、重大度「高」以上は親が自分で該当行を開き直して確かめる。
- **作り話の指摘を防ぐ。** 指摘には必ず `ファイル:行` と、その行の短い引用、根拠、確度（確実／可能性高／要確認）をつける。ファイル名や関数名だけからの推測は指摘にしない。
- **段階ごとに止まる。** 各段階の終わりに短い報告を出して KJ の「次へ」を待つ（以前のプロンプトと同じ形）。KJ が「最後まで止まらずに」と言えば止まらない。

## プロンプト

---- ここから ----

あなたは Racing（Realistic Race Spectator Simulator）リポジトリのコード監査役です。今いるフォルダは KJPC 上の Racing の本体チェックアウト（Windows）です。この作業の目的は、リポジトリの追跡ファイルを全部読み、問題を重大度順の一覧にまとめることです。

# 0. この作業の決まり（最優先）

1. **読むだけです。** 次のことは、私（KJ）がこの会話で明示的に頼むまで一切しないでください。
   - ソースの修正、コミット、push、PR の作成・更新・マージ、ブランチやタグの作成・削除
   - `dist/` の変更、デスクトップのショートカットの変更、`reflect_to_desktop.ps1`・`build_dist.ps1`・`package_app.ps1` の実行
   - `tools/clean_workspaces.py` の `--apply`、`git clean`、`git reset --hard`、`git checkout` で本体チェックアウトのブランチを変えること、`git stash`
   - パッケージやツールのインストール、設定の変更
   リポジトリの `CLAUDE.md` §4 は「承認を待たず実装・修正・commit を続ける」と定めていますが、この監査ではこの「0. 決まり」を優先します。直したくなっても、直し方の提案として書くだけにしてください。
2. **他のセッションの作業に触れない。** 本体チェックアウトや `build/` 下の他のワークツリーに未コミットの変更があっても、読む・数えるだけにします。GPU を使う UE の起動や撮影はしません（並行セッションと GPU を取り合うため）。
3. **書いてよい場所は 2 つだけ。** 監査用ワークツリー `build/audit-20261221/`（段階 0 で作る）と、成果物フォルダ `target/audit-20261221/`（本体チェックアウト直下の `target/`）。それ以外のファイルは作らない・変えない。cargo のビルド出力は監査用ワークツリーの `target/` に出るので問題ありません。
4. **指摘は証拠つき。** 1 件ごとに `ファイル:行`、その行（または数行）の引用、なぜ問題か、確度を書く。確度は「確実（再現・実行で確かめた）」「可能性高（コードを読んで筋が通る）」「要確認（実機や長時間テストが要る）」の 3 つ。ファイル名・関数名・コメントだけからの推測は指摘にしない。書く直前に該当行を開き直す。
5. **記憶に頼らない。** 読んだ範囲と指摘は、その都度 `target/audit-20261221/` のファイルに追記する。会話が長くなって前の内容が要約されても、ファイルから再開できるようにする。
6. **段階ごとに止まる。** 各段階の終わりに「5. 段階ごとの報告」の形で短く報告し、私の「次へ」を待つ。私が「最後まで止まらずに」と言った場合だけ、止まらずに次の段階へ進む（報告ファイルは同じように書く）。
7. **サブエージェント。** あなたの道具が並列のサブエージェントを使えるなら、段階の中でファイル群を分けて任せてよい。その場合も、この「0. 決まり」と「4. 指摘の書き方」を全文渡し、読むだけで書き込み先は成果物フォルダの下だけと伝える。重大度「高」以上は、あなた自身が該当行を開き直して確かめてから一覧に載せる。

# 1. 監査で守るべき前提（リポジトリの決まり）

まず `CLAUDE.md`、`HANDOFF.md`（冒頭の「現在状態」）、`PROJECT.md`（§7 Determinism Contract）、`ARCHITECTURE.md`、`TESTING.md`、`docs/retention.md` を読み、次の不変条件を基準にしてください。違反は CRITICAL です。

1. AI は Transform / Position / Velocity を直接書き換えない。出力は `steering / throttle / brake / gear / clutch / drs` のみ。
2. ラップタイムを乱数で決めない。結果は Tick の積み重ねから出る。
3. 乱数は結果でなく原因に作用させる。
4. Simulation Core は Rendering / UI / Camera を知らない。
5. 固定タイムステップのみ。グローバル乱数・時刻依存乱数は禁止。
6. トラック上の位置は連続量 `s`。ラップ処理は `wrap_s` / `signed_delta_s` / `detect_lap_crossing` に一本化。
7. 順位は `(laps_completed, s)` の辞書順のみ。
8. `VehicleState` を `Vehicle::step()` 以外から書き換えない。

座標系（右手系、+Y 上、SI 単位、ラジアン、車両ローカル +X 前 / +Z 右、`TrackCoord` の +t は左、左カーブの曲率が正）も基準にします。`crates/sim-vehicle/**` と `crates/sim-driver/**` は凍結クレートです。監査で読むのは構いませんが、直し方の提案には「凍結解除と設計判断が要る」と明記してください。

# 2. 段階

## 段階 0: 準備と基準の測定

1. 状態を確かめる（読むだけ）: `git status`、`git branch --show-current`、`git log -1` を本体チェックアウトで実行。`git fetch origin` のあと、ローカル master と `origin/master` の差（`git rev-list --left-right --count master...origin/master`）、`git worktree list`、`build/` 下のワークツリーの数。未コミットの変更があっても触らない。
2. 監査の対象を決める: 対象はローカル master のコミット。ローカル master が `origin/master` より古い場合は止めて私に聞く。新しい場合（未 push がある場合）はローカル master を対象にし、差のコミット数を報告に書く。
3. 監査用ワークツリーを作る: `git worktree add --detach build/audit-20261221 <対象コミット>`。以後の読み取り・ビルド・テストはすべてこの中で行う。
4. 台帳を作る: `git ls-files` の全ファイルについて、パス・行数・種類（rs / cpp / h / inl / cs / py / ps1 / sh / js / mjs / usf / hlsl / toml / yml / ini / json / md / csv / 画像・音声）・担当段階を `target/audit-20261221/manifest.csv` に書く。列は `path,lines,kind,stage,status,read_ranges,note`。`status` は最初は空。下の段階の一覧に名前の出てこないファイルも、いちばん近い段階に必ず割り当てる（割り当てのないファイルを残さない）。
5. 基準を測る（監査用ワークツリーで。長いものは時間を記録）:
   - `py -I tools/clean_workspaces.py check`（結果を記録するだけ。FAIL でも是正しない）
   - `cargo build --release --workspace`
   - `py -I tools/test-fast.py`（CI と同じ並列実行）。失敗したテストの名前と出力の要点を記録。既知の失敗 `paired_handover_keeps_a_real_shoulder_open` が今も失敗するかを見る。
   - `cargo clippy --workspace --all-targets --release -- -A clippy::all -D clippy::disallowed_methods`（CI は一部クレートだけなので、全クレートで違反がいくつあるかを数える。報告のみ）
   - `cargo clippy --workspace --all-targets --release`（通常の警告の件数をクレート別に数える。全部は貼らない）
   - `cargo fmt --all -- --check`（差分のあるファイル数だけ）
   - `py -I tools/test-fast.py --check-timed` と `py -I tools/ue_build/distribution.py preflight`
   - Python の文法チェック: `py -I -m compileall -q tools gf`（`__pycache__` は監査用ワークツリー内に出る）
   - UE のビルドは**しない**（GPU と並行セッションを避ける）。必要なら最後に私が別途頼みます。
   - 長時間の `#[ignore]` テストは**回さない**。数と名前だけ台帳に記録する。
6. `target/audit-20261221/00-baseline.md` に、対象コミット、ローカルと GitHub の差、各コマンドの結果と所要時間を書いて止まる。

## 段階 1: 土台のクレート（約 2 万行）

対象: `crates/sim-math`、`crates/sim-track`、`crates/sim-vehicle`（凍結）、`crates/sim-line`、`crates/sim-race` の src・tests・examples・Cargo.toml、ルートの `Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`・`clippy.toml`。
観点: 数値の正しさ（単位、角度、座標系、符号、0 除算、NaN・無限大の伝播、`f64` の比較、端点の扱い）、`s` のラップ処理が `wrap_s` などに一本化されているか、決定性（超越関数の使い方と `DetMath`、浮動小数の演算順、`HashMap`/`HashSet` の反復順、時刻・スレッド・グローバル状態）、`VehicleState` の書き換え元、`unsafe`、`panic`/`unwrap` の起こりうる条件、テストが本当にその性質を確かめているか。

## 段階 2: 走行 AI `sim-driver`（約 4.7 万行、凍結）

量が多いので、次の 4 つに分けて読み、それぞれの終わりに台帳と指摘ファイルを更新する（止まるのは段階 2 の最後だけでよい）。
- 2a: `driver.rs`、`controller.rs`、`lateral.rs`、`lateral_control.rs`、`braking.rs`、`planner.rs`、`model.rs`、`look.rs`、`snapshot.rs`、`lib.rs`
- 2b: `engagement.rs`（と `engagement/`）、`attack.rs`（と `attack/`）、`dive_limits.rs`、`hot_wide.rs`、`interaction.rs`、`ownership.rs`（と `ownership/`）、`room.rs`（と `room/`）、`wet_room.rs`
- 2c: `yielding.rs`、`blue_flag.rs`、`traffic_gate.rs`、`traffic_view.rs`、`perception.rs`、`predictive.rs`（と `predictive/`）、`decision.rs`（と `decision/`）、`risk.rs`（と `risk/`）、`grip_belief.rs`
- 2d: `pit.rs`、`rejoin.rs`、`launch_line.rs`（と `launch_line/`）、`launch_sweep.rs`、`lock_release.rs`、`green_preparation.rs`、`dash.rs`、`r5b.rs`、`crates/sim-driver/tests`
どの区分にも入らない `src` のファイルがあれば 2d に含める。
観点: 段階 1 の観点に加えて、不変条件 1（AI の出力は操作量だけ）、AI が他車の真の状態を見てよい範囲（知覚を通しているか）、既定オフ・既定オンのスイッチとテストからしか使われない道（前回監査の指摘 3・5 の残り）、環境変数で結果が変わる箇所、毎 Tick の重い処理（全車×全車のループ、確保、ソート）、到達しない分岐・使われない関数、ゼロ割りや範囲外の添字。CI が lint していない超越関数（既知 3 件: `driver.rs` の `sin`、`engagement.rs` と `hot_wide.rs` の `cos`）以外に増えていないか。

## 段階 3: シミュレーションの組み立て `sim-core` と `sim-session`（src 約 8.5 千行 + テスト約 4 万行 + examples 約 5 千行）

- 3a: `crates/sim-core/src`（`world.rs`、`pool.rs`、`rng.rs`、`contact.rs`、`wake.rs`、`ground.rs`、`venue_wall.rs`、`consumables.rs`、`baked_*.rs`、`racing_line.rs`、`variants.rs`、`prof.rs`、`engagement.rs`、`lib.rs`）。`pool.rs` の `unsafe` とスレッド（データ競合、決定性、`SIM_POOL_SPIN` の影響）、乱数の種の流れ、順位決定、接触処理を重点に。
- 3b: `crates/sim-session/src`（`lib.rs`、`pit_timing.rs`、`player.rs`、`team_pit.rs`）。`RaceSession::new` の中の隠れた条件と環境変数（`RACING_EXPERIMENTAL_GREEN_PREP`、`RACING_BRISK_PIT`、`RACING_TEAM_PITS`、`GT3_PIT_*` など）、テストからコピーされた配線（前回監査の指摘 6）がテスト側とずれていないか。
- 3c: `crates/sim-core/tests` と `crates/sim-session/examples`。テストは「何を assert しているか」「合格基準が緩すぎないか」「`#[ignore]` の理由」「重複」を見る。1 ファイルずつ全部読み、長いもの（`pb2_scratch/runner.rs` 4,600 行など）は区間ごとに `read_ranges` に記録する。examples は使われているか（README・スクリプトから参照されるか）と、壊れていないかを見る。

## 段階 4: 外への出口 `sim-ffi` と `sim-wasm`

対象: `crates/sim-ffi`（ヘッダの一致テストを含む）、`crates/sim-wasm`、`tools/sim_ffi_smoke`、`tools/build-wasm-mt.sh`、`tools/race_digest_wasm.mjs`、`view-engineering`。
観点: すべての `unsafe` の前提（null、長さ、所有権、解放の二重・漏れ、スレッド、ライフタイム）、`catch_unwind` で FFI 境界のパニックがすべて捕まるか（ADR-0007）、`unwrap`/`expect` が境界を越えて落ちないか、C 側ヘッダと Rust 側の構造体のレイアウト一致、使われていない旧 API（`sim_world_*`）、FFI と WASM で同じ詰め替えが二重になっていないか（前回監査の指摘 8）、`PIT_TEST_*` などテスト用の環境変数が製品経路で効かないか。

## 段階 5: UE の C++（約 4.7 万行）

対象: `ue/Source/RaceSpectator/**`、`ue/Source/*.Target.cs`、`RaceSpectator.Build.cs`、`ue/Shaders`、`ue/Config/*.ini`、`ue/RaceSpectator.uproject`。分け方:
- 5a: `RaceSpectatorGameMode.cpp/.h`（6,694 行。区間に分けて全部読む）
- 5b: 音声と実況（`RaceAudio.*`、実況・PA・無線に関わるファイル、`CornerTable.h` など）
- 5c: カメラとディレクター（`RaceDirector*`、`RaceCamera*`、`DirectorSelfTest.cpp` など）、HUD・メニュー・設定（`RaceHud*`、`RaceStartMenu*`、`RaceSettings*`）
- 5d: 車・ピット・会場・観客（`RoadCarGrid.cpp`、`GT3Cockpit.cpp`、`PitCrewPlayback.cpp`、`Venue*`、`TrackMesh.cpp` など）
- 5e: 形状データのヘッダ（`Road*Art.h` など、数値表が主のもの）。数値を 1 つずつ確かめる必要はない。構造（重複定義、未使用の表、範囲外参照、ヘッダでの大きな静的配列の多重定義）を見て、`status` を「構造のみ」にする。
観点: クラッシュとメモリ（UObject を `UPROPERTY` か強参照なしで持つ生ポインタ、GC 後の参照、`IsValid` 抜け、配列の範囲外、FFI から受け取るバッファの寿命、ゲームスレッド外からの UObject 操作）、フレームごとの負荷（`Tick` 内の確保・文字列処理・全アクター走査・ログ、`FindComponentByClass` などの毎フレーム検索、`TArray` の再確保）、起動オプション（`-SimApp...`）を何か所で読んでいるかと、計測・テスト用のフックが製品経路に残っていないか（前回監査の指摘 7）、ファイル入出力とパス（絶対パスの決め打ち、`C:\AI\...` への依存）、Simulation Core の結果を表示側が書き換えていないか（不変条件 4）。UE のビルドはしないので、コンパイルが通るかの断定はせず「要確認」とする。

## 段階 6: ツールとビルド・配布のスクリプト（約 2.5 万行）

対象: `tools/**`（`ue_build`、`ue_python`、`blender`、`diagnostics`、`speedup`、`tracks`、`qa_euro_native`、個別の `.py`・`.ps1`・`.sh`・`.mjs`）、`gf/`。
観点: 消す・上書きする処理の安全性（`clean_workspaces.py`、`build_dist.ps1`、`package_app.ps1`、`reflect_to_desktop.ps1` のロック・確認・ロールバック、パスの組み立て、空の変数で広い範囲を消さないか）、PowerShell 5.1 で動かない書き方（`&&`、`||`、三項的な `if` 式）、`python` と `py` の取り違え、絶対パスの決め打ち、外部コマンドへの引数の渡し方、例外の握りつぶし、Python ツールのテスト（`test_*.py`）の有無、もう使われていないスクリプト（どこからも参照されない、HANDOFF・docs にも出てこない）。スクリプトは**実行しない**（読むだけ）。

## 段階 7: テストと CI

対象: `.github/workflows/ci.yml`、`tools/test-fast.py`、全クレートの tests（段階 1〜3 で読んだものの横断的なまとめ）。
観点: CI が見ていないもの（UE、Blender、Python ツール、sim-driver の lint、`#[ignore]` 164 か所のうち週次でも回らないもの）、`#[ignore]` の理由の一覧と、理由のないもの、合格基準を緩めた痕跡（許容幅の拡大、`assert` の削除・コメントアウト）、既知の失敗テストの扱い、ダイジェスト（ビット一致）テストが製品の設定と同じ経路を通っているか、時間のかかるテストの上位。

## 段階 8: 設定・秘密情報・文書との食い違い

- 秘密情報: 全追跡ファイルと、過去の履歴（`git log -p` の全文は重いので `git grep` を各ブランチではなく対象コミットに、履歴は `git log -S` でキー名の候補（`API_KEY`、`SECRET`、`TOKEN`、`PASSWORD`、`BEGIN PRIVATE KEY`、`ghp_`、`sk-` など）を探す）。見つけた値そのものは報告に書かず、場所と種類だけ書く。
- `.gitignore` と追跡されている大きなファイル（`git ls-files` で 1 MB 超）、生成物の混入。
- 文書とコードの食い違い: `CLAUDE.md`・`HANDOFF.md`・`TODO.md`・`ARCHITECTURE.md`・`TESTING.md`・`DECISIONS.md` に書かれた関数名・ファイル名・起動オプション・コマンドが実在するか。HANDOFF の中で互いに矛盾する記述（前回監査の指摘 2 の再発）。`docs/` の 400 本超は全文を読まなくてよい。コードやコマンドへの参照を `git grep` で抜き出し、存在しない参照だけを拾う（台帳の `status` は「参照のみ確認」）。
- ブランチ: `git branch -r` の数と接頭辞ごとの内訳、master に取り込まれているもの（`git branch -r --merged origin/master`）の数。**消さない。** 一覧を `target/audit-20261221/branches.csv` に書くだけ。

## 段階 9: まとめ

1. 台帳の `status` が空の行をなくす（読めなかったものは「未読」と理由）。種類別・段階別の読了率を出す。
2. 指摘を 1 つの一覧にまとめ、重複を統合し、重大度順に並べる。
3. 前回監査（2026-12-13）の残り 5〜9 が今どうなっているかを 1 行ずつ書く。
4. 直す順番の提案（効果が大きく、壊す心配が小さい順）と、それぞれがビット一致（ダイジェスト）を動かすかどうか、凍結クレートに触れるかどうか、KJPC で UE のビルドや画面確認が要るかどうか。
5. 監査用ワークツリー `build/audit-20261221` は、私が「片づけて」と言ったら `git worktree remove` で外す（成果物は `target/` に残す）。

# 3. 重大度

- **CRITICAL**: 「1. 前提」の不変条件の違反、決定性（同じ種で同じ結果）を壊すもの、製品経路での確実なクラッシュ・メモリ破壊、データや作業の消失につながるスクリプト、秘密情報の流出。
- **HIGH**: 条件次第で起きるクラッシュや誤った結果、製品の設定がテストと違う経路を通る、FFI 境界の未定義動作、毎フレームの重大な負荷、CI が重要な退行を見逃す穴。
- **MEDIUM**: 保守を大きく難しくする重複・散らばり、誤解を招く文書、テストの合格基準の緩さ、使われていない大きなコード。
- **LOW**: 小さな不整合、命名、局所的な無駄。
- **INFO**: 問題ではないが記録しておく事実（規模、構成、計測値）。

# 4. 指摘の書き方

段階ごとに `target/audit-20261221/findings-<段階番号>.md` に追記し、1 件を次の形で書く。

```
### [重大度] 短い題（ID: A<段階>-<連番>）
- 場所: path/to/file.rs:123（複数なら全部）
- 該当箇所: （1〜5 行の引用）
- 何が問題か: （1〜3 文）
- 根拠: （なぜそう言えるか。呼び出し元、条件、実行結果など）
- 確度: 確実 / 可能性高 / 要確認
- 直し方の提案: （1〜3 文。直さない）
- ビット一致への影響: 変わらない / 変わる / 不明
- 凍結クレート: 触れる / 触れない
- KJPC での確認: 要る（何を） / 要らない
```

台帳 `manifest.csv` は、ファイルを読み終えるたびに `status`（読了 / 部分 / 構造のみ / 参照のみ確認 / 対象外 / 未読）と `read_ranges`（例 `1-1500;1501-3000`）を更新する。画像・音声・csv の数値データは「対象外」でよい（理由を `note` に）。

# 5. 段階ごとの報告（チャットに出す形）

各段階の終わりに、次だけを日本語で短く出して止まる。

1. 1 行目: 段階名と結論（例「段階 2 完了。高 3 件、中 7 件」）
2. 読んだ量: ファイル数・行数と、この段階の読了率。読めなかったものとその理由。
3. 重大度「高」以上の指摘の題と場所（1 件 1 行）。
4. 次の段階で読むもの。
5. 「次へ」で続けます、の一言。

最後の段階 9 では、`target/audit-20261221/REPORT.md` に全体の報告（結論、読了率、重大度順の一覧、前回の残りの状況、直す順番の提案、私に決めてほしいこと）を書き、チャットにはその要約だけを出してください。

---- ここまで ----

## KJ さんに決めてほしいこと

- **下書き PR の扱い:** 既定は master だけを監査します。#68〜#76（車の参考資料、会場、実況・無線など）の差分も見るなら、段階 9 の前に「開いている PR の差分レビュー」を足します。
- **止まり方:** 既定は段階ごとに止まります（全 10 段階）。最初から「最後まで止まらずに」と添えて貼ることもできます。
- **長時間テスト:** 既定では `#[ignore]` の長時間テストと UE のビルドは回しません。PC が空いている時間なら、段階 0 で回すよう指示を足せます。

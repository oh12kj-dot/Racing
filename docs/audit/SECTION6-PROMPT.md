# 監査報告 §6 の 9 件の提案と、それを直すプロンプト

## これは何か

`docs/audit/2026-12-21/REPORT.md` の §6「KJ に決めてほしいこと」の 9 件について、それぞれの直し方の提案（やる・どうやる・やらない）と、提案どおりに直すためのプロンプトをまとめたものです。プロンプトは KJPC の Racing フォルダで Claude Code か Codex に貼れば、どちらでも動くように書いてあります。

この文書を書いた時点では、どれも直していません。プロンプトを貼って動かしたときに、新しいブランチの上で直します。master へのマージはしません（最後は KJ が決めます）。

## 9 件の今の状態（2026-12-23、origin/master `d333dc26` で確かめた）

| # | 内容 | 今の master |
|---|---|---|
| 1 | 停止リタイア 60 s → 120 s | 未着手。`crates/sim-session/src/lib.rs` の `race_config` が `retire_stall_ticks: 3600`、テスト側の `crates/sim-core/tests/pb2_scratch/runner.rs` は 7200 |
| 2 | 環境変数を設定へ | 未着手。sim-session が 3 つの変数を直接読む。sim-driver の `green_preparation.rs` は `OnceLock` で読む。`tools/` で使っているものは無い |
| 3 | sim-driver の超越関数を DetMath へ | 未着手。直接呼び出しは 18 件（CI の上限も 18）。`ownership.rs:541` の `steps != steps` も残る。なお sim-driver は監査のあとも master で変わっている（`73e53521` など）ので、監査時のダイジェストの値は今の master とは違う |
| 4 | S/F 通過判定の一本化、`start_finish_s ≠ 0` の順位 | 未着手 |
| 5 | 太陽の色が真黄色 | 未着手。`ClearSkyAppearance.h` の `KelvinToColor` のまま。使われるのは `-SimAppSunPath=<morning/noon/sunset/default>` を付けたときだけ |
| 6 | `-SimAppVenueWalls` の扱い | 未着手。読むのは `RaceSpectatorGameMode.cpp`（BeginPlay）、`TrackMesh.cpp`、`RaceDust.cpp` の 3 か所。`run_g0/m1/m3/m4/m5.ps1` はこのフラグ無しで起動している（M4 の基準は会場なしの数字） |
| 7 | 起動オプションの整理と GameMode の分割 | 未着手。`-SimApp...` は 160 種、`FCommandLine::Get()` を読むファイルは 32 本、`RaceSpectatorGameMode.cpp` は 6,909 行、`UE_BUILD_SHIPPING` の囲みは 1 か所 |
| 8 | `cargo fmt` の全体適用 | 未着手。`cargo fmt --all -- --check` で 139 ファイル、うち凍結クレート（sim-driver・sim-vehicle）が 41 ファイル |
| 9 | スクリプトとブランチの削除 | スクリプト 16 本はすべて残っている（`compare-candidate.py` は今も git の外）。**取り込み済みのリモートブランチ 119 本は、すでに 117 本が消えていた**。今 master に取り込み済みで残るのは `release/trunk` と `venue-liveliness-2-20261221` の 2 本だけ。未取り込みのリモートブランチは 518 本 |

## 9 件の提案

1. **停止リタイア: やる。** 製品の値を 7200 tick（120 s）にし、テスト側の runner と同じ 1 つの定数を両方が使うようにする。変わるのは、止まったまま動かない車が出たレースだけ（その車のリタイアが 60 秒遅れる。その間に動き出せば走り続ける）。KJPC の画面確認は要らない。
2. **環境変数: sim-session 側はやる、sim-driver 側は凍結解除の了承後。** 3 つの変数を `Pb2Config` の項目にし、既定値を「今、変数が無いとき」と同じにする。製品のライブラリは環境変数を読まなくなる。結果は変わらない。sim-driver の `OnceLock` を外すのは第 7 段で 3 と一緒に聞く。KJPC では、これらの変数が設定されていないかを見るだけ。
3. **sim-driver の 18 件: やる。ただし凍結解除を KJ が了承してから。** 18 件を `DetMath` に置き換え、`ownership.rs` の常に偽の条件を直す。ダイジェストは変わる見込みで、基準の取り直しが要る。今は Windows と Linux のダイジェストが一致しているので急ぎではないが、WASM 版との一致が保証される。プロンプトでは使い捨てのブランチで試して、何が変わるかを測ってから止まって聞く。
4. **S/F の判定: まず測ってから。** 今の製品プリセットで、後ろ向きの通過と、2 系統の周回数の食い違いが何回起きるかを数える。0 回なら規則を 1 つにそろえる（結果は変わらない）。1 回でもあれば、その例を添えて止まって聞く。`start_finish_s ≠ 0` の順位の直しは、今のコースが 0 なので結果は変わらず、試験を足してやる。
5. **太陽の色: やる。** UE の `FLinearColor::MakeFromColorTemperature` に置き換える。変わるのは `-SimAppSunPath` を付けたときの太陽の色だけで、ショートカット起動の絵は変わらない。KJPC で morning・noon・sunset の前後の見比べ画像が要る。
6. **会場の既定: やる。** 会場ありを既定にし、外すときは新しい `-SimAppNoVenueWalls` を使う。`-SimAppVenueWalls` はこれからも受け付ける（付けても付けなくても同じ）。会場なしで基準を取っている `run_m4.ps1` などには `-SimAppNoVenueWalls` を足し、基準の数字を変えない。ショートカット起動の結果は変わらない。KJPC で UE のビルドと、3 通りの起動での確認が要る。
7. **起動オプションと GameMode: 一部だけやる。** (a)「中継の映像を映しているか」の条件を 1 つの関数にまとめる。(b) 毎フレーム読むものと、2 つのファイルで別々に読むものを、1 つの構造体に起動時に読む形にする。(c) 起動オプションの一覧表をスクリプトで作る。自己テストを Shipping ビルドから外すのはやらない（KJPC の確認が Shipping 版で自己テストを使っているため）。GameMode のファイル分割は、会場の続き（PR #81 の作業）と実況（PR #76）が master に入ってからにする。どれも見た目は変わらない。KJPC で UE のビルドと既存の試験スクリプトが要る。
8. **cargo fmt: 凍結していない部分だけやる。** 98 ファイルを整形し、CI に整形の検査（凍結クレートは外す）を足す。凍結クレートの 41 ファイルは第 7 段で 3 と一緒に聞く。結果は変わらない。
9. **削除: 一覧を作って、消す前に止まって聞く。** ブランチは `venue-liveliness-2-20261221` を消す候補にし、`release/trunk` は残す。未取り込みの 518 本は分類した一覧だけ作る。スクリプトは、動かない診断 4 本（git の外の `compare-candidate.py` を読むもの）を消す提案にし、参照の無い残りは 1 本ずつ残すか消すかを聞く。

## 段の一覧

危ないものほど後ろに置いています。

- 準備: 作業ツリー、master と GitHub の差、配布版、ショートカット、重なる作業を記録する（何も変えない）。基準のダイジェストを今の origin/master で取る。
- 第1段（Rust、結果を変えない）: 2 の sim-session 側、4 の `start_finish_s ≠ 0` の順位、8 の凍結していない部分。
- 第2段（Rust、結果が変わる）: 1 の停止リタイア。変わったレースを全部書き出す。
- 第3段（Rust、測ってから）: 4 の S/F の判定。食い違いが 0 回のときだけ直す。
- 第4段（UE、表示だけ・付けたときだけ）: 5 の太陽の色。
- 第5段（UE、既定の起動）: 6 の会場の既定。
- 第6段（UE、見た目を変えない整理）: 7 の (a)(b)(c)。条件が合えば GameMode の分割も。
- ここで push と下書き PR（既定）。
- 第7段（止まって聞く）: 凍結解除が要る 3、2 の sim-driver 側、8 の凍結クレート分を、使い捨てのブランチで試して測り、KJ に聞く。
- 第8段（止まって聞く）: 9 の削除の一覧を作り、KJ に聞く。

## 渡し方

1. KJPC で Racing のフォルダ（`C:\AI\App_Dev\Racing`）を開き、Claude Code か Codex を起動する。
2. 下の「プロンプト」の節を全部コピーして貼る。同じ文が `/mnt/project-files/racing-audit-20261221/SECTION6-prompt.txt` にもある。
3. 第7段と第8段で止まったら、報告を見て「第7段を進めて」「ブランチだけ消して」のように返事をする。

会場の続きのプロンプト（PR #81）が KJPC で動いている間は、`RaceSpectatorGameMode.cpp` と `ClearSkyAppearance.h` が重なります。できればそちらが終わってから貼るのが安全です。重なったまま始めても、プロンプトは準備でそれを見つけて、GameMode の分割だけを後回しにします。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）

- 最後に push して下書き PR を作るか: 既定は作る（マージはしない）。作らないなら、プロンプトの「push と PR」の節を「しない」に書き換える。
- 1 の値: 既定は 7200 tick（runner と同じ）。
- 6 の新しいフラグ名: 既定は `-SimAppNoVenueWalls`。
- 比べる種の数: 既定は 8 種（`0x6C0A0051`、`1812594824`、1〜6）。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の監査報告 `docs/audit/2026-12-21/REPORT.md` の §6 にある 9 件を、下の段に書いた直し方で、この KJPC で新しいブランチの上で直してください。対象は今の origin/master です。直すたびに、レースの結果（ダイジェスト）と、見た目が変わるものは画像を、前後で比べて記録してください。master へのマージ、ブランチやファイルの削除、凍結クレートの変更は、KJ が返事をするまでしません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。下の「止まる条件」に当たらなければ、準備から第6段まで続けて進め、push と下書き PR を作ってから第7段・第8段の報告を書いて止まります。

- 準備: 何も変えずに記録し、基準のダイジェストを取る。
- 第1段: 結果を変えない Rust の直し（2 の sim-session 側、4 の後半、8 の凍結していない部分）。
- 第2段: 停止リタイアを 120 s に（1）。結果が変わる。
- 第3段: S/F の判定（4 の前半）。測ってから直す。
- 第4段: 太陽の色（5）。
- 第5段: 会場ありを既定に（6）。
- 第6段: 起動オプションと GameMode の整理（7 の一部）。
- push と下書き PR。
- 第7段: 凍結解除が要るもの（3、2 の sim-driver 側、8 の凍結クレート分）を使い捨てのブランチで試し、止まって聞く。
- 第8段: 削除の一覧（9）を作り、止まって聞く。

### 絶対にしないこと（KJ が言うまで）
- master への push・マージ、ローカルの master を変えること（コミット、マージ、リセット、`reflect_to_desktop.ps1` の実行）。
- 配布版 `dist\RaceSpectator` とデスクトップのショートカットを変えること。`package_app.ps1` は必ず `-NoMirror` を付け、`-Shortcut` を付けない。
- `crates/sim-vehicle/**` と `crates/sim-driver/**`（凍結クレート）を作業ブランチで変えること。第7段の試しは、作業ブランチとは別の使い捨てのローカルブランチでだけ行い、作業ブランチに入れない。
- GitHub のブランチの削除、git の管理下のファイルの削除（第8段で KJ が返事をするまで。第1段〜第6段で、この作業で自分が足した一時ファイルを消すのはよい）。
- 合格基準を緩めること、既知の失敗テスト以外の失敗を残したまま進むこと。
- KJ のコミットしていない変更の stash・破棄・コミット、KJ のキャッシュや設定（DerivedDataCache、Saved、ユーザーフォルダ）を消すこと。
- ソフトやライブラリを入れること、Windows や GPU ドライバーの設定を変えること。自分が起動していないプロセスを止めること。
- ここに書いていない項目まで直すこと。報告書の他の指摘に気づいたら、報告に書くだけにする。

### 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更がある、作業ツリーが決められない、fetch が失敗した。
- 基準を同じ条件で 2 回走らせて、ダイジェストか `SIMAPP digest=` が違った（決定性が崩れている）。
- 「結果を変えない」はずの段でダイジェストが 1 つでも変わった。その変更をすぐ戻し、どの変更で変わったかを確かめてから止まる。
- 第3段で、後ろ向きの通過か周回数の食い違いが 1 回でも見つかった（直す前に止まる）。
- 既知の失敗テスト（`paired_handover_keeps_a_real_shoulder_open`）以外のテストが落ち、2 回直しても通らない。
- UE のビルドが、この作業の変更のせいで通らず、2 回直しても通らない。
- `py -I tools/clean_workspaces.py check` が FAIL で、何かを消さないと続けられない。
- ライブラリやツールを入れないと続けられない。
- 第7段と第8段の報告を書いたとき（ここで必ず止まる）。

### 準備（何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら `C:\AI\App_Dev\Racing` を見る。1 つに決まらなければ止まる。ue/Content は git の外にあるので、ue/Content があるいつもの作業ツリーを使う。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧と今のブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）。
   - 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`。
   - `git fetch origin --prune` のあと、`git rev-list --left-right --count master...origin/master`。差があれば一覧にする（直さない）。
   - `dist\RaceSpectator\SOURCE_COMMIT.txt` の中身と、デスクトップのショートカットの TargetPath と Arguments（`(New-Object -ComObject WScript.Shell).CreateShortcut("<パス>")` で読むだけ。Save しない）。
   - 環境変数 `RACING_EXPERIMENTAL_GREEN_PREP`、`RACING_BRISK_PIT`、`RACING_TEAM_PITS`、`SIM_POOL_SPIN` が、このシェル・ユーザー・システムのどこかに設定されていないか（`Get-ChildItem Env:`、`[Environment]::GetEnvironmentVariable(<名前>, "User")` と `"Machine"`）。設定されていたら値を記録し、この作業の間は外したシェルで動かす（KJ の設定は変えない）。
4. 重なる作業を調べて記録する。
   - ローカルとリモートに `venue-liveliness-3-*` のブランチがあり、master に入っていないか（会場の続き、PR #81 のプロンプトの作業）。
   - `origin/commentary-impl-2026-12-21`（PR #76、実況）が master に入っているか（`git merge-base --is-ancestor`）。
   - そのほか、今 KJPC で UE や UBT を使っているプロセスがあるか（`Get-Process`）。あれば終わるのを待つ。自分では止めない。
   どちらかが master に入っていなければ、第6段の GameMode のファイル分割はやらない（理由を報告に書く）。第4段〜第6段は、それらと重なる関数を最小限だけ触る。
5. `py -I tools/clean_workspaces.py check`。FAIL があれば止まる条件。
6. 作業ブランチを作る: `git switch -c audit-section6-fixes-YYYYMMDD origin/master`（YYYYMMDD は今日）。基準のコミットとして `git rev-parse HEAD` を記録する。
7. 結果の置き場所: `target\audit-section6-YYYYMMDD\`（git の外）。ログ・CSV・画像はここに置き、コミットしない。報告の文書だけを `docs\audit\2026-12-21\SECTION6-RESULTS.md` に書いてコミットする。

### 最初に読むもの
1. CLAUDE.md と HANDOFF.md（凍結範囲、5 節の CRITICAL の不変条件、`cargo test --release`、`py` を使う、PowerShell 5.1 の制約）。
2. `docs/audit/2026-12-21/REPORT.md` の §3 と §6、`KJPC-CHECK.md`（前回の確認のやり方と、ダイジェストの取り方）。
3. 指摘の本文: `findings-3ab.md` の A3-3ab-01・02、`findings-2ab.md` の A2-2ab-01・27、`findings-2cd.md` の A2-2cd-18、`findings-1.md` の A1-1-25・26・36、`findings-5cde.md` の A5-5cde-01・23・24、`findings-5ab.md` の A5-5ab-01・02・03、`findings-67.md` の A6-67-22・23、`branches.csv`。行番号は監査時のものなので、開いて今の場所を確かめる。
4. `docs/environment-switches.md`、`docs/sim-speedup.md` の 3 節（ビットが同じであるための規則）、`docs/product-preset.md`。
5. `.github/workflows/ci.yml`（clippy の対象、sim-driver の件数上限、fmt の手順が無いこと）。

### 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 直すのも確かめるのも、この作業をしている自分が行う。別のモデルに独立して点検させられる環境なら、push の前に差分を見せてよい。
- 凍結クレートの凍結解除は、CLAUDE.md の Opus の承認ではなく、KJ の返事で決める（第7段）。
- 1 件につき 1 コミット以上、件をまたいで混ぜない。コミットの説明に、何を・なぜ・どう確かめたか、と監査の ID を書く。

### 比べ方（全段で使う）
- Rust のダイジェスト: `docs/audit/2026-12-21/audit_digest.rs.txt` を `crates/sim-session/examples/audit_digest.rs` に写す（一時ファイル。コミットしない。終わったら消し、`git status` がきれいなことを確かめる）。種を 3 つ目の引数で受け、終わりに各車の状態（完走・リタイアと理由・リタイアした tick・周回数）を 1 行ずつ出すように足す。7 ケース（app5、gt3_5、gt3_5_rain、gt3_8、legacy、road、road_rain、tick 数は監査と同じ）× 8 種（`0x6C0A0051`、`1812594824`、1、2、3、4、5、6）を回し、`target\audit-section6-YYYYMMDD\digests-<段>.csv` に「ケース, 種, ダイジェスト, 抜きの数, 各車の状態」を残す。
- テスト: `py -I tools/test-fast.py`。既知の失敗は `paired_handover_keeps_a_real_shoulder_open` の 1 件だけ（文面 `hard contact while releasing car 6 at 1245`）。合格・失敗・ignore の数を毎段記録する。
- FFI: `py -I tools/ue_build/ref_digest.py --mode frames --setup app --preset 2 --mixed 2` と `py -I tools/ue_build/app_race_check.py --seed 1812594824`。
- UE: Editor ビルド（`build_app.ps1`）と Shipping（`package_app.ps1 -Config Shipping -NoMirror`）。ほかのセッションが UBT を使っていたら終わるのを待って再実行する。UE の `SIMAPP digest=` は KJPC-CHECK.md と同じやり方（`run_m4.ps1 -Seed 1812594824` のログ、または同じ起動を前後で）で取る。新しい -userdir での初回起動が D3D12 の residency で exit 3 になることがある（既知）。別の新しいフォルダか既定の userdir でもう一度試し、それでも落ちたら記録する。
- 画像: 同じ種・同じ再生時刻・同じカメラで、前（基準のコミットの Shipping）と後を撮り、左右に並べた比較画像と、画素差の平均を残す。基準どうしを 2 回撮った差も測り、それより大きい差だけを「変わった」とする。

### 準備の続き: 基準を取る
1. 基準のコミットで、上の Rust のダイジェスト（7 ケース × 8 種）を 2 回取り、一致を確かめる。違えば止まる条件。
2. `test-fast.py`、FFI の 2 本を回して記録する。
3. 基準のコミットの Shipping をパッケージし（`-NoMirror`）、アーカイブのパスを記録する。後の比較の「前」はこれを使う。

### 第1段: 結果を変えない Rust の直し
1. **環境変数を設定へ（A3-3ab-02 の sim-session 側）。** `Pb2Config` に 3 つの bool 項目を足す（例: `green_pass_preparation`、`brisk_pit`、`team_pits`）。既定値は「今、変数が無いとき」と同じにする（3 つとも、今の条件が成り立つ場面では有効）。`RaceSession::new_with_config` の `std::env::var` の 3 か所をこの項目に置き換え、sim-session のライブラリが環境変数を読まないようにする。FFI と WASM の設定構造体（`SimRaceSetup` など）は変えない（UE 側の受け渡しは今は要らない）。診断で切り替えたいときのために、example・テスト向けに環境変数から項目を上書きする小さな関数を 1 つ置いてよいが、製品の経路（sim-ffi・sim-wasm・`Pb2Config` の各プリセット）からは呼ばない。`docs/environment-switches.md` と `docs/pit-team-strategy.md` を新しい形に直す。sim-driver の `green_preparation.rs` は変えない（第7段）。
2. **`start_finish_s ≠ 0` の順位（A1-1-26）。** 順位と積算距離に使う `s` を、S/F からの前進距離（`track.wrap_s(s - start_finish_s)`）にする。場所は `crates/sim-race/src/classification.rs` と `crates/sim-core/src/world.rs` の `standings`。`wrap_s` が長さ L ちょうどを返す端（A1-1-01）に気をつけ、`start_finish_s = 0` のとき今と 1 ビットも同じ値になるように書く。`start_finish_s ≠ 0` の円周トラックで、順位と Gap が正しいことを見る試験を sim-race に足す。CLAUDE.md の不変条件 7 の「s」を「S/F からの前進距離」と読むように、文書の言葉をそろえる。
3. **cargo fmt（A1-1-36、凍結していない部分）。** 凍結クレート以外のパッケージにだけ `cargo fmt -p <名前>` をかける（`cargo fmt --all` は使わない）。整形だけのコミットにし、ほかの変更と混ぜない。`.github/workflows/ci.yml` に、凍結クレートを除いたパッケージの `cargo fmt --check -p ...` の手順を足す。凍結クレートの 41 ファイルは第7段。
4. 確かめる: 各変更のあとにテストとダイジェスト。ダイジェストは 56 個とも基準と同じでなければならない（違えば止まる条件）。2 は、試験を足した上で、今のコース（`start_finish_s = 0`）のダイジェストが同じことを見る。

### 第2段: 停止リタイアを 120 s に（A3-3ab-01）
1. sim-session の `race_config` の `retire_stall_ticks` を 7200 にする。値は 1 つの公開定数（例 `PRODUCT_RETIRE_STALL_TICKS`）に置き、`crates/sim-core/tests/pb2_scratch/runner.rs` もそれを使う（今の runner の値 7200 と同じなので runner の結果は変わらない）。`race_start.rs`・`phase6b_*` のテストの 3600 は、それぞれの説明が「製品と同じ」と言っている場合だけ同じ定数に変え、言っていなければそのままにする（どちらにしたかを報告に書く）。`lib.rs` の冒頭と `race_config` の上の「3600 と 7200 で違う」という説明を直す。ピットでリタイアした車を片付ける `retired_on_pit >= 3600` は別の規則なので変えない。
2. 確かめる: テストと、56 個のダイジェスト。変わったケース・種ごとに、どの車が、いつ、何の理由でリタイアしていたのが、直したあとどうなったか（遅れてリタイア、動き出して完走、順位の変化）を表にする。変わらなかったものは「変わらず」と書く。
3. `pb2_session_equivalence`（`#[ignore]`）が回せる長さなら回し、結果を記録する。

### 第3段: S/F の判定（A1-1-25）
1. まず測る（コードの意味は変えない）。56 個のレースで、毎 tick 各車の World 側の `laps_completed` と、LapTimer 側の `timing.timer(car).laps_completed()` を比べ、食い違いの回数と、S/F を後ろ向きに通過した回数を数える（グリッドの最初の通過などの決まったずれは最初にそろえてから比べる）。公開されている値で取れなければ、結果を変えない読み出し用の関数を別コミットで足してよい。
2. 食い違いも後ろ向きの通過も 0 回なら、直す。`crates/sim-track/src/lap.rs` の `detect_lap_crossing` を、`lap_timer.rs` と同じ対称の規則にし、`lap_timer.rs` と `blue_flag.rs` の手書きの判定は `detect_lap_crossing` を呼ぶ形にする。周回数は World 側と LapTimer 側のどちらを正とするかを決め、もう一方はそれに従うか、一致を `debug_assert` で見る形にする。S/F の上で行ったり来たりする車の試験と、後ろ向きに通過して戻る車の試験を足す。56 個のダイジェストが基準と同じことを確かめる。
3. 1 回でも見つかったら、直さずに止まる。どのケース・種・車・tick で起きたか、World 側と LapTimer 側の値、直したら順位や周回数がどう変わるかの見込みを報告する。

### 第4段: 太陽の色（A5-5cde-01）
1. `ue/Source/RaceSpectator/ClearSkyAppearance.h` の `KelvinToColor` の本体を、UE の `FLinearColor::MakeFromColorTemperature(TempK)` を返す形にする（自前の式を直すより確実なため）。同じファイルの `FreezeCloudWind` など、ほかの関数には触れない。
2. Editor と Shipping をビルドする。`-SimAppSunPath=morning`、`noon`、`sunset` と、`-SimAppSunPath` 無しの 4 通りを、`-SimAppVenueWalls` を付けて、前（基準の Shipping）と後で撮って比べる。`-SimAppSunPath` 無しは差が出ないこと、3 つのプリセットは真黄色でなくなることを、比較画像とログの `SIMAPP sun_path=` 行で確かめる。前後の色（ログか画像の太陽の色の値）を報告に書く。
3. 見た目が変わるので、比較画像を KJ に見てもらう項目として最後の報告に入れる（ここでは止まらない）。

### 第5段: 会場ありを既定に（A5-5cde-23）
1. 起動オプションの読み取りを `RaceSpectatorGameMode.cpp` の BeginPlay の 1 か所にまとめる: 会場を使うかを `bVenue = !FParse::Param(Cmd, TEXT("SimAppNoVenueWalls"))` で決める。`-SimAppVenueWalls` は付いていても付いていなくても会場ありのまま（今後も受け付けるが何もしない。説明を残す）。`TrackMesh.cpp` と `RaceDust.cpp` は自分でコマンドラインを読まず、GameMode から値を受け取る。名前の似たオプション（`-SimAppNoVenueScenery`、`-SimAppNoVenuePolish`、`-SimAppNoVenueSight`、`-SimAppNoVenueFlags`、`-SimAppNoVenuePA`）がすでにあるので、それらを付けたときに `-SimAppNoVenueWalls` と取り違えないことを、ログで 1 回確かめる。
2. 今の「フラグ付き」の挙動（会場の壁をシミュレーションに渡す、会場の景色、開始メニュー、ピットの白線、砂利の砂煙）が新しい既定、今の「フラグ無し」が `-SimAppNoVenueWalls` になるようにする。開始メニューの条件（自動実行やスクリプトのときは出さない）は変えない。
3. `tools/` と `tools/ue_build/` で RaceSpectator を起動している全部の場所（`run_g0/m1/m3/m4/m5.ps1` など、`git grep -n "RaceSpectator.exe\|UnrealEditor"` などで探す）を一覧にし、今フラグ無しで起動しているものには `-SimAppNoVenueWalls` を足す。今フラグ付きのものはそのままでよい（同じ結果になる）。`reflect_to_desktop.ps1` が作るショートカットの引数は変えない。HANDOFF.md と関係する docs の「試験フラグ」の説明を直す。
4. 確かめる（Editor と Shipping）。
   - 新しい既定（フラグ無し）と新しい `-SimAppVenueWalls` の `SIMAPP digest=` が、前の `-SimAppVenueWalls` と同じ。
   - 新しい `-SimAppNoVenueWalls` の `SIMAPP digest=` が、前のフラグ無しと同じ。
   - `run_m4.ps1 -Seed 1812594824` の A1〜A13 の結果とダイジェストが、基準と同じ（`-SimAppNoVenueWalls` を足したので変わらないはず）。
   - 自己テスト 4 本（`-SimAppDirectorTest`、`-SimAppFacilityTest`、`-SimAppRoadDetailTest`、`-SimAppVenueSightTest`）が exit 0。
   - フラグ無しで起動したとき、開始メニューと会場が出る画像（前のフラグ付きと並べる）。

### 第6段: 起動オプションと GameMode の整理（A5-5ab-01・02・03、A5-5cde-24 の一部）
どれも見た目と結果を変えない。1 つずつコミットし、毎回 Editor ビルドを通す。
1. 「中継の生の映像を映しているか」の条件（`bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty()` を書き写している所。今は 3 か所以上）を 1 つの関数（例 `IsLiveBroadcastView()`）にし、各所はそれを呼ぶ。
2. 起動オプションを 1 つの構造体（例 `FSimAppOptions`、新しいヘッダ `SimAppOptions.h`）に起動時に一度だけ読む形を作る。最初に移すのは、毎フレーム読んでいるもの（GameMode の Tick・TickDrive・TickStartMenu で `FCommandLine::Get()` を読む所が残っていれば）と、同じオプションを 2 つのファイルで別々に読んでいるもの（`SimAppNoTracksideFurniture`、`SimAppNoRidges`、`SimAppFreezeCrowd` など、`git grep` で探す）だけにする。残りは今回は移さない。
3. 起動オプションの一覧表を作るスクリプト（例 `tools/list_simapp_options.py`、`ue/Source` から `TEXT("SimApp...")` を拾い、オプション名・読むファイルと行・値を取るか）を足し、出力を `docs/simapp-options.md` に置く。CI に、表が古くなったら落ちる検査を足すかどうかは足さずに提案だけ書く。GameMode.h の古い説明欄は、この表を指す 1 行に置き換える。
4. 自己テスト・`RunScript`・QA 用カメラを `#if !UE_BUILD_SHIPPING` で囲むことはしない（KJPC の確認は Shipping の exe で自己テストを使っている）。
5. 準備 4 で、会場の続き（`venue-liveliness-3-*`）と実況（PR #76）がどちらも master に入っていたときだけ: GameMode の自己テスト群・`RunScript`・`AimCamera` の QA 視点を、同じクラスのまま別の .cpp（例 `RaceSpectatorGameModeQa.cpp`）へ移す。関数の中身は変えない。入っていなければやらず、報告に「後でやる」と書く。
6. 確かめる: Editor と Shipping のビルド、`run_m4.ps1 -Seed 1812594824` が基準と同じ、自己テスト 4 本が exit 0、KJPC-CHECK.md の「起動オプションのキャッシュ化」と同じ確認（`-SimAppGarageMenuTest`、`-SimAppDriveInput`、`-SimAppNoRearView`、`-SimAppNoPip`、`-SimAppVoiceCastReport`）、ショートカットと同じ引数の起動で、前と後の画像の差が基準どうしの差の範囲。

### push と下書き PR
1. ここまでで `test-fast.py` と UE のビルドが通っていることを確かめ、`SECTION6-RESULTS.md` の途中版（第1段〜第6段の結果）をコミットする。
2. `git push -u origin audit-section6-fixes-YYYYMMDD`。下書きの PR を master に向けて作る（`gh` が使えればそれで。使えなければ push だけして報告に書く）。PR の説明は、直した件、変わる結果、変わる見た目、KJPC での確認結果、残した件。マージはしない。
3. ローカルの master、配布版、ショートカットが準備 3 の記録と同じことを確かめる。

### 第7段: 凍結解除が要るもの（止まって聞く）
作業ブランチとは別に、使い捨てのローカルブランチ `try-unfreeze-YYYYMMDD`（作業ブランチから作る）でだけ試す。push しない。
1. sim-driver の超越関数の直接呼び出し 18 件（今の数を `git grep` で数え直す）を `sim_math::DetMath` の `dsin`・`dcos`・`dtan`・`datan`・`datan2`・`dsin_cos` に置き換える。`ownership.rs` の `steps != steps` を `steps != OWN_STEPS` にする（または使われていない steps 版と `OWN_STEPS_PUB` を消す）。
2. `green_preparation.rs` の `OnceLock` を外し、既定を無効、セッションが `set_green_pass_preparation` で明示的に決める形にする（第1段の `Pb2Config` の項目とつなぐ）。
3. 凍結クレート 2 つに `cargo fmt -p sim-driver -p sim-vehicle` をかける（別コミット）。
4. それぞれ別々に、56 個のダイジェストとテストを取り、基準と比べる。どれが何個のダイジェストを変えたか、変わったレースで順位・抜きの数・完走がどう違うかを表にする。WASM のビルドが KJPC でできるなら、ネイティブと WASM のダイジェストの一致も見る（できなければ書く）。
5. 結果を `SECTION6-RESULTS.md` に書き、次を KJ に聞いて止まる: 「3 を入れる（ダイジェストを取り直す）か」「2 の sim-driver 側を入れるか」「8 の凍結クレート分を入れるか」。返事があったら、了承されたものだけを作業ブランチに移し、CI の件数上限を新しい数（置き換えたら 0）に下げ、sim-driver を clippy の禁止メソッド検査に入れ、凍結クレートを fmt の検査に入れて push する。基準を取り直すときは、新しいダイジェストを文書に残す。

### 第8段: 削除の一覧（止まって聞く）
何も消さずに一覧だけ作る。
1. ブランチ: `git branch -r --merged origin/master` で取り込み済みのリモートブランチを一覧にする（2026-12-23 には `release/trunk` と `venue-liveliness-2-20261221` の 2 本だった）。`release/trunk` は消す候補にしない。未取り込みのブランチは、`git cherry` や `git log --cherry-pick` で中身がすでに master にあるもの、`archive/` のもの、最後のコミットが 30 日より前のもの、開いている PR のブランチ、に分けた CSV を `target\audit-section6-YYYYMMDD\branches.csv` に作り、数を報告する。
2. スクリプト: `docs/audit/2026-12-21/findings-67.md` の A6-67-22・23 の一覧を、今の master で `git grep` し直して参照の有無を確かめる。`compare-candidate.py` が git に無いために動かない診断（`contact_attribution.py`、`mirror-pair.py`、`regdiag.py`、`regdiag7.py`）は「消す提案」、参照の無い残りは 1 本ずつ「何をするものか」と「残すなら docs に書く入口の 1 行」を書く。
3. KJ に聞いて止まる: 「取り込み済みのブランチ（名前を全部書く）を消すか」「動かない診断 4 本を消すか」「残りのスクリプトをどうするか」。返事があったら、了承されたものだけを、スクリプトは作業ブランチのコミットで、ブランチは `git push origin --delete <名前>` で消し、消したものを報告する。消す前に、ブランチの先頭のコミットを `target\audit-section6-YYYYMMDD\deleted-branches.txt` に書き残す（戻せるように）。

### 報告（第7段・第8段で止まるとき）
`SECTION6-RESULTS.md` と、KJ への短い報告に次を書く。
- 9 件それぞれの結果: 直した・試して止まった・やらなかった、とその理由。
- 結果が変わったもの: どのケース・種で、何が変わったか（第2段、第7段の試し）。
- 見た目が変わったもの: 比較画像のパス（第4段）と、KJ に見てほしい点。
- テストの数（合格・失敗・ignore）と、失敗が既知のものだけか。
- push したブランチと下書き PR の番号。
- KJ に決めてほしいこと（第7段の 3 つ、第8段の 3 つ）を番号つきで。
- 確かめられなかったこと。
- ローカルの master、配布版、ショートカットが変わっていないこと。

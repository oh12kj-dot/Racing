# 監査の修正（PR #78）を KJPC で確かめるプロンプト

2026-12-22 作成。KJ の依頼「KJPCで確かめるようのプロンプトを作成して」「監査の修正で一本にして」を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。

## これは何か
2026-12-21 にクラウドで行った監査と修正（下書き PR #78、ブランチ `audit-fixes-2026-12-21`、報告は同ブランチの `docs/audit/2026-12-21/REPORT.md`）は、クラウドに UE も PowerShell も Windows も無いため、次を確かめていない（REPORT.md §5）。
- UE のビルドと実行（変わった UE のファイル 17 本、15 コミット）
- `tools/ue_build/reflect_to_desktop.ps1` と `package_app.ps1` の構文と実行
- Windows での `cargo test --release`、製品プリセットのダイジェスト、#78 が CI に足した検査
- KJPC のローカル master と GitHub の差、今のショートカットの先

このプロンプトを KJPC で貼ると、AI がブランチを自分で取ってきて、上を順に確かめ、ビルドやテストのエラーは #78 の意図の範囲で直してローカルにコミットし、結果を `docs/audit/2026-12-21/KJPC-CHECK.md` に記録する。KJ が見て聞く確認（第4段）と、REPORT.md §6 の決めごとの前で止まる。

push、マージ、ブランチの削除、ローカル master の変更、配布版とショートカットの変更は、KJ が言うまでしない。`reflect_to_desktop.ps1` は本番の master と配布版を書き換えるので、使い捨ての複製の中で `-NoBuild` だけを試す。

## 段の一覧
- 準備: 作業ツリー、KJPC の master と GitHub の差、配布版の SOURCE_COMMIT とショートカットを記録（何も変えない）
- 第1段: Rust を修正前（`abd3c6a0`）と修正後で比べる（ビルド、全テスト、ダイジェスト 7 種、sim-ffi、CI の検査）
- 第2段: UE（Editor ビルド、Shipping を `-NoMirror` で、自己テスト、起動オプションの効き方、音声の新しい警告、3 クラスのレース）
- 第3段: PowerShell 2 本（構文、robocopy の再試行、reflect の 5 つの場面を使い捨ての複製で）
- 第4段: KJ が見て聞く（止まる）
- 第5段: 今の origin/master に重ねて Rust のテスト（ローカルだけ）
- 最後: 記録と、KJ に決めてほしいこと（§6 ほか）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（ue/Content があるいつものもの）で起動する。クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。
3. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、修正前と修正後でダイジェストが違ったとき、凍結クレートに触れないと直せないとき、第4段（KJ が見て聞く）、最後の決めごと。
4. 時間がかかるのは、全テスト 2 回（クラウドでは 1 回 約 14 分）、UE の Editor ビルドと Shipping パッケージ、3 クラスのレース。

## 渡す前に KJ が決めること
特になし。#76・#75 は含めていない（KJ の指示 2026-12-22）。それぞれの KJPC での確認は、`docs/commentary/REBUILD-PROMPT-COMMENTARY-2.md`（PR #76 のブランチ）と `docs/venue/REBUILD-PROMPT-VENUE-2.md`（PR #75 のブランチ）の第0段にある。#78 は `RaceAudio.cpp`・`distribution.py` など同じファイルを触るので、先に #78 を確かめるのがよい。

## クラウドで確かめた前提（2026-12-22）
- origin/master は #78 の分岐点 `abd3c6a0` から 4 コミット進んでいる（sim-driver の `pace_decision.rs` など）。#78 を今の origin/master に重ねる試しのマージは競合なし。
- origin/master の sim-driver の超越関数の直接呼び出しは 18 件のまま（#78 が CI に足した上限と同じ）。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の監査の修正、下書き PR #78（ブランチ audit-fixes-2026-12-21）を、この KJPC で確かめてください。修正はクラウド（Linux）で作られ、UE のビルド、PowerShell の実行、Windows でのテストは一度もされていません。この作業は「確かめて記録する」ことが目的です。新しい修正や §6 の課題の実装はしません（ビルドやテストを通すための最小限の修正だけは例外）。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段を仕上げたら止まって報告し、KJ が「続けて」と言ったら次へ進みます。ただし準備・第1段・第2段・第3段は、エラーや下の「止まる条件」に当たらなければ、続けて進めてかまいません（KJ が見る第4段の前で必ず止まる）。
- 準備: 作業ツリー、KJPC の master と GitHub の差、今の配布版を記録する（何も変えない）。
- 第1段: Rust（ビルド、全テスト、製品プリセットのダイジェスト、新しい CI の検査）を、修正前と修正後で比べる。
- 第2段: UE（Editor ビルド、Shipping パッケージ、自己テスト、起動オプションの効き方、音声の警告）。
- 第3段: PowerShell の 2 本（reflect_to_desktop.ps1、package_app.ps1）を、本物の master と配布版に触れずに確かめる。
- 第4段: KJ が見て聞く確認（止まる）。
- 第5段: 今の origin/master に #78 を試しに重ねて、Rust のテストが通るか（ローカルだけ）。
- 最後: 結果の文書と、KJ に決めてほしいことの一覧（止まる）。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の更新・マージ、ブランチの削除。
- ローカルの master を変えること（コミット、マージ、リセット、reflect_to_desktop.ps1 の本番実行）。
- 配布版 dist/RaceSpectator とデスクトップのショートカットを変えること（package_app.ps1 を -NoMirror なしの Shipping で、または -Shortcut 付きで動かさない。build_dist.ps1 もミラーありでは動かさない）。
- crates/sim-vehicle/** と crates/sim-driver/**（凍結クレート）の変更。直さないと先へ進めないときは、止まって KJ に聞く。
- REPORT.md §6 の課題（停止リタイア 120 s、環境変数、DetMath、S/F の統一、太陽の色、VenueWalls の既定、fmt、ブランチの削除など）の実装。
- KJ のコミットしていない変更の stash・破棄・コミット。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更がある、作業ツリーが見つからない・決められない、fetch が失敗した。
- 凍結クレートや CRITICAL の不変条件（CLAUDE.md 5節）に触れないと直せないエラー。
- 修正前と修正後で製品プリセットのダイジェスト（第1段 3）が違った。
- 修正前（abd3c6a0）では通るのに修正後で落ちるテストが出て、#78 の意図を変えずに直せない。
- 第3段で、本物の master・配布版・ショートカットに何かが起きた形跡（準備で記録した値と違う）。すぐに止まる。

## 準備（何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で探す（C:\AI\App_Dev\Racing が候補。`.git` と上の remote を持つフォルダ）。1つに決まらなければ止まって KJ に場所を聞く。UE の ue/Content は git の外にあるので、ue/Content があるいつもの作業ツリーを使う。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧と今のブランチ名を KJ に報告する。
3. 次を記録する（あとで変わっていないことを確かめる）。
   - 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`。
   - `git fetch origin master audit-fixes-2026-12-21` のあと、`git rev-list --left-right --count master...origin/master`（KJPC の master と GitHub の差。差があれば、どちらにだけあるコミットかを `git log --oneline` で一覧にする。直さない）。
   - `dist\RaceSpectator\SOURCE_COMMIT.txt` の中身と、デスクトップのショートカット「Race Spectator.lnk」の TargetPath と Arguments（読むだけ。PowerShell なら `(New-Object -ComObject WScript.Shell).CreateShortcut("<パス>")` の TargetPath と Arguments を表示するだけで、Save しない）。HANDOFF.md には「現在のショートカット先は KJPC で要確認」とあるので、その答えになる。
   - `git worktree list`。
4. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおりに扱う（retention.md に従う。消すものがあるなら、何を消すかを先に報告する）。
5. 作業用のローカルブランチを作って移る: `git switch -c kjpc-check-audit-YYYYMMDD origin/audit-fixes-2026-12-21`（YYYYMMDD は今日）。`git log --oneline -1 origin/audit-fixes-2026-12-21` と、`git merge-base origin/master origin/audit-fixes-2026-12-21` が abd3c6a0 で始まることを記録する。origin/master は #78 の分岐点 abd3c6a0 より先に進んでいる（2026-12-22 時点で sim-driver の pace_decision など 4 コミット）。ここではマージしない（第5段で扱う）。
6. 修正前と比べるための作業ツリーを作る: `git worktree add --detach build\kjpc-check-base abd3c6a0`。ここは第1段の比較だけに使い、最後に `git worktree remove` で消す（ブランチは作らない）。
7. 結果の置き場所を作る: target\kjpc-check-audit-YYYYMMDD\（git の外）。ログ・数値・画像はここに置き、コミットしない。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読んで守る（凍結範囲、CRITICAL の不変条件、`cargo test --release`、stop rule、py を使う、PowerShell 5.1 の制約）。ただし Opus と Sonnet の役割分担は下の「役割の読み替え」に従う。グローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. 監査の報告: docs/audit/2026-12-21/REPORT.md（特に §3 の表、§4 の修正の中身、§5 の「確かめられなかったこと」、§6）。段階 0 の測定 docs/audit/2026-12-21/00-baseline.md。修正前後のダイジェスト digests-before.txt / digests-after.txt と、それを取った一時プログラム audit_digest.rs.txt。
3. 既知の失敗: TODO.md の「既知の失敗テスト」（`paired_handover_keeps_a_real_shoulder_open`）。
4. 変わった UE のファイル: `git diff --stat abd3c6a0 origin/audit-fixes-2026-12-21 -- ue`（17 ファイル、15 コミット。`git log --oneline abd3c6a0..origin/audit-fixes-2026-12-21 -- ue` でコミットごとの説明が読める）。
5. 変わった PowerShell: `git diff abd3c6a0 origin/audit-fixes-2026-12-21 -- tools/ue_build/reflect_to_desktop.ps1 tools/ue_build/package_app.ps1`。ビルドの手順は tools/ue_build/README-distribution.md と HANDOFF.md。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 実装も点検も、この作業をしている自分が行う。別のモデルに独立して点検させられる環境なら使ってもよい。
- ビルドやテストのエラーを直すときは、#78 のそのコミットの説明（`git show <コミット>`）の意図を変えない範囲で、最小の修正にする。直す前に原因の証拠（エラー全文、該当行）を結果の文書に書き、直したあと同じ検査を通す。同じエラーで2回失敗したら、直し方全体を見直して書く。
- 修正はローカルブランチ kjpc-check-audit-YYYYMMDD に、1 件ずつ説明付きでコミットする。push はしない。

## 第1段: Rust を修正前と修正後で比べる
修正前は build\kjpc-check-base（abd3c6a0）、修正後は作業用ブランチ。どちらも同じ手順で測り、表にする。
1. `cargo build --release --workspace`（両方）。
2. 全テスト: `py -I tools/test-fast.py`（両方。CLAUDE.md の `cargo test --release` と同じテスト）。合格・失敗・ignore の数と、失敗したテストの名前を両方で並べる。クラウドの結果は修正前 1,167 合格・1 失敗（既知の paired_handover）で、修正後も同じ 1 件だけだった。KJPC でも「修正後にだけ落ちるテスト」が無いことを確かめる。ほかに `cargo test --release -p sim-session --test launch_shoulder` を修正後で1回走らせ、paired_handover の今の失敗の文面を記録する（直さない。TODO.md の次の手順のための記録）。
3. 製品プリセットのダイジェスト: docs/audit/2026-12-21/audit_digest.rs.txt を、両方の作業ツリーの crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を、digests-after.txt と同じ 7 種（app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000）で走らせる。終わったら写したファイルを消す（コミットしない。`git status` が元に戻ること）。
   - 合格の条件は「KJPC の修正前と KJPC の修正後が 7 種とも一致」。違えば止まって報告する。
   - クラウドの値（digests-after.txt）とも比べて書く。Windows と Linux では数学関数の実装が違うので、ここが違っても #78 の不合格ではない（違ったら、どのケースかを記録し、KJ に伝える情報にする）。
4. sim-ffi と実行時の一致: 両方で `cargo build --release -p sim-ffi` のあと、`py -I tools/ue_build/ref_digest.py --mode frames --setup app --preset 2 --mixed 2 --dll <その作業ツリーの target\release\sim_ffi.dll>` と `py -I tools/ue_build/app_race_check.py --seed 1812594824 --dll <同じ>`を走らせ、修正前と修正後で数値が同じこと。修正後だけ `py -I tools/sim_ffi_smoke/smoke_test.py --dll <修正後の sim_ffi.dll>` も通す（#78 で `sim_race_*` の 14 関数に panic の捕捉が入り、ヘッダを作り直している）。
5. #78 が CI に足した検査を、修正後で KJPC でも回す（.github/workflows/ci.yml の該当の段）。
   - `cargo clippy -p sim-core -p sim-session -p sim-ffi -p sim-wasm --no-deps --lib --release -- -A clippy::all -D clippy::disallowed_methods`
   - sim-driver の超越関数の件数の検査（ci.yml の「sim-driver transcendental call budget」の段。bash の書き方なら、同じことを PowerShell か Python で数える）。18 件のままであること。
   - `py -I -B -m unittest discover -s tools -p "test_*.py"` と `py -I -B -m unittest discover -s tools/ue_build -p "test_*.py"`。test_clean_workspaces.py は一時 git リポジトリを使うので、Windows のパス・ロックで落ちないかを特に見る。本物のショートカットや dist には触れないテストのはず（ファイル冒頭の説明）。触れそうなら走らせずに止まる。
   - ci.yml の「Repo-only drift checks」の 6 本（py で）。
   - C++ の単体テスト 2 本（tools/diagnostics/athlete_kinematics_test.cpp、crew_motion_test.cpp）。g++ が無ければ Developer PowerShell の `cl /std:c++17 /EHsc /O2` で作って実行する。作った exe は target\ の下に置く。
   - `py -I tools/test-fast.py --check-timed`、`py -I tools/ue_build/distribution.py preflight`。
6. 結果を表にまとめ、修正が必要だったらコミットする。止まる条件に当たらなければ第2段へ進む。

## 第2段: UE
1. 修正後の作業用ブランチで `cargo build --release -p sim-ffi` のあと、`powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1`（Editor、Development）。ログは target\app1\g0_build.log。コンパイルエラーは「役割の読み替え」のとおり直す。UE は変数の隠れ（C4456〜C4458）などの警告をエラーにするので、#78 で足したメンバー（RaceSpectatorGameMode.h の bCmd* の 4 つ、GT3RearView.h の bCmdChecked/bCmdDisabled、RaceBattlePip.h の bCommandLineChecked）と、RaceAudio.cpp の `#include "RaceSpectator.h"` と Warning ログ、VenueRoadDetail.cpp の箱の関数の一本化、RaceRoster.h の表の一本化を特に見る。警告の数も、修正前のビルドのログがあれば比べる（無ければ修正後の数だけ記録）。
2. Shipping のパッケージを、配布版に触れずに作る: `powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1 -Config Shipping -NoMirror`。-NoMirror を必ず付ける（付けないと dist\RaceSpectator を置き換える）。音声バンクは今の配布版と同じものを使う（README-distribution.md の RACE_SPEECH_ASSETS など。どれか分からなければ、今の dist の Audio と同じ本数のバンクを探し、見つからなければ止まって聞く）。できたアーカイブ target\app1\package_Shipping_*\Windows の場所を記録する。
3. 自己テスト（Editor か Shipping アーカイブで。HANDOFF.md と run_m4.ps1 の起動の仕方に合わせる）。
   - `-SimAppDirectorTest`、`-SimAppFacilityTest`、`-SimAppRoadDetailTest`、`-SimAppVenueSightTest`（どれも -nullrhi）が終了コード 0／全件合格。
   - `tools/ue_build/run_m4.ps1 -Seed 1812594824` の A1〜A13。A2・A3 は修正前の master でも不合格の既知の項目（HANDOFF.md）。それ以外が落ちたら原因を調べる。
   - Shipping アーカイブの exe の起動確認: `-RenderOffscreen -nosound -unattended -SimAppSeconds=8` で終了コード 0（reflect_to_desktop.ps1 の起動確認と同じ形）。新しいユーザーフォルダで。
   - UE のログの `SIMAPP digest=` と、第1段 4 の ref_digest.py の値の関係を、docs/app1-results.md のやり方で確かめる（同じ設定なら一致するはず）。
4. #78 で「毎フレーム読んでいた起動オプションを最初に一度だけ読む」形に変えた所が、今までどおり効くか（どれも「結果は同じ」という修正なので、効かなくなっていないことを見る）。
   - `-SimAppGarageMenuTest`（メニューからガレージに入る自己操作）、`-SimAppDriveInput=` と `-SimAppDriveLog`（使い方は RaceSpectatorGameMode.cpp の該当箇所と HANDOFF.md）、`-RenderOffscreen` のとき車載視点でマウスを捕まえないこと。
   - `-SimAppNoRearView`（GT3 の後方の画面が出ない）、`-SimAppNoPip`（バトルの小窓が出ない）、`-nullrhi` で後方の画面を作ろうとしないこと。
   - `-SimAppVoiceCastReport=<パス>`（2 回目の読み込みを消した）でトレースのファイルが書かれること。
   - 各オプションの有無で、ログか画像に違いが出ることを確かめ、画像は target\kjpc-check-audit-YYYYMMDD\ に置く。
5. 音声の新しい警告: #78 で、存在するのに読み込めない WAV（10 秒を超える、48 kHz 16 bit モノラルでない）に Warning が出るようになった。5 周のレースのログから `LogRaceSpectator: Warning` の行を集め、ファイル名と理由を一覧にする。出たら、それは今まで黙って捨てていた音で、#78 の不具合ではない。数と中身を KJ に伝える情報にする（直さない）。
6. 範囲検査を足した所（車 id と配列の添字、FFI の書き込み数、衝突の光、GT3 の車載、Formula のグリッド、ピットクルー）: 5 周の GT3、Formula、市販車のレースを各 1 本、等倍か早送りで最後まで動かし、全車 FIN、ログに新しい Error・ensure・範囲外の警告が無いこと。早送りの方法は HANDOFF.md の既存の確認（NullRHI 8 倍速など）に合わせる。
7. 結果をまとめ、修正したらコミットする。止まる条件に当たらなければ第3段へ進む。

## 第3段: PowerShell の 2 本（本物の master と配布版に触れない）
どちらもクラウドでは構文チェックも実行もしていない。
1. 構文: PowerShell 5.1 で、両方を `[System.Management.Automation.Language.Parser]::ParseFile(<フルパス>, [ref]$null, [ref]$errs)` にかけ、$errs が空であること。
2. package_app.ps1: 第2段 2 の -NoMirror の実行で、変わっていない前半は通った。変わったのはミラーの robocopy の `/R:2 /W:5` だけで、ここは本番では走らせない。代わりに、同じ引数の robocopy を target\ の下の一時フォルダ同士で走らせ、コピー先のファイルを1つ開いたまま（例: PowerShell で `[System.IO.File]::Open(<パス>,'Open','Read','None')`）にして、無期限に再試行せず約 10 秒で失敗し、終了コードが 8 以上になることを確かめる。終わったら一時フォルダを消す。
3. reflect_to_desktop.ps1 は、master へのマージと配布版の置き換えをする本番用のスクリプトなので、本物の作業ツリーでは絶対に動かさない。次のとおり、使い捨ての複製で -NoBuild（master への統合だけ）を確かめる。
   - 使い捨ての複製を作る: `git clone --no-hardlinks <本物の作業ツリーのパス> <%TEMP%\reflect-test-YYYYMMDD>`。git worktree は使わない（worktree は master を本物と共有するので、本物の master が変わってしまう）。複製の中で `git remote remove origin` をして、どこにも push できないようにする。複製の中で `git switch -c reflect-test` し、無害なテキストファイルを 1 つ足してコミットする。
   - 複製の中のスクリプトを、複製の中から動かす: `powershell -ExecutionPolicy Bypass -File <複製>\tools\ue_build\reflect_to_desktop.ps1 -Branch reflect-test -NoBuild -DistRoot <%TEMP%\reflect-test-dist>`。複製の master だけに reflect-test が入り、`build\tmp-reflect-merge` が残らず、終了コード 0。
   - 失敗の場面を 4 つ作って、#78 で足した守りが効くか確かめる。どれも複製の master が変わらないこと。
     a. 複製の `build\tmp-reflect-merge` に、worktree ではないふつうのフォルダを作り、中のファイルを開いたままにする → 終了コード 10 で止まる。
     b. 複製の `.git\reflect.lock` フォルダを作り、その中の `pid` に今動いている別のプロセスの番号を書き、フォルダの更新時刻を 4 時間前にする → 「another reflect is running」で終了コード 2。
     c. b と同じで、pid を存在しない番号にする → 古いロックとして消して先へ進む。
     d. master と競合する変更を持つブランチを作って渡す → 終了コード 3、`merge --abort` されて複製の master は元のまま。
   - 最後に、本物の作業ツリーで `git rev-parse master`、`git worktree list`、`dist\RaceSpectator\SOURCE_COMMIT.txt`、ショートカットの TargetPath と Arguments が、準備で記録した値と同じことを確かめる。違ったら直ちに止まって報告する。
   - 使い捨ての複製と %TEMP%\reflect-test-dist を消す。
   - 本番の手順 2〜3（release-trunk の更新、Shipping ビルド、ロールバック、dist の置き換え）は走らせない。KJ が「反映して」と言ってから、HANDOFF.md の反映の手順で行う。
4. 結果をまとめる。

## 第4段: KJ が見て聞く確認（ここで止まる）
第3段まで終わったら、次を KJ に渡して止まる。KJ が見るのは、修正後の Shipping アーカイブの exe（配布版ではない）。起動のためのコマンドをそのまま貼れる形で用意する（ショートカットと同じ `-SimAppVenueWalls` を付ける）。
- 見るもの（5 周の GT3 を 1 本、等倍で数分）: 開始メニューとガレージの出入り、中継の切り替え、バトルの小窓、GT3 の車載と後方の画面、車載でのマウス操作、接触の光、ピットクルーの動き、実況と無線の音。今の配布版と比べて、何か変わって見える・聞こえる所があるか。
- 先に自分で同じ場面の画像を撮っておき、場所を添える（KJ が見比べやすいように、同じシード・同じ再生時刻で、今の配布版と修正後を左右に並べた画像を 3〜5 組）。今の配布版は起動して撮るだけで、ファイルを変えない。
- KJ の返事を結果の文書に書く。直してほしいと言われたら、どのコミットが原因かを調べて報告し、直すかどうかを聞く。

## 第5段: 今の origin/master に重ねて試す（ローカルだけ、KJ が続けてと言ったら）
1. `git switch -c kjpc-check-audit-on-master-YYYYMMDD origin/master` のあと `git merge --no-edit kjpc-check-audit-YYYYMMDD`。競合したら直さずに `git merge --abort` して、競合したファイルを報告する（クラウドの試しでは競合なし）。
2. 競合しなければ `py -I tools/test-fast.py` を回し、origin/master だけの結果（同じ手順で別の作業ツリーで、または第1段の修正前の代わりに）と比べ、重ねたことで増えた失敗が無いこと。origin/master 側は sim-driver が変わっているので、ダイジェストは第1段の値と違ってよい。
3. このブランチは push しない。マージするかは KJ が決める。

## 記録
- docs/audit/2026-12-21/KJPC-CHECK.md を作業用ブランチに作り、コミットする。中身: 準備で記録した値（KJPC の master と GitHub の差、配布版の SOURCE_COMMIT、ショートカットの先と引数）、第1段の表（テストの数、失敗、ダイジェスト 7 種の修正前・修正後・クラウドの値、ref_digest と app_race_check、CI の検査）、第2段（ビルドの成否と警告の数、直したエラーと原因、自己テスト、起動オプションの確認、音声の警告の一覧、3 クラスのレース）、第3段（構文、robocopy、reflect の 5 つの場面）、第4段の KJ の返事、第5段、直したコミットの一覧、確かめられなかったこととその理由。
- ログ・画像・数値の生データは target\kjpc-check-audit-YYYYMMDD\ に置く（コミットしない）。
- HANDOFF.md の「現在のショートカット先は KJPC で要確認」に、準備で読んだ値を短く書き足す（作業用ブランチで。元の文は消さない）。
- 最後に build\kjpc-check-base を `git worktree remove` で消し、元のブランチに戻るかどうかは KJ に聞く（作業用ブランチは消さない）。

## 報告
第4段の前と、最後に、次を短く報告して止まる。
- 合格したこと、落ちたこと、直したこと（コミットの一覧と理由）。
- 修正前と修正後のダイジェストの一致、クラウドの値との一致・不一致。
- テストの数（修正前・修正後）と、修正後にだけ落ちるテストの有無。
- UE のビルドの成否、自己テストと 3 クラスのレースの結果、音声の新しい警告の数。
- PowerShell の 2 本の結果と、本物の master・配布版・ショートカットが変わっていないこと。
- KJ に見てほしいもの（第4段の起動コマンドと画像の場所）。
- KJ に決めてほしいこと。REPORT.md §6 の 9 項目を、KJPC で分かったことを添えて並べ直す（例: §6-5 の太陽の色は、第4段の画像で今の色を見られる）。ほかに、作業用ブランチの修正を GitHub の audit-fixes-2026-12-21 に push して PR #78 を更新するか、#78 をマージするか（マージするなら reflect_to_desktop.ps1 の本番を使うか）、配布版に反映するか、REPORT.md §8 の DefaultEngine.ini の SecurityToken を消すか。どれも KJ の返事があるまでしない。
```

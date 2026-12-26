# コードと描画を軽くして整理するプロンプト（監査の残りの拡大版）

2026-12-26 作成。KJ の依頼「コード監査の残りについては、コード、および描画、処理最適化としてプロンプトを新しく検討してください。見た目を損なわずに、可能な限り、VRAMや処理時間、ロード時間を削減してください。コードはつぎはぎにならないように、メンテナンスがしやすいように最適化してください。可能であれば、つぎはぎコードにならないような仕組みも検討してください。」を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。

## これは何か
監査 §6 の残り 1 件（#7 の GameMode の分割、findings-5ab.md の A5-5ab-01〜03）を、観戦アプリ全体の「軽くする」と「整理する」に広げたもの。KJPC で貼ると、AI が次の順で進める。

1. 今の作業と重ならないことを確かめ、コードの大きさ・起動オプション・検証用の仕掛け・前回までの軽量化の結果を数える（何も変えない）。
2. 今の origin/master の Shipping 版で基準を測る（VRAM、GPU・ゲーム・描画スレッドの時間、起動からメニュー・レース開始・最初の中継画面までの時間、パッケージの大きさ、テクスチャ・メッシュのメモリ）。見た目の基準とダイジェストも残す。
3. 振る舞いを変えずにコードを整理する（起動オプションを 1 か所に、検証用の仕掛けを製品の経路から分ける、GameMode を役割ごとの部品に分ける、ほかの大きいファイルも同じ規則で分ける）。
4. つぎはぎが戻らない仕組みを入れる（構造の文書と ADR、CI の検査、性能の予算と確かめる道具、PR のチェックリスト、AI 向けの規則）。**ここで止まって KJ に報告する。**
5. 時間とメモリがどこで使われているかを調べる。
6. 軽くする案を並べ、上位を 1 件ずつ試して測る。
7. 合格した案を 1 本のブランチにまとめ、全部を確かめて報告する。**ここで止まる。**

master、配布版、ショートカットは変えない。push、マージもしない。採用するかは報告を見て KJ が決める。

## 走っている作業との関係と、勧める順番
- **走行ロジック（PR #87、2026-12-26 に KJPC で開始）**: 変えるのは Rust（`crates/sim-driver/`、`crates/sim-core/src/world.rs`、`crates/sim-session/src/lib.rs`、drive_review、`tools/driving_metrics.py`）。このプロンプトは `crates/**` に一切触らないので、ファイルはぶつからない。ただし走行の作業は何十本ものレースを回し、パッケージも作るので、**同じ PC で速さを測ると数字が無効になる**。このプロンプトは、速さを測る直前にほかの UE・レース・ビルドの処理を調べ（`tools/diagnostics/course_vfx/bench.py` が自動で判定する）、動いていれば速さの測定だけを後回しにして、コードの整理など測らない作業を先に進める。
- **車の音（PR #85）**: 変えるのは `RaceAudio.cpp`・`RaceAudio.h` だけ。このプロンプトは、音の作業が master に入るまで `RaceAudio.*` に触らない。音声 3,500 本をメモリに読む件（起動時間と作業メモリに効く）は、案と見積もりだけにする。音の作業が master に入っていれば第5段で試してよい。
- **走行の作業がスイッチを製品で入れると、ダイジェストが変わる**（設計どおり）。このプロンプトは、自分の作業ブランチの基準コミットと比べるので、途中で master が動いても判定は狂わない。止まる所で origin/master が動いていたら取り込み、基準を取り直す（プロンプトに手順あり）。

勧める順番:
1. **今すぐ貼ってよい。** 準備・第0段・第2段（コードの整理）・第3段（仕組み）は、走行の作業と並べて進められる。速さの測定（第1段の一部と、各段の速さの確認）は、走行の作業が段の報告で止まっている間か、終わったあとに自動で行う。第3段の報告までに静かな時間が取れなければ、AI は止まって KJ に聞く。
2. 第4段〜第6段（描画と読み込みを軽くする本体）は、走行の作業が終わってから（少なくとも段の報告で止まっている間に）進めるのが確実。測定に数時間、PC を専有する。
3. master に入れる順番は、先に終わった方から。後の方は取り込み直して確かめる。整理（第2〜3段）は大きな移動なので、ほかの UE の作業が少ない時期に早めに入れる方が、あとの衝突が小さい。

## 段の一覧
- 準備: 作業ツリー、master と GitHub の差、配布版、走っているほかの作業、ほかのブランチが変えているファイル、機械の情報を記録（何も変えない）
- 第0段: 読む・数える（コードの大きさ、起動オプションの読み方、Shipping に入っている検証用の仕掛けと、それを Shipping で使う道具、前回までの軽量化の結果）
- 第1段: 基準（Shipping と Development のパッケージ、速さ・VRAM・起動時間・パッケージの大きさ・画像・音・ダイジェスト・自己テスト）
- 第2段: コードの整理（振る舞いは変えない。2a 起動オプション、2b 検証用の仕掛け、2c GameMode の分割、2d ほかの大きいファイル）
- 第3段: つぎはぎを防ぐ仕組み（文書、CI の検査、性能の予算、PR のチェックリスト、AI 向けの規則）→ **止まる**
- 第4段: 時間とメモリがどこで使われているか
- 第5段: 案の一覧と、上位 8 件までを試す
- 第6段: 合格した案をまとめて確かめ、報告 → **止まる**

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（ue/Content があるいつものもの、`C:\AI\App_Dev\Racing`）で起動する。クラウド上で動く版は使わない（GPU と UE が要る）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイルは同じ中身。
3. 止まって聞いてきたら答える。止まるのは、コミットしていない変更があるとき、ほかの作業と同じファイルを変えないと進めないとき、ダイジェストが変わったとき、見た目の判定ができないとき、静かな時間が取れないとき、何かを入れる必要があるとき、第3段と第6段の報告。
4. 時間がかかるのは、Shipping と Development のパッケージ（各段で作り直す）、速さの測定（場面ごとに交互に数回）、画像（固定視点と効果の場面を 2 組）。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **止まる所**: 既定は第3段のあと（整理と仕組みが終わった所）と第6段のあと（最後）の 2 回。各段で止めたいなら、貼るときに「各段のあとで止まって」と書き足す。整理だけでよいなら「第3段で終わり」と書く。
2. **試す案の数**: 既定は上位 8 件まで（第5段）。0 にすると第5段は一覧と見積もりで止まる。
3. **見た目の基準**: 既定は、同じ版を 2 回撮ったときの揺れ（基準どうしの揺れ）を超えないこと。物差しは course-vfx の第0段と同じ（画面全体の画素の差の平均と、16×16 画素の塊の最大、差分画像）。並べて違いが分かれば不合格。形・影・反射の位置が変わったら不合格。
4. **速さの合格**: 既定は、案ごとに「良くなった指標が測定の揺れより大きく、どの場面のどの指標（GPU・ゲーム・描画の平均と p95、33 ms 超の数、VRAM、起動時間）も悪くならない」。上限（S1〜S4 の GPU 平均 14.0 ms、VRAM 7.0 GB、course-vfx の契約）は守る。
5. **Shipping に入っている検証用の仕掛け**: 既定は、自己テスト（`-SimApp…Test` 16 種）・スクリプト（`-SimAppScript`）・QA 用カメラ・計測レポートを別のファイル（QA 部品）へ移す。そのうち `tools/` と `docs/` の手順が **Shipping のパッケージで使っているもの**（速さの測定が使う `-SimAppScript`・`-SimAppTimingReport`・`-SimAppAudioCapture`・`-SimAppStopAtFinish` など）は Shipping に残す。どの手順も Shipping で使っていないものだけを `#if !UE_BUILD_SHIPPING` で外す。迷うものは残す。
6. **戻すスイッチ（`-SimAppLegacy…` 14 種）と機能を切るスイッチ（`-SimAppNo…` 約 90 種）**: 既定は消さない。種類・入れた日・消してよい条件を登録表に書き、消す候補の一覧を報告に出すだけ（消すかは KJ）。
7. **大きいファイルの分割の範囲**: 既定は GameMode に加えて、上限を超えるほかのファイルも分ける（第2段 2d）。ただし `RaceAudio.*`（音の作業）、生成物（`.inl` や、スクリプトが書き出すデータのヘッダ）、ほかの走っているブランチが変えているファイルは除く。GameMode だけにしたいなら「2d はしない」と書く。
8. **整形（clang-format）**: 既定は、設定ファイルを足して、新しく作るファイルと分割で動かしたコードだけに当てる。既存のファイル全体は整形しない（差分が大きくなり、ほかの作業とぶつかる）。
9. **AI 向けの規則**: 既定は、CLAUDE.md に短い節を足し、Codex が読む AGENTS.md（中身は「CLAUDE.md を読む」と構造の規則への案内だけ）を新しく作る。要らなければ「AGENTS.md は作らない」と書く。
10. **Rust（`crates/**`）**: 既定は触らない（走行の作業が動いているため）。Rust 側の案（記録のメモリなど）は書くだけ。

## リポジトリで確かめた前提（2026-12-26、origin/master `a46ed8dc`）
- **GameMode**: `ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp` は 7,221 行（監査時 4,344 → §6 の時点 6,694 → 今）。`.h` は 650 行。`RaceSpectatorGameModeGrid.cpp`（157 行）と `RaceSpectatorGameModeSeries.cpp`（197 行）は分けて作られた先例。ガレージ・試乗・スタジオ・表示と HDR・設定・メニュー・ディレクター・リプレイ・HUD・音声との連携・スクリプト・計測レポートが 1 クラスの状態とフラグで分かれている（A5-5ab-03）。「放送の生映像を映しているか」の同じ条件が 3 か所に書き写されている。
- **起動オプション**: `docs/simapp-options.md` の表に 213 種（`tools/list_simapp_options.py` が作り、CI が `--check` で見る）。`SimAppOptions.h` が 1 回だけ読むのは 9 項目だけで、`FCommandLine::Get()` は GameMode.cpp に 67 か所、RaceAudio.cpp に 31 か所、ほか 8 ファイル。監査で見つけた毎フレームの解析（A5-5ab-01）が全部消えたかは未確認。
- **検証用の仕掛け**: `UE_BUILD_SHIPPING` のガードは VenueCrowdMesh.cpp の 1 か所だけ。自己テストは `-SimAppDirectorTest` ほか 16 種。
- **ほかの大きいファイル**: RaceAudio.cpp 5,660 行、RoadCarGrid.cpp 3,910、PitCrewPlayback.cpp 2,563、GT3Cockpit.cpp 2,397、RoadNewCoupeArt.h 1,770、RaceHud.cpp 1,119、VenueFacilities.cpp 1,090。`ue/Source/RaceSpectator` は 183 ファイル、約 54,700 行。
- **描画の設定**: UE 5.8、Lumen のハードウェアレイトレース（反射はヒットライティング）、Nanite、仮想シャドウマップ、TSR、1920x1080、ストリーミングプール 3000 MB。形の多くは実行時に作る `UProceduralMeshComponent`（37 ファイル）で、インスタンス描画は RaceSurfaceEffects だけ。
- **前回までの軽量化**: 2026-12-24 に 3 件（雲の影の範囲、半透明用の間接光の格子、P キーの小窓）と `.pdb` を配布から外す件を反映（`docs/perf/2026-12-24/apply-check.md`、自動中継 64→79 fps、コックピット 52→60 fps、配布 −234 MiB）。調査の報告（案の一覧と、採らなかった案。残りは M1「VRAM −382 MB、画像は未確認」、G1・B1 など）は KJPC のローカルブランチ `perf-study-20261223` の `docs/perf/2026-12-23/REPORT.md` にあり、GitHub には無い。
- **今の数字**（course-vfx 第5段のあと、`docs/course-vfx/notes.md`）: GPU 平均 S1 12.25、S2 13.79、S3 11.03、S4 13.46、S5 コックピット 15.81 ms。VRAM は最大 4.8 GB。S2 と S4 は上限 14.0 ms まで余裕が小さい。会場の改修（`docs/venue/notes.md`）は性能が不合格のまま反映された（GPU +2.36 ms、game +4.20 ms。その後に観客の更新を間引いて game p95 −2.4 ms）。
- **測る道具がそろっている**: `tools/diagnostics/course_vfx/`（`bench.py` が 1 回の実行を起動して、1 秒ごとにメモリ・CPU・スレッド・VRAM を記録し、ほかの UE・レース・ビルドの処理が動いていたら「汚れた回」として止める。`scenes.py` が S1〜S5 の速さ、固定視点と効果の画像、Development 版でのダイジェスト）。`SIMAPP digest=` は Shipping では出ない。
- **CI**（`.github/workflows/ci.yml`）: Rust のテスト・整形・clippy、Python の道具の試験、ソースだけ読む検査（起動オプションの表など）、UE のヘッダの C++ 単体試験（g++）。UE のビルドと実行は CI に無い（KJPC だけ）。
- **ADR** は DECISIONS.md（必須項目が決まっている）。構造の文書は ARCHITECTURE.md（Rust 中心。UE 側は 10 節に少し）。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE の RaceSpectator と配布パッケージ）を、見た目と音とレース結果を変えずに軽くし（VRAM、フレームの処理時間、起動・読み込みの時間、パッケージの大きさ）、コードをつぎはぎでない、直しやすい形に整理し、つぎはぎが戻らない仕組みを入れてください。これは監査（docs/audit/2026-12-21/）の §6 の残り #7（GameMode の分割、findings-5ab.md の A5-5ab-01〜03）を広げたものです。この KJPC で作業し、対象は今の origin/master です。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。下の「止まる条件」に当たらなければ、準備から第3段まで続けて進め、第3段の報告を書いたら止まります。KJ が「続けて」と言ったら第4段から第6段まで進め、第6段の報告を書いたら止まります。
- 準備: 作業ツリー、master と GitHub の差、配布版、走っているほかの作業、ほかのブランチが変えているファイル、機械の情報を記録する（何も変えない）。
- 第0段: 読む・数える（何も変えない）。
- 第1段: 基準を取る。
- 第2段: コードの整理（振る舞いは変えない）。2a 起動オプション、2b 検証用の仕掛け、2c GameMode の分割、2d ほかの大きいファイル。
- 第3段: つぎはぎを防ぐ仕組み。終わったら報告して止まる。
- 第4段: 時間とメモリがどこで使われているか。
- 第5段: 案の一覧と、上位 8 件までを 1 件ずつ試す。
- 第6段: 合格した案をまとめて確かめ、報告して止まる。

## 言葉の意味
- 軽くする: 次のどれかが、ほかを悪くせずに良くなること。VRAM（ピークと定常）、GPU・ゲーム・描画スレッドの平均と p95・p99、33 ms を超えたフレームの数、作業メモリとコミット、起動からメニュー・レース開始・最初の中継のフレームまでの時間（キャッシュのある 2 回目以降と、新しい -userdir での 1 回目）、パッケージの大きさ、ビルドの時間。平均だけで判断しない。
- 見た目を損なわない: 同じ種・同じレース時刻・同じカメラで撮った画像が、基準どうしの揺れの範囲に入ること（第1段 5 で、測る前に基準を書いて決める）。解像度、影・反射・GI・描く距離・描く物の数、テクスチャやメッシュの細かさを下げる案、フレームを補間や生成で水増しする案も、この判定に通ったときだけ採用候補にする。通らない案は「見た目が落ちるので採らない」の欄に、数字と比較画像を付けて残す。
- 音を変えない: 同じ種・同じ区間を -SimAppAudioCapture=<wav> で録った音が基準と一致すること（一致しないなら、基準どうしの揺れの大きさと比べる）。実況が同じ所で同じ文を話すこと。
- レース結果を変えない: Development 版の `SIMAPP digest=`（S1〜S4）と、製品プリセットのダイジェスト 7 種が、作業ブランチの基準コミットと 1 ビットも違わないこと。
- 振る舞いを変えない（第2段）: 上の 3 つに加えて、メニュー・設定画面・ガレージ・試乗・コックピット・リプレイ・シリーズの順位表・HUD の画面とキー操作が同じで、自己テストが全部通り、tools/ の手順が使う起動オプションが同じ名前で同じ動きをすること。速さも悪くならないこと（揺れの範囲）。
- つぎはぎ: 役割の違う処理が 1 つのクラスやファイルにフラグの組み合わせで足されていく形、同じ条件や値が何か所にも書き写されている形、古い版に戻すスイッチが期限なく残る形、製品の経路に検証用の分岐が混ざる形。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。
- ローカルの master を変えること（コミット、マージ、リセット）と、reflect_to_desktop.ps1 の実行。配布版 dist\RaceSpectator とデスクトップのショートカットを変えること。package_app.ps1 は必ず -NoMirror を付け、-Shortcut を付けない。
- crates/**（Rust。凍結クレートと、走行ロジックの作業 PR #87 が変えている sim-driver・sim-core/src/world.rs・sim-session/src/lib.rs を含む）、assets/vehicles/**、docs/driving/**、tools/driving_metrics.py、drive_review の変更。Rust の案は書くだけにする。
- ue/Source/RaceSpectator/RaceAudio.cpp と RaceAudio.h の変更（車の音の作業 PR #85 が変えている）。準備 4 で、音の作業が origin/master に入っていると確かめられたときだけ、第5段で触ってよい。
- 準備 4 で見つけた「ほかの走っている作業が変えているファイル」の変更。
- CLAUDE.md 5 節の CRITICAL の不変条件に触れる変更。
- 出荷の既定（DefaultEngine.ini、DefaultGame.ini、既定の起動オプション、設定画面の既定）を master で変えること。試しと採用候補は作業ブランチでだけ行う。
- 起動オプションの名前を変える・消すこと（第2段は場所を移すだけ）。戻すスイッチや機能を切るスイッチを消すこと（候補の一覧を出すだけ）。
- KJ のキャッシュや設定を消すこと（DerivedDataCache、Saved、PSO のキャッシュ、ユーザーフォルダ）。キャッシュの無い起動は、新しい -userdir や使い捨てのフォルダで測る。
- ソフト、ライブラリ、ドライバーを入れること、Windows や GPU ドライバーの設定を変えること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。
- KJ のコミットしていない変更の stash・破棄・コミット。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更がある、作業ツリーが決められない、fetch が失敗した。
- ほかの走っている作業と同じファイルを変えないと進めない。
- 基準を同じ条件で 2 回取って、ダイジェストが違った（決定性が崩れている）。
- 第2段・第3段の変更、または試した案で、ダイジェストが変わった。その変更はすぐ戻し、原因を記録してから止まる。
- 基準どうしの画像の揺れが大きすぎて、見た目の判定ができない場面がある。
- 速さの測定が、ほかの UE・レース・ビルドの処理と重なり続けて取れない（下の「静かな時間」）。
- `py -I tools/clean_workspaces.py check` が FAIL で、何かを消さないと続けられない（消すものの一覧を先に報告する）。
- ライブラリやツールを入れないと続けられない。
- 同じ確認が 2 回続けて不合格になった（CLAUDE.md の不合格時の進め方に従って原因を調べ、設計を見直したうえで、3 回目の前に止まって報告する）。合格の基準を緩めたくなったときも止まる。

## 静かな時間（速さの測定だけの規則）
- 速さ・VRAM・起動時間は、ほかの UE（UnrealEditor、RaceSpectator、UnrealBuildTool、ShaderCompileWorker）、cargo・rustc、Blender、ffmpeg などが動いていない時だけ測る。tools/diagnostics/course_vfx/bench.py が測っている間ずっと調べ、重なった回を「汚れた回」として止める（終了コード 9）。汚れた回の数字は使わず、捨てた回として記録する。
- KJPC では走行ロジックの作業（PR #87）が動いていることがある。その作業のプロセスは止めない。重なっているときは、速さの測定だけを後回しにして、測らなくてよい作業（第0段、第2段・第3段のコード、ビルド、画像、ダイジェスト）を先に進め、5 分以上あけて測り直す。
- 第3段の報告を書く時点で、第1段の基準と第2段の速さの確認がまだ取れていなければ、その旨を書いて止まる（第2段の変更は速さの確認なしに「合格」と書かない）。

## 準備（何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。ue/Content があるいつもの作業ツリー（C:\AI\App_Dev\Racing が候補）を使う。決まらなければ止まって聞く。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）。
4. 走っているほかの作業を調べる。
   - `git branch --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、ue/、tools/ue_build/、tools/diagnostics/、.github/、CLAUDE.md、ARCHITECTURE.md、DECISIONS.md、docs/simapp-options.md、tools/list_simapp_options.py に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。
   - 特に、走行ロジック（driving-*、PR #87 の作業ブランチ）と車の音（sound-real-*、PR #85 の作業ブランチ）。車の音の変更が origin/master に入っているか（`git log origin/master --oneline -- ue/Source/RaceSpectator/RaceAudio.cpp` に音の作業のコミットがあるか、HANDOFF.md の記述）を記録する。
   - ここで見つけた「ほかの作業が変えているファイル」は、この作業では変えない。GameMode.cpp・GameMode.h が入っていたら、第2段 2c に入る前に止まって聞く。
   - 結果を docs/optimize/YYYY-MM-DD/00-inventory.md の最初の節に書く。
5. 機械と負荷を記録する: CPU の名前とコア数、メモリ、GPU の名前・VRAM・ドライバーの版（`nvidia-smi`）、画面の解像度とリフレッシュレート、空きディスク。`Get-Process` で UE・レース・ビルド・GPU を使うプロセス。
6. 作業用のローカルブランチを作る: `git switch -c optimize-YYYYMMDD origin/master`（YYYYMMDD は今日）。`git rev-parse HEAD` を「基準のコミット」として記録する。
7. 結果の置き場所: target\optimize-YYYYMMDD\（git の外。ログ、CSV、画像、音、パッケージの写し）。文書だけを docs\optimize\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md（凍結範囲、CRITICAL の不変条件、`cargo test --release`、py を使う、PowerShell 5.1 の制約、パッケージの素材は build/release-trunk/ue/Content を使うこと、SecurityToken の行をコミットしないこと）。
2. 監査の残り: docs/audit/2026-12-21/REPORT.md、SECTION6-RESULTS.md、findings-5ab.md（A5-5ab-01〜04、A5-5ab-10〜17）、ほかの findings で ue/Source に関わる「KJPC確認が要る」「設計判断が要る」の項目（まだ直っていないものを、今のコードで確かめて一覧にする）。
3. 前回までの軽量化: docs/perf/2026-12-24/apply-check.md、ローカルブランチ perf-study-20261223 の docs/perf/2026-12-23/REPORT.md（`git show perf-study-20261223:docs/perf/2026-12-23/REPORT.md`。無ければ無いと書く）、docs/course-vfx/00-baseline.md と notes.md と design-contract.md（場面 S1〜S5、上限、測り方）、docs/venue/notes.md の性能の節、docs/race-spectator-frame-pacing.md、docs/app1-results.md、docs/phase-0.5-results.md（1080p で GPU 14 ms、VRAM 7 GB という目標）。
4. 測る道具: tools/diagnostics/course_vfx/ の bench.py と scenes.py（使い方は各ファイルの冒頭）、metrics.py、make_masks.py、effect-moments.json。前回と同じ道具と条件で測ることで、数字を前回の表と並べられる。
5. 起動オプション: docs/simapp-options.md、tools/list_simapp_options.py、ue/Source/RaceSpectator/SimAppOptions.h。
6. 描画とパッケージ: ue/Config/DefaultEngine.ini と DefaultGame.ini（行ごとのコメントに理由と落とし穴）、tools/ue_build/README-distribution.md、package_app.ps1、distribution.json。
7. 構造の文書: ARCHITECTURE.md（とくに 1 節の依存の向きと 10 節の表示の層）、DECISIONS.md の ADR の書き方。
8. 主なソース: RaceSpectatorGameMode.h/.cpp、RaceSpectatorGameModeGrid.cpp・RaceSpectatorGameModeSeries.cpp（分けた先例）、SimWorker.*・SimRecording.*、RaceHud.cpp、RaceDirector*.cpp、RaceBattlePip.cpp・GT3RearView.cpp（シーンキャプチャ）、TrackMesh.cpp・VenueFacilities.cpp・VenueCrowdMesh.cpp・VenueCrowdAnimation.cpp・RoadCarGrid.cpp・GT3Cockpit.cpp・FormulaGrid.cpp（実行時に作る形）。RaceAudio.cpp は読むだけ。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- CLAUDE.md が Opus の Design Contract を求める所（複数のサブシステムの契約を変える変更）は、第2段 2c の前に docs/optimize/YYYY-MM-DD/DESIGN-CONTRACT.md を自分で書き、実装の前に独立した点検を受ける。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の数字を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。REJECTED なら直して点検を受け直す。第3段と第6段の報告の前にも、同じ形で点検を受ける。
- コミットは小さく分ける。「移すだけ」のコミット（中身を変えずに別のファイルや関数へ動かす）と「変える」コミットを混ぜない。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 読む・数える（何も変えない）
数字は grep やスクリプトで出し、出し方も書く。結果は docs/optimize/YYYY-MM-DD/00-inventory.md。
1. ファイルと関数の大きさ: ue/Source/RaceSpectator の全ファイルの行数（上位 30）。関数の行数（上位 30。Tick、AimCamera、FinishRun、RunScript、BeginPlay など）。生成物（.inl、スクリプトが書き出すデータのヘッダ）は分けて数える。
2. 起動オプション: `FCommandLine::Get()`・`FParse::Param`・`FParse::Value` を読む場所の数（ファイルごと）。そのうち毎フレームや毎回の操作で通る場所（Tick、TickDrive、TickStartMenu、AimCamera、入力の処理など）。213 種を、種類ごとに分ける: 製品の設定（ショートカットや設定画面と同じ意味のもの）、機能を切るスイッチ（-SimAppNo…）、戻すスイッチ（-SimAppLegacy…）、検証・計測・撮影用（Test、Script、Report=、Capture、Dump、Photo など）、そのほか。各スイッチを入れたコミットと日付（`git log -S` で最初のもの）も表にする。
3. 検証用の仕掛けと Shipping: 自己テスト（-SimApp…Test）、RunScript、QA 用のカメラ表、計測レポート（…Report=）、メッシュやログの出力が、どのファイルのどこにあり、Shipping に入っているか。tools/、docs/、.github/ の手順（tools/diagnostics/**、tools/ue_build/**、docs の手順書）が、それぞれを Shipping・Development・エディタのどれで使っているか（-SimApp… を grep し、その手順がどのパッケージを渡しているかを読む）。「Shipping で使っているもの」「Shipping では使っていないもの」「分からないもの」の 3 つに分ける。
4. 書き写された条件と値: 同じ条件式（例: 放送の生映像を映しているか）、同じ定数、同じ計算が何か所にあるか。
5. GameMode の中身の地図: メンバー変数とメソッドを役割ごとに分類する（起動とレースの準備、シミュレーションの再生、カメラ、ディレクター、リプレイ、小窓、ガレージ、試乗、スタジオ・写真、表示設定と HDR、設定画面、メニュー、HUD との連携、音との連携、シリーズ、計測レポート、スクリプト、自己テスト）。各メソッドがどのメンバーを読み書きするかの表（分割の境界を決める材料）。
6. 監査の残り: 2 で読んだ findings のうち ue/Source の未修正のものを、今のコードで確かめた結果つきで一覧にする（直したものは直したと書く）。
7. 描画と読み込みの材料（数えるだけ）: UProceduralMeshComponent を作るファイルと、1 レースで作る数・セクション数・頂点数の見込み、インスタンス描画の数、シーンキャプチャの数と大きさ、マテリアルの数、DefaultGame.ini の DirectoriesToAlwaysCook に入っている試作のフォルダ。
8. 前回までの結果: perf-study の案のうち採用したもの・残したもの（M1、G1、B1 など）・採らなかったものと理由。会場の改修の性能が不合格のまま残っている件（GPU の原因が未解明）。今回の第5段で同じことを繰り返さないための一覧にする。

## 第1段: 基準を取る
1. 基準のコミットから、Shipping と Development のパッケージを作る: `cargo build --release -p sim-ffi`、`powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1 -Config Shipping -NoMirror` と `-Config Development -NoMirror`。素材と音声バンクは今の配布版と同じものを使う（HANDOFF.md、README-distribution.md。`RACE_SPEECH_ASSETS`。分からなければ止まって聞く）。パッケージの場所を記録し、Development 版は target\optimize-YYYYMMDD\base-dev に写す（あとのパッケージで上書きされるため）。
2. ダイジェスト: `py tools/diagnostics/course_vfx/scenes.py digest <Development 版> <出力>` で S1〜S4 を 2 回（同じであること）。製品プリセットのダイジェスト 7 種は `git show origin/audit-fixes-2026-12-21:docs/audit/2026-12-21/audit_digest.rs.txt` を crates/sim-session/examples/audit_digest.rs に一時的に置き、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で 1 回ずつ。終わったらファイルを消す（コミットしない。`git status` が元に戻ること）。この作業は Rust を変えないので、7 種は第6段の最後にもう一度だけ取る。
3. 速さ（静かな時間に）: `scenes.py timing` で S1・S5 を各 3 回、S2〜S4 を各 1 回（前回と同じ条件: 1920×1080、-RenderOffscreen、種 1812594824、暖機のあとレース時刻 10.5〜45 秒）。加えて S1 を画面の上（-RenderOffscreen なし）で 1 回。GPU・フレーム・ゲーム・描画スレッドの平均と p95・p99、33 ms 超、effects ほかの内訳、VRAM（プロセス専用と nvidia-smi）、作業メモリとコミットのピーク。
4. 起動と読み込みの時間: Shipping で、プロセスの起動 → メニューの表示 → レースの開始 → 最初の中継のフレーム → レース前の場面の終わり、をログの時刻で取る（足りない時刻の印があれば、第2段のブランチで計測レポートに加える。今は推測で埋めない）。キャッシュのある 2 回目以降を 3 回、新しい -userdir での 1 回目を 2 回。ガレージを開くまでの時間も 2 回。
5. 見た目と音の基準: `scenes.py views` で固定視点 18 か所（晴れと小雨）、`scenes.py effects` で効果の場面を、それぞれ 2 組撮り、2 組の差を「基準の揺れ」とする（course-vfx の 00-baseline.md と同じ物差し。表は前回と並べる）。第2段のために、メニュー、設定画面、ガレージ（3 クラス）、試乗、コックピット、リプレイ、シリーズの順位表、HUD あり・なしの画面も、スクリプトで同じ場面を 2 組撮る。音は S1 と S4 の 60 秒を -SimAppAudioCapture で 2 回録る。測る前に、合格の基準をここに書いて決める（目安: すべての画像で、基準との差が基準どうしの揺れの最大を超えない。差分画像に、形・影・反射の位置のまとまった差が無い。揺れが大きすぎる場面は、並べた画像を KJ が見て決める扱いにする）。
6. 自己テスト: 第0段 3 の自己テストを全部、決めたパッケージで走らせ、終了コードと出力を記録する。
7. パッケージの大きさ: 全体とフォルダごと（Paks・utoc・ucas、Audio、Binaries ほか）、大きいファイルの上位 20。
8. 長いレース: 8 周を最後まで 1 回（S6）。作業メモリ・VRAM が時間とともにどう増えるか（最初と最後の 60 秒の速さも）。
9. テスト: `py -I tools/test-fast.py` を 1 回（基準の記録。既知の失敗は TODO.md に登録された 2 件）。`py -I tools/list_simapp_options.py --check` と CI が回す Python の検査。
10. 結果を docs/optimize/YYYY-MM-DD/01-baseline.md に表でまとめる（前回 apply-check.md と course-vfx 00-baseline.md の数字と並べる）。

## 第2段: コードの整理（振る舞いは変えない）
最初に docs/optimize/YYYY-MM-DD/DESIGN-CONTRACT.md を書き、独立した点検を受ける。中身: 分ける部品の名前と責任、部品どうしの依存の向き（循環しない）、毎フレームの処理の順番（今と同じ順番を表で示す）、部品の持つ状態と、それを読み書きしてよい部品、UObject（UPROPERTY、ガベージコレクションの参照）の持ち方、起動オプションの登録表の形、Shipping から外すものと残すもの、変えないもの、確かめ方。
方針:
- 1 つの役割を 1 つの部品（ファイルの組）に置く。GameMode は「部品を作り、決まった順番で呼ぶ」だけにする（目安 1,500 行以下、Tick は 100 行以下）。
- 部品は、UE の作法に合う形を Contract で決める（例: GameMode が持つ普通の C++ クラスや構造体、ActorComponent、WorldSubsystem。UObject への参照の寿命とガベージコレクションを壊さない形を選び、理由を書く）。
- 毎フレームの処理の順番は 1 か所（GameMode の Tick の表）にだけ書く。部品が勝手に Tick を足さない。
- 同じ条件は 1 つの関数にする（例: IsLiveBroadcastView()）。
- 計算だけの処理（UE の型に頼らないもの）は、純粋なヘッダや関数に出して、CI の g++ 単体試験で試せるようにする（先例 CornerCompare.h と tools/commentary_tests/、tools/diagnostics/*_test.cpp）。

### 2a 起動オプションを 1 か所に
1. すべての -SimApp…（と、アプリが読む -RenderOffscreen などのエンジンのオプション）を 1 つの登録表から読む形にする。例: SimAppOptions.h/.cpp に、名前・種類（値かスイッチか）・型・既定値・分類（第0段 2 の分類）・説明・入れた日・消してよい条件（戻すスイッチのとき）を並べた表を置き、起動時に 1 回だけ読む。各所は FSimAppOptions::Get().<項目> を読む。`FCommandLine::Get()` と `FParse` を直接読むのは登録表のファイルだけにする（RaceAudio.* は音の作業が入るまで今のまま残し、残したことを書く）。
2. 名前・意味・既定値は変えない。値の範囲の制限（例: 1〜1800）も今と同じ。同じ名前を別の場所が別の意味で読んでいたら、変えずに記録して報告する。
3. tools/list_simapp_options.py を、登録表から docs/simapp-options.md を作る形に直す（説明・分類・日付の列は登録表が正本。`--check` は CI のまま）。
4. 毎フレームの解析が 0 になったことを grep で示す。

### 2b 検証用の仕掛けを製品の経路から分ける
1. 自己テスト、RunScript、QA 用のカメラ表（AimCamera の中の bScripted の分岐）、計測レポート（FinishRun の書き出し）、メッシュやログの出力を、QA 部品（例 RaceSpectatorQa.h/.cpp と、レポートの部品）へ移す。製品の経路からは、QA 部品への 1 行の呼び出しだけが残る形にする。
2. Shipping からは、第0段 3 で「Shipping で使っていない」と確かめたものだけを `#if !UE_BUILD_SHIPPING`（またはビルドの設定で決める 1 つのマクロ）で外す。「Shipping で使っている」「分からない」ものは残す。外したものの一覧と、Shipping で使えなくなったオプションを報告に書く。
3. Shipping で外したオプションが渡されたときは、黙って無視せず、ログに 1 行出す（測る手順が間違って Shipping を使ったと分かるように）。

### 2c GameMode を役割ごとの部品に分ける
1. Contract の順に、1 部品ずつ移す。1 部品ごとに「移すだけ」のコミット → ビルド → 下の確認、の順。確認に通ってから次の部品へ進む。
2. 書き写された条件と値（第0段 4）を 1 つにまとめる。
3. Tick、AimCamera、FinishRun、BeginPlay、StartRace など長い関数は、役割ごとの関数に分ける（目安 1 関数 150 行以下）。
4. RaceSpectatorGameModeGrid.cpp・Series.cpp は、Contract で決めた部品の形に合わせる（中身は変えない）。

### 2d ほかの大きいファイル
第3段で決める上限（行数）を超えるほかのファイルを、大きい順に同じ規則で分ける。除くもの: RaceAudio.*（音の作業が入るまで）、生成物、準備 4 で見つけたほかの作業が変えているファイル。1 ファイルずつ、同じ確認をしてから次へ。分けないで残したファイルは、理由と分け方の案を書く。

### 第2段の確認（各部品・各ファイルのあとに）
- Development と Shipping のビルドが通り、新しい警告が無い。
- Development 版の S1〜S4 のダイジェストが基準と同じ（変わったら戻して止まる）。
- 自己テストが全部、基準と同じ結果。
- 第1段 5 の画面（メニュー、設定、ガレージ、試乗、コックピット、リプレイ、シリーズ、HUD）と固定視点の一部（晴れ 6 か所）が、基準の揺れの範囲。キー操作（P、M、F12、カメラの切り替え、一時停止・シーク）が同じ動き。
- tools/ の手順が使う起動オプションで、同じ出力が出る（計測レポートの列、スクリプトの操作）。
- `py -I tools/list_simapp_options.py --check` と CI の Python の検査。
- 第2段の最後にまとめて: 固定視点と効果の全部、S1〜S5 の速さ（静かな時間に。基準と交互に。S1・S5 は 3 回ずつ）、起動時間、音、Shipping のパッケージの大きさ。速さは悪くならないこと（ゲームスレッドの p95 は揺れの範囲）。
結果は docs/optimize/YYYY-MM-DD/02-structure.md（部品の一覧、行数の前後、移した関数の対応表、確認の表）。

## 第3段: つぎはぎを防ぐ仕組み
「規則を書く」だけでなく、破ったら CI か KJPC の確認で落ちる形にする。どれも ue/Source の C++ を UE なしで読める範囲で作る（CI に UE は無い）。
1. 構造の文書: docs/ue-architecture.md を作る（部品の地図、責任、依存の向き、毎フレームの処理の順番、状態の持ち主、データの流れ「シミュレーション → 記録 → 再生 → 表示・音」、新しい機能を足すときにどこへ置くか、の手順）。ARCHITECTURE.md の 10 節からそこへ案内する。分割の判断を DECISIONS.md に ADR として書く（DECISIONS.md の必須項目どおり）。
2. 構造の検査 tools/check_ue_structure.py（CI で回す。Python の標準ライブラリだけ）:
   - ファイルの行数の上限（目安: 新しいファイルは 1,200 行まで）。今それを超えているファイルは docs/optimize/structure-baseline.json に今の行数を記録し、増えたら落とす（減ったら基準を下げるよう知らせる。少しずつしか小さくならない「歯止め」）。生成物は除く（一覧を JSON に書く）。
   - 関数の行数の上限（目安 150 行）。今超えている関数は同じく基準に記録し、伸びたら落とす。関数の切れ目は簡単な字句の解析で取り、取り違えやすい形は検査の試験で確かめる。
   - `FCommandLine::Get()`・`FParse::Param`・`FParse::Value` を読んでよいのは登録表のファイルだけ（RaceAudio.* は一時的な例外として基準に書く）。
   - 検証用の仕掛け（…Test、Script、Report= など、登録表で QA に分類したもの）を読んでよいのは QA 部品だけ。
   - 部品どうしの include の向き（docs/ue-architecture.md の表を JSON にして、それに反する #include を落とす）。
   - 登録表の全項目に、分類と説明がある。戻すスイッチには入れた日と消してよい条件があり、日付から 60 日（既定）を過ぎたものを CI の注意として出す（落とさない。消すのは KJ の判断）。
   - 検査そのものの単体試験（わざと破ったファイルで落ちること）を tools/ に置き、CI の Python の試験に入れる。
3. 整形: ue/Source 用の .clang-format を足す（今のコードの書き方に一番近い設定を選び、理由を書く）。CI で、変えた行だけを見る検査（`git clang-format --diff` に相当するもの。CI の runner に clang-format を入れる手順は ci.yml に書く。KJPC には入れない）。既存のファイル全体は整形しない。
4. 性能の予算: docs/perf/budget.json（場面ごとの GPU 平均と p95、ゲームスレッドの p95、33 ms 超、VRAM、起動からレース開始までの時間、パッケージの大きさ。第1段の基準と上限から決める）と、tools/perf/check_budget.py（scenes.py timing の出力フォルダを読み、予算と比べて合否を出す）。UE の実行は CI に無いので、これは KJPC で回すもの。CI では budget.json の形だけを確かめる。描画・読み込み・パッケージを変える作業は、master に入れる前に check_budget.py を通す、という規則を CLAUDE.md に書く。
5. PR のチェックリスト: .github/pull_request_template.md（どの部品を変えたか、新しい起動オプションを登録表に足したか、戻すスイッチの期限、ダイジェスト、見た目の確認、性能の予算の結果、文書の更新、ほかの走っている作業と同じファイルを変えていないか）。
6. AI 向けの規則: CLAUDE.md に短い節を足す（新しい機能は GameMode に足さず部品にする、置き場所は docs/ue-architecture.md、起動オプションは登録表から、検証用は QA 部品へ、check_ue_structure.py と check_budget.py を通す、ファイルと関数の上限）。Codex のために AGENTS.md を作る（中身は「CLAUDE.md と HANDOFF.md を読む」と、この節への案内だけ）。CLAUDE.md の 7 節の方針どおり、一時的な状態は書かない。
7. 第2段の確認をもう一度（文書と検査だけの変更なのでダイジェストと自己テストだけでよい）と、CI が手元で通ること（`py -I tools/check_ue_structure.py`、Python の試験、`tools/list_simapp_options.py --check`）。
8. origin/master が基準のコミットから動いていたら、作業ブランチへ取り込み（merge。rebase しない）、衝突があれば自分のファイルだけ直す（ほかの作業のファイルなら止まる）。取り込んだあとの master を新しい比較の相手にして、ダイジェストと自己テストを取り直す。
9. 報告 docs/optimize/YYYY-MM-DD/03-report-structure.md を書いて、独立した点検を受け、止まる（下の「報告」）。

## 第4段: 時間とメモリがどこで使われているか（KJ が「続けて」と言ってから）
数字で示し、推測は推測と書く。Development か Test のパッケージで取ったものはそう書く。
1. フレームの内訳: 場面ごとに、どのスレッドがフレームを決めているか。33 ms 超の前後で何が起きているか。
2. GPU の内訳: ProfileGPU（r.ProfileGPU）、stat gpu、Unreal Insights（-trace=cpu,gpu,frame,bookmark,memory,loadtime,assetloadtime）で、Lumen（GI、反射のヒットライティング）、仮想シャドウマップ、Nanite、ベースパス、半透明（雨の水煙・煙・しぶきの重なり）、TSR、ポストプロセス、シーンキャプチャを場面ごとに。会場の改修で GPU が増えた原因（未解明）もここで調べる。
3. VRAM の内訳: memreport -full、ListTextures、stat streaming、stat rhi などで、テクスチャ（グループ別、ミップ、圧縮の形式、ストリーミングされないもの）、メッシュ（手続きメッシュ、Nanite、レイトレーシングの形）、レンダーターゲット（小窓、後方の画面、TSR の履歴、仮想シャドウマップのページ）、そのほか。ストリーミングプール 3000 MB が実際にどれだけ使われているか。
4. CPU とメモリ: 観客の動き、車の部品、ディレクター、HUD、エフェクト、記録の読み出しと補間。作業メモリの内訳（テクスチャ以外に、音声 3,500 本の PCM、記録、手続きメッシュの CPU 側の写し）。
5. 起動の流れ: マップの読み込み、シェーダーと PSO、実行時の形作り（コース、会場、観客、車の部品）、JSON、音声の読み込み、sim-ffi とレースの準備、最初のフレームまで、を秒で並べる。初回の PSO のカクつき。
6. 描く物の数: 描画コール、三角形、手続きメッシュの数・セクション・頂点（ファイル別）、同じ形が何度出るか（観客、柵、看板、木、旗）、マテリアルとシェーダーの数（静的スイッチによる組み合わせの数）。
7. 機能ごとの重さの上限: -SimAppNo… で 1 つずつ切って測る（機能を消す案ではなく、重さを知るため）。
8. パッケージ: 何が大きいか、使われていないのに入っているもの（DirectoriesToAlwaysCook の試作のフォルダ、クックのログ、アセットの参照から）。
結果は docs/optimize/YYYY-MM-DD/04-where-time-goes.md。

## 第5段: 案の一覧と試す
1. 第4段の数字から案を並べる。少なくとも次の分類を検討し、当てはまらない分類は理由を書く。前回の perf-study で調べた案は、その結果を引いて、繰り返すなら理由を書く。
   - テクスチャ: 圧縮の形式（BC7・BC5・BC4 の使い分け、法線と粗さの組み合わせ）、ミップと LOD グループ、ストリーミングの設定（プールの大きさを実測の必要量に合わせる、ストリーミングしない設定の見直し）、同じ画像の重複、大きすぎる画像、仮想テクスチャ。前回の M1（VRAM −382 MB、画像未確認）を確かめ直す。
   - 形: 実行時の手続きメッシュを、起動時に一度だけ静的メッシュにする・ビルド時に焼く（-SimAppFacilityStaticPrototype の試作を先例として調べる）、同じ形のインスタンス描画（観客、柵、看板、木、旗）、Nanite にできる物、24 台の車と会場の遠い所の LOD、セクションとマテリアルをまとめる、CPU 側の写しを捨てる、レイトレーシング用の形を軽くする（見た目が変わらない範囲）。
   - 効果: 雨・煙・しぶき・火花の数と重なり（画面を埋める瞬間の GPU）の予算、見えない所の効果を止める。
   - 描画の設定: Lumen・仮想シャドウマップ（ページの数）・TSR・半透明の設定で、見た目が同じまま安くなるもの（場面ごとに必要な所だけ）。シーンキャプチャを映っている間だけ・必要なフレームだけ撮る。
   - シェーダー: マテリアルの静的スイッチと使い道の印による組み合わせの数、重複したマテリアルをまとめる、PSO の事前準備（初回のカクつきと起動時間）。
   - 読み込み: 形作りや読み込みを並べて行う・後回しにする（結果が同じことを確かめる）、作った形のキャッシュ、JSON の前処理。音声の読み込み（必要なときに読む、圧縮して持つ）は RaceAudio の変更なので、音の作業が master に入っていなければ案と見積もりだけ。
   - 毎フレームの CPU: 観客、車の部品、ディレクター、HUD。
   - パッケージ: 使われていない試作のクック、音声の形式、`.pdb` 以外の要らないもの。
   - Rust・シミュレーション: 記録のメモリ、ワーカーの優先度。案だけ（crates に触らない）。
   各案に: 効く指標と見積もり（第4段の数字から）、見た目の危険、コードの危険、変えるファイル、ほかの作業と重なるファイル、戻し方（スイッチを付けるなら登録表に戻すスイッチとして期限付きで登録）。
2. 上位 8 件まで（見積もりの効果 ÷ 危険の順）を、1 件ずつ基準のコミット（第3段までを含む作業ブランチの先頭）から分けたローカルブランチ（optimize-try-<名前>-YYYYMMDD）で試す。1 案 1 コミット以上、案を混ぜない。
3. 各案の確認（apply-check.md と同じ形）: 速さは基準と交互に（S1・S5 は 3 回ずつ、ほかは 1 回ずつ）、効く場面は 3 回。VRAM、起動時間（効く案）。見た目は固定視点と効果の場面を全部、第1段 5 の基準で判定。ダイジェスト S1〜S4。自己テスト。音（読み込みや音に関わる案）。測る前に合格の条件を書く。
4. 結果を docs/optimize/YYYY-MM-DD/05-candidates.md（採る・採らない・見た目が落ちるので採らない・試していない、の表と数字と比較画像の場所）。

## 第6段: まとめて確かめる
1. 合格した案を、第3段までの作業ブランチ optimize-YYYYMMDD に 1 件ずつ取り込む（cherry-pick）。組み合わせで効果が重なるか打ち消すかを確かめる。
2. 全部の確認: Shipping と Development のパッケージ、S1〜S5 の速さ（基準と交互、S1・S5 は 3 回ずつ）、S6、VRAM、起動時間（2 回目以降 3 回、1 回目 2 回）、パッケージの大きさ、固定視点と効果の全部と第1段 5 の画面、音、ダイジェスト S1〜S4 と製品プリセットの 7 種、自己テスト全部、`py -I tools/test-fast.py`（新しい失敗が無いこと）、CI の Python の検査と check_ue_structure.py、check_budget.py（新しい予算で）。
3. origin/master が動いていたら第3段 8 と同じように取り込み、確認をやり直す。
4. 新しい数字で docs/perf/budget.json を更新する（下げられた所は下げる。予算は「今より悪くしない」の線）。
5. HANDOFF.md に節を足す（何をしたか、ブランチ、結果の文書、戻すスイッチ、残り）。TODO.md の監査の残りを更新する。
6. 報告 docs/optimize/YYYY-MM-DD/REPORT.md を書いて、独立した点検を受け、止まる。

## 報告（第3段と第6段）
KJ が読むので、短く、日本語の普通の言葉で。最初の 3 行で「何が良くなったか（数字）」「見た目・音・結果は変わっていないか」「KJ に決めてほしいこと」が分かるようにする。そのあとに:
- 前後の表（VRAM、GPU・ゲーム・描画の平均と p95、33 ms 超、起動からメニュー・レース開始・最初の中継まで、パッケージの大きさ、作業メモリ）。前回の apply-check.md・course-vfx の数字とも並べる。
- コードの前後（GameMode と大きいファイルの行数、最長の関数、FCommandLine を直接読む場所の数、Shipping に入っている検証用の仕掛けの数、起動オプションの分類別の数）。
- 入れた仕組みの一覧と、それぞれが何を落とすか。
- 不合格・緩めた基準・未解決・試していないもの（理由つき）。汚れた回と捨てた回の数。
- 戻すスイッチ・機能を切るスイッチのうち、消してよさそうな候補（入れた日、KJ が了承した記録があるか）。
- ほかの作業との関係（どの作業のどのファイルを避けたか、master へ入れる順番の提案、走行ロジックのスイッチが製品で入ったら何を取り直すか）。
- KJ に決めてほしいこと（番号つき。master と配布版へ入れるか、Shipping から外すものの確認、消すスイッチ、音の作業のあとに RaceAudio を同じ規則で分けるか、など）。
- ほかの提案（このプロンプトの範囲の外で、効きそうなもの）。
最後に、準備 3 で記録したもの（master、配布版、ショートカット、ほかの作業ツリー）が変わっていないことを確かめて書く。
```

## 結果の置き場所（KJPC）
- ブランチ: `optimize-YYYYMMDD`（第3段まで）、試しは `optimize-try-<名前>-YYYYMMDD`。どちらもローカルだけ。
- 文書: `docs/optimize/YYYY-MM-DD/`（00-inventory、01-baseline、DESIGN-CONTRACT、02-structure、03-report-structure、04-where-time-goes、05-candidates、REPORT）。
- 測定の生データ・画像・音・パッケージの写し: `target/optimize-YYYYMMDD/`（git の外）。

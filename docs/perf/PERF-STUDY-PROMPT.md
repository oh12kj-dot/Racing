# 見た目を落とさずにアプリ全体を軽くする案を検討させるプロンプト

2026-12-23 作成。KJ の依頼「見た目を落とさず、アプリ全体の動作軽量化案を検討させるプロンプトを検討して」を受けて書いた。対象のアプリは名前が無かったので、最近の作業がすべてこれなので Racing（UE の観戦アプリ、sim-ffi、配布パッケージ）と決めた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。

## これは何か
KJPC で貼ると、AI が次の順で進める。
1. 今の origin/master の Shipping 版で、基準を測る（フレーム時間、CPU・GPU、メモリと VRAM、起動の時間、パッケージの大きさ）。同時に、決めた場面の画像と音を「見た目の基準」として残し、レース結果のダイジェストを記録する。
2. 時間とメモリがどこで使われているかを調べる。
3. 軽くする案を一覧にし、測った数字から効果を見積もる。
4. 上位の案だけを、ローカルのブランチで試して測る。
5. 効果と危険で順位を付けた報告を書いて止まる。

「見た目を落とさない」は、同じ種・同じ時刻・同じカメラで撮った画像を基準と比べ、基準どうしを2回撮ったときの揺れ（TSR や Lumen のちらつき）の範囲に入ることで判定する。画面が変わりうる案は、並べた比較画像を KJ が見て決める。レース結果は、製品プリセットのダイジェスト 7 種と、アプリのログの `SIMAPP digest=` が基準と一致しなければ不合格。

この作業は「調べて試して報告する」まで。ローカル master、配布版とショートカットは変えない。push、マージ、ブランチの削除もしない。試した変更はローカルのブランチ `perf-study-YYYYMMDD` に残るだけで、採用するかは報告を見て KJ が決める。

## 対象を origin/master だけにした理由
下書き PR #68〜#79 はまだマージされておらず、#68・#75（会場の観客や木）、#76（実況の音声）、#78（監査の修正）は、このプロンプトが見る `RaceAudio.cpp`・`VenueCrowdAnimation.cpp`・`VenueFacilities.cpp`・`TrackMesh.cpp`・`package_app.ps1`・`DefaultEngine.ini` に触っている。混ぜて測ると、どの変化がどこから来たか分からなくなる。そこで基準も試しも origin/master だけで行い、報告で案ごとに「同じファイルを触る下書き PR」を挙げる。#75・#76 は描くものや音声を増やすので、それらをマージしたあとに効果を測り直す必要があることも報告に書かせる。

## 段の一覧
- 準備: 作業ツリー、KJPC の master と GitHub の差、配布版、ほかに GPU を使っているプロセス、機械の情報を記録（何も変えない）
- 第1段: 基準の測定（5 つの場面を各 3 回、画像と音の基準、ダイジェスト、起動時間、パッケージの大きさ）
- 第2段: どこに時間とメモリが使われているか（フレームの内訳、GPU の内訳、描く物の数、起動の流れ、ファイルの大きさ）
- 第3段: 案の一覧と見積もり（コードは変えない）
- 第4段: 試す（起動オプションや cvar だけの試し、そのあと上位 6 件までをローカルのブランチで）
- 第5段: 順位付きの報告と、KJ に決めてほしいことの一覧（止まる）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（ue/Content があるいつものもの）で起動する。クラウド上で動く版は使わない（GPU と UE が要る）。
2. 測っている間は、ほかの UE やレースのアプリ、ゲーム、動画の再生を止めておく。止めていないと AI は止まって聞いてくる。
3. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。
4. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更があるとき、GPU をほかが使っているとき、基準のダイジェストが同じ条件で揺れたとき、凍結クレートに触れないと進めないとき、何かを入れる必要があるとき、最後の報告。
5. 時間がかかるのは、Shipping のパッケージ（試すたびに作り直す）、5 つの場面を各 3 回、全テスト（クラウドでは 1 回 約 14 分）。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
- 試す案の数: 既定は上位 6 件まで。0 にすると、第3段の一覧で止まる。
- 途中で止めるか: 既定は止めずに第5段まで進む（止まる条件に当たったときだけ止まる）。段ごとに止めたいなら、貼るときに「各段のあとで止まって」と書き足す。
- #78 を先にマージするか: 既定では含めない。#78 をマージしてから使うと、基準が #78 込みになる（それでも動く）。

## リポジトリで確かめた前提（2026-12-23、origin/master `2df8791a`）
- 描画: `ue/Config/DefaultEngine.ini` で Lumen のハードウェアレイトレース（反射はヒットライティング）、Nanite、仮想シャドウマップ、TSR、1920x1080、ストリーミングプール 3000 MB。
- 形: `ue/Source/RaceSpectator` の 28 ファイルが `UProceduralMeshComponent` で形を実行時に作っている（コース、会場、観客、車の部品など）。インスタンス描画は 2 ファイルだけ。会場を静的メッシュにした試作が `-SimAppFacilityStaticPrototype` にある。
- 小窓: バトルの小窓（640x360）、GT3 の後方の画面（384x96）、観客用のシーンキャプチャがある。
- 音声: 実況などの約 3,000 本の音声を、起動時に全部読んで 16 bit の PCM でメモリに置く（`RaceAudio.cpp` の `LoadExtraSpeech`）。ミキサーと合成は `RaceAudio.cpp`（約 4,200 行）の自前のもの。
- シミュレーション: `SimWorker` のスレッドが、できるだけ速く先へ進めて全フレームを記録する（1 フレーム 9,520 B、15 分で約 514 MB、`docs/app1-results.md`）。Rust 側の高速化はビットが同じことを条件にすでに行われている（`docs/sim-speedup.md`）。
- 計測の仕組み: `-SimAppTimingReport=<csv>`（フレームごとの wall・game・render・GPU と、scan・parts・director・effects・audio・HUD の内訳）、`-SimAppScript` の `perfreset`・`seek`・`pose`・`pause`・`shot`・`quit`、`-SimAppAudioCapture=<wav>`、機能ごとの切り替え `-SimAppNo*`（約 40 種）。
- これまでの数字: GT3 24 台 1080p で frame p50 7.53 ms・p95 8.65 ms、GPU p50 7.12 ms（`docs/race-spectator-frame-pacing.md`）。Road 24 台で frame p50 8.71・p95 12.74 ms、ピークの作業メモリ 8.6 GB（HANDOFF.md、GPU を他と共用した測定）。初回起動からレース開始まで約 93 秒（シェーダー、`docs/app1-results.md`）。パッケージは M5 の時点で約 1 GB で、その後の音声バンクで増えている。
- 古いブランチ `perf/quality-preserving-optimizations`（v1〜v3、2026-09）は、今の UE 版より前のブラウザ版のもので、参考にしかならない。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE の RaceSpectator、sim-ffi、配布パッケージ）を、見た目と音を落とさずに全体として軽くする案を、この KJPC で調べて試し、順位を付けて報告してください。対象は今の origin/master だけです。この作業は「測って、試して、報告する」ことが目的で、どの案を本番に入れるかは KJ が報告を見て決めます。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。下の「止まる条件」に当たらなければ、準備から第5段まで続けて進めてかまいません。第5段の報告を書いたら必ず止まります。
- 準備: 作業ツリー、KJPC の master と GitHub の差、今の配布版、GPU を使っているほかのプロセス、機械の情報を記録する（何も変えない）。
- 第1段: 基準を測る（5 つの場面を各 3 回。フレーム時間、CPU・GPU、メモリ・VRAM、起動時間、パッケージの大きさ）。見た目と音の基準、レース結果のダイジェストを残す。
- 第2段: 時間とメモリがどこで使われているかを調べる。
- 第3段: 軽くする案の一覧と見積もり（コードは変えない）。
- 第4段: 試す。まず起動オプションと cvar だけで、次に上位 6 件までをローカルのブランチで。
- 第5段: 順位付きの報告と、KJ に決めてほしいことの一覧（止まる）。

## 「軽くする」と「見た目を落とさない」の意味
- 軽くする: 次のどれかが、ほかを悪くせずに良くなること。frame の p95・p99 と最長フレーム、1 秒あたりのカクつき（33 ms を超えたフレーム）の数、game・render・GPU の各スレッドの時間、CPU 使用率、作業メモリとコミット、VRAM、起動からメニュー・レース開始・最初の中継画面までの時間、パッケージの大きさ。平均だけで判断しない。
- 見た目を落とさない: 同じ種・同じレース時刻・同じカメラで撮った画像が、基準と見分けられないこと。判定のしかたは第1段 4 で決める。解像度を下げる、影・反射・GI・描く距離・描く物の数を減らす、テクスチャやメッシュの細かさを落とす、フレームの補間や生成で枚数を水増しする、といった案も、この判定に通ったときだけ採用候補にする。通らなければ「見た目が落ちるので採らない」の欄に、数字と比較画像を付けて書く（捨てずに記録する）。
- 音を落とさない: 同じ種・同じ区間を `-SimAppAudioCapture=<wav>` で録った音が基準と同じ（サンプルが一致、圧縮などで一致しないなら差の大きさと、聞き比べ用の 2 本）であること。実況が同じ所で同じ文を話すこと。
- 結果を変えない: レースの結果と順位、抜きのイベントは 1 ビットも変えない。判定は第1段 5 のダイジェスト。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。
- ローカルの master を変えること（コミット、マージ、リセット、reflect_to_desktop.ps1 の実行）。
- 配布版 dist\RaceSpectator とデスクトップのショートカットを変えること。package_app.ps1 は必ず -NoMirror を付け、-Shortcut を付けない。build_dist.ps1 をミラーありで動かさない。
- crates/sim-vehicle/** と crates/sim-driver/**（凍結クレート）の変更。そこを変える案は、案として書くだけにする。
- CLAUDE.md 5節の CRITICAL の不変条件に触れる変更（固定タイムステップ、乱数、順位の決め方など）。
- 出荷の既定（DefaultEngine.ini、DefaultGame.ini、既定の起動オプション、設定画面の既定）を master で変えること。試しはローカルのブランチでだけ行う。
- KJ のキャッシュや設定を消すこと（DerivedDataCache、Saved、PSO のキャッシュ、ユーザーフォルダ）。「キャッシュが無いとき」を測るには、新しい -userdir や使い捨てのフォルダを使う。
- ソフト、ライブラリ、ドライバーを入れること、Windows や GPU ドライバーの設定（電源プラン、NVIDIA の設定など）を変えること。必要なら止まって KJ に聞く。
- 自分が起動していないプロセスを止めること。
- KJ のコミットしていない変更の stash・破棄・コミット。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更がある、作業ツリーが見つからない・決められない、fetch が失敗した。
- 測っている間に、ほかの UE・レースのアプリ・GPU を大きく使うプロセスが動いている（準備 4 で調べる）。自分では止めない。
- 基準を同じ条件で 2 回走らせて、`SIMAPP digest=` か製品プリセットのダイジェストが違った（決定性が崩れている。原因を調べる前に報告する）。
- 基準どうしの画像の揺れが大きすぎて、見た目の判定ができない（第1段 4）。
- 試した案でダイジェストが変わった。その案はすぐ戻し、原因を記録してから止まる。
- `py -I tools/clean_workspaces.py check` が FAIL で、何かを消さないと続けられない（消すものの一覧を先に報告する）。
- ライブラリやツールを入れないと続けられない。

## 準備（何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で探す（C:\AI\App_Dev\Racing が候補）。1つに決まらなければ止まって KJ に聞く。ue/Content は git の外にあるので、ue/Content があるいつもの作業ツリーを使う。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧と今のブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）。
   - 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`。
   - `git fetch origin` のあと、`git rev-list --left-right --count master...origin/master`。差があれば、どちらにだけあるコミットかを `git log --oneline` で一覧にする（直さない）。
   - `dist\RaceSpectator\SOURCE_COMMIT.txt` の中身と、デスクトップのショートカットの TargetPath と Arguments（PowerShell の `(New-Object -ComObject WScript.Shell).CreateShortcut("<パス>")` で表示するだけ。Save しない）。
4. 機械と負荷を記録する: CPU の名前とコア数、メモリの量、GPU の名前・VRAM・ドライバーの版（`nvidia-smi`）、画面の解像度とリフレッシュレート、電源プランの名前（読むだけ）、空きディスク。`Get-Process` で UnrealEditor・RaceSpectator・ほかの GPU を使うプロセスを一覧にする。測定の間に動いていたら止まる条件。
5. `py -I tools/clean_workspaces.py check`。FAIL があれば止まる条件。
6. 作業用のローカルブランチを作る: `git switch -c perf-study-YYYYMMDD origin/master`（YYYYMMDD は今日）。基準のコミットとして `git rev-parse HEAD` を記録する。
7. 結果の置き場所: target\perf-study-YYYYMMDD\（git の外）。ログ・CSV・画像・音はここに置き、コミットしない。報告の文書だけを docs\perf\YYYY-MM-DD\ に置いて、ローカルブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。AGENTS.md は無いので CLAUDE.md をこの作業の規則として守る（凍結範囲、CRITICAL の不変条件、`cargo test --release`、py を使う、PowerShell 5.1 の制約）。Opus と Sonnet の役割は下の「役割の読み替え」に従う。グローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. 計測のやり方の先例: docs/race-spectator-frame-pacing.md（-SimAppTimingReport、perfreset、A/B の取り方）、docs/app1-results.md（M1・M3・M5 の測り方と数字、-SimAppScript の操作の一覧）、docs/phase-0.5-results.md（1080p で GPU 14 ms 以下、VRAM 7 GB 以下という目標と、nvidia-smi・csv プロファイラの使い方）、tools/ue_python/profile_gpu.py、docs/evidence/car-livery/rain-perf/（GPU の取り合いを除いた A/B の例）、docs/runtime-tts-verification.md（重すぎて採らなかった例）。
3. 結果を変えないための規則: docs/sim-speedup.md の 3 節（ビットが同じであるための規則と、凍結クレートで許される変更の種類）と 4 節以降（すでに入っている高速化）、docs/product-preset.md。
4. 描画の設定: ue/Config/DefaultEngine.ini と DefaultGame.ini（一行ごとのコメントに、なぜその値かと、ini の書き方の落とし穴がある）。
5. ビルドと配布: tools/ue_build/README-distribution.md、tools/ue_build/package_app.ps1、HANDOFF.md の反映の手順（使うのは -NoMirror の部分だけ）。
6. 主なソース: ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp（毎フレームの処理、起動オプション、スクリプトの操作）、SimWorker.*・SimRecording.*（先読みと記録）、RaceAudio.cpp（音声の読み込み、ミキサー）、TrackMesh.cpp・VenueFacilities.cpp・VenueCrowdMesh.cpp・VenueCrowdAnimation.cpp・RoadCarGrid.cpp・GT3Cockpit.cpp（実行時に作る形）、RaceBattlePip.cpp・GT3RearView.cpp（シーンキャプチャ）、RaceHud.cpp。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも試すのも、この作業をしている自分が行う。別のモデルに独立して点検させられる環境なら、第5段の報告の前に使ってよい。
- 試す変更は 1 案につき 1 コミット（説明に、何を・なぜ・どう測ったかを書く）。案どうしを混ぜない。測り終えたら次の案は基準のコミットから始める（`git switch -c perf-try-<名前> <基準のコミット>` のように案ごとにローカルブランチを分けてもよい）。

## 第1段: 基準を測る
すべて Shipping のパッケージで測る（Development とエディタは数字が違う）。プロファイル用の情報が要るときだけ、別に Development か Test のパッケージを作り、そうと書く。
1. パッケージを作る: `cargo build --release -p sim-ffi` のあと `powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1 -Config Shipping -NoMirror`。音声バンクは今の配布版と同じものを使う（README-distribution.md。どれか分からなければ、dist の Audio と同じ本数のバンクを探し、見つからなければ止まって聞く）。できた target\app1\package_Shipping_*\Windows の場所を記録する。以後の基準はこのパッケージ。
2. 場面を決める（起動オプションは HANDOFF.md と RaceSpectatorGameMode.cpp で確かめて、正しい名前を使う）。どれも種 1812594824、1920x1080、新しい -userdir、決めたスクリプト（暖機 → perfreset → 決めた区間を測る → 決めた時刻で撮る → quit）。
   - S1: GT3 24 台、晴れ、自動の中継（既定の起動。デスクトップのショートカットと同じ引数 -SimAppVenueWalls を付ける）。
   - S2: Road 24 台（-SimAppRoad）。
   - S3: Formula 24 台（-SimAppFormula）。
   - S4: GT3 の雨（-SimAppLightRain）。
   - S5: 車載・コックピットの視点と、バトルの小窓・後方の画面が出ている時間を含む区間（スクリプトの pose・displaymode・key で固定する）。
   - S6: 8 周を最後まで（メモリが時間とともにどう増えるかを見る。フレーム時間は最初の 60 秒と最後の 60 秒）。
   画面の上での測定（ふつうのウィンドウ）と -RenderOffscreen の測定は数字が違うので、S1 だけは両方を取り、ほかはどちらかに決めて書く。
3. 各場面を 3 回ずつ走らせ、次を集める。中央値とばらつき（最小〜最大）を表にする。
   - -SimAppTimingReport の CSV から、frame・game・render・GPU の p50・p95・p99・最大と、33 ms を超えたフレームの数、scan・parts・director・effects・audio・HUD の p50・p95。
   - 1 秒ごとに、プロセスの作業メモリ・コミット（Get-Process の WorkingSet64・PrivateMemorySize64）、CPU 使用率（スレッドごとが取れれば、ゲーム・描画・シミュレーションのワーカー・音声のスレッド別に）、`nvidia-smi --query-gpu=memory.used,utilization.gpu --format=csv -l 1` の VRAM と GPU 使用率。ピークと定常を分けて書く。
   - シミュレーションのワーカーが最後のフレームまで計算し終えた時刻と、かかった計算時間（ログに出ていれば。出ていなければ、出す方法を第2段で調べる）。
   - 起動の時間: プロセスの起動から、メニューの表示、レースの開始、最初の中継のフレームまで（ログの時刻から）。「キャッシュがある 2 回目以降」と「新しい -userdir での 1 回目」を分けて書く。KJ のキャッシュは消さない。
   - パッケージの大きさ: 全体と、フォルダごと（Paks・utoc・ucas、Audio、Binaries ほか）の大きさ、大きいファイルの上位 20 本。
4. 見た目と音の基準を作る。
   - 各場面で、決めたレース時刻（例: 15 秒、60 秒、ピットやバトルの場面）と決めたカメラ（pose で固定、pause してから数フレーム待って撮る）で、シナリオごとに 6 枚以上撮る。中継の自動カメラの絵も別に撮る。HUD あり・なしの両方。
   - 同じ基準のパッケージで、もう一度同じ画像を撮る。2 組の差（画素の差の平均と最大、SSIM か PSNR、差の大きい場所を示す差分画像）を「基準の揺れ」として記録する。これが見た目の判定の物差しになる。比べる道具は、入っているもの（Python と入っていれば Pillow・NumPy、ffmpeg の ssim フィルタなど）を使う。何も無ければ止まって KJ に聞く（自分で入れない）。
   - 合格の基準を、測る前にここで書いて決める。目安は「すべての画像で、基準との差が基準どうしの揺れの最大を超えない。差分画像に、形や影や反射の位置のまとまった差が無い」。揺れが大きすぎて判定できない場面は、その場面だけ KJ が並べた画像を見て決める扱いにする。
   - 音: S1 と S4 の決めた 60 秒を -SimAppAudioCapture=<wav> で 2 回録り、2 本が一致するか（一致しなければ揺れの大きさ）を記録する。
5. レース結果のダイジェストを記録する。
   - アプリのログの `SIMAPP digest=`（場面ごと、3 回とも同じこと）。
   - 製品プリセットのダイジェスト 7 種: `git show origin/audit-fixes-2026-12-21:docs/audit/2026-12-21/audit_digest.rs.txt` の中身を crates/sim-session/examples/audit_digest.rs に一時的に置き、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で走らせる。終わったらファイルを消す（コミットしない。`git status` が元に戻ること）。
   - `py -I tools/ue_build/ref_digest.py`（使い方はファイルの冒頭）で、sim-ffi 経由の値も記録する。
   - 全テスト `py -I tools/test-fast.py`（CLAUDE.md の `cargo test --release` と同じ）。既知の失敗は `paired_handover_keeps_a_real_shoulder_open` の 1 件（TODO.md）。ほかの失敗があれば記録する。
6. 第1段の結果を docs\perf\YYYY-MM-DD\00-baseline.md に表でまとめる（機械の情報、場面ごとの数字、揺れ、ダイジェスト）。

## 第2段: 時間とメモリがどこで使われているか
数字で示す。推測は推測と書く。
1. フレームの内訳: 第1段の CSV で、どの場面でどのスレッドがフレームを決めているか（game・render・GPU のどれが一番長いか）。カクつきのフレームの前後で何が起きているか（カメラの切り替え、小窓、ピット、天気、音声の読み込みなど、CSV の列とログで）。
2. GPU の内訳: Development か Test のパッケージで、`stat gpu`、`ProfileGPU` か `r.ProfileGPU` の出力、Unreal Insights（`-trace=cpu,gpu,frame,bookmark,memory,loadtime`、使える版なら）で、Lumen（反射のヒットライティング、GI）、仮想シャドウマップ、Nanite、ベースパス、半透明、TSR、ポストプロセス、シーンキャプチャ（小窓、後方の画面、観客）の時間を場面ごとに出す。
3. 描く物の数: `stat scenerendering`・`stat rhi` の描画コール・三角形・プリミティブの数。ProceduralMeshComponent の数・セクションの数・頂点の数、マテリアルの種類の数を、場面ごとにどのファイル（TrackMesh、VenueFacilities、VenueCrowdMesh、RoadCarGrid、GT3Cockpit、FormulaGrid など）が作ったものかに分けて数える（`obj list` や一時的なログで。一時的なコードはローカルブランチでだけ足し、測り終えたら戻す）。手続きメッシュは Nanite もインスタンス描画も使えないので、同じ形が何度出てくるか（観客、柵、看板、木など）も数える。
4. 機能ごとの重さの上限: 既存の切り替え `-SimAppNo*`（-SimAppNoPip、-SimAppNoRearView、-SimAppFreezeCrowd、-SimAppNoVenueScenery、-SimAppNoRidges、-SimAppNoTracksideFurniture、-SimAppNoPaddockActivity、-SimAppNoRaceAudio、-SimAppNoSparks、-SimAppNoTireSpray など。正しい一覧は ue/Source/RaceSpectator の `TEXT("SimAppNo` を検索する）で 1 つずつ消して測り、各機能がどれだけ使っているかを出す。これは「その機能がどれだけ重いか」を知るためで、機能を消す案ではない。
5. 起動の流れ: ログの時刻から、マップの読み込み、シェーダーと PSO、実行時のメッシュ作り（コースは sim-track の断面表から作る）、JSON の読み込み、音声約 3,000 本の読み込み（LoadExtraSpeech）、sim-ffi の読み込みとレースの作成、最初のフレームまでを、かかった秒数で並べる。
6. メモリ: `memreport -full`（Development）か Insights の memory で、テクスチャ、メッシュ、音声の PCM、記録（SimRecording）、そのほかの大きいものを並べる。記録が周回数とともにどう増えるか（S6）。
7. シミュレーションのワーカー: レースの最初の数十秒に、ワーカーがゲームと描画のスレッドと CPU を取り合っていないか（コアの数と CPU 使用率、ワーカーが先に進んでいる秒数）。sim-ffi の毎フレームの呼び出し（surfaces、wheel_brake_slip など）と、記録からの読み出し・補間にかかる時間。
8. パッケージ: 何が大きいか（音声の wav、テクスチャ、試作のフォルダ。DefaultGame.ini の DirectoriesToAlwaysCook に FacilityPrototype や L_Spike がある）。使われていないのに入っているものがあるか（クックのログやアセットの参照から）。
9. 結果を docs\perf\YYYY-MM-DD\01-where-time-goes.md にまとめる。各項目に、数字の出どころ（ファイルと場面と回）を書く。

## 第3段: 案の一覧と見積もり（コードは変えない）
第2段の数字から、軽くする案を挙げる。最低でも次の分類を検討し、当てはまらない分類は「調べたが効果が小さい」などと理由を書く。
- 描画の設定: 見た目が同じまま安くなる Lumen・影・TSR・ストリーミングの設定（場面ごとに必要な所だけ）、PSO のキャッシュを入れて初回のカクつきと起動を減らすこと。
- 形の作り方: 実行時の手続きメッシュを、起動時に一度だけ静的メッシュにする、ビルドのときに焼いておく、セクションやマテリアルをまとめる、同じ形をインスタンス描画にする、Nanite にする（-SimAppFacilityStaticPrototype の試作を先例として調べる）。
- 見えない物を描かない: カメラから見えない物の更新を止める・間引く（更新の中身や見た目が変わらない範囲で）。
- シーンキャプチャ: 映っていない間は撮らない、撮る必要があるフレームだけ撮る。
- 毎フレームの CPU: 車の部品の動き（parts）、観客の動き、ディレクター、HUD、エフェクト。docs/race-spectator-frame-pacing.md の先例のように、結果を変えずに処理を減らすもの。
- 音声: 必要なときに読む・先に少しだけ読む、メモリに持つ形、ミキサーの処理の重さ。同じ所で同じ音が鳴ること。
- シミュレーションと記録: ワーカーのスレッドの優先度や走る速さ（どこまで先に進めるか）、記録のメモリ。docs/sim-speedup.md 3 節の規則（ビットが同じ）を守るものだけ。凍結クレートに触れるものは案だけにする。
- 起動: 読み込みを並べて行う・後回しにする、メッシュを焼いておく、JSON を前処理する。
- パッケージの大きさ: 使わないものを入れない、音声の保存の形（音を落とさない形だけ。可逆の圧縮か、聞き比べで差が無いもの）、pak の圧縮。
- メモリと VRAM: 使っていないテクスチャやバッファ、記録の持ち方。
各案について、次を 1 行ずつ書いた表を docs\perf\YYYY-MM-DD\02-candidates.md に作る。
- 何をするか、変えるファイル。
- 効果の見積もり（第2段の数字から。どの指標がどれだけ）。見積もりと測ったものを区別する。
- 見た目・音への危険（無し／判定で確かめる／KJ が見る必要あり）。
- 結果（ダイジェスト）への危険（無し／ある、その理由）。
- 手間と、元に戻しやすさ。
- 同じファイルを触る下書き PR: `git branch -r` の feat/spectator-banks（#68）、car-references-2026-12-20（#69）、f1-car-references-2026-12-21（#71）、car-references-gt3-2026-12-21（#72）、venue-liveliness-2026-12-21（#73）、commentary-variety-2026-12-21（#74）、venue-liveliness-impl-2026-12-21（#75）、commentary-impl-2026-12-21（#76）、audit-prompt-2026-12-21（#77）、audit-fixes-2026-12-21（#78）、kjpc-check-prompt-2026-12-22（#79）それぞれで `git diff --name-only origin/master...origin/<ブランチ>` を取り、変えるファイルと重なるものを書く。重なりがあれば、マージの順の考えも書く。#75 と #76 は描く物と音声を増やすので、その案の効果が #75・#76 のあとでどう変わりそうかも書く。
- 順位の点: 効果が大きく、見た目と結果の危険が小さく、手間が小さいものを上にする。点の付け方を表の上に書く。

## 第4段: 試す
1. 起動オプションと cvar だけの試し（コードを変えない）: `-ExecCmds="..."` か `-dpcvars=...` で設定を変え、第1段と同じ場面・同じスクリプトで 3 回ずつ測る。基準と交互に走らせる（基準、案、基準、案…）。見た目の判定（第1段 4）を全画像で行う。cvar の名前と値が本当に効いたかを、ログか `r.` の読み戻しで確かめる（DefaultEngine.ini のコメントにあるとおり、優先度で無視されることがある）。
2. コードを変える試し: 第3段の順位の上から 6 件まで（KJ が別の数を言っていればそれに従う）。1 案ずつ、基準のコミットから作る。
   - 作ったら、Editor のビルド（tools/ue_build/build_app.ps1）、Shipping の -NoMirror パッケージ、第1段と同じ測定 3 回ずつ（基準と交互）、見た目の判定、音の比較（音に関わる案）、ダイジェスト（`SIMAPP digest=`、Rust を変えた案は製品プリセットの 7 種と ref_digest.py と全テストも）を通す。
   - 自己テスト（-SimAppDirectorTest、-SimAppFacilityTest、-SimAppRoadDetailTest、-SimAppVenueSightTest、どれも -nullrhi）が基準と同じ結果であること。
   - ダイジェストが変わったら、その案はすぐ戻して止まる条件。見た目の判定に落ちたら、その案は「見た目が落ちる」として記録して次へ進む（直して通るなら直してよいが、直したことを書く）。
   - 効果が測定のばらつきより小さい案は「効果を確かめられない」と書く。
3. 試した案を組み合わせたときの効果は、全部を重ねた版で一度だけ測る（足し算で見積もらない）。重ねた版も見た目とダイジェストの判定を通す。
4. 案ごとのコミットとブランチは消さずに残し、その一覧（ブランチ名、コミット、案の名前）を記録する。

## 第5段: 報告（止まる）
docs\perf\YYYY-MM-DD\REPORT.md に次を書き、ローカルブランチにコミットする（push しない）。
1. 最初に、3 行で結論: いちばん効く案と効果、見た目と結果への影響、KJ に決めてほしいこと。
2. 基準の数字（場面ごとの表。第1段）と、どこに時間とメモリが使われていたか（第2段の要点）。
3. 順位付きの案の表: 順位、案、測った効果（場面ごとの p95・p99・最長・カクつき・メモリ・VRAM・起動・大きさのうち変わったもの。見積もりだけのものは見積もりと書く）、見た目の判定の結果と比較画像の場所、音の比較、ダイジェストの一致、手間、重なる下書き PR、試したコミット。
4. 見た目が落ちるので採らない案（数字と比較画像付き）。
5. 凍結クレートや CRITICAL の不変条件に触れるので案だけにしたもの。
6. #75・#76・#78 をマージしたあとに測り直すべき案。
7. 確かめられなかったこと（測れなかった場面、使えなかった道具、ばらつきが大きくて判断できなかったもの）。
8. KJ に決めてほしいことの一覧（どの案を入れるか、KJ が目で見て決める比較画像、入れる順番）。
9. 最後に、準備 3 で記録した値（ローカル master、HEAD の元のブランチ、配布版の SOURCE_COMMIT、ショートカット）が変わっていないことを確かめて書く。作業用のブランチ（perf-study-YYYYMMDD と案ごとのブランチ）は消さずに残し、作業ツリーは準備 3 で記録した元のブランチに戻す（`git switch <元のブランチ>`。ほかのセッションが同じ作業ツリーを使うため）。戻したあと `git status --porcelain` が空であることを書く。
報告を書いたら、上の 1 と 8 を KJ にそのまま伝えて止まる。KJ が言うまで、どの案も master にも配布版にも入れない。
```

# F1 の3Dモデル作り直しプロンプト（実在の11チームに置き換え、測りながら作る）

2026-12-21 作成。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動くように書いた共通版（ツールごとの版は作らない）。写真の一覧は [README-F1.md](README-F1.md)、測り方は [MEASURE-F1.md](MEASURE-F1.md)。

2026-12-21 の KJ の指示で、Formula クラスの24台を**実在のチームに置き換える**版にした。今の24台は同じ架空の車体（AX-26）。これを、2026 年の11チームの車（MCL40、W17、RB22、SF-26、FW48、VCARB 03、AMR26、VF-26、R26、A526、MAC-26）の 2026年イギリスGP の仕様に、チームごとに作り直す。チーム名・車名・基本の配色・チームのロゴを付け、スポンサーのロゴと実在のドライバー名は付けない（MEASURE-F1.md の11節）。

**2026-12-26 改訂（KJ「F1を今のmasterに合わせて」）**: 今の master（`a46ed8dc`、GT3 5台の作り直し、当たり判定の第2段、ブレーキの光・火花・排気の炎、ガレージの色替えを含む）を、このブランチに取り込んだ。作業用のブランチは **origin/master から切り**、このブランチからは F1 の資料（docs/car-references/f1/）だけを持ってくる。GT3・市販車の作り直しで分かったこと（測り方の注意、表示名とエンブレムの置き方、三角形の上限、ダイジェストの確かめ方、デスクトップ版への反映の手順、KJ の「手戻りを繰り返さない」）と、新しい車体に合わせて直す所（ブレーキの光、排気の炎、当たり判定）、KJPC で動いているほかの作業と重ならない範囲を書き足した。

進め方は、**まず Mercedes（写真を集めてある）で通して止まって報告し、KJ が続けるよう言ったら残りの10チームを1チームずつ進め、最後に24台全部で確かめる**。

どのツールでも同じに動かすための決めごと（ロードカーの [../REBUILD-PROMPT-ROAD.md](../REBUILD-PROMPT-ROAD.md) と同じ）:
- 特定のツールにしかない機能（別のモデルを呼ぶ、サブエージェント、専用のコマンド）には頼らない。手順は「このファイルを読む」「この git コマンドを実行する」「ここで止まって聞く」のように、ふつうの言葉とコマンドで書いた。
- CLAUDE.md の「Opus の Design Contract」「Opus audit」「Sonnet が実装」は、ツールによっては呼べない。そこで、作業する AI が自分で Design Contract を書き、**KJ の確認を取ってからコードを変える**。実装後の点検は、自己点検と報告にする。別のモデルに点検させられるツールなら、使ってもよい。
- stop rule で「Opus が次の修正を決める」ところは、作業する AI が原因と次の修正を notes.md に先に書いてから直す形にした。凍結範囲や Design Contract の外に及ぶ修正は、自分で判断せず KJ に聞く。
- リポジトリに AGENTS.md はないので、規則は CLAUDE.md をファイルとして読ませて守らせる（CLAUDE.md が参照するグローバル `~/.claude/CLAUDE.md` は読めなくてよい。必要な分はこのプロンプトに書いた）。

## 渡し方
1. KJPC で、使うコーディング用 AI（Claude Code、Codex など）を Racing の作業フォルダで起動する。描画のビルド（UE）と確かめは KJPC でしかできないので、クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。ブランチの取り込み（git fetch・checkout）は AI がプロンプトの「最初にやること」で自分でする。KJ が先に git を操作する必要はない。
3. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、ほかの作業（走行・音・軽量化）が動いているとき、ほかの作業と同じファイルを変える必要が出たとき、Design Contract を書いたとき（特に、どの部品を車体の色にし、どれをカーボンにするかの一覧）、第1段・第2段・第3段のあと。

## 走っている作業との関係と、勧める時期（2026-12-26 時点）
- **走行ロジック（PR #87 のプロンプト。KJPC で 2026-12-26 に開始）**: 変えるのは Rust（`crates/sim-driver/`、`crates/sim-core/src/world.rs`、`crates/sim-session/` など）。この F1 のプロンプトは `crates/**` に触らないので、ファイルはぶつからない。ただし KJPC の作業ツリー（ue/Content があるもの）は1つで、走行の作業は何十本もレースを回して測る。**同じ作業ツリーで同時には動かせず、UE のビルドやガレージの撮影は走行の作業の測定を乱す。**
- **車の音（PR #85）**: 変えるのは `RaceAudio.cpp`・`RaceAudio.h` だけ。この F1 のプロンプトは `RaceAudio.*` と音声バンクに触らない。
- **軽量化と整理（PR #88。GameMode を役割ごとの部品に分ける）**: この F1 のプロンプトが GameMode で触るのは、Formula の車にチームの情報を渡す数行だけにした。分割が master に先に入っていれば、F1 はその新しい置き場（部品のファイル）を直す。**分割の作業と F1 の作業を同時には走らせない。**
- **勧める時期**: 走行ロジックの作業が終わり（コミットして、作業ツリーにコミットしていない変更がない状態）、音の作業とも重ならない時に貼る。軽量化（PR #88）を走らせるなら、その前か、master に入ったあと。プロンプトは始める前に、ほかの作業が動いていないか、作業ツリーがきれいかを確かめ、だめなら何も変えずに止まって聞く。

## 渡す前に KJ が決めること（決めずに貼ったら、下の既定の案で進む）
1. 台数：2026 年は11チーム22台、ゲームは24台。既定の案は、0〜21番を実在のチーム（2台ずつ）、22・23番を架空の AX-26 のまま残すこと（MEASURE-F1.md の11.1）。
2. ドライバー名：既定の案は架空のまま。実況の音声（1306本）が今の名前で作ってあるため、実在の名前にすると音声の作り直しが要る。
3. 配色：既定の案は、チームの基本の配色（大きな塗り分け）だけ。細かい模様は後で決める。
4. ロゴ：チームのロゴの画像は手元にないので、AI は付ける場所を測って空けておき、画像は KJ が用意する（どのロゴが要るかは AI が報告する）。
5. 当たり判定：既定の案は**変えない**。Formula の箱は 2026-12-25 に中心だけを車体の中心に合わせた（`formula_x.spec.json` の `collision.center_x` 0.366、長さ・幅・高さは spec のまま。docs/car-references/gt3/measurements/STAGE2-COLLISION.md）。箱は24台で共通。AI はチームごとに、新しい車体が箱から前後に何 cm はみ出すか（足りないか）を表にして報告するだけにする。変えると決めたら、レースの結果（ダイジェスト）が変わるので、見た目の作業が終わったあとの別の段として、走行の作業と順番を決めてから行う。
6. デスクトップ版への反映：既定の案は**しない**。`reflect_to_desktop.ps1` は master へのマージを含むので、最後の報告を見て KJ が決める。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の Formula クラスの24台（今はすべて同じ架空の車体 AX-26）を、実在の 2026 年の F1 チームの車に置き換えてください。これはユーザー（KJ）の 2026-12-21 の指示です。0〜21番を11チーム（McLaren MCL40、Mercedes F1 W17、Red Bull Racing RB22、Ferrari SF-26、Williams FW48、Racing Bulls VCARB 03、Aston Martin AMR26、Haas VF-26、Audi R26、Alpine A526、Cadillac MAC-26）に2台ずつ割り当て、22・23番は AX-26 のまま残します（割り当ては docs/car-references/f1/references-f1.json の teams と MEASURE-F1.md の11.1。KJ が別の割り当てを言ったらそれに従う）。

各チームの車は、2026年イギリスGP の仕様の実車写真から測った値に合わせて作ります。外形（シルエット）だけでなく、部品の継ぎ目、塗った面とカーボンの部品の境目、フロントウイング・サイドポッドの吸気口・ハロー・ミラー・エンジンカバー・フロア・ディフューザー・リアウイングなどの部品の位置と形も、写真から測りながら合わせます。チーム名・車名・チームの基本の配色・チームのロゴを付けます。スポンサーのロゴと文字、実在のドライバー名は付けません（MEASURE-F1.md の11.3）。

進め方は次の3段です。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 第1段：Mercedes（写真は集めてある）を、下の「チームごとの手順」の最後まで仕上げる。チームごとに形を変えられる仕組み（下の「作業の前に決めること」）もここで作る。仕上がったら止まって報告する。
- 第2段：KJ が続けるよう言ったら、残りの10チームを references-f1.json の teams の順に1チームずつ、写真を集めるところから仕上げる。1チームごとにコミットし、短く報告して次へ進む（止まらない）。KJ に決めてもらうことが出たら、それは最後の報告にまとめる。真横の輪郭の基準の写真が見つからないチームは、今の AX-26 の形のまま名前と配色だけ付けて次へ進む。
- 第3段：24台全部をガレージで回して、チームごとの形・名前・配色・ゼッケンが正しく出ること、22・23番が AX-26 のままであることを確かめて報告する。

## 最初にやること（準備。KJ は何もしなくてよい）
このプロンプトは、KJ が KJPC で貼るだけで始められるように書いてある。git の操作とファイルの取り込みは自分でする。
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。ue/Content があるいつもの作業ツリー（C:\AI\App_Dev\Racing が候補）を使う。違ったら KJPC の中で探す。見つからない、または2つ以上あってどれか決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧と今のブランチ名を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。
3. ほかの作業が動いていないか確かめる（何も止めない）: UnrealEditor・RaceSpectator・cargo・blender・py のレース実行のプロセス（`tasklist`）、今のブランチ名、`git worktree list`。走行ロジック（driving-*）、車の音（sound-*）、軽量化（optimize-*）の作業のブランチにいる、またはそれらのプロセスが動いているときは、ブランチを切り替えずに止まり、見つけたものを KJ に報告して聞く。
4. `git fetch origin master f1-car-references-2026-12-21` のあと、作業用のブランチを **origin/master から**切って移る（`git switch -c f1-rebuild-YYYYMMDD origin/master`、YYYYMMDD は今日）。続けて F1 の資料だけを持ってくる: `git checkout origin/f1-car-references-2026-12-21 -- docs/car-references/f1`、コミット（「F1 の写真の一覧と測り方を取り込む」）。`git diff --stat origin/master...origin/f1-car-references-2026-12-21` に docs/car-references/f1/ 以外が出ても、それは持ってこない。master には触らない。fetch が失敗したら、そのエラーをそのまま KJ に報告して止まる。
5. 次を記録する（docs/car-references/f1/measurements/notes.md の先頭）: 基準のコミット（`git rev-parse origin/master`）、`git branch -r --no-merged origin/master` のうち driving・sound・optimize を名前に含むブランチと、それぞれが origin/master から変えているファイルのうち ue/Source/RaceSpectator/ と assets/vehicles/ のもの（`git diff --name-only origin/master...<ブランチ>`）。**ここに出たファイルは、この作業では変えない。** どうしても変える必要が出たら、止まって KJ に聞く。
6. docs/car-references/f1/README-F1.md があることを確かめてから、下の「最初に読むもの」に進む。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担（2節・3節の Opus の設計判断・Opus audit、Sonnet の実装）は、使うツールによっては呼べないので、下の「役割の読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. docs/car-references/f1/ の README-F1.md（写真の一覧と、仕様の範囲を決めた根拠）、MEASURE-F1.md（F1 用の測り方）、references-f1.json（機械可読版）。共通の手順として docs/car-references/MEASURE-ROAD.md も読む。（上の準備で切ったブランチにある。）
3. docs/road-metrology/README.md、docs/road-metrology/calibrated-views/README.md と check_numbers.py、tools/road_metrology.py。測定の原則と、カメラの投影式、目印の付け方はこれに従う。
4. チーム名と配色の今の仕組み：ue/Source/RaceSpectator/RaceRoster.h（Teams[]、全クラス共通の24の架空チーム）、RaceHud.*（CarColors）、tools/ue_build/render_race_speech.py（実況の音声がチーム名を読むか）。F1 の車体を作っているコード：ue/Source/RaceSpectator/FormulaGrid.cpp と FormulaGrid.h、SpectatorBodyMesh.h（メッシュの部品）、DriverPlayback.h（ドライバーの腕）、PitCrewPlayback.*（ピット作業員とタイヤの位置）。設計の経緯は docs/formula-sprint.md、docs/formula-art.md（実写比較の撮り方と、body-local のカメラ位置の表）、docs/pit-crew-playback.md。
5. assets/vehicles/formula_x.spec.json（諸元と `collision`）。
6. GT3・市販車の作り直しで分かったこと: docs/car-references/gt3/measurements/DESIGN-CONTRACT.md（契約の形、三角形の上限、エンブレムの置き方）、STAGE2-COLLISION.md（当たり判定の箱と、その確かめ方）、HANDOFF.md の「GT3」「市販車13台」「軽量化」「反映の手順」「配布の注意」の行。
7. 新しい車体に合わせて直す所（下の「今の master で F1 の車につながっているもの」）: ue/Source/RaceSpectator/RoadHotParts.h の `HotParts::Formula`、RaceImpactFx.*（ブレーキの光、火花）、GT3Effects.*（排気の炎と熱。Formula も `BindPipes` で使う）、CourseLook.h、CourseSmoke.cpp（水しぶき）、RaceSpectatorGameMode.cpp の FormulaGrid を呼ぶ所（SetSubject、SetGaragePaint、Bind、Apply、HotParts::Formula）。

## 作業の前に決めること
- この作り直しは描画側の大きな変更なので、コードを変える前に Design Contract を自分で書き、docs/car-references/f1/measurements/DESIGN-CONTRACT.md に置く。中身：チームごとに形・配色・ロゴを変える仕組み（今は全車が同じ Chassis。チームごとの形の値を1つの表に持たせ、車の番号からチームを引く形を勧める）、Formula だけでチーム名を実在のものにする方法（RaceRoster の Teams[] は GT3・Road と共通なので、ほかのクラスの名前は変えない）、実況の音声がチーム名を読む場合の扱い（新しい音声は作らず、読まないようにするか今のままにするかを報告して KJ に聞く）、作り直す範囲（車体の面、部品、継ぎ目、塗装の分かれ目）、変えないもの（下の「変えないもの」）、実車の形を AX-26 の諸元（全チーム共通のホイールベース・トレッド・タイヤ）に移す決まり（MEASURE-F1.md の5節）、どの部品を車体の色（Paint）にし、どれをカーボン（Trim・Carbon）にするかの一覧（MEASURE-F1.md の7節）、合格基準（MEASURE-F1.md の9節）、確かめ方（下の「確かめ方」）、記録の置き場所（MEASURE-F1.md の8節）、モデルを撮る仕組みを新しく作るならその形（描画側だけに作ること）。
- 書いたら、コードを変える前に一度止まり、Design Contract の要点（チームと番号の割り当て、チーム名の出し方、Mercedes の塗り分けとカーボンの一覧、ロゴの置き方）をユーザーに示して確認を取る。ユーザーが OK と言うまで、コード（ue/ 以下、crates/ 以下、assets/ 以下）は変えない。写真の保存と測定（手順1・2）は確認を待たずに進めてよい。ユーザーが直すよう言ったら、直した版をもう一度示す。
- GT3 の作り直しと同じ形を使う: チーム名と車名の表は ue/ の新しいヘッダー1つ（GT3Roster.h・RoadSportRoster.h と同じ形。例 FormulaRoster.h）に置き、ガレージの題と HUD はそこから出す。spec の name と内部 id は凍結クレートが使うので変えない。チームのロゴは assets/vehicles/formula_badges/<チームid>/ に、位置と大きさは1つの表に、全部を外す設定を1つ置き、ロゴ用の部品はレイトレーシングの対象から外す。
- 負荷の上限: 1台 250,000 三角形以下（GT3 と同じ。2026-12-10 の KJ の指示）。部品とマテリアルの数は今の AX-26 より増やさない（ロゴ用に各1つまでは可）。直す前に AX-26 の三角形・部品・マテリアルの数を測って notes.md に書く。
- 新しいコードはできるだけ FormulaGrid.*、新しいファイル（チームの形の表など）、RoadHotParts.h の `Formula` の中に置く。RaceSpectatorGameMode.* は、チームの情報を渡す数行だけにする。
- 合格基準は、直す前に docs/car-references/f1/measurements/<チームid>/notes.md にも書く。
- DECISIONS.md の IP Policy に、2026-12-21 の KJ の決定（Formula は実在のチーム名・車名・基本の配色・チームのロゴを使う。スポンサーのロゴと実在のドライバー名は入れない）を追記する（MEASURE-F1.md の11.3）。

## 今の master で F1 の車につながっているもの（新しい形に合わせて直す）
F1 の車体は FormulaGrid.cpp の手続き型のメッシュ（GLB ではない）。今の master では、次のものが AX-26 の寸法を前提にしている。チームごとに形を変えたら、それぞれ下のとおりに確かめ、ずれたら直す。
- **ガレージの色替え**: `FFormulaGrid::SetGaragePaint` は、車の番号から差し色を決めて `FormulaArt::Chassis` を作り直している。チームごとの形と配色で作るように直す（`OriginalPaint` に戻す動きも）。
- **ブレーキの光**: `HotParts::Formula`（RoadHotParts.h）が、車輪ごとにディスクの面の位置（前 14 cm、後 18.75 cm から 4.6 cm 内側）、内径 12.4 cm・外径 16.7 cm、キャリパーの向き（前は車の中央側、後ろは外側、0.45）を決め打ちしている。車輪とタイヤは変えないので、そのままで合うはず。ホイールのカバーやハブなど、ディスクの見え方を変えたときは、光るディスクが見えるディスクと重なり、カバーから突き出たり隠れたりしないことを、強いブレーキの場面で確かめる（`-SimAppNoBrakeGlow` と並べる）。
- **排気の炎と熱**: 同じ関数が、炎の位置を車体（`Tub`）から見て `FVector(-230, 0, 42)` cm に決め打ちしている。これは AX-26 の排気口。チームごとに排気口の位置を写真から測り、チームの形の表に持たせ、`HotParts::Formula` がそれを読むように直す（GT3 は部品名 exhaust_outlets から求めているが、Formula には部品名がないので表にする）。炎と熱がリプレイとガレージで排気口に出ることを確かめる（`-SimAppNoClassExhaust` と並べる）。
- **火花**: RaceImpactFx は、底のスキッドの火花を前後の車軸の間（後ろ寄り 0.4）の路面に出す。車輪から求めているので形を変えても動かない。見えるスキッドの位置と大きくずれたら報告する（クラス共通の処理なので変えない）。
- **水しぶき・ピット作業員**: CourseSmoke.cpp と PitCrewPlayback.cpp の Formula の値は車輪とタイヤの寸法から来ている。変えない。
- **当たり判定**: 上の「渡す前に KJ が決めること」の5。既定は変えない。チームごとに、新しい車体の前端・後端・側面と箱（重心から前へ 0.366 m ずらした spec の全長・全幅の箱）の差を、STAGE2-COLLISION.md の1節の表の形で notes.md に書き、報告する。
- **ログの文字**: GameMode が出す `formula=AX-26` は tools/ue_build/test_start_menu_layout.ps1 が照合している。変えない（チーム名を足したいときは別のキーにする）。
- **ダイジェスト（レースの結果）**: この作業は見た目だけなので、変える前と後で **1ビットも変わらない**こと。確かめ方は下の「確かめ方」。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いてユーザーの確認を取る。
- 「Sonnet が実装する」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 各段を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。別のモデルに独立して点検させられる環境なら、それを使ってもよい。独立した点検が要るとユーザーが言ったら、そのとき従う。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その部位の作り方全体（断面の取り方、目印、縮尺、実車から AX-26 の諸元への移し方）を見直して notes.md に書く。
- 「凍結クレートや契約の範囲外に及ぶ修正は Opus ゲートで判断し、ユーザーに戻さない」→ その判断をする別のモデルがいるとは限らないので、凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まってユーザーに聞く。
- KJ の指示（2026-12-25）: 手戻りを繰り返さない。不合格は原因を特定して1回で直す。途中の検査は直したチームの該当項目だけにし、全車の検査は第3段の最後に1回。
- 修正するかどうかは、何回目の不合格でもユーザーに聞かない（CLAUDE.md の stop rule のとおり）。聞くのは、合格基準を緩めるとき、不合格のまま受け入れるとき、上の範囲外の修正、ユーザーの要件を変えるときだけ。

## 変えないもの
- crates/** 全体（レースの計算。走行ロジックの作業が変えている）。CLAUDE.md の5節の不変条件。
- assets/vehicles/formula_x.spec.json の値（ホイールベース 3.40 m、トレッド、タイヤの半径と幅、全幅、全高、車高、`collision` を含む）。当たり判定は KJ が変えると言ったときだけ（上の5）。
- RaceAudio.*、音声バンク、render_race_speech.py の音声（車の音の作業と実況）。
- 「最初にやること」の5で記録した、ほかの作業のブランチが変えているファイル。GameMode を分ける作業（PR #88）が master に入っていなければ、GameMode の構造（関数の分け方や並び）は変えない。
- `formula=AX-26` のログの文字。製品のダイジェスト。
- 4つの車輪の位置と大きさ、車輪の回転とサスペンションの動き（Apply が記録の車輪の姿勢を使う仕組み）。
- ドライバー（ヘルメット、腕と手、ステアリングの位置と操作、Controls と Instruments。Instruments は UpdateMeshSection のため頂点の並びが固定）、車内視点のカメラ（FFormulaGrid::View、docs/formula-art.md の formulaeye）。
- ピット作業員の立つ位置と、タイヤ交換の位置関係（docs/pit-crew-playback.md の AX-26 のタイヤのすき間）。
- 24台という台数、グリッドの並び方、ノーズのゼッケン（形は直してよいが、番号の付け方は変えない）、ガレージ（-SimAppGarage=formula）の動き。22・23番の AX-26。
- GT3 と Road のチーム名・配色・車（RaceRoster の Teams[] をそのまま書き換えない）。実況の音声ファイル。
- 写真はリポジトリに入れない。target/ 以下に置く。スポンサーのロゴと文字、実在のドライバー名は入れない。

## 写真の使い方（必ず守る）
- Mercedes 以外のチームの写真は、MEASURE-F1.md の11.2 に従って自分で集め、Mercedes と同じ形で references-f1.json に足す（team_id を付ける）。イギリスGP の週末の写真と、イギリスGP で更新していない部位についてのオーストリアGP の写真だけを使う。
- 形の合否判定に使うのは、references-f1.json の views で class が outline の写真（Mercedes は真横の1枚だけ）と、諸元の寸法だけ。正面・真後ろの輪郭の基準の写真はない（MEASURE-F1.md の4.2）。
- extra_views は、各写真の use に書いた用途だけに使う。outline_check は縮尺と外形の確かめだけ、斜めはカメラを解いて3D の位置を求めることと検証、細部は比率と有無・数・配置だけ。
- checked が「サムネイルで向きを確認」「ファイル名と説明のみ」の写真は、使う前に開いて、撮影日（2026-06-26〜28 か 2026-07-03〜05）・車（そのチームの車）・向きを確かめる。違ったら使わず、notes.md に書く。
- 写真ごとに前後の翼の開閉を確かめて wing_states.csv に書き、MEASURE-F1.md の3節に従う（フラップは閉じた写真だけで測る）。走行中の車高・傾き・タイヤのたわみ・前輪の切れ角の扱いも3節に従う。
- 写真が足りないとき（正面・真後ろ・斜め後ろ・真上がない、測りたい部位がどの写真にも写っていない、ページが消えた）は、web 上から写真を探して足してよい。そのときは MEASURE-F1.md の2節と11.2 に従い、そのチームの車を 2026年イギリスGP（部位によってはオーストリアGP）の週末に撮ったと確かめられる写真だけを使い、根拠と出典を added_views.csv と notes.md に書く。発表時の CG、図解、ゲームの画面、別のレースの写真は使わない。見つからなければ、その部位は写真から測らず今の形を残す。

## チームごとの手順（1チームずつ、部位は1つずつ）
1. 写真をそろえる（MEASURE-F1.md の2節）。views と extra_views の写真を local_file の場所に保存し、sources.csv に出典URL・ファイル名・SHA-256・幅と高さ・撮影日時・レース・セッション・焦点距離を書く。
2. 写真を測る（MEASURE-F1.md の3〜6節）。
   - 真横で縮尺を決め（前後のタイヤの横の直径）、前後の縮尺の差が ±1.0% 以内か調べる（scales.csv）。そのチームの車のホイールベース・全長・全高を測って notes.md に書く。
   - 外形、継ぎ目、塗装の分かれ目、開口、部品に目印を付ける（landmarks.csv、lines.csv）。
   - 斜めの写真でカメラの位置（と車体のピッチ・ロール）を解き（cameras.csv）、点の3D 位置を三角測量する（points_cm.csv、高信頼・低信頼を付ける）。
   - 細部の写真から部品の中の比率と数を測る（ratios.csv）。
   - 斜めの写真のうち1枚を検証用に残し（Mercedes は f1_x03）、測定にもモデル合わせにも使わない。
   - 配色（大きな塗り分け）とロゴの位置・大きさも測る（MEASURE-F1.md の11.3）。
   - 測った実車の点を、MEASURE-F1.md の5節の決まりで AX-26 の諸元に移し、mapping.md に書く。
3. 今のモデルを同じ方法で測る（直す前）。ガレージ（-SimAppGarage=formula -SimAppGarageCar=<そのチームの番号>）を土台にした撮影用の起動オプションで、真横は正射影、斜めは手順2で解いたカメラと同じ位置・向き・画角で撮り、同じ目印を付けて model_vs_photo.csv に「前」として書く。決まった位置・向き・画角・正射影で撮る仕組みがなければ、描画側だけに作る（レースの計算は変えない）。docs/formula-art.md の venueview の撮り方も参考にする。
4. 作り直す。
   - 車体の面は、測った外形と、高信頼の3D 点から作った断面（ノーズの先端近く、前車軸、コクピットの前端、サイドポッドの吸気口、ロールフープ、サイドポッドの後端、後車軸、少なくとも7か所）を通るように作る。
   - 部品の分かれ目は、測った位置に本物の溝か段差として作る。すき間の幅は写真で測れればその値、測れなければ 3 mm とし、どちらにしたか notes.md に書く。
   - 塗装の分かれ目は、Design Contract で決めた一覧どおりに材質（色の割り当て）を分ける。絵で描かない。
   - 翼は閉じた形で作る。翼の枚数、エンドプレートの形、フラップの後縁の線は、閉じた写真で測った値に合わせる。
   - 開口（サイドポッドの吸気口、エアボックス、エンジンカバーの出口、ルーバー）は、測った外形の位置に作る。奥行きは、2枚以上の写真で決まったものだけを変え、決まらないものは今の形を残す。
   - 一度に1つの部位だけを直す。
5. 測り直す（直した後）。手順3と同じ方法で撮って測り、MEASURE-F1.md の9節の基準で合否を出し、model_vs_photo.csv に「後」として書く。最後に、検証用に残した斜めの写真でも確かめる。不合格なら、上の「役割の読み替え」の stop rule に従って原因を調べ、次の修正を notes.md に書いてからやり直す。修正するかどうかはユーザーに聞かない。基準を緩めるとき、不合格のまま受け入れるときは、ユーザーに確認する。
6. 記録する。部位ごとにコミットし、CLAUDE.md と TESTING.md が指定するテスト（cargo test --release ほか）を通す。コミットは準備で切った作業用のブランチに積み、master への push やマージはしない（GitHub へ push するのは KJ が言ったときだけ）。重ねた画像は target/car-references/f1/<チームid>/overlays/ に置き、コミットしない。

## 確かめ方
- 描画は KJPC でビルドして確かめる（tools/ue_build/ の手順、HANDOFF.md の注意に従う）。
- ガレージ（-SimAppGarage=formula）で、作り直した車を真横・斜め前・斜め後ろ・真上から撮り、写真と並べた画像を target/ に保存する。docs/formula-art.md の formulafront・formulaside・formularear・formulapod・formulaeye の位置からも撮り、直す前と比べる。
- レース（F キーの 5周、G キーの 8周とピットストップ）を1回ずつ動かし、車輪・ドライバーの腕・ピット作業員の位置が崩れていないこと、24台が走ること、HUD に Formula のチーム名が出て GT3・Road のチーム名が変わっていないことを確かめる。
- ブレーキの光と排気の炎: 強いブレーキの場面と加速の場面をリプレイで撮り、光がディスクに、炎が排気口に出ていることを、AX-26（22・23番）と並べて見る。
- ダイジェスト: 基準のコミットと最後のコミットで、Development 版の `py tools/diagnostics/course_vfx/scenes.py digest <Development 版> <出力>`（S1〜S4）と、製品プリセットのダイジェスト7種（master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000。終わったら消してコミットしない）を取り、1ビットも違わないこと。Rust を変えないので7種は最初と最後の2回だけでよい。違ったら、すぐ原因を調べて止まる。
- テスト: `cargo test --release` の失敗は登録済みのもの（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`。走行の作業で直っていればそれも含めて）だけであること。tools.blender.tests.test_pipeline の `TestGridVariants` 7件は master でも失敗する（HANDOFF.md）。tools/ue_build/test_start_menu_layout.ps1 が通ること。
- 測るときの注意（市販車の作り直しで分かったこと）: 近くから高い位置で撮った写真は、遠い側の稜線が高く、車の端が短く写る。真横に近い写真と、高さの違う写真の比で合わせ、車輪の中心で重ねた画像で確かめる。
- 速さを測る作業がほかにないときだけ、ガレージとレースを撮る（UE やレースを動かすほかの作業があれば、待つか KJ に聞く）。
- デスクトップ版への反映はしない（KJ が最後に決める。するときは HANDOFF.md の「反映の手順」どおり `tools/ue_build/reflect_to_desktop.ps1` で、自分のブランチから `build_dist.ps1` でミラーしない）。
- 合否の数値は model_vs_photo.csv と notes.md に書く。

## 報告
第1段のあと、第2段の終わり、第3段のあとに、次を報告する（第2段の途中は1チームごとに短く報告して進む）。報告のあとは止まって、ユーザーの返事を待つ。
- チームごとに、集めた写真の数（輪郭の基準があったか）、直した部位と、外形・継ぎ目と塗装の分かれ目・検証用の写真の数値（前→後）、合否。
- 付けたチーム名・配色・ロゴの場所、KJ に用意してもらうロゴの画像の一覧、実況の音声がチーム名を読むかどうか。
- 測った実車のホイールベース・全長・全高と、AX-26 の諸元との差、5節の移し方で例外にした部位。
- 低信頼のまま残した点、使えなかった写真、web 上から足した写真（撮影日とレースの根拠つき）、翼が開いていて使えなかった写真。
- 諸元と写真の食い違い（spec_file を直すかどうかはユーザーが決める）。
- 当たり判定の箱と新しい車体の差（チームごとの表）と、ブレーキの光・排気の炎の位置を直したかどうか。
- ダイジェストが変わっていないこと、三角形・部品・マテリアルの数（前→後）。
- ほかの作業のブランチと重なったファイル（あれば）と、そのためにやらなかったこと。
- 緩めた基準や不合格のまま残したもの（あれば）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
```

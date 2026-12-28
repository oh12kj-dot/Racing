# コースのつぎはぎを直し、寂しさを埋めるプロンプト

2026-12-28 作成。KJ の依頼「コースにつぎはぎテクスチャがあるのですが、改善のプロンプト検討可能ですか？」「あと、まだコースが寂しいです」を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版。このプロンプト自体はまだ実行していない。

## これは何か
観戦アプリ（UE の RaceSpectator）の青山リングで、地面（路面、芝、砂利、舗装）の継ぎはぎに見える所を直し、そのあと、よく映る画面の空いた所を埋める。KJPC の AI に次をさせる。

1. 第0段: どの層がつぎはぎを出しているかを、決めた視点の画像と数で特定する（見た目は変えない）。→ **止まって KJ が原因を見る**
2. 第1段: つぎはぎを直す（写した材質とスイッチの裏）。→ **止まって KJ が前後を見る**
3. 第2段: 寂しい所を中継の画面で数え、足す物の案を出す（何も足さない）。→ **止まって KJ が選ぶ**
4. 第3段: 選んだ物を足す（スイッチの裏）。→ **止まって KJ が見る**
5. 第4段: 重さ、Shipping、まとめ。→ 止まる。既定にするのは KJ が言ってから

レースの計算と結果、衝突、コースの形、カメラは変えない。push もマージもしない（KJ が言うまで）。

## 前のプロンプトとの関係（2026-12-28、origin/master `a2289e55` で確かめた）
- **コースの見た目と効果（docs/course-vfx、2026-12-25〜26）**: 第0〜5段まで実行済みで master にある。太陽・空・色調、路面・縁石・芝・砂利の色、タイヤの跡、かすみ・雲・木の色・陽炎、煙・土ぼこり・火花、雨、ブレーキの光。第0段の差の一覧（01-gaps.md の A1）は「アスファルトが大きなまだら模様に見える」と書いたが、第1段はまだらの効きを 35% に弱めただけで、継ぎ目と繰り返しは扱っていない。
- **会場の改修（docs/venue、#75 と VENUE-2、2026-12-21〜24）**: 全段が実行済みで master にある。コース脇の観客 1,797 人、観客の土手、駐車場 732 台とテント 78 張、旗 52 本、架空スポンサー（社名は KJ の確認待ち）、奥の林 298 本と建物 16 棟、情報画面 4 基、木の揺れ、芝と地面のむら（I）、場内アナウンス。
- どちらのプロンプトも「つぎはぎ」は対象にしていない。実行されずに残っているプロンプトで、これを扱うものも無い。だから新しく書いた。前のプロンプトで合格した色の物差しと、置いた物は壊さない決まりにした。

## つぎはぎの候補（クラウドの Claude がコードを読んで出したもの。画面は見ていないので、第0段で確かめる）
1. **路面の補修の四角**: `tools/ue_python/bake_aoyama_aggregate.py` の `detail()` が、模様の R に、黒い縁取りのある四角を 27 個描く。`build_aoyama_surfaces.py` はそれを約 43 m ごとに繰り返して読み（`wearTex`、`p/4291`）、縁の線を「ひび」として 3〜4 割暗く描く。明るさの変化は第1段の `calm`（.35）で弱まったが、縁の線には効かない。いちばん怪しい。
2. **外の地面の 10 m の格子**: `VenueScene.cpp` は地面を 10 m おきの格子で作り（`TerrainStep=1000`）、色を頂点ごとに `GroundTint` で決める。その中の値ノイズ（`LandNoise`、軸に沿った格子）の 15 m の波で明るさを ±31% 変えるので、三角形ごとの四角や菱形のむらに見えうる。
3. **材質の継ぎ目**: コース脇の芝の帯（`TrackMesh.cpp` の `Verge`、路面の材質の Mode 3、世界座標の cm で模様）と、外の地面（`M_AoyamaGround`、UV の m で模様、頂点の色）は、色も模様の大きさも違う。路面・舗装ランオフ・ピットの舗装も単色の色が違い、舗装ランオフには 7 区画おきに単色の四角（`VenueRoadEdge.inl` の `AsphaltPatina`）が載る。
4. **繰り返し**: 1 枚の 1024 の模様を、15 m、34 m、43 m、72 m の大きさで使い回している。

KJPC で確かめるとき KJ ができること: つぎはぎが見える画面のスクリーンショットを撮り、どのカメラか（中継、車載、追いかけ）と、場所（どのコーナーか、路面か芝か）を添えて、プロンプトと一緒に貼る。プロンプトはそれを第0段の最初の手がかりにする。

## 寂しく見える理由の見込み
観客・駐車場・林・建物・画面は入っているが、地面の上の立体の草・低木・花・小物が無い（インスタンス描画を使っていない）。近い視点の芝が平らな面に見え、10 m の格子の地面が広く映る。人の動き（マーシャル、カメラマン、歩く観客、作業車）も少ない。第2段で、よく映る画面ごとに「何も置かれていない芝・地面・空」の割合を数えてから、足す物を決める。

## 走っている作業との関係と、貼る時期
- **F1（#71、KJPC で実行中）**: 車の形と `FormulaGrid.*` を触る。地面のファイルとは重ならないので、並べて貼ってよい。ただし UE のビルドと速さの測定が重なると数字がぶれるので、AI は F1 のビルドや測定が動いている間は速さを測らない（プロンプトに書いた）。
- **途中から再開（#91）、ドライバーの個性（#93）、ペナルティ（#96）、作戦（#94）、セーフティーカー（#95）、ドライバーの体（#99）**: 主に crates、HUD、車、ドライバーを触る。重なるのは起動オプションの登録表 `SimAppOptionTable.inl` と `docs/simapp-options.md` に 1 行ずつ足す所だけ（小さくぶつかる）。並べてよい。
- **天気と時刻（#97）**: 路面と芝の濡れ方、`CourseLook.h`、空と光を変えるので、地面の材質と重なる。**同時に動かさない**。#97 がまだなら、このプロンプトを先に終えてから #97 を貼る（または #97 が master に入ってから、このプロンプトを貼る）。走っていたら、AI は第0段まで進めて止まり、どちらを先にするか聞く。
- まとめ: **今すぐ貼ってよい**（#97 が動いていなければ）。最初に止まるのは第0段の終わり（原因の画像）なので、KJ が画面を見られる時間に貼るとよい。

## このプロンプトが触るファイル
- 変える: `ue/Source/RaceSpectator/` の `TrackMesh.cpp`、`VenueScene.cpp`、`VenueRoadEdge.inl`、`VenueFacilities.cpp`（土手の芝）、`VenueGround.h`、`CourseLook.h`（スイッチの読み口）、`SimAppOptionTable.inl`、QA の部品（視点、層の色の見え方）。`tools/ue_python/` の `build_aoyama_*.py` と `bake_aoyama_aggregate.py`（写しの材質とテクスチャを作るスクリプトを足す。今の物を作るスクリプトの出力は変えない）。
- 足す: 物を置く部品（第3段、選んだ物だけ）、`tools/diagnostics/course_ground/`（測る道具と試験）、`docs/course-ground/`。
- 素材: `ue/Content/Spike/Materials/` に**別の名前の写し**を足す。今ある材質とテクスチャは上書きしない（`ue\Content` は本体と配布とつながった 1 つの実物なので）。変える前に `content_lock.py take`。
- 触らない: `crates/**`、`assets/**`、衝突、コースの形、カメラ、音、HUD、車、配布、`ue/Config/*.ini`。

## 段の一覧
- 準備: 作業フォルダ `build\wt-course-ground-YYYYMMDD` とブランチ `course-ground-YYYYMMDD`、ほかの作業の確認
- 第0段: 層の切り分け（既にあるスイッチと unlit）、層の色の QA の見え方、数（境い目の段 G1、四角い補修 G2、繰り返し G3、格子 G4）、手本の写真との比較 → **止まる**
- 第1段: 当たった原因だけを、写した材質と `-SimAppGroundSeams=v2` の裏で直す → **止まる**
- 第2段: よく映る画面の空き率、手本との比較、足す物の案と重さの見込み → **止まって KJ が選ぶ**
- 第3段: 選んだ物を物ごとのスイッチの裏で足す（視線、決定性、重さ） → **止まる**
- 第4段: S1〜S4 の重さ、Shipping、目録、まとめ → 止まる。既定にするのは KJ の言葉で

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing のフォルダ（`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダを作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。つぎはぎのスクリーンショットがあれば、同じメッセージに付ける。貼り付け用のファイルは同じ中身。
3. 第0段のあと、原因の画像を見て「これで直して」と答える。第2段のあとは、足す物を選ぶ（「1 と 3 と 4」など）。
4. UE のビルドが要る（Development、最後に Shipping）。レースを頭から最後まで走らせることはない（最後のまとめで要るなら、AI が時間を書いて聞く）。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **社名**: 新しく足す物（門、看板、旗）には社名を描かない。架空スポンサー 10 社の社名を KJ が良しとしたら足す。
2. **素材**: 自分のスクリプトで作る。有料の素材は使わない。CC0 を使いたくなったら AI が止まって聞く。
3. **重さの上限**: つぎはぎの直しは GPU と game thread の p95 の増加をそれぞれ 0.3 ms 以内、足す物は 1 つ 0.5 ms 以内・合計 1.0 ms 以内。
4. **既定**: どれもスイッチの裏で、製品の既定は今のまま。KJ が画像を見て「既定にして」と言ってから変える。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE の RaceSpectator）で、青山リングのコースの地面に見える「つぎはぎ」を直し、まだ寂しく見えるコースの周りを賑やかにしてください。KJ の言葉は「コースにつぎはぎテクスチャがある」「まだコースが寂しい」です。この KJPC で作業し、対象は今の origin/master です。描画だけの変更で、レースの計算・結果・決定性・衝突・コースの形には触れません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: つぎはぎがどの層から出ているかを、決めた視点の画像と数で特定する（ゲームの見た目は何も変えない。QA だけの道具は足してよい）。→ 止まって KJ に原因を見せる。
- 第1段: つぎはぎを直す（スイッチの裏、写した材質で）。→ 止まって KJ に前後の画像を見てもらう。
- 第2段: 寂しく見える所を、よく映るカメラの画面で数え、足す物の案と重さの見込みを出す（何も足さない）。→ 止まって KJ に選んでもらう。
- 第3段: KJ が選んだ物を足す（スイッチの裏）。→ 止まって KJ に見てもらう。
- 第4段: 重さ、Shipping、まとめの確認。→ 止まる。製品の既定を新しい見た目にするのは KJ が言ってから。
KJ が「止まらずに最後まで」と言っても、第0段・第1段・第3段のあとの見た目の確認と、第2段の選択では必ず止まります（見た目と、何を足すかは KJ が決めるので）。

KJ がこのメッセージに画像を付けていたり、つぎはぎの見える場所（カメラ、コーナー、路面か芝か）を書いていたりしたら、それを第0段の最初の手がかりにし、その場所を必ず視点に入れてください。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（crates、音、HUD、車、差分に入っていない材質や部品）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。UE の C++ → ビルドと `py -I tools/check/run_checks.py --level quick --changed`、画像は描き方を変えた画面だけ。材質（ue/Content）→ その材質が写る固定視点だけ。このプロンプトは crates を変えないので、Rust の試験とダイジェスト 7 種は回さない（回す理由が出たら止まって聞く）。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、visual-all、速さの測定 speed の全部、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: 画像は `tools/diagnostics/course_vfx/scenes.py views`（seek して一時停止して撮る）を使い、必要な視点だけ `--only` で撮る。レースを頭から最後まで走らせない。動きのある物は、決めた時刻に seek して数秒だけ再生した連番で見る。途中から再開する仕組みは docs/snapshot/README.md に従う。
5. ログを詳しく残す: 走らせた回ごとに target\course-ground-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、画像、ログ、CSV を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、速さを測らない（数字が使えなくなる）。同じ確認を 2 回走らせない。
8. ゲートは緩めない: SIMAPP のダイジェスト（S1〜S4）の一致、視線の検査、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 言葉の意味
- 固定視点: `scenes.py` の VIEWS（road、marshal、edgefast、edgehairpin、edgelast、gravelexit、hairpin、fast、stands、woodfast、woodridge、meadow、rig1、rig8、rig13、back、local-turn1、gate）。ue/Source/RaceSpectator/RaceQaViews.cpp の表にある。足りなければ QA の部品に視点を足す（Shipping に入れない）。
- 場面: S1 GT3 晴れ、S2 一般車（-SimAppRoad）、S4 小雨（-SimAppLightRain）。つぎはぎと寂しさは主に S1 の昼（-SimAppSunPath=noon）と既定の太陽で見る。雨は第1段の最後に 1 回だけ。デスクトップのショートカットと同じ引数（-SimAppVenueWalls など。ショートカットを読んで写す）を付ける。
- よく映るカメラ: docs/venue/notes.md「その2: 第2段 J」にある、中継で映る時間の割合（リグ15 13.2%、リグ8 8.5%、チェイス 8.5%、リグ7 7.3% …）。第2段で取り直してよい（-SimAppSightReport、1 seed、200 秒以内）。
- 層: 地面の見た目を作っている部品。路面の材質（M_AoyamaSurface、build_aoyama_surfaces.py。補修の四角とひびは T_AoyamaDetail の R、bake_aoyama_aggregate.py の detail()）、路面の作り込みの上掛け（VenueRoadEdge.inl の AsphaltPatina、GravelDust、GravelDarker など）、コース脇の芝の帯（TrackMesh.cpp の Verge と PitVerge。路面と同じ材質の Mode 3）、外の地面（VenueScene.cpp の Turf。M_AoyamaGround または M_AoyamaGroundVaried、10 m の格子の頂点の色 GroundTint）、土手の芝（VenueFacilities.cpp の BankTurf）、砂利（M_AoyamaGravelVaried）、舗装ランオフとピットの舗装（TrackMesh.cpp の PavedRunoff、PitAsphalt。単色の BaseColor）。

## いまわかっていること（クラウドの Claude がコードを読んで出した候補。画面は見ていない。第0段で確かめる）
1. 路面の補修の四角: T_AoyamaDetail の R に、縁取りの黒い線のある四角が 27 個描かれ、材質が約 43 m ごとにそれを繰り返して使う（wearTex、p/4291 cm）。明るさの変化は Finish.y（calm .35）で弱めてあるが、縁の線は crack として 3〜4 割暗く描かれ、calm が効かない。近い視点で「四角い継ぎはぎ」に見えている可能性が高い。
2. 外の地面の 10 m の格子: VenueScene.cpp は地面を 10 m おきの格子で作り（TerrainStep=1000）、色を頂点ごとに GroundTint で決める。その中の値ノイズ（LandNoise。軸に沿った格子のノイズ）の 15 m の波で明るさを ±31% 変えているので、頂点の間の色が三角形ごとに直線でつながり、四角や菱形のむらに見える可能性がある。
3. 材質の継ぎ目: コース脇の芝の帯（路面の材質の Mode 3、世界座標の cm で模様）と、その外の地面（別の材質、UV の m で模様、頂点の色）では、色も模様の大きさも違う。境い目が帯や線に見える可能性がある。舗装ランオフ・ピットの舗装・路面も単色の色が違い、境い目がはっきりした段になる。舗装ランオフには 7 区画おきに単色の四角（AsphaltPatina）が載る。
4. 繰り返し: 1 枚の 1024 の模様を、15 m、34 m、43 m、72 m の大きさで使い回している。遠くの路面と芝で同じ模様の繰り返しが見える可能性がある。
5. 寂しさ: 観客、駐車場、テント、旗、林、建物、画面は VENUE と VENUE-2 のプロンプトで入っている（docs/venue/notes.md）。地面の上の立体の草・低木・花・小物は無く（インスタンス描画が無い）、近い視点の芝が平らな面に見える可能性がある。
前のプロンプト（docs/course-vfx、docs/venue の REBUILD-PROMPT-VENUE.md と VENUE-2）は全段が実行済みで master にある。それらで決めた色の物差し（docs/course-vfx/notes.md 第1段の表: 路面 R/G、縁石、芝 R/G、砂利 R/G など）と、置いた物（観客、林など）は壊さない。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。製品の既定（ue/Config/*.ini、登録表のスイッチの既定）を新しい見た目にすること。
- 今ある材質とテクスチャ（M_AoyamaSurface、M_AoyamaGround、M_AoyamaGroundVaried、M_AoyamaGravelVaried、T_AoyamaAggregate、T_AoyamaDetail など）を上書きすること。ue\Content は本体・配布・ほかの作業フォルダとつながった 1 つの実物なので、新しい見た目は必ず別の名前の写し（例 M_AoyamaSurfaceV2、T_AoyamaDetailV2）で作り、スイッチで選ぶ。ue\Content を変える前に `py -I tools\worktree\content_lock.py take` で印を取り、終わったら目録（tools\ue_build\check_content.py）を確かめて印を返す。
- crates/**、assets/**（コースのデータ、車）、衝突、コースの形と高さ、カメラの位置、RaceAudio.*、HUD、車の部品の変更。
- 実在の会社・ブランドのロゴや名前、実在のサーキットの看板や建物をまねること。架空のスポンサーの社名（VELKARO など 10 社）は KJ の確認待ちなので、新しく足す物に社名を描かない（色と記号だけ。KJ が社名を良しとしたら足す）。
- 有料の素材や、許諾の分からない素材、外のソフト・ツール・プラグインを取ってくる・入れること。テクスチャと形は、今と同じくスクリプトで自分で作る。CC0 の素材を使いたくなったら止まって聞く。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4 で、まだ master に入っていない作業が TrackMesh.*、VenueScene.*、VenueRoadEdge.inl、VenueFacilities.cpp、VenueGround.h、CourseLook.h、tools/ue_python/build_aoyama_*.py、bake_aoyama_aggregate.py を変えている。特に天気と時刻（weather-time-*、PR #97。路面と芝の濡れ方と CourseLook.h を変える）が走っていたら、第0段（何も変えない）まで進めて止まり、どちらを先にするか聞く。
- 自分の変更で SIMAPP のダイジェストが 1 つでも変わった（描画だけのはず）。すぐ戻し、原因を記録してから止まる。
- 視線の検査（tools/check_trackside_sight.py、tools/check_trackside_sites.py、-SimAppSightReport）で、足した物が中継のカメラから車を隠した。
- 重さの上限を 2 回直しても超える。上限を緩めたくなったとき。
- 前のプロンプトで合格した色の物差しが、直したあとに範囲の外へ出て、2 回直しても戻らない。
- 第0段・第1段・第3段の終わりと、第2段の選択。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。KJPC で UE を動かしているほかのセッションがあるかも書く（速さを測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name course-ground -Branch course-ground-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin course-ground-prompt-2026-12-28` と `git checkout origin/course-ground-prompt-2026-12-28 -- docs/course-ground/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md。既存の印は消さない）。
6. 結果の置き場所: target\course-ground-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下。前後と手本を並べた 1 枚にする）だけを docs\course-ground\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節）、AGENTS.md、HANDOFF.md、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 前の作業の記録: docs/course-vfx/notes.md、00-baseline.md、01-gaps.md、design-contract.md（色の物差しと測り方。tools/diagnostics/course_vfx/ の scenes.py、metrics.py、make_masks.py）。docs/venue/notes.md と design-contract-2.md（置いた物、場所、映る時間の割合、スイッチ、重さ）。docs/trackside-furniture.md（重さの測り方 3.3）、docs/spectator-banks.md、docs/track-venue-*.md の地面と路肩の記録。
3. 地面のコード: ue/Source/RaceSpectator/TrackMesh.cpp（FBand の表、Verge・PavedRunoff・PitAsphalt、ShoulderUV・RubberUV・KerbUV）、VenueRoadEdge.inl、VenueScene.cpp（格子、GroundTint、LandNoise、Turf）、VenueFacilities.cpp（BankTurf）、VenueGround.h、CourseLook.h、tools/ue_python/build_aoyama_surfaces.py・build_aoyama_ground.py・build_aoyama_variation.py・bake_aoyama_aggregate.py・build_aoyama_canopy.py。
4. 物を置くコード: VenueTracksideSites.h、VenueBackdropSites.h、VenueTracksideProps.inl、VenueBackgroundFill.inl、VenueLandscape.inl、VenueTracksideCrowd.inl、VenueSpectatorBanks.*、VenueMotion.h、RaceSurfaceEffects.*（インスタンス描画の先例）、視線の道具 tools/check_trackside_*.py、tools/check_spectator_banks.py、tools/diagnostics/venue_liveliness/preview.py（配置のコードを UE なしで数えて略図にする）。
5. 重さ: docs/race-spectator-frame-pacing.md、docs/perf/budget.json、tools/perf/check_budget.py。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: つぎはぎの出どころを特定する（ゲームの見た目は変えない）
1. docs/course-ground/YYYY-MM-DD/notes.md に、撮る視点、場面、太陽、解像度（1080p。近い 2 枚だけ 4k）、測る値と合格の値を先に書く。KJ の画像や場所の手がかりがあれば、その場所の視点を足す（QA の部品に視点を足すのはここで行ってよい）。
2. 層の切り分け: 同じ視点・同じ時刻で、既にあるスイッチを 1 つずつ付けて撮り、つぎはぎが消えるスイッチを探す。-SimAppNoGroundVariation、-SimAppLegacyRoadFinish、-SimAppLegacyGroundTone、-SimAppNoRoadEdge、-SimAppNoRunoffWear、-SimAppNoMown、-SimAppNoAoyamaSurface。光か模様かは、Development 版に `-ExecCmds="viewmode unlit"` を渡して分ける（効いていることを先に、空と影が変わることで確かめる。docs/course-vfx/notes.md の落とし穴）。1 回の起動で、決めた視点だけを撮る（`--only`）。
3. QA だけの道具（Shipping に入れない、スイッチ -SimAppSurfaceIdView）: 地面の層ごとに決まった単色で塗る見え方を足す。これで画像の中の層の境い目の線（マスク）が取れる。製品の画にはまったく影響しないことを、スイッチなしの画像がビット同じか、差が止めたままの揺れの範囲であることで確かめる。
4. 数（画像から。道具は tools/diagnostics/course_ground/ に新しく作り、試験ファイルを 1 つ付ける）:
   - G1 境い目の段: 層の境い目の両側 0.5〜2 m の明るさと色（R/G、B/G）の差。芝の帯と外の地面、路面と舗装ランオフ、舗装ランオフとピットの舗装、砂利と地面。
   - G2 四角い補修: 近い路面の視点で、縁の暗い線の数と、線の暗さ（周りとの比）。
   - G3 繰り返し: 路面と芝の、コースに沿った明るさの並びの自己相関で、15 m・34 m・43 m・72 m の山の高さ。上から見る視点が無ければ QA に足す。
   - G4 格子: 外の地面の、10 m ごとの格子の向きにそろった明るさの模様の強さ（画像の 2 次元の周波数で、格子の向きと間隔に出る山）。UE なしで、GroundTint の隣り合う頂点の明るさの比を数えてもよい（preview.py と同じく代用品でコンパイル）。
   - 前のプロンプトの色の物差し（路面 R/G、縁石、芝 R/G、砂利 R/G、日なた／日陰）を、同じ視点で今の値として記録する（`metrics.py measure`）。
5. 手本: docs/course-vfx/refs-used.json の写真（秋のサーキット、路面と芝）で G1〜G3 を同じ道具で測り、写真の幅を合格の値の元にする。写真で測れない値は、目で並べた感想として書く。
6. 結果を docs/course-ground/YYYY-MM-DD/00-patchwork.md に書く: どの層のどの仕組みが、どの視点で、どれだけ目立つか（目立つ順）。上の候補 1〜4 のうち当たったもの・外れたもの、候補に無かった原因。前後と手本を並べた縮小画像。直し方の案と、触るファイルと、重さの見込み（測っていない見込みと書く）。
7. ここで止まり、KJ に原因を見せる。KJ が「これで直して」と言ったら第1段へ。

## 第1段: つぎはぎを直す（スイッチの裏、写した材質で）
1. 直す前に、第0段で当たった原因ごとの直し方と合格の値を notes.md に書く（Design Contract）。直すのは第0段で当たった原因だけ。既定の案:
   - 補修の四角: 縁取りの線を無くすか、ごく細く薄くする。形は四角でなく、角の丸い不規則な形にし、境い目を 10〜30 cm でぼかす。数を減らし、ブレーキで傷む所（コーナーの入口）に寄せる。同じ模様の繰り返しは、世界座標のセルごとに向きとずれを変える読み方（タイルごとの乱れ）で崩す。
   - 外の地面の格子: 色のむらを頂点でなく材質の中で、世界座標から画素ごとに計算する（今の VenueGround の変化と同じ考え。軸に沿った格子が見えないよう、座標を曲げる・回す）。頂点の色は 60 m より大きな、ゆるい変化だけに使う。
   - 芝の継ぎ目: コース脇の芝の帯と外の地面と土手で、同じ芝の計算（同じ世界座標、同じ大きさ、同じ色の元）を使う。帯の外側 1〜2 m で、外の地面の色へなめらかに移す。路肩の刈り込みや土の見え方（今の fringe）は残す。
   - 舗装の継ぎ目: 路面・舗装ランオフ・ピットの舗装は、同じ骨材の大きさと色の系統にし、色の段は 1 割以内、境い目は汚れや砂でぼかす。AsphaltPatina の単色の四角は、ぼかした形にするか無くす。
   - 繰り返し: 1 枚の模様の使い回しを減らし、大きな模様は別のチャンネルか、もう 1 枚のテクスチャ（スクリプトで作る）から読む。
   - 遠くと斜め: 画素より細かい模様はミップで平均に戻す（今の材質の決まりを守る）。遠くでちらつかないことを、6 秒の連番で確かめる。
2. スイッチ: 新しい見た目は -SimAppGroundSeams=v2 のとき（既定は今の見た目。登録表 SimAppOptionTable.inl に 1 行、docs/simapp-options.md に 1 行）。材質とテクスチャは写しで作り、作るスクリプトを tools/ue_python/ に置く（作った物はコミットしない。今の流れと同じ）。
3. 確かめる: 第0段と同じ視点だけ（直した層が写る視点）で、前後を撮る。G1〜G4 が合格の値に入ること、前のプロンプトの色の物差しが範囲の中のままのこと（変えた層が写る視点だけ）、6 秒の連番でちらつきや模様の泳ぎが無いこと、雨（S4）の 1 視点で水たまりと濡れた芝が壊れていないこと。UE の C++ を変えたらビルドと `run_checks.py --level quick --changed`、SIMAPP のダイジェスト（描画だけなので変わらないはず。変えた C++ がダイジェストの入力に触れたときだけ回す）。
4. 重さ: 変えた層が写る S1 と S2 の 60 秒（-SimAppTimingReport、1080p、seek したあと perfreset）を、スイッチの有無で 1 回ずつ。GPU と game thread の p95 の増加がそれぞれ 0.3 ms 以内（材質の変更だけなので）。ほかのセッションが UE を動かしている間は測らない。見込みが 10 分を超えるなら先に聞く。
5. ここで止まり、KJ に前後の画像（近い視点・中くらい・遠い視点、手本の写真と並べて）を見てもらう。

## 第2段: 寂しく見える所を数え、足す物の案を出す（何も足さない）
1. よく映るカメラ（上の割合の上位 8 つと、チェイス、ヘリ）ごとに、決めた 3 つの時刻の画像を撮る（S1、昼）。
2. 第0段の層の見え方（-SimAppSurfaceIdView）に、物（観客、テント、車、木、建物、柵、看板）の色を足して、画面のうち「何も置かれていない芝・地面・空」の割合を数える（空き率）。映る時間の割合で重みを付け、空きの多い画面と場所（コースの距離 s と横の位置）の順に並べる。
3. 手本と比べる: refs-used.json と docs/venue の手本の写真（実在のサーキットの中継の画面に近い構図のもの）で、同じ数え方の空き率と、何がそこを埋めているか（人、草むら、低木、旗、作業車、仮設の建物、橋や門など）を書く。写真を新しく探すときは、使ってよい許諾のものだけを、出どころと一緒に記録する（ゲームには取り込まない）。
4. 足す物の案の表（空きの多い場所の順）: 物、置く場所、数、作り方（スクリプトで作る形か、今ある部品の使い回しか）、動くかどうか（動く物は PictureSeconds とシードだけで決まり、一時停止で止まり、seek で同じ形になる）、重さの見込み（三角形の数、描画の回数、GPU の見込み）、視線の心配。既定の候補:
   - 地面の立体の草むら・低木・野の花・刈り残しの草（インスタンス描画、カメラに近い所だけ、遠くで消える。風は VenueMotion.h と同じ向き）。
   - 柵と壁の際の雑草と土の盛り上がり、溝、標識、消火器や看板の小物。
   - 人の気配: マーシャルのいるポスト、写真を撮る人、中継のカメラマン、歩く観客（決まった道を、時刻で決まる速さで）、パドックの作業車の動き。
   - 大きな物: ヘアピンの観客席、コースをまたぐ架空の門（社名なし）、仮設の足場の塔、キャンピングカーの並ぶ所。
   - 光と空気: 遠くの観客席の色のむら、旗の数、日よけの傘。
5. 結果を docs/course-ground/YYYY-MM-DD/02-sparse.md に書き、空き率の上位の画面に、案を描き入れた見本の画像（重ねた略図でよい）を付ける。ここで止まり、KJ に足す物を選んでもらう（既定の勧めを 3〜5 個、理由付きで示す）。

## 第3段: 選んだ物を足す（スイッチの裏）
1. 選んだ物ごとに Design Contract（置く場所、数、形、色、動き、重さの上限、視線の決まり）を notes.md に書いてから作る。物ごとにスイッチ（例 -SimAppNoGroundCover、-SimAppNoTracksidePeople2）を作り、既定は今の見た目（足さない）。新しいスイッチを全部付けたときの見た目を「v2」として撮る。
2. 置く場所は、中継のリグの前、フラッグポストの前後、SightClear の区間、走路と退避路の上、車が飛び出す砂利の上を空ける（今の決まりと同じ）。土手と観客と林と重ならない。衝突は持たせない。
3. 物ごとに確かめる: 視線（check_trackside_sight.py などの道具に、足した物を入れて隠れ 0 秒）、置いた数（ログと preview.py の略図）、その物が写る視点の前後の画像、動く物は一時停止で止まり seek で同じ形（同じ時刻の 2 枚の差が、止めたままの揺れの範囲）。
4. 重さ: 物ごとに、その物が写る場面の 60 秒をスイッチの有無で 1 回ずつ。GPU と game thread の p95 の増加が 1 つの物で 0.5 ms 以内、第3段の合計で 1.0 ms 以内（docs/perf/budget.json の上限も超えない）。超えたら数を減らす・遠くで消す距離を縮める手を 1 つ試し、それでも超えたら止まる。
5. ここで止まり、KJ に見てもらう（空き率の前後、よく映る画面の前後の画像、重さの表）。

## 第4段: 重さ、Shipping、まとめ
1. 第1段と第3段のスイッチを全部付けた状態で、check_budget.py の S1〜S4 を 1 回（見込みが 10 分を超えるなら先に時間を書いて聞く）。上限の中であること。
2. Shipping のビルドと起動、新しい材質とテクスチャが配布の目録に入ること（check_content.py）、QA の道具が Shipping に入っていないこと、配布の大きさの増え方。
3. master に入れる前の確認は、変えた入力に関わる検査だけ（`run_checks.py --level merge --changed`）。フルレースの一括の確認を 1 回するかは、時間の見込みを書いて KJ に聞く。
4. 新しい見た目を製品の既定にするか、古い見た目のコードを消すかは KJ が決める。このプロンプトでは既定を変えず、消さない。
5. HANDOFF.md と docs/course-ground/YYYY-MM-DD/notes.md に、段ごとの結果、スイッチ、数、重さ、画像の場所、やめたこととその理由を書く。ここで止まって報告する。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 前後と手本を並べた縮小画像の場所。数の表（前→後、合格の値、合否）。
- 走らせた確認と時間、走らせなかった確認と理由。UE の起動とビルドの回数と時間。
- 気づいたが直していないこと（ほかの作業の範囲のもの）。
```

# 青山リングを「生きているサーキット」にするプロンプト（Codex 版）

2026-12-21 作成。[REBUILD-PROMPT-VENUE.md](REBUILD-PROMPT-VENUE.md)（Claude Code 向け）を、OpenAI の Codex で動くように書き直したもの。調べたこと、6項目、3段の進め方、変えないもの、合格基準は同じ。

Claude Code 版との違い（車のプロンプトの Codex 版と同じ読み替え）:
- CLAUDE.md の「Opus の Design Contract」「Opus audit」「Sonnet が実装」は、Codex では呼べない。代わりに、Codex が自分で Design Contract を書き、**KJ の確認を取ってからコードを変える**。実装後の Opus audit は、Codex の自己点検と報告に置き換える。
- stop rule で「Opus が次の修正を決める」ところは、Codex が原因と次の修正を notes.md に先に書いてから直す形にする。凍結範囲や Design Contract の外に及ぶ修正は、Codex が自分で判断せず KJ に聞く。
- リポジトリに AGENTS.md はない。規則は CLAUDE.md をファイルとして読ませて守らせる（CLAUDE.md が参照するグローバル `~/.claude/CLAUDE.md` は Codex からは読めないので、その分はこのプロンプトに書いた）。
- サブエージェントなど Claude 専用の機能には頼らない。

KJ の指摘「コースが生きている感じがせず、寂しい」「見た目的にも寂しい」を受けて、コードと 12/19 版の画面キャプチャ（`docs/evidence/trackside-furniture/images/`、`docs/evidence/camera-sightline/`）を調べた結果を、3段の作業にまとめた。実況の言い回しの繰り返しは**この作業に含めない**（別のプロンプトで扱う）。

## 調べて分かったこと（2026-12-21、master `fbfc0f43`）
- コースは青山リング（4,139 m）の1つだけ。
- **人**: 観客はメインストレートの観客席2棟（7段×3区画×19席、約4/7が着席、約460人）だけ。1コーナー外側の観戦テラス（`VenueLocalLandmarks.inl` の `ApproachTerrace`、s=144 m）は座席だけで人がいない。パドックの作業員はピット裏のヤード（s 3857〜3918 m）だけ。ポスト員は静止した人型。一周の残り約4 kmには人が動いていない。
- **看板**: 横断幕は73枚で、青・赤・黄の無地。ロゴも文字もない（`VenueBarrierDress.inl` の `DressBanner`、`docs/trackside-furniture.md` 4節）。壁はほぼ灰色のコンクリートで、28〜42 m おきの小さな銘板（約205枚）だけ。中継リグの視線にかかる横断幕は外してある（`VenueTracksideSites.h` の `SightClear`）。
- **背景**: 引きの画の多くで、フェンスの奥は黄色っぽい開けた野原に木がまばらに立つだけ。12/19 に遠景の集落（22棟）を足したが、手元のキャプチャには写っていない。
- **動き**: 雲は一時停止とシークで絵がずれないよう、風を0にして止めている（`ClearSkyAppearance.h` の `FreezeCloudWind`）。木、旗、のぼりは動かない（フラッグポストは灯火だけで布の旗はない）。
- **地面**: ランオフの砂利は一色の黄土色、芝もほぼ均一。
- **場内アナウンス**: `tools/ue_build/build_race_pa.ps1` が Windows の音声で2文（スタートとゴール）を作り、`RaceAudio.cpp` は実況の音声バンクにその場面の文がないときだけ鳴らす。今の配布版では実況が鳴るので、実質聞こえない。
- 既定でオフになっていて、入れればすぐ賑やかになるスイッチはない（`-SimAppFacilityStaticPrototype` は性能の試作で、中身は増えない）。

## 渡し方
1. KJPC で Codex（Codex CLI か Codex のデスクトップアプリ）を、Racing の作業フォルダを開いて起動する。描画のビルド（UE）と音声バンクの作成は KJPC でしかできないので、クラウドの Codex は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、Codex の最初のメッセージとしてそのまま貼る。ブランチの作成は Codex が「最初にやること」で自分でする。
3. Codex が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、Design Contract を書いたとき（特に架空スポンサーの一覧と場内アナウンスの文の一覧）、性能の上限を超えたとき、第1段・第2段・第3段のあと、配布してよいかの確認。

## 渡す前に KJ が決めること
1. **スポンサー看板**: 架空のブランド（名前とロゴを新しく作る）にする前提で書いた。GT3 の車のように実在のブランドにしたいなら、ここを書き換える。
2. **場内アナウンスの言葉**: 実況と同じく英語の声と、日本語の字幕にする前提で書いた。日本語の声にしたいなら書き換える。
3. **性能の上限**: 各段で、GPU と game thread のフレーム時間の p95 の増加をそれぞれ 0.5 ms 以内とした。変えたければ書き換える。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦画面で、青山リングのコースが「生きている感じがせず寂しい」「見た目も寂しい」という指摘を直してください。原因は、人がメインストレートにしかいないこと、看板が無地であること、背景が開けた野原であること、雲・木・旗が止まっていること、地面が均一であること、場内アナウンスが実質聞こえないことです。描画と音だけの変更で、レースの計算・結果・決定性には触れません。

進め方は次の3段です。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。CLAUDE.md の Opus と Sonnet の役割は、下の「Codex での読み替え」に従います。各段を仕上げたら止まって報告し、KJ が続けるよう言ったら次の段に進みます。
- 第1段（手軽で効果が大きいもの）: A. コース脇の観客、B. スポンサー看板。
- 第2段: C. 背景を埋める、D. 動き（木・旗・のぼり・雲）、E. 地面のむら。
- 第3段: F. 場内アナウンス。
実況の言い回しの繰り返しは別の作業で扱うので、実況の cue・言い回し・選び方には触れません（F で場内アナウンスと実況の音量の兼ね合いを決めるのは除く）。

## 最初にやること（準備。KJ は何もしなくてよい）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で Racing の作業ツリーを探す（`.git` があり上の remote を持つフォルダ。見つかったものが1つならそこへ移る）。見つからない、または2つ以上あって決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧と今のブランチ名を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。
3. `git fetch origin master` のあと、作業用のブランチ `venue-liveliness-<今日の日付>` を `origin/master` から切って移る（`git switch -c venue-liveliness-YYYYMMDD origin/master`）。master には触らない。fetch が失敗したら、エラーをそのまま KJ に報告して止まる。
4. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおりに扱う。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）、配布の手順は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担（2節・3節の Opus の設計判断・Opus audit、Sonnet の実装）は、Codex には当てはまらないので、下の「Codex での読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. 会場の経緯: docs/trackside-furniture.md（視線の検査と性能 A/B の測り方。必ず読む）、docs/camera-sightline.md、docs/track-venue-facilities.md、docs/track-venue-art.md、docs/track-venue-landscape.md、docs/track-venue-sugo-landscape.md、docs/track-venue-scenery.md、docs/spectator-venue-people.md、docs/spectator-photoreal-grade.md、docs/immersion-ideas-6-7-8-12-15-17.md。
3. 会場のコード: ue/Source/RaceSpectator/ の VenueScene.*、VenueFacilities.*（観客席と観客の生成は 2棟のループ、`bPolish`）、VenueCrowdMesh.*、VenueCrowdAnimation.*（観客の動きは記録と再生時刻だけで決まる）、VenuePaddockActivity.*、VenueLocalLandmarks.inl（`ApproachTerrace`）、VenueBarrierDress.inl（`DressBanner`、`CatchZonesAdded`）、VenueTracksideSites.h（`NearRig`、`SightClear`）、VenueFlagPosts.inl、VenueLandscape.inl、VenueRoadDetail.*（遠景の集落）、TrackMesh.cpp（壁の銘板、路面、各スイッチ）、ClearSkyAppearance.h（`FreezeCloudWind`）、RaceYellowFlags.*、RaceSpectatorGameMode.cpp（`PictureSeconds` と各 Update の呼び出し）。
4. 材質と撮影: tools/ue_python/ の build_aoyama_*.py、build_road_surfaces.py、capture.py、README.md。
5. 音（第3段の前に）: ue/Source/RaceSpectator/RaceAudio.*（`PA[]`、`PAKind` まわりと実況の再生の優先度）、tools/ue_build/build_race_pa.ps1、render_race_speech.py、render_broadcast_intonation.py、master_broadcast.py、check_voice_semantics.py、README-speech.md、docs/broadcast-liveliness.md、docs/race-voice-semantics.md、docs/screen-match.md。
6. 観客の動きの負荷を下げる試みのブランチ `origin/t3/optimize-crowd-animation` と `origin/t3/optimize-crowd-animation-1`（master には入っていない）。A の前に差分を読み、使えるか判断する。

## 作業の前に決めること
- 会場の中身を増やす変更で、性能と視線（中継のカメラから車が隠れないこと）にかかわるので、コードを変える前に Design Contract を自分で書き、docs/venue/design-contract.md に置いて KJ に見せ、確認を取ってからコードを変える。中身: 6項目それぞれの範囲、置く場所（弧長 s と横位置 t の区間）、変えないもの（下の「変えないもの」）、性能の上限、視線の守り方、各項目を無効にするスイッチ名、合格基準、確かめ方、記録の置き場所（docs/venue/ に作業記録 notes.md、画像は target/venue/）。
- 次の2つはユーザーの好みにかかわるので、Design Contract の中で特に目立つように書き、KJ の確認を取る。第3段の文の一覧は、第2段が終わってから見せてよい。確認を待つ間も、コードを変えない作業（調べもの、場所の一覧づくり、性能の基準の測定）は進めてよい。

## Codex での読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いて KJ の確認を取る。
- 「Sonnet が実装」→ Codex が実装する。
- 「実装後に1回の bounded Opus audit」→ 各段を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。独立した点検が要ると KJ が言ったら、そのとき従う。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その項目の作り方全体を見直して notes.md に書く。
- 「凍結クレートや契約の範囲外に及ぶ修正は Opus ゲートで判断し、ユーザーに戻さない」→ Opus がいないので、凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まって KJ に聞く。
  1. B の架空スポンサーの一覧（名前、色、ロゴの形の説明、どこに何枚貼るか）。
  2. F の場内アナウンスの文の一覧（場面ごとの言い回しと、事実を差し込む場所）。

## 変えないもの
- crates/** のレースの計算（Rust）と、CLAUDE.md の5節の不変条件。走行・衝突・タイム・ピット戦略・結果。
- RaceDirector* とカメラの選び方、assets/tracks/aoyama_ring.cameras.json のリグ。
- コースの形、走行面、壁と衝突判定。新しく置くものはすべて衝突なし（NoCollision）で、走行面・ランオフ・退避帯の上には置かない。
- 実況の cue・言い回し・選び方（別の作業）。
- 決定性: 新しく動くものは、記録・シード・再生時刻（`PictureSeconds`）だけで決める。一時停止すると止まり、シークやリプレイでは同じ絵と音になる。エンジンの経過時間や乱数の状態に頼らない。
- 実在のサーキット、ブランド、人物の名前・ロゴ・写真を取り込まない（KJ が「渡す前に決めること」で実在のブランドを選んだ場合を除く）。

## 共通の守り方（全項目）
- 視線: 中継のカメラから主役の車が隠れないこと。新しく置く不透明なもの・人の列・看板は、`VenueTrackside::NearRig` と `SightClear` の除外区間に置かず、`py -I tools/check_trackside_sight.py` の検査対象に入れる（ツールが読めるよう、書式を変えるならツールも直す）。置いたら `py -I tools/check_trackside_sites.py` と `py -I tools/check_trackside_sight.py` を通す。視線模型（`FVenueScene::RequiredLift`）に入っていないものが車を隠さないことは、連続画像でも確かめる（docs/trackside-furniture.md 3.4 の撮り方）。
- 性能: 各段の前後で、docs/trackside-furniture.md 3.3 と同じ方法（同じパッケージ・同じ機械・順次の A/B を各2回、seed 826、200 s、1080p、`-SimAppNoHud`、`-nosound`、RenderOffscreen、`-SimAppTimingReport`）で測り、GPU と game thread の p95 の増加がそれぞれ 0.5 ms 以内であること。超えたら、軽くする手を1つ試し、それでも超えたら止まって KJ に報告する（上限を緩めるかどうかは KJ が決める）。遠くのものは影を落とさない、決まった距離より先は描かない、など既存の会場の作りに合わせる。
- スイッチ: 項目ごとに無効にするコマンドライン引数を作る（例: `-SimAppNoTracksideCrowd`、`-SimAppNoSponsorArt`、`-SimAppNoBackgroundFill`、`-SimAppNoVenueMotion`、`-SimAppNoRunoffWear`、`-SimAppNoVenuePA`）。既定は有効。A/B の比較に使う。
- 材質を新しく作るときは、tools/ue_python/ にスクリプトを作り、KJPC の UE エディタで cook する。cook に失敗して古い材質や無地に落ちたことを、成功と取り違えない（レポートに材質が新しいものか出す。docs/track-venue-sugo-landscape.md の `vertex_gradient_turf=1` と同じ考え方）。

## 項目ごとの手順

### 第1段
A. コース脇の観客
1. 観客席2棟の観客の作り方（VenueFacilities.cpp のループ。席の間隔、着席率、服の色、`FPerson` と反応）を関数に分け、ほかの場所でも使えるようにする。既存の2棟の見た目と人数は変えない（同じシードで同じ人）。
2. 1コーナー外側の観戦テラス（`ApproachTerrace`）の座席に観客を入れる。
3. フェンスの外側に立ち見の人の列を置く。候補はヘアピンの外側（観測デッキの周り）、高速コーナーの外側（s 980〜1270 m の外）、1コーナーの外、裏ストレートの中継で映る区間。場所は、中継のショットで映る時間の長い区間から選ぶ（docs/trackside-furniture.md の `exposure.py` の考え方）。人は地形の高さに立たせ、フェンスや壁より奥、ランオフの外に置く。人と人の間隔と密度には区間ごとにむらを付け、家族連れのような小さな塊、旗やタオルを持つ人も混ぜる。
4. 遠くの人は軽くする。今の観客は頂点ごとに CPU で動かしているので、遠くの列は更新を間引くか、少ない姿勢の切り替えにするか、材質の頂点のずらしで動かす。上の t3/optimize-crowd-animation のブランチが使えるならそれを使う。車が近づくと顔を向ける反応は、手前の人だけでよい。
5. 人数の目安は全体で 1,500〜3,000 人。性能の上限の中で決め、実数をレポートに出す。

B. スポンサー看板
1. 架空のスポンサーを 10〜14 社作る（名前、2〜3色、ロゴの形）。実在の会社名や似せた名前にしない。一覧を KJ に見せて確認を取る。
2. ロゴと文字を並べたテクスチャ（アトラス）を作るスクリプトを tools/ue_python/ に作り、材質を cook する。横断幕（`DressBanner`）と壁の銘板にアトラスの UV を割り当て、無地の青・赤・黄の代わりにスポンサーの絵を出す。遠くでちらつかないようにミップマップを使う。
3. タイヤ壁に色付きのカバー（2〜3色の交互）を付ける。ブースや観客席の手すりにも、スポンサーの幕を少し足す。
4. 横断幕を増やすのは、視線の検査を通る区間だけ。今の 73 枚より何枚増えたか、レポート（`-SimAppWallArtReport` に足す）で出す。

### 第2段
C. 背景を埋める
1. 中継のリグ（cameras.json）と実際のショット（`-SimAppSightReport` の記録）から、画面の奥に開けた野原が長く映る方向を調べ、一覧にする（リグ番号、向き、映る時間）。
2. その方向に、密な林の帯、来場者の駐車場（並んだ車）、テントや売店、照明塔、キャンプ場などを置く。木は既存の規則（中心線から 65 m 以上、カメラの周りを空ける、衝突なし）に従う。遠景の集落（VenueRoadDetail.cpp）は必要なら棟数を増やす。
3. 既存の木の三角形数（約23万）に注意し、遠くは粗い形を使う。

D. 動き
1. `PictureSeconds` を材質に渡す仕組みを作る（材質パラメータコレクションなど）。エンジンの Time ノードは使わない。
2. 木の葉と枝を、その時間で小さく揺らす（頂点のずらし、遠くは弱く）。
3. メインストレート、観客席の上、ゲート、ヘアピンの観測デッキなどに、布の旗とのぼりを立て、同じ時間ではためかせる。風向きはレースごとにシードで決め、全部の旗と木で同じにする。
4. 雲: `FreezeCloudWind` で0にしている風の代わりに、雲の位置を `PictureSeconds` から決めて流せるか調べる。材質に位置をずらすパラメータがあればそれを使い、一時停止で止まりシークで同じ位置になることを確かめる。決定的に流せないときは、今のまま止めておき、理由をレポートに書く。`-SimAppLegacyClearSky` の動きは変えない。雨天（`RaceRain::Configure`）でも崩れないこと。

E. 地面のむら
1. ランオフの砂利に、色の濃淡と粒の大きさのむらを付ける。コーナーの出口では砂利が路面の縁に少し散った跡を付ける。
2. コーナーの外側のランオフに、はみ出したタイヤの跡を少し付ける（位置は決まった表で、レースの記録には連動させなくてよい）。
3. コース脇の芝に、刈り跡（既存の `-SimAppNoMown` の仕組み）に加えて、乾いた所や土の見える所のむらを付ける。
4. 衝突、グリップ、コースの境界は変えない。

### 第3段
F. 場内アナウンス
1. 今の仕組み（build_race_pa.ps1 の2文、RaceAudio の `PA[]` と `PAKind`。実況の音声バンクにその場面の文があると鳴らない）を、実況とは別の「場内アナウンス」の役として作り直す。
2. 声: 実況の4役（プレゼンター、アナリスト、ピットレポーター、無線）と聞き分けられる別の声にする。音声は今の実況と同じ流れ（Kokoro → Chatterbox → マスタリング）で事前に作り、ゲームは事前に作った音だけを鳴らす。スピーカーから響く音にする（帯域を狭め、短い反響を付ける。今の build_race_pa.ps1 のフィルタを出発点にしてよい）。
3. 場面（記録で裏付けられる事実だけ）: レース前の案内とグリッド、スタート、残り周回（先頭がラインを通るとき、全部ではなく間を空けて）、ファイナルラップ、首位の交代、ファステストラップ（タイムつき）、上位の車のピットイン、リタイア（原因は言わない）、チェッカー、1〜3位の発表、レース後の案内。名前は「車番＋姓」の部品を場内アナウンスの声で作って組み合わせる（実況と同じ仕組み、RaceRoster.h の姓のプールと順番を合わせる）。
4. 言い回し（KJ の「同じことの繰り返しで芸がない」への答え）: 場面ごとに 4〜6 通りの言い回しを作り、レースの事実（名前、車番、周回、差、タイム、順位、天気）を差し込んで毎レース違う文になるようにする。同じ言い回しは、その場面の言い回しを使い切るまで同じレースで繰り返さない。同じ種類の案内は 60 秒以上空ける（残り周回の案内は除く）。選び方はフレームとシードのハッシュだけで決め、1倍速以外では話さず、シーク・一時停止のあとに遡って話さない。実況の禁止語（render_race_speech.py の `BANNED`）を同じく守る。
5. 実況との兼ね合い: 実況が優先。実況の文が鳴っている間は場内アナウンスを始めない。場内アナウンスの途中で実況が始まったら、場内アナウンスを 10 dB ほど下げる。音量はカメラと場内スピーカー（メインストレート、観客席、1コーナーのテラス、ヘアピン）の距離で決め、メインストレート・ピット・グリッドのショットでははっきり、遠い区間では小さく、車載の視点ではほとんど聞こえないようにする。5.1ch では周囲の成分を後ろにも回す。
6. 字幕: 設定で字幕を出しているときは「場内」と分かる印を付けて出す（英語と日本語）。
7. 音声バンクを作り直す（README-speech.md の手順、`--reuse` で既存の分は作り直さない）。古いバンクのままでも動くこと（場内アナウンスの音がなければ黙るか、今の2文に戻る）。check_voice_semantics.py に場内アナウンスの検査（言った事実が記録と合うこと、間隔、言い回しの重複）を足す。

## 確かめ方
- 描画と音は KJPC でビルドして確かめる（tools/ue_build/ の手順、HANDOFF.md の注意に従う）。
- 各項目の前後を、同じシード・同じ固定視点（`venueview` の既存の視点と、変えた場所の近くに新しく足した視点）と、同じ再生時刻の中継ショットで撮り、左右に並べた画像を target/venue/ に保存する。スイッチで無効にした絵とも比べる。
- 一時停止・シーク・リプレイで、観客、旗、木、雲が同じ絵になることを、同じ時刻を2回撮って確かめる。
- 自己テスト `-SimAppDirectorTest`、`-SimAppVenueSightTest`、`-SimAppFacilityTest`、`-SimAppRoadDetailTest`（`-nullrhi`）を通す。視線の2つのツールを通す。
- `cargo test --release`（crates は変えないが、CLAUDE.md の規則どおり実行する。既知の失敗は HANDOFF.md にある）。
- 5周と8周のレースを1回ずつ最後まで動かし、24台が FIN すること、場内アナウンスが言った事実が記録と合うこと（チェッカー）を確かめる。
- 性能は「共通の守り方」の方法で測る。

## 記録とコミット
- 項目ごとにコミットし、作業用のブランチに積む。master への push・マージはしない。GitHub への push も KJ が言うまでしない。
- docs/venue/notes.md に、項目ごとの置いた場所・数（人数、横断幕の数、木の本数など）・スイッチ・性能の数値（前→後）・視線の検査結果・画像の場所を書く。画像と大きな生成物は target/ に置き、コミットしない。
- デスクトップのショートカットが指す配布版への反映は、第3段のあとに KJ が「反映して」と言ってから、HANDOFF.md の配布の手順で行う。

## 報告
第1段のあと、第2段のあと、第3段のあとに、次を報告する。報告のあとは止まって、KJ の返事を待つ。
- 直した項目と、前後の画像の場所、どこがどう変わったか（短く）。
- 数: 観客の人数（場所ごと）、横断幕・幕の数、足した木・建物・車の数、旗の数。
- 性能の数値（GPU と game thread の p95、前→後）と上限との比較。
- 視線の検査の結果と、連続画像で車が隠れていないことの確認。
- 決定性の確認（一時停止・シークで同じ絵・音になるか）。
- 雲を流せたかどうかと、その理由。
- 場内アナウンス（第3段）: 1レースで言った回数、場面ごとの言い回しの使い方、事実の検査の結果。
- 緩めた基準、不合格のまま残したもの（あれば）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして）。
```

# Akarimachi Street Circuit のコースとまわりを充実させるプロンプト

2027-01-01 作成。KJ の依頼「サーキット追加が終盤に差し掛かりました。追加したサーキットそれぞれについて、青山同様、コースやコース周辺を充実させるためのプロンプトを作成してください。」の 1 本（3/4）。ほかの 3 コースは別のプロンプト（下の「4 本の関係」）。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版。このプロンプト自体はまだ実行していない。

## これは何か
青山リングには、これまでの作業（会場の改修 #73・#75、会場その2 #81、コースの効果 course-vfx、地面のつぎはぎの直し #102、場内放送）で、スタンドと観客、芝の土手、旗ポストと係員、コース脇の設備、奥の林と建物、観客の画面、背景の車と天幕、はためく旗、パドックの係員、レース前の約 25 秒の場面、場内放送が入っている。これらのほとんどは青山の距離で書いた表か、`IsAoyamaRing()` の判定の後ろにあり、新しい 4 コースには出ていないか、青山の距離のままコースの別の所に出ている。

このプロンプトは、KJPC の AI に Akarimachi Street Circuit の会場を、コースの性格に合わせて作らせる。市街地で名前が「あかりまち」（明かりの町）なので、壁のすぐ外に町を作る。2〜8 階の建物の並び（店の間口と窓、看板は無地か一般の語だけ）、町の地面（敷石とアスファルト）、壁の上の金網、仮設スタンド、歩道橋、街の物、提灯と窓の明かり（夜に光る形だけ）、広場のパドックを入れる。固定カメラが建物の中に入らないよう、カメラの所は建物の屋上か足場にする。

段: 準備、第0段（今を撮って数える）、第1段（4 コース共通の下地。master に無いときだけ）、第2段（置き場所の設計と独立した点検）、第3段（大きい物と地面）、第4段（人と動くもの）、第5段（音）、第6段（重さ、Shipping、まとめ）。各段のあとで止まって報告する。貼るときに「止まらずに最後まで」と書き足せば、第6段まで止まらずに進む（crates か assets を変えないと進めない、青山の見た目が変わった、重さが上限を超えて戻らない、10 分を超える確認、ほかの作業とぶつかるファイル、のときだけ止まる）。push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 調べて分かったこと（2027-01-01、origin/master `1bda298f`）
- サーキットの作業（#108 のプロンプト、作業ブランチ `circuits-20261230`）は master に入っている（`1bda298f`、2027-01-01 20:25）。HANDOFF では、第6段の長い確認（S1〜S4、native と WASM、Shipping と配布）は未実行で、「景観の充実は別のセッション」とある。
- Akarimachi Street Circuit: 一周 3.3 km、道幅 11 m、白線から 2.5 m の壁がほぼ一周を囲む（1 コーナーの逃げ場だけ 15 m）、路面のグリップ 0.97、4 m の上り。ピットは左（箱は 3010 m から）。固定カメラ 14 台（白線から 27.5 m、高さ 7 m。建物を置くと、その中に入る所）。サーキットの作業が撮った画では、壁と縁石はあるが、壁の外はすぐ芝の野原で町が無い。
- 会場のコードは青山のために書いたものが全部のコースで動き、コースで分けているのは `IsAoyamaRing()` の 13 か所だけ。判定が無い物（メインスタンド 2 棟、係員の小屋 3 つ、ブレーキの看板、旗のパネル、遠くの町）は、青山の距離のままこのコースにも出ている。詳しくはプロンプトの「いまわかっていること」。
- 当たり判定の壁は `assets/tracks/akarimachi_street.venue.json`（`sim-track` の `venue.rs`、`sim-core` の `venue_wall.rs` が使う）。これを変えると走りが変わるので、このプロンプトは変えない。見た目だけの物は、車が届かない所に置く決まりにした。

## 4 本の関係と、貼る時期
- 4 本: Hayakaze Speedway（ブランチ `venue-hayakaze-prompt-2027-01-01`）、Tsuzura Park（ブランチ `venue-tsuzura-prompt-2027-01-01`）、Akarimachi Street Circuit（ブランチ `venue-akarimachi-prompt-2027-01-01`）、Yamabiko Ridge（ブランチ `venue-yamabiko-prompt-2027-01-01`）。どれも `docs/circuit-venues/<id>/VENUE-PROMPT.md` で、ブランチは別々。
- **一度に 1 本ずつ。** 4 本は同じ会場のファイル（`VenueFacilities.cpp`、`VenueScene.cpp` ほか）と `SimAppOptionTable.inl` を触り、UE のビルドと画の撮影も重い。最初に貼った 1 本が第1段で 4 コース共通の下地（`VenueCourse.h`、道具の `--track`）を作る。次の 1 本は、前の 1 本が master に入ってから貼る（下地を二重に作らない。入る前に貼ると、第1段の止まる条件で止まる）。順の案は、はやかぜ → つづら → あかりまち → やまびこ（サーキットの作業の順）。KJ が変えてよい。
- **今すぐ貼ってよい**（サーキットが master に入っているので）。ただし KJPC のサーキットのセッションがまだ動いているなら、それが終わってから（そのセッションは第3段で `VenueFacilities.cpp` などに触った）。
- ピットの作業員（今 KJPC で作業中、`pitcrew-*`）: 並べてよい。向こうはピットの建物と路面の表示に触らず、こちらもピットの建物・ガレージ・作業員に触らない。`SimAppOptionTable.inl` と QA の部品には両方が行を足すだけ。重さを測る時（第0・3・4・6段）は、向こうがビルドや測定をしていない時にする。
- 描画を軽くする #109（まだ貼っていない）: 同じ会場のファイルを大きく変える。同時に走らせない。会場の 4 本を先に、#109 をあとにすると、足した物もまとめて軽くできる。
- 時刻と天気 #97（まだ貼っていない）: `VenueScene.*` と `VenueMotion.h` を触る。同時に走らせない。夜の明かりは #97 の仕事。こちらは光る部品を 1 つの値で点けられる形にしておくだけ（C8）。
- セーフティーカー #95（まだ貼っていない）: `VenueRoadDetail.cpp`（旗のパネル）と `VenueFlagCloth.h` を触る。こちらの第3・第4段とは同時に走らせない。
- メカニカルトラブル #106、チーム代表 #107: 触るファイルが別（Rust と HUD）。並べてよい（重さの測定の時だけ避ける）。
- 走りと計算（crates）には触らないので、ダイジェストや走りの作業とはぶつからない。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing のいつものフォルダ（`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダを作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（AKARIMACHI-VENUE-prompt.txt）は同じ中身。
3. 止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す。
4. UE のビルドと画の撮影が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければプロンプトの中の既定で進む）
共通（C1〜C8）: 見た目だけ（当たり判定の壁・路面・カメラは変えない）、すべて架空でスポンサー名は KJ の OK まで無し、新しい uasset を作らない、品目ごとの `-SimAppNo<品目>` と全部を戻す `-SimAppLegacyVenue`、重さは青山の同じ場面の上限以下かつ今 + 1.5 ms 以下、決定的、固定カメラの視線をふさがない、夜の明かりは #97 に任せて点けられる形だけ。
Akarimachi Street Circuit の品目（プロンプトの T1〜T10）:
1. 壁の外に 2〜8 階の建物の並び（看板は無地か一般の語、実在の店名無し）。固定カメラの所は屋上か足場の台にする（カメラは動かさない）。
2. 壁の上の 3 m の金網と、色の帯とコース名の幕。
3. 町の区域の地面を敷石とアスファルトに。
4. 仮設スタンド 2 棟（青山の距離の 2 棟は外す）。
5. コースをまたぐ歩道橋 2 本。
6. 街灯、袋をかぶせた信号、街路樹、ガードパイプ、バス停など。
7. 提灯の列と窓の明かり（今は昼の色。夜は #97）。
8. ピットの裏を広場の駐車場に（パドックの係員つき）。
9. 角ごとの小さい係員の旗ポストと、壁に貼るブレーキの看板。
10. レース前の約 25 秒の場面をこのコースで。
11. 音: コース名の場内放送 8 通りと、建物に挟まれた区間の響き。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の Akarimachi Street Circuit（コースの id `akarimachi_street`）で、コースとコースのまわりを、青山リング（Aoyama Ring）と同じくらい充実させてください。KJ の依頼は「追加したサーキットそれぞれについて、青山同様、コースやコース周辺を充実させるためのプロンプトを作成してください」（2027-01-01）です。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2027-01-01 の master `1bda298f` を読んで書いた。4 本の新しいサーキットと、レース設定の Circuit の行は、そこに入っている）。同じ依頼で、ほかの 3 コースにも 1 本ずつプロンプトがあります。このプロンプトが変えるのは Akarimachi Street Circuit の見た目と、まだ master に無ければ 4 コースが共通で使う下地（第1段）だけです。

Akarimachi Street Circuit は市街地のコースです（一周 3.3 km、道幅 11 m、短い街区、白線から 2.5 m の壁がほぼ一周を囲む、路面のグリップ 0.97、一周のおよそ 26% の所で 4 m 上がる）。名前の「あかりまち」（明かりの町）に合わせて、壁のすぐ外に町を作ります: 建物の並び、歩道と街の物、壁の上の金網、仮設スタンド、歩道橋、提灯と窓の明かり。今は、壁の外がすぐ芝の野原で、町がありません。

下の「KJ が決めること」の値は、このプロンプトの案です。KJ が変えると言ったら、その値で進めてください。

## 進め方
これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、各段の報告を書いたうえで止まらずに次の段へ進み、第6段の報告まで続けます（画像は各段の報告に並べ、KJ があとで見る）。そのときも、下の「止まる条件」に当たったら、そこで止まります。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業と、共通の下地が master にあるかを調べる（本体のフォルダは何も変えない）。
- 第0段: 今の Akarimachi Street Circuit を撮って数える（何も変えない）。
- 第1段: 4 コース共通の下地（master に無いときだけ。どのコースの見た目も変えない）。
- 第2段: 置き場所の設計と独立した点検（形はまだ作らない）。
- 第3段: 大きい物と地面（このコースの性格を決める物）。
- 第4段: 人と動くもの（観客、係員、旗、画面、パドック、レース前の場面）。
- 第5段: 音（場内放送のコース名と、町の響き）。
- 第6段: 重さ、Shipping、まとめ。
push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 検証の決まり（KJ の指示 2026-12-26、2026-12-28 改訂。CLAUDE.md の 9 節と AGENTS.md の中身。どの段もこれに従い、この文書のほかのどの行よりも優先する）
- 確かめるのは、変えた所だけ（KJ「変更していない部分については検証の必要はない」）。走らせる前に `git diff --stat origin/master...HEAD`（直している間は前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（crates、車、HUD、実況、ほかのコース）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分（KJ「検証なんか数分で終わらない？」）。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、`run_checks.py --level merge` の全部、`visual-all`、5 コースの全部の場面）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
- この作業は `crates/**` と `assets/**` を変えない。レースの計算は変わらないので、製品プリセットのダイジェスト 7 種と Rust の試験は走らせない（変えていない）。どうしても変えることになったら止まる（止まる条件）。
- UE の C++ を変えたら、ビルドと `run_checks.py --level quick --changed`。画像は、置いた物が映る固定視点と、その段で決めた見下ろしの数枚だけ。ほかの画面は撮り直さない。
- 短い場面で確かめる: 見た目を見るためにレースを最後まで走らせない。`-SimAppTrack=akarimachi_street` で起動し、決めた絵の時刻（スタートの 20 秒後など）で固定視点の画を撮って終える（今の自動操作の道具の waitplay と撮影のコマンド。サーキットの作業の `target\circuits-20270101\shots.py` が残っていれば、それを使う）。物の数と置き場所は、SIMAPP のログの行（scenery、venue facilities、trackside crowd、venue background fill など）と、置き場所の表（CSV）で確かめる。`-SimAppTrack` はレース構成を使う起動だけに効く（`docs/circuits/2026-12-30/03-stage3-report.md`、`docs/simapp-options.md`）。撮影や重さの道具の起動で効かないときは、レース構成を使う起動の引数を `docs/simapp-options.md` とサーキットの作業の撮影の道具から探して足す。見つからなければ止まって報告する。
- ログを詳しく残す: 走らせた回は `target\venue-akarimachi-YYYYMMDD\runs\<連番>_<名前>\` に、引数、コミット、SIMAPP のログ、画像、置き場所の CSV を残し、`runs\index.csv` に 1 行足す。あとで一部を見たいときは、まずこのログを読む。走らせ直さない。
- 早めに止める: 測った値（物の数、視線の検査、重さ）が外れたら、その時点で打ち切る。直したあとは、直した所に関わる確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
- ゲートの基準は緩めない。青山リングの見た目は 1 つも変えない: 青山の SIMAPP の会場のログの行が第0段の基準と 1 字も違わないこと、青山の固定視点 4 枚が基準の 2 回撮りのばらつきの中にあること。重さの上限（`docs/perf/budget.json`）は上げない。
- 重さは、形を足した段（第3段・第4段）の終わりに 1 回ずつと、第6段で測る。`tools/diagnostics/course_vfx/scenes.py timing <出力> --a <パッケージ> --cases S1,S2 --reps 1 --xa=-SimAppTrack=akarimachi_street`（S1 は GT3、S2 は Road。見込み 1 本 2〜3 分、2 本で 6 分以内）。測る版は、`run_checks.py` がいつも作る速い版（前の全体のパッケージを使い回す `tools/ue_build/package_reuse.py` の作り方）が使えるならそれを使い、まるごと作り直すのは第6段の 1 回だけ。ほかのセッションが UE をビルドしたり重さを測ったりしている間は測らない（終わるのを待つ）。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
4 コース共通:
C1. 見た目だけ。当たり判定の壁、路面、走行ライン、ピット、固定カメラの位置は変えない。コースの外に置く物は、車が届かない所に置く（下の「車が届かない所」）。
C2. 足す物はすべて架空。実在のサーキットの名物の建物や形をまねない。実在の会社名・ロゴ・商標は描かない。スポンサーの名前は KJ が OK するまで入れない（看板と幕は、無地、色の帯、コース名、数字だけ）。実在の人物も描かない。
C3. 作り方は青山と同じ: コードで作る形（ProceduralMeshComponent にまとめた束、`M_VehicleMaster` などの今ある材質の写しに色と粗さ）。新しい uasset は作らない。外から素材を持ち込まない。
C4. スイッチ: 足した物は、既定で出る。品目ごとに `-SimAppNo<品目>` で消せる（`SimAppOptionTable.inl` に 1 行ずつ。説明は日本語で短く）。4 コースで共通の `-SimAppLegacyVenue` で、新しいコースの見た目を全部、このプロンプトの前の姿に戻せる（青山には効かない）。同じ名前の品目のスイッチ（`-SimAppNoMainStands`、`-SimAppNoBrakeBoards`、`-SimAppNoCatchFences`、`-SimAppNoFootbridge` など）は 4 コースで 1 つを使う。先にほかのコースが作っていれば、それをこのコースにも効かせる。製品の既定で出すかは、master に入れるときに KJ が決める。
C5. 重さ: このコースの S1・S2（上の測り方）の GPU 平均が、`docs/perf/budget.json` の同じ場面の上限（S1 12.6 ms、S2 14.0 ms）以下で、かつ第0段のこのコースの値 + 1.5 ms 以下。GPU p95 と VRAM も budget.json の同じ場面の上限以下。起動の時間は budget.json の startup 以下。超えたら、まず数を減らす・束をまとめる・遠くの物を簡単な形にする。それでも超えたら止まる。
C6. 決定性: 置き場所、人の姿勢、木の形は、コースと seed だけで決まり、何度撮っても同じ。動き（旗、木の揺れ、観客、回る物）は絵の時刻で決まる（`VenueMotion.h` の決まり。リプレイで巻き戻しても同じ絵）。
C7. 視線: 固定カメラ（`assets/tracks/akarimachi_street.cameras.json`、14 台）から車を見る線をふさがない。ふさぐ所はカメラの同じ側の前後 70 m をあける（青山の `RigWindow`）か、物をずらす。`tools/check_trackside_sight.py --track akarimachi_street` で 0 件。カメラのいる所の近くには、カメラの台（青山の `BuildCameraPlatforms` の形）を置く。
C8. 夜の明かり: 光る部品（窓、灯具、画面、提灯など）は、1 つの値（例 `VenueCourse::NightLight()`、今は常に 0）で光る形にしておく。夜そのものは時刻と天気のプロンプト（PR #97）の仕事で、ここでは点けない。
Akarimachi Street Circuit の品目:
T1. 町並み（`-SimAppNoStreetBlocks`）: 壁（白線から 2.5 m）の外、歩道 4 m の奥から、2〜8 階の建物を街区ごとに並べる。1 階は店の間口（シャッター、ガラス、ひさし。看板は無地か、一般の語だけ: CAFE、BOOKS、BAKERY、HOTEL、FLOWERS など。実在の店の名前は無し）、上の階は窓の並び、屋上に機械の箱と給水の塔。高さ、色、窓の形は街区ごとに seed で決める。建物の面は `AddSightBarrier` でディレクターの視線の模型に入れる。固定カメラ（白線から 27.5 m、高さ 7 m）の所は、建物の屋上か建物の間の足場の上にカメラの台が見えるようにする（カメラの位置は動かさない）。カメラから車への線をふさぐ建物の角は、削るか低くする。遠い建物は窓を描かない簡単な箱にし、影を落とさない。
T2. 壁の上の金網（`-SimAppNoCatchFences`）: 壁の上に高さ 3 m の金網と支柱（`DressCatchFences` の形）。係員の出入り口の切れ目を角ごとに 1 つ。壁の面は、今の白に加えて、色の帯とコース名の幕（無地の色と AKARIMACHI の字だけ）。
T3. 町の地面（`-SimAppNoStreetGround`）: 壁の外の町の区域（建物、歩道、その間の道）の地面を、芝から、歩道の敷石とアスファルトと、町の中の道の白い線に（コースの路面には描かない）。町の区域の外（遠く）は今の芝と林のまま。地面の形は変えない（面と材質だけ）。
T4. 仮設スタンド（`-SimAppNoMainStands`）: 今、青山の距離に出ている 2 棟は外し、メインストレートの向かいと、1 コーナーの逃げ場の外（左の壁 15 m の外）に、鉄の足場がむき出しの仮設スタンド 2 棟（8 段）。
T5. 歩道橋（`-SimAppNoFootbridge`）: コースをまたぐ見た目だけの歩道橋 2 本（道路から 6.5 m 以上、柱は壁の外）。橋の上と下の歩道に観客。
T6. 街の物（`-SimAppNoStreetFurniture`）: 街灯（壁の外の歩道に 30 m おき）、袋をかぶせた信号、無地の標識、街路樹（低い広葉樹）、ガードパイプ、自転車、バス停の屋根、ベンチ。
T7. 明かり（`-SimAppNoAkari`）: 名前の「明かり」に合わせて、メインストレートと商店街の区間 1 つの上に提灯の列（赤と白と生成り、字は無し）、建物の窓の明かり、街灯の灯具。今は昼の色だけ（C8 の値は 0）。夜に光る形にしておくのは #97 のため。
T8. ピットとパドック（`-SimAppNoPaddockActivity` を新しいコースにも効かせる）: ピットの建物の裏を、広場の駐車場に見せる（青山のパドックの庭の形、トランスポーター、係員の道筋）。
T9. 係員と看板（`-SimAppNoTracksideFurniture`、`-SimAppNoBrakeBoards`）: 角ごとの係員の旗ポストは、壁の切れ目の後ろに小さく。ブレーキの看板は、壁の面に貼る板（100・50 m）。今の青山の距離の看板は外す。
T10. レース前の場面（`-SimAppNoGridShow`）: このコースのグリッド、仮設スタンド、町に合わせたショット。

## 車が届かない所
Akarimachi Street Circuit の当たり判定の壁（`assets/tracks/akarimachi_street.venue.json`。`crates/sim-track/src/venue.rs` と `crates/sim-core/src/venue_wall.rs` が使う）は、右は一周ずっと白線から 2.5 m（高さ 1.13 m）、左は 300〜2923 m が 2.5 m、1 コーナーの逃げ場（130〜300 m）が 15 m、ピットの外（2923 m → 130 m）が 34.5 m です。ほぼ全周が壁に囲まれているので、壁の外に置く物には車が届きません（左の 130 m より前とピットの所だけ、壁の位置を確かめる）。
- 見た目だけの物（柵、タイヤの壁、ガードレール、建物、観客、木）は、当たり判定の壁の外側（白線から見て壁より遠い所）か、壁の無い所では「白線から 40 m 以上、かつ第0段で測った、車が白線から離れたいちばん遠い距離 + 15 m 以上」に置く。
- 当たり判定の壁の表面を飾る（色、幕、タイヤを積んだ形、ガードレールの形）のは、今の壁の面の上なのでよい（青山の `VenueBarrierDress.inl` と同じ）。
- 当たり判定の壁を足す・近づける・高くするのは、走りが変わる（サーキットの作業の T3・T4 のやり直しが要る）ので、このプロンプトではしない。要ると思ったら止まって KJ に聞く。

## いまわかっていること（クラウドの Claude が master `1bda298f` のコードと、サーキットの作業が撮った画 `docs/circuits/2026-12-30/stage3/*.jpg` から出したもの。第0段で確かめる）
- 会場は、青山のために書いたコードが全部のコースで動く。コースによって分けているのは `FTrackGeometry::IsAoyamaRing()`（`TrackMesh.h` 86 行。長さ 4139.087 m で見分ける）の 13 か所だけ。
- `IsAoyamaRing()` で青山だけに出している物（新しいコースには無い）: 旗ポスト・カメラ台・係員の小物・安全の車・コース脇の天幕（`VenueFacilities.cpp` 772〜787 行）、1 コーナー手前の観客席・コース脇の観客・背景の車と天幕・会場の旗（792〜806 行）、芝の土手の観客（810 行）、奥の建物（1038 行）、パドックの係員（1067 行）、パドックの庭（587 行）、ピットの裏の道（197 行）、芝の刈り目（`VenueScene.cpp` 367 行）、奥の林（395 行）、観客の画面 4 基（`RaceVenueStage.cpp` 159 行）、ヘアピンの中の芝（`VenueInfield.inl` 18 行）、レース前の約 25 秒の場面（`RaceGridShow.cpp` 156 行）、実況の角の番号（`RaceAudio.h` 391 行）。
- 判定が無く、青山の距離のまま新しいコースにも出ている物（コースの別の場所に出る）: メインスタンド 2 棟（`VenueFacilities.cpp` 670 行、s 3937 m と 4020 m、t −32 m）、係員の小屋 3 つ（171 行の `Posts`、s 1105・2565・3337 m）、ブレーキの看板（`VenueRoadDetail.cpp` 19〜23 行の `Approaches`、青山の 8 つの角の手前）、旗のパネルと係員（同 167・171 行と 288・290 行。330 m から 260 m おき、3190 m で打ち切り）、遠くの町（同 415 行、青山の s 1057 m から見た方向）、低い木と岩をよける整備の道（`VenueLandscape.inl` 283〜296 行）。林（`AddPlantedLandscape`）と森（`VenueScene.cpp` 290〜353 行）はどのコースにも出る。
- 画（`stage3/akarimachi_street.jpg`）: 壁と縁石はあるが、壁の外はすぐ芝の野原で、町が無い。
- 地面は `VenueScene::Build`（`VenueScene.cpp` 181 行）。道路の点から 14 m の格子（上限 320×320、コースの広がりはおよそ 3.1 km まで）で、道路の近くは道路の高さより 0.86 m 下、33 m から 155 m の間でゆるい起伏（14 ± 10 m ほど）に移り、遠くはさらに大きい起伏になる（209〜228 行）。起伏は 4 m。広がりはおよそ 1.0 × 0.6 km。地面の形はこのままで、町の区域の材質だけを変える見込み。
- 固定カメラは `RaceCameraRig.cpp` 217 行が `akarimachi_street.cameras.json` を読む（UE だけが読む）。青山の置き場所の表（`VenueTracksideSites.h`、`VenueBackdropSites.h`、`VenueSpectatorBanks.h`）は、青山のカメラから道具で出した値で、新しいコースには使えない。
- 角の表は `CornerTable.h` の `CornerTable::Build(Track)`（24 行）が、どのコースでも曲がり方から作る。角の番号、頂点の s、向きが取れる。看板、係員、土手の置き場所はこれから決められる。

## 絶対にしないこと（KJ が言うまで）
- `crates/**`、`assets/**`（コース、当たり判定の壁、路面、ピット、固定カメラ、規則、焼き込み）の変更。
- 青山リングの見た目を変えること（青山の表の値を書き換える、並べ替える、青山の判定を外す、青山の物を動かす）。
- 実在のサーキットの形や建物のまね、実在の会社名・ロゴ、スポンサーの名前。
- ピットの建物・ガレージ・作業員・ピットの路面の表示の変更（ピットの作業員のプロンプトの範囲）。
- 新しい uasset、外の素材、新しいプラグイン。`ue/Content` と `ue/Config/*.ini` の変更。
- このコース以外のコースの表を変えること（共通の下地を作る第1段は除く。そのときも見た目は変えない）。
- push、PR、マージ、配布版の更新。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- `crates/**` か `assets/**` を変えないと形にならない（当たり判定の壁を足したい、固定カメラを動かしたい、など）。何を・なぜ・走りと映り方への影響を書いて待つ。
- 青山の会場のログの行が変わった、または青山の画がばらつきを超えた。
- 重さが C5 を超え、数を減らしても戻らない。
- 共通の下地が master に無く、ほかのコースのセッションが今それを作っている（origin か作業フォルダに、ほかのコースの `venue-` で始まるブランチがあり、まだ master に入っていない）。
- 準備で見つけた、ほかの走っている作業が変えているファイルを変えないと進めない。
- 10 分を超える確認が要る（何を・なぜ・見込みの時間を書いて待つ）。
- 新しい uasset や `ue/Content` の変更が要る。

## 準備（本体のフォルダは何も変えない）
1. `git fetch origin`。origin/master から作業フォルダ `build\wt-venue-akarimachi-YYYYMMDD` とブランチ `venue-akarimachi-YYYYMMDD` を作る（`git worktree add`）。本体のフォルダ（`C:\AI\App_Dev\Racing`）のブランチは切り替えない。
2. 走っているほかの作業を調べる: `git worktree list`、`git branch -a --sort=-committerdate` の上の 30 行、HANDOFF.md の先頭。ほかのセッションが変えているファイルを書き出す（ピットの作業員 `pitcrew-*`、ほかのコースの `venue-*`、時刻と天気、セーフティーカー、描画を軽くする作業など）。
3. 共通の下地が master にあるかを調べる: `ue/Source/RaceSpectator/VenueCourse.h` と `docs/circuit-venues/README.md` があれば、第1段はとばし、README の形に合わせる。無ければ第1段を行う（止まる条件の 4 つ目に当たらないか先に見る）。
4. このプロンプトは `ue/Content` を変えない。もし要るようになったら、`tools/worktree/content_lock.py` の決まりに従う前に止まる。

## 触るファイル
- 新しく作る: `ue/Source/RaceSpectator/VenueCourse.h`（第1段、まだ無ければ）、`VenueCourseAkarimachi.h`（このコースの置き場所の表）、`VenueCourseAkarimachi.inl`（このコースだけの形を作る関数）、`docs/circuit-venues/akarimachi_street/`（棚卸し、設計、報告、画像の一覧）。
- 変える（表を選ぶ・呼び出しを足すだけ。青山の道はそのまま）: `VenueScene.cpp`、`VenueFacilities.cpp`、`VenueLandscape.inl`、`VenueRoadDetail.cpp`、`VenueBarrierDress.inl`、`VenueScreens.cpp`、`VenuePaddockActivity.cpp`、`RaceGridShow.cpp`、`RaceVenueStage.cpp`、`SimAppOptionTable.inl`、`RaceAudioAcoustics.cpp`（町の響きを足すなら）。道具: `tools/check_trackside_sight.py`、`check_trackside_crowd.py`、`check_trackside_sites.py`、`check_spectator_banks.py`、`check_venue_screens.py`（`--track`）と、その試験。
- 触らない: `crates/**`、`assets/**`、`ue/Content/**`、`ue/Config/*.ini`、`PitCrew*`、車、HUD、実況（`RaceAudioSpeech*`）。

## 最初に読むもの
CLAUDE.md（9 節）、AGENTS.md、HANDOFF.md の先頭、`docs/circuits/2026-12-30/03-stage3-report.md`（4 コースの今）、`docs/circuits/2026-12-30/05-stage4-akarimachi.md`（このコースを作ったときの記録）、`docs/venue/notes.md` と `docs/venue/design-contract-2.md`（青山で足した物の記録、重さ、視線の決まり）、`docs/spectator-banks.md`、`docs/course-ground/2026-12-29/notes.md`（地面のつぎはぎの直し）、`docs/circuit-venues/README.md`（あれば）。

## 読む場所（2027-01-01 に origin/master `1bda298f` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む）
- 会場を作る順: `RaceVenueStage.cpp` の `FRaceVenueStage::BuildCircuit`（119 行、frames を読んで `SpawnTrackMesh`）、`BuildVenue`（139 行。`VenueScene.Build` 142 行、`VenueFacilities.Build` 150 行、画面の判定 159 行）、`BuildRoadDetail`（165 行）。
- コースの選び方: `RaceFiles.h` の `Tracks`（14〜20 行）、`Selected()`（23 行）、`TrackFile()`（37 行）、`NamesAnotherCircuit()`（53〜56 行）。
- コースの形: `TrackMesh.h` の `FVenueWall`（30 行）、`VenueWalls`（63 行）、`IsAoyamaRing()`（86 行）。`TrackMesh.cpp` の `FTrackGeometry::Load`（56 行）、`At`（261 行）、`ToUe(s, t, up)`（286 行）、`WallFoot`（292 行）、壁の飾りの読み込み（355〜357 行の `VenueBarrierDress.inl` ほか）。
- 地面と森: `VenueScene.cpp` の `FVenueScene::Build`（181 行。格子 194〜228 行、上限 198 行、芝の面 355〜391 行、刈り目 367 行、林 394 行、奥の林 395 行）、`Height`（131 行）、`AddSightBarrier`（100 行）。`VenueScene.h` の `TerrainStep`（26 行）。`VenueLandscape.inl` の `AddPlantedLandscape`（252 行、土手の判定 270 行、整備の道 283〜296 行）、木の形 `PlantPine`・`PlantBroad`・`PlantColumn`（113・149・183 行）、`PlantRock`（201 行）。`VenueBackdropWoods.inl` の `AddBackdropWoods`（4 行）。`VenueInfield.inl` の `AddHairpinInfield`（16 行）。`VenueGround.h`（芝の材質）。
- 設備: `VenueFacilities.cpp` の `FVenueFacilities::Build`（368 行）、`GantryBrand`（141 行、スタートの門のコース名）、`Posts` と `BuildMarshalPosts`（171・178 行）、ピットの裏の道（197 行）、パドックの庭（587 行）、メインスタンド（667〜700 行、`AddSpectator` の使い方）、判定の所（772・792・810・1038・1067 行）、`Foundation`（296 行）、`Grade`（172 行）。
- 青山の置き場所の表: `VenueTracksideSites.h`（`Rigs` 13 行、`FlagPosts` 29 行、`SightClear` 44 行、`CrowdZones` 56 行、`NearRig`・`NearFlagPost`・`SightCleared`）、`VenueBackdropSites.h`（`Woods` 16 行、`Buildings` 29 行、`Screens` 52 行）、`VenueSpectatorBanks.h`（`Banks` 30 行）。
- 形を作る関数: `VenueTracksideProps.inl`（`BuildCameraPlatforms` 15 行、`BuildMarshalProps` 92 行、`BuildSafetyVehicles` 126 行、`BuildTracksideTents` 169 行）、`VenueFlagPosts.inl`（`LocatePost` 36 行、`BuildFlagPosts` 117 行）、`VenueTracksideCrowd.inl`（`BuildTracksideCrowd` 155 行、`AddStandingPerson` 64 行、`AddSeatedPerson` 22 行）、`VenueBackgroundFill.inl`（`BuildBackgroundFill` 105 行、`ParkedCar` 73 行、`EventTent` 85 行、`BuildVenueFlags` 142 行）、`VenueBackdropBuildings.inl`（`BuildBackdropBuildings` 107 行、売店・トイレ・照明塔・建物 24〜106 行）、`VenueLocalLandmarks.inl`（`ApproachTerrace` 22 行、`FinalExitBoards` 71 行、`MainStandConcourse` 116 行）、`VenueSpectatorBanks.inl`（`BuildSpectatorBanks` 255 行、`BuildBankTurf` 81 行）、`VenueScreens.cpp`（`FVenueScreens::Build` 57 行）、`VenuePaddockActivity.cpp`（`Build` 175 行、青山の道筋 98〜103 行と 147〜150 行）、`VenueBarrierDress.inl`（`DressBanner` 182 行、`DressCatchFences` 218 行、`NearRig` の使い方 232 行、`DressTyreRuns` 323 行、`DressBarrier` 349 行）、`VenueFastRail.inl`（ガードレールの形）、`VenueSponsors.h`（看板の文字の並べ方。名前は使わない）、`VenueLetters.h`（A〜Z の 5×7 の字）。
- 道の飾り: `VenueRoadDetail.cpp` の `Approaches`（19〜23 行）、`CornerAnchor`（26 行）、`SpawnDistantRidges`（110 行）、`SpawnVenueRoadDetail`（158 行、旗のパネル 167〜171 行、係員 288〜290 行、遠くの町 412〜430 行）。
- 動きと人: `VenueMotion.h`（風と揺れ、絵の時刻）、`VenueCrowdAnimation.cpp`、`VenueCrowdMesh.cpp`、`VenueFlagCloth.h`。
- レース前の場面: `RaceGridShow.cpp` の `WantsGridShow`（153〜156 行）と青山のショット（130〜138 行）。
- 場内放送: `RaceVenuePA.cpp` の `Load`（57 行）、`Say`（188 行）、`Dispatch`（314 行）、`tools/ue_build/render_venue_pa.py`、`tools/ue_build/build_race_pa.ps1`。
- 角: `CornerTable.h` の `CornerTable::Build`（24 行）。
- スイッチ: `SimAppOptionTable.inl` の会場の行（140〜189 行。`bNoBackdropWoods`、`bNoBackgroundFill`、`bNoGridShow`、`bNoPaddockActivity`、`bNoRidges`、`bNoSpectatorBanks`、`bNoTracksideCrowd`、`bNoTracksideFurniture`、`bNoVenueFlags`、`bNoVenuePolish`、`bNoVenueScreens`）。
- 道具: `tools/check_trackside_sight.py`（44〜45 行で青山の frames と cameras を決め打ち）、`tools/check_trackside_crowd.py`（32〜33 行）、`tools/check_trackside_sites.py`、`tools/check_spectator_banks.py`、`tools/check_venue_screens.py`、`tools/camera_sight_report.py`、重さは `tools/diagnostics/course_vfx/scenes.py`（場面 31 行、起動 95 行）と `tools/perf/check_budget.py`、上限は `docs/perf/budget.json`。
- このコースのデータ（読むだけ）: `assets/tracks/akarimachi_street.track.json`（中心線と幅）、`.frames.json`（壁の点）、`.venue.json`（当たり判定の壁）、`.pit.json`、`.cameras.json`、`.rules.json`、`docs/circuits/2026-12-30/akarimachi.design.json` と `akarimachi.svg`（設計の平面図）、`docs/circuits/2026-12-30/05-stage4-akarimachi.md`、`ue/Source/RaceSpectator/RaceAudioAcoustics.cpp`。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
CLAUDE.md の「Opus」「Sonnet」は役割の名前。今動いている AI が Opus や Sonnet を呼べないときは、「独立した点検」は、作った本人ではない新しいセッション（または同じ道具の別のモデル）に、設計の文書と差分と画だけを渡して行う。

## 第0段: 今の Akarimachi Street Circuit を撮って数える（何も変えない）
1. 今の master のままビルドし、`-SimAppTrack=akarimachi_street`、GT3 24 台、晴れ、seed 826 で起動する。固定カメラ 14 台の画を、スタートの 20 秒後の同じ絵の時刻で 1 枚ずつ撮る。見下ろし（高さ 120 m、コースを 4 つに分けた区間の真ん中から）を 4 枚。同じものを 2 回撮り、ばらつきを記録する。
2. 青山も同じ条件で、固定視点 4 枚（メインスタンド前、ヘアピン、スイーパー、1 コーナー）と、SIMAPP の会場のログの行を基準にする（2 回撮り）。
3. 映っている物の表: 物の種類、s と t、どこから来たか（関数と行）。とくに上の「判定が無く、青山の距離のまま出ている物」が、このコースのどこに出ているかを画と一緒に書く。
4. 空いた所を数える: 固定視点ごとに、道路より上・地平線より下で、芝と空しか映っていない画素の割合。材質で色分けする QA の表示があればそれで数える。無ければ、道路・壁・物と芝・空を分ける小さい道具を作る（作った道具は `tools/` に入れ、試験を 1 つ）。割合の大きい視点の順に並べる。
5. 車が白線から離れたいちばん遠い距離: サーキットの作業のログ（`target\circuits-20261230\` と `target\circuits-20270101\` の T3・T4・相性の走行の CSV）が残っていれば、そこから読む（走らせない）。無ければ、GT3 24 台 2 周の短い走行を保存と復元の途中から 1 回（見込み 3 分）。
6. 重さの基準: 上の測り方で S1・S2 を 1 回ずつ。
7. `docs/circuit-venues/akarimachi_street/00-inventory.md` に書く。ここで止まる（「止まらずに最後まで」なら次へ）。

## 第1段: 4 コース共通の下地（master に無いときだけ。5 コースとも見た目を変えない）
目的: 青山の置き場所は、今はコードの中の表（アーク長 s と横の t）と `IsAoyamaRing()` の判定 13 か所で決まっている。これを「コースごとの表」を選ぶ形にする。このコースの物は、第3段からこの形の上に足す。ほかのコースのプロンプトも同じ形を使う。
1. `VenueCourse.h` を作る: `VenueCourse::Id()`（`RaceFiles::Selected().Id`）、`FCourseSites`（表の集まり。固定カメラの台、旗ポスト、視線をあける区間、コース脇の観客の区間、奥の林、奥の建物、画面、芝の土手、メインスタンド、係員の小屋、ブレーキの看板、旗のパネルの範囲、整備の道、刈り目、パドックの庭と係員の道筋、レース前の場面のショット）、`VenueCourse::Sites()`（今のコースの表）、`VenueCourse::NightLight()`（今は 0）、`VenueCourse::Legacy()`（`-SimAppLegacyVenue`）。
2. 青山の表は、今の constexpr の表（`VenueTracksideSites.h`、`VenueBackdropSites.h`、`VenueSpectatorBanks.h`、`VenueFacilities.cpp` の `Posts` とメインスタンドの 2 つの s、`VenueRoadDetail.cpp` の `Approaches` と旗のパネルの範囲、`RaceGridShow.cpp` のショット、`VenuePaddockActivity.cpp` の道筋）を指すだけにする。値を打ち直さない、並べ替えない。`IsAoyamaRing()` の判定は残す（青山はこれまでどおりの道を通る）。
3. 新しい 4 コースの表は、はじめは「今そのコースで実際に出ている物」と同じ値にする（メインスタンドは 3937 m と 4020 m、係員の小屋は 1105・2565・3337 m、ブレーキの看板と旗のパネルも今のまま、判定で出ていない物は空）。これで第1段では、どのコースの見た目も変わらない。各コースのプロンプトは、自分のコースの表だけを書き換える。
4. 判定の付いた物（旗ポスト、カメラ台、観客、背景の車と天幕、旗、土手、奥の林と建物、画面、パドックの庭と係員、刈り目、中の芝、レース前の場面）は、「青山か、このコースの表に項目がある」ときに作る形にする。
5. 道具に `--track <id>`（既定 `aoyama_ring`）を足し、そのコースの frames・cameras と表を読む。青山での出力は前と 1 字も違わない。関わる道具の試験（`tools/test_*.py`）。
6. 確かめる: UE のビルド、`run_checks.py --level quick --changed`、5 コースの SIMAPP の会場のログの行が第0段と同じ（5 コースとも 1 字も違わない。4 コースは起動 1 回ずつ、画は撮らない）、青山の 4 枚がばらつきの中。
7. `docs/circuit-venues/README.md` に、表の形、足し方、スイッチの決まり、車が届かない所の決まり、重さの測り方、このコースのプロンプトの名前を書く（あとのコースのプロンプトが読む）。第1段だけのコミットにする（別に master へ入れられるように）。

## 第2段: 置き場所の設計と独立した点検（形はまだ作らない）
1. 下の品目（Akarimachi Street Circuit の品目の既定）ごとに、置き場所（s、t、大きさ、向き、段の数、人の数）を、このコースの形から決める: 壁（frames の `VenueWalls`）、ピット（`akarimachi_street.pit.json`）、固定カメラ、角（`CornerTable::Build` の番号と頂点の s）、地面の高さ（`FVenueScene::Height`）、車が届かない所。
2. 視線: `check_trackside_sight.py --track akarimachi_street` で、置く物が固定カメラから車への線をふさがないこと。ふさぐ所は、あける区間（`FSightClear` と同じ形）にするか、物をずらす。
3. 見下ろしの平面図（SVG）に全部の品目を色分けして描き、第0段で空いた所の多かった視点に何が映るかの表（空いた所の割合の見込み 前 → 後）。
4. 品目ごとの三角形の数の見込みと、青山で似た物にかかった重さ（`docs/venue/notes.md` の性能の節）から、重さの見込みを出す。C5 を超える見込みなら、ここで数を減らした案にする。
5. `docs/circuit-venues/akarimachi_street/DESIGN-CONTRACT.md`（置き場所の表、スイッチの名前、合格の値、変えない物）。
6. 独立した点検（作った本人ではない者）: 実在のサーキットに似ていないか、実在の名前・ロゴ・スポンサーが無いか、視線、車が届かない所、重さの見込み、決定性、レースの計算に届く物が無いか。指摘を直して再点検。

## 第3段: 大きい物と地面
T3（町の地面。町の区域を決める）→ T1（建物。置くたびに視線の検査）→ T2 → T4 → T5 → T6 → T7 の形 → T9 の形。建物は数が多いので、同じ形の部品を 1 つの束にまとめ、遠い建物は簡単な箱にする。建物の影の重さを見て、遠い建物は影を落とさない。
どの品目も: 1 品目 1 コミットとスイッチ。置いたら、その物が映る固定視点と見下ろしだけを撮る（前後を並べる）。SIMAPP のログに品目ごとの数の行を 1 行足す。視線の検査。段の終わりに重さを 1 回（C5）。

## 第4段: 人と動くもの
歩道、橋、建物のバルコニーと窓の人（`AddStandingPerson`。窓の人は上半身だけの簡単な形でよい）、T4 のスタンドの人、T9 の係員、会場の旗（街灯に付ける細い旗）、観客の画面 1 基（メインストレートの建物の壁に）、T8 のパドックの係員、T10 のレース前の場面。
どの品目も: 人の形、姿勢、密度、動きは青山の仕組みをそのまま使う（`VenueTracksideCrowd.inl`、`VenueSpectatorBanks.inl`、`VenueCrowdAnimation.cpp`、`VenueFlagCloth.h`、`VenueMotion.h`）。新しい動きの仕組みは作らない。リプレイで巻き戻して、同じ絵の時刻で同じ絵になることを 1 か所で確かめる。段の終わりに重さを 1 回（C5）。

## 第5段: 音
- 場内放送にこのコースの名前を入れる: 今は、青山の名前の入った 8 通りを、ほかのコースでは使わない（`RaceFiles::NamesAnotherCircuit`）。このコースの名前の入った文を、青山の 8 通りと同じ場面（歓迎、スタート前、残り周回、最終周、チェッカーなど）に 8 通り足す。英語の声と日本語の字幕は今の仕組み（`render_venue_pa.py`、`build_race_pa.ps1`、`render_race_speech.py` の BANNED の点検）。作った声の一覧と wav の場所を報告に書き、KJ があとで聞けるようにする。
- 町の響き: 両側に建物がある区間で、車の音の反響を少し強くする（`RaceAudioAcoustics.cpp` の今の反響の値を、その区間だけ。既定は青山のメインスタンド前の反響と同じくらい。強さは KJ が聞いて決める）。今の仕組みで足せるときだけ。足せないなら、足す案と触るファイルを報告に書いて、足さない。
- 音を足したら、その場面だけを短く再生して、SIMAPP の音のログ（場内放送の cue と Said）で確かめる。フルレースは走らせない。

## 第6段: 重さ、Shipping、まとめ
1. 差分の全部（`git diff --stat origin/master...HEAD`）を見て、確かめていない所が無いかを見る。
2. 重さ（C5）。Shipping でパッケージを作り（`tools/ue_build/package_app.ps1`）、Shipping の起動で固定視点を数枚と見下ろし 4 枚。表は C++ の中なので、配布物に足すファイルは無いはず（足したなら `tools/ue_build/distribution.json` を見る）。
3. 第0段の画と、仕上がりの画を並べた一覧と、空いた所の割合 前 → 後、重さ 前 → 後を `docs/circuit-venues/akarimachi_street/REPORT.md` に書く。
4. まだしていない長い確認（`visual-all`、`run_checks.py --level merge`、5 コースの全部の場面）を、見込みの時間つきで書いて KJ の「はい」を待つ。「はい」なら 1 回だけ走らせる。
5. HANDOFF.md の先頭に、このブランチの状態を数行で書く。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 前後の画（固定視点と見下ろし）、品目ごとの数、空いた所の割合 前 → 後、重さ（GPU 平均と p95、VRAM）前 → 後と合否。
- 走らせた確認と時間、走らせなかった確認と理由。UE のビルドと起動の回数と時間。
- 気づいたが直していないこと（ほかの作業の範囲のもの）。
```

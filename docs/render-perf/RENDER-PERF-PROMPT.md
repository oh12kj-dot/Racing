# 描画を軽くするプロンプト（計算の仕方と描画の仕組み）

2026-12-30 作成。KJ の依頼「描画を軽くするためのプロンプトをお願い。計算方法や、描画の仕組みの改善できる？」を受けて書いた。Claude Code、Codex、ほかの AI のどれに貼ってもよい 1 つの文書。KJPC の Racing のフォルダで、下の「プロンプト」の節を貼る。プロンプトは自分でこのブランチ（`render-perf-prompt-2026-12-30`）を取りに行く。

## これは何か
観戦アプリの GPU の時間とビデオメモリは、いくつかの場面で `docs/perf/budget.json` の上限をわずかに超えたまま（市販車 S2 と雨 S4 の GPU 平均、S2 と F1 の S3 のビデオメモリ）。前の軽量化（2026-12-24 の調査 #80 と適用、2026-12-26 の整理と軽量化 #88）は、雲の影・半透明の光の格子・小窓と、ビデオメモリ・起動・パッケージを減らしたが、**#88 は GPU の時間にはほとんど手を付けていない**（fps は前後で同じ）。このプロンプトは、絵と結果を変えずに、1 コマごとの計算（CPU）と描画の仕組み（GPU）の両方から重さを下げる。

1. 第0段: 今の master で測り直し、どこに時間とメモリを使っているかを場面ごと・描画の段ごとに出す（コードは変えない）。→ 止まる
2. 第1段: 測る道具（QA だけ。描く物の目録と、1 コマの CPU の内訳）。絵も結果も変わらない。→ 止まる
3. 第2段: 計算の仕方を直す（毎コマ作り直している形、動かない部品の動かし直し、材料の値の毎コマの書き込み、計算のスレッドの優先度など）。絵は 1 画素も変えない。→ 止まる
4. 第3段: 描画の仕組みを直す（動かない会場を「動く物」として描いている所、毎コマ集め直す形、レイトレーシングと影に入れる物の選び方、描く物の数）。絵は基準どうしの揺れの中。→ 止まる
5. 第4段: 絵がわずかに変わりうる案（Lumen の光の計算、雨の光のぼかし、焼いた会場の形など）を、スイッチの裏で測って画像を残す。既定にはしない。→ 止まる
6. 第5段: まとめの測定、上限の見直し（下げるだけ）、報告。→ 止まる

KJ が「止まらずに最後まで」と言ったら、段の終わりでは止まらず第5段の報告まで続ける（KJ 2026-12-29）。安全と失敗の止まる条件（ダイジェストが変わった、測った値が外れた、10 分を超える確認、ほかの作業とぶつかる）では止まる。push もマージもしない（KJ が言うまで）。

## 今のコードで分かったこと（2026-12-30 に origin/master `25b5b9f4` を読んだ。KJPC では動かしていない）
- **重さの上限と今の値**: 上限は 2026-12-27 の測定（`aeec4c1d`）から作った「今より悪くしない」値（S1 GPU 平均 12.6 ms、S2 14.0、S3 11.4、S4 14.0、S5 16.3、ビデオメモリ 3,653〜4,177 MB）。その後に F1 の 11 チーム、地面の直し（2026-12-30 に既定）などが入り、記録では S2 の GPU 平均 14.01〜14.02 ms、S4 14.10〜14.25 ms（上限 14.0）、S2 のビデオメモリ 4,283 MB（上限 4,177）、S3 3,870 MB（上限 3,685、KJ が受け入れた）。どれも 1 回ずつの値で、master の今の値は測り直していない。
- **GPU がフレームを決めている**（#88 の第4段: どの場面でも GPU が 96〜100 % のコマ）。CPU を軽くしても fps はほとんど変わらないが、ゲームの p95 とひっかかりには効く。
- **GPU の内訳**（#88、2026-12-26、S1 GT3 / S2 市販車、ProfileGPU 5 コマ）: 影 2.67 / 4.00 ms、光の計算 2.13 / 2.61（うち反射 0.96 / 1.32）、後処理 1.94 / 2.00（うち TSR 1.65 / 1.72）、不透明の描画 1.37 / 1.57、動きの速さの描画（Velocities）0.45 / 0.80、小窓と場面の外 約 1.1 / 約 2.7。別の列で動く Lumen の計算は入っていない（前の調査で間接光 4.6 ms）。影の中身は「Nanite でない物の描画が大半」。描画の回数は S1 で 1,750、S2 で 1,277。
- **機能を 1 つずつ切ったときの差**（前の調査）: レイトレーシング −4.3 ms、間接光 −3.2、コースと施設を反射から外す −2.4、小窓 −1.0、コース脇の設備 −0.7。会場の改修で GPU が +2.36 ms 増えた原因は、今も分かっていない（影・VSM・観客のレイトレーシングは否定済み、土手の差は約 0.6 ms）。
- **ビデオメモリの内訳**（#88、S1）: Lumen 689 MB、影の地図 512 + 85、レイトレーシングの形 318（F1 の 24 台で 409 MB になり、置き場を 512 MB に広げた）、頂点と番号 221 + 62、TSR の履歴 193、画像 28。Nanite の置き場は #88 で 512 → 128 MB にした。
- **会場の大半は、実行時にコードで作る形（`UProceduralMeshComponent`、以下 PMC）**: コース（`TrackMesh.cpp`）、地面（`VenueScene.cpp`、`VenueLandscape.inl`）、奥の林と建物（`VenueBackdropWoods.inl`、`VenueBackdropBuildings.inl`）、施設（`VenueFacilities.cpp`）、路面の細部（`VenueRoadDetail.cpp`）、画面（`VenueScreens.cpp`）、市販車とフォーミュラの部品、ピットの作業員。ソースの中で PMC は 112 か所に出てくる。PMC は UE の中で「毎コマ集め直す形」（dynamic relevance）として描かれ、影の地図・反射・小窓のそれぞれの見え方ごとに集め直される。描く命令の使い回し（cached mesh draw commands）も、同じ形をまとめて描く仕組み（auto instancing）も効かない。Nanite にも、Lumen の表面の記録（カード）にもならない。
- **動かない物も「動く物」のまま**: コードの中で `SetMobility` は `Movable` の 8 か所だけで、`Static` にしている所は無い。実行時に作った部品は既定の動き方のままで、動かない会場が「動きの速さの描画」と、影の地図の「毎コマ描き直す側」に入っている見込み（第0段で数えて確かめる）。
- **観客**は独自の描き方（`VenueCrowdMesh.cpp`）で、毎コマ集め直し（dynamic relevance）、動きの速さを描き、レイトレーシングにも毎コマ入る。姿勢の計算は 20 Hz の格子と 60 m の区画で減らした（`-SimAppNoCrowdThrottle`、`-SimAppNoCrowdSplit`）。
- **毎コマ形を作り直す物**: 土ぼこり（`RaceDust.cpp:143`、影なし、レイトレーシングの指定なし）、濡れた路面の表示（`RaceWetVisuals.cpp:87`）、煙（`CourseSmoke.cpp`、区画ごとに作り直し・消し）。`r.RayTracing.Geometry.ProceduralMeshes` が効いているので、レイトレーシングに入る PMC は形を変えるたびにレイトレーシングの形も作り直す（煙・ブレーキの煙・濡れ・衝突の効果はレイトレーシングから外してある。土ぼこりは外していない）。
- **描画の設定**（`ue/Config/DefaultEngine.ini`）: Lumen（ハードウェアのレイトレーシング、`r.Lumen.HardwareRayTracing.LightingMode=2`、当たった所で材料と直接光を計算する重い方式）、反射も Lumen、影は VSM、Nanite あり（GT3 の車体は見た目のために切ってある）、TSR、1080p は 100 % の解像度。PMC にはカードが無いので、方式 2 をやめると会場の反射が暗くなる見込み（第4段で測る）。
- **雨**（`RaceRainAppearance.h` の `SetTrailFix`）: 雨のときだけ Lumen の光のぼかしを 8 回にし、地面の直し（既定）では履歴も残す。S4 が上限を超えている理由の候補。
- **1 コマの CPU**: `ARaceSpectatorGameMode::Tick` に区間の時計がある（`FRaceFrameRow` の Scan・Parts・Director・Effects・Audio・HUD、`-SimAppTimingReport`）。GT3 の部品は 1 つずつ動かしている（`RaceField.cpp` の `MoveCarParts`、同じコマなら飛ばす）。レースの計算（`SimWorker.cpp`）は通常の優先度で、観戦では止まらずに最後まで先に計算する（1 コア分をずっと使う）。小窓は 1 秒 20 回、影なしで写す。
- **測る道具はもうある**: `tools/diagnostics/course_vfx/scenes.py timing`（S1〜S5、前と後を交互に、1 回は待ち 10 秒＋測定 45 秒）、`summary`、`tools/perf/check_budget.py`、`tools/perf/startup.py`、固定カメラの画像の組 `tools/diagnostics/visual_check/`、`tools/check/run_checks.py`。

## 前の軽量化でやったこと（同じことをくり返さない）
- 済み（master に入っている）: 雲の影の地図の範囲（150 → 37.5 km）、半透明用の間接光の格子（64 px）、P キーの小窓を軽く、`.pdb` を配布から外す（2026-12-24）。Nanite の置き場 512 → 128 MB、レースの計算を会場作りと同時に始める、使わないプラグインを外す（2026-12-27）。観客の姿勢の 20 Hz と区画分け（2026-12-23）。
- 試して外した・採らなかった（同じやり方ではやらない）: シェーダーの事前準備（効果が出なかった）、TSR の履歴を 100 %（細い線がぼけた）、反射を半分の解像度（濡れた路面と車体がぼけた）、影の細かさを 1 段落とす（影の縁がぼけた）、レイトレーシングを切る、遠い森と町を反射から外す、小窓を 1 秒 10 回（かくつく）、画像の圧縮とミップ（28 MB しか使っていない）。
- #88 が「次にやるならこれ」と書いた案: コース本体を区画に分ける（G2、GPU −0.5 ms の見込み）。このプロンプトの第3段に入れた。

## KJ が変えられる既定の値（プロンプトの「既定の値」の節が正本）
1. 目標: S1〜S5 の GPU 平均・p95・ビデオメモリを、今の上限の中に入れる。そのうえで、S2 と S4 の GPU 平均に 0.5 ms 以上の余りを作る（あとで描く物を足すため）。
2. 第2段と第3段は「絵を変えない」。第4段の絵がわずかに変わる案は、測って画像を残すだけで既定にしない（KJ が画像を見て選ぶ）。
3. レースの結果（ダイジェスト）は 1 ビットも変えない。`crates/` は変えない。
4. 案ごとに 1 コミットと戻すスイッチ（`-SimAppNo…`、登録表の「前に戻す」）。
5. 画質の設定（解像度、画面の設定の項目、表示の既定）は変えない。
6. 上限（`budget.json`）は緩めない。速くなった所だけ下げる（KJ の言葉を待たずに下げてよい。上げるのは KJ の言葉のあと）。

## ほかの作業と、いつ貼るか（2026-12-30 時点）
- KJPC で動いている: ドライバーの姿 #99、能力の個性 #105、サーキット #108。
- **貼るのは、サーキット #108 とドライバーの姿 #99 が master に入ってからがよい**。理由は 2 つ。サーキットの第3段は `TrackMesh.cpp`、`Venue*`、`VenueFacilities.cpp`、`RaceField.cpp` を変え、このプロンプトの第3段と同じファイルになる。ドライバーの姿は車の中の形と `SimWorker.cpp` を変える。先に測ると、入ったあとの重さとずれる。
- 今すぐ貼ってもよいが、そのときは第0段を読むだけで進め、ほかのセッションが UE のビルドや重い処理をしている間は測らずに待つ。第2段・第3段は、ほかの作業が変えているファイルに触れる案を後に回す（プロンプトが自分で調べる）。
- 能力の個性 #105 は Rust と構成の画面が中心で、ぶつかるのは起動オプションの登録表の行くらい。並べてよいが、その cargo のビルド中は測らない。
- まだ貼っていないセーフティカー #95、天気と時刻 #97 とは、第3段（会場と雨の描き方）を同時にしない。

## KJPC で確かめるとき KJ ができること
- 10 分を超える測定（最初の基準の画像、最後の通しの測定）を止まらずに走らせたいときは、貼るときに「10 分を超える確認は 40 分まで聞かずに走らせてよい」のように時間を書いて足す。書かなければ、その前で止まって見込みの時間を書いて聞く。
- 第4段の画像（絵がわずかに変わる案）を見て、入れたいものを選ぶ。
- 既定の値を変えたいときは、プロンプトの後ろに一言足して貼る（例「雨の場面を先に」「絵が少し変わってもよい」）。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE、`ue/Source/RaceSpectator`）を、絵とレースの結果を変えずに軽くしてください。1 コマごとの計算の仕方（CPU）と、描画の仕組み（GPU）の両方を見直します。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2026-12-30 の master `25b5b9f4` を読んで書いた。地面の直し、F1 の 11 チーム、予選 #103、作戦 #94 が入っている）。KJ の依頼は次のとおりです（2026-12-30）。
- 「描画を軽くするためのプロンプトをお願い。計算方法や、描画の仕組みの改善できる？」
目標の大きさ、案の順番、絵が変わる案をどう扱うかは決まっていません。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進めてください。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 今の master で測り直し、時間とメモリの使い道を場面ごと・段ごとに出し、案の表を作る（コードは変えない）。→ 止まる
- 第1段: 測る道具（QA の部品だけ）。→ 止まる
- 第2段: 計算の仕方を直す（絵は 1 画素も変えない）。→ 止まる
- 第3段: 描画の仕組みを直す（絵は基準どうしの揺れの中）。→ 止まる
- 第4段: 絵がわずかに変わりうる案を、スイッチの裏で測って画像を残す（既定にしない）。→ 止まる
- 第5段: まとめの測定と報告。→ 止まる
KJ が「止まらずに最後まで」と言ったら、段の終わりでは止まらず、第5段の報告まで続けます（KJ 2026-12-29）。数と画像は各段の報告に残し、KJ があとで見ます。下の「止まる条件」に当たったときは、そこで止まります。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（`crates/`、音、車の形、触っていない会場の物）は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。UE の C++ → ビルドと `py -X utf8 tools/check/run_checks.py --level quick --changed`。`SimWorker.cpp` かレースの記録の読み方に触れたら SIMAPP のダイジェストを触れた場面だけ（`py -I tools/diagnostics/course_vfx/scenes.py digest PKG OUT --cases S1`）。`crates/` は変えないので、製品プリセットのダイジェスト 7 種と Rust の試験は走らせない。速さは、案が効く場面だけを前と後で交互に（下の 5）。画像は、案が描き方を変えた場面の固定カメラだけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（S1〜S5 の通しの測定、`check_budget.py` の全部、基準の画像の組を撮り直す、visual-all、`--level merge` の全部、フルレース）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。KJ がプロンプトに時間を書いて許したとき（例「40 分まで聞かずに」）は、その時間の中なら聞かずに走らせ、使った時間を報告に書く。
4. 短い場面で確かめる: 速さは 1 回 45 秒の測定（scenes.py timing の今の形）。レースを頭から最後まで走らせない。途中の場面を見たいときは docs/snapshot/README.md の保存と復元を使う。
5. 速さの比べ方: `py -I tools/diagnostics/course_vfx/scenes.py timing OUT --a PKG_A --b PKG_B --cases <効く場面> --reps 2`（交互に 2 回ずつ。1 場面で約 5 分の見込み。自分の最初の回の時間で見込みを直す）。同じパッケージでスイッチだけを変えるときは `--xb "-SimAppNo…"` を使い、ビルドを 2 つ作らない。合格: 狙った数（GPU 平均、ゲームの p95 など）で、B の 2 回がどちらも A の 2 回のどちらよりも良く、平均の差が 0.10 ms 以上（ビデオメモリは 20 MB 以上）。ほかの数が上限の余白（GPU 平均 +2 %、GPU p95 +3 %、ゲーム p95 +15 %、ビデオメモリ +2 %、33 ms 超のコマが増えない）を超えて悪くならない。差が揺れより小さい案は「効果が分からない」として入れない。
6. ログを詳しく残す: 走らせた回ごとに target\render-perf-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、パッケージ、スイッチ、ログ、CSV（1 コマごとの GPU、ゲーム、描画の時間、CPU の区間）、ProfileGPU の出力を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
7. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
8. 重い確認を並べない: ほかのセッションが KJPC で UE のビルド・クック・パッケージ、cargo のビルド、ffmpeg、シェーダーの作成などをしている間は、速さを測らない（数字が使えなくなる）。測る前と後に、ほかの重いプロセス（UnrealEditor、UnrealBuildTool、ShaderCompileWorker、cl.exe、link.exe、cargo、rustc、ffmpeg、python の重い処理）と CPU の使用率を記録し、他のプロセスが 1 コア分を超えて使っていた回は捨てて測り直す。待つ間は、測らずにできる作業（読む、書く、ビルド）を進める。同じ確認を 2 回走らせない。
9. ゲートは緩めない: SIMAPP のダイジェスト（S1〜S4）、製品プリセット 7 種、ネイティブと WASM の一致、固定カメラの画像の基準、`budget.json` の上限を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
10. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。
11. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）、捨てた回とその理由を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. 目標: S1〜S5 の GPU 平均・GPU p95・ゲーム p95・ビデオメモリを、今の `docs/perf/budget.json` の上限の中に入れる。そのうえで、S2 と S4 の GPU 平均に 0.5 ms 以上の余りを作る。届かなくても、合格した案は残し、どこまで来たかを書く。
2. 絵: 第2段は 1 画素も変えない（同じ種・同じカメラ・同じコマで、画像が基準と同じか、基準どうしの揺れの中）。第3段は、固定カメラの画像の組（`tools/diagnostics/visual_check/`）の基準どうしの揺れの中。第4段で絵が揺れの外に出る案は、既定にせずスイッチの裏に置き、前と後の画像（縮小版）を docs に残して KJ が選ぶ。
3. 結果: `crates/` を変えない。レースの結果は 1 ビットも変えない。UE からの読み方（`SimWorker.cpp`、`FSimFrame`）を変えたら S1 のダイジェストを確かめる。
4. スイッチ: 案ごとに 1 コミットと、前の描き方に戻す起動オプション（`-SimAppNo<案の名前>`、`SimAppOptionTable.inl` の「前に戻す」、入れた日と消してよい条件を書く。docs/simapp-options.md に 1 行）。案をまとめて切る 1 つのスイッチ（`-SimAppLegacyRender`）も足し、比べるときに使う。
5. 画質の設定は変えない: 解像度、`r.ScreenPercentage` の決め方、表示の既定、設定の画面の項目、雨・煙・観客・木の揺れなどの見える効果。効果を消して軽くする案は採らない（第4段の案にもしない）。
6. 上限: `budget.json` は緩めない。合格して速くなった所は、第5段の測定の値と余白で下げる。上げるのは KJ の言葉のあと。
7. 計算のスレッド: レースの計算は結果に関わらないので、優先度や先に計算する量（観戦で今どれだけ先まで計算するか）を変えてよい。ただし、レースが始まるまでの時間（`startup` の上限）と、途中から再開・巻き戻し・リプレイの動きを悪くしない。
8. 素材: `ue\Content` の今ある物は上書きしない。焼いた形を足すなど素材が要る案は、写しで作るか、第4段の設計（見込みと手順）だけにする。

## 言葉の意味
- 場面: `scenes.py` の S1（GT3 の自動中継、リプレイあり）、S2（市販車）、S3（フォーミュラ）、S4（小雨）、S5（運転席）。1920×1080、画面に出さない描画。
- PMC: 実行時にコードで作る形（`UProceduralMeshComponent`）。
- 毎コマ集め直す形（dynamic relevance）: UE が見え方ごと（主画面、影の地図、反射、小窓）に毎コマ集め直して描く形。描く命令の使い回しと、同じ形をまとめて描く仕組みが効かない。
- 動き方（Mobility）: Static、Stationary、Movable。Movable の物は動きの速さの描画と、影の地図の毎コマ描き直す側に入りうる。
- 揺れ: 同じパッケージ・同じ設定で 2 回測ったときの差、同じ基準を 2 回撮ったときの差。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1 を変えること・走らせること。製品の既定の画質と表示を変えること。
- `crates/` を変えること。レースの結果を変えること。
- `docs/perf/budget.json` の上限を上げること。ゲートを省くこと・緩めること。速さの合格の値を測ったあとで変えること。
- 見える効果（雨、水しぶき、煙、ほこり、観客、木の揺れ、反射、影、小窓、解像度）を消したり減らしたりして軽くすること。前の軽量化で外した案（シェーダーの事前準備、TSR の履歴 100 %、反射を半分の解像度、影の細かさを 1 段落とす、レイトレーシングを切る、遠い森と町を反射から外す、小窓を 1 秒 10 回）を同じやり方でくり返すこと。
- 新しいプラグイン、外のライブラリ、新しい crate を足すこと。エンジンのファイルや Windows・GPU のドライバの設定を変えること。
- `ue\Content` の今ある物の上書き（要るときは写しで作り、`py -I tools\worktree\content_lock.py take` の手順に従う）。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4 で、まだ master に入っていない作業が、これから触るファイルを変えている。とくに:
  - サーキット（circuits-*、#108）の第3段が走っているか master に入っていなければ、`TrackMesh.*`、`Venue*.*`、`VenueFacilities.cpp`、`RaceField.cpp`、`RaceStartup.cpp`、`CourseLook.h` に触る案を後に回し、ほかの案を先に進める。後に回した案しか残らなくなったら止まる。
  - ドライバーの姿（driver-*、#99）が走っていれば、車の中の形（`DriverPlayback.h`、`GT3Cockpit.*`、`RoadCarGrid.*`、`FormulaGrid.*` の運転手の部分）と `SimWorker.cpp` に触る案を後に回す。
  - セーフティカー（safety-car-*、#95）か天気と時刻（weather-time-*、#97）が走っていれば、雨と空と会場の描き方（`RaceRainAppearance.h`、`ClearSkyAppearance.h`、`RaceWetVisuals.*`、`VenueMotion.h`）に触る案を後に回す。
  - ほかのブランチの変更が入ると重さが変わるので、master が進んだら、次の測定の前に取り込み、基準を測り直す（触った場面だけ）。
- ダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第2段の案で、画像が基準と同じにならない（揺れの外）。第3段の案で、2 回直しても画像が揺れの中に入らない（その案は外し、記録して次へ進む。3 案続けて外れたら止まる）。
- 10 分を超える確認（KJ が時間を書いて許した範囲を除く）。
- 30 分待っても、ほかのセッションの重い処理で静かに測れず、測らずにできる作業が残っていない。
- 上限を緩めたくなったとき。
- 第0〜4段の終わり（KJ が「止まらずに最後まで」と言ったときは、ここでは止まらない）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち `ue/Source`、`ue/Config`、`tools/diagnostics`、`tools/perf` のものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。サーキット #108、ドライバーの姿 #99、能力の個性 #105、セーフティカー #95、天気と時刻 #97、ピットの作業員 #104 が master に入ったかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE や cargo を動かしているほかのセッションがあるかも書く（測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name render-perf -Branch render-perf-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin render-perf-prompt-2026-12-30` と `git checkout origin/render-perf-prompt-2026-12-30 -- docs/render-perf/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\render-perf-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\render-perf\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節、ビルドの再利用）、AGENTS.md、HANDOFF.md、docs/ue-architecture.md（部品の地図と毎コマの順番）、docs/worktrees.md、docs/simapp-options.md と `SimAppOptionTable.inl`。
2. 前の軽量化: docs/optimize/2026-12-26/ の REPORT.md、04-where-time-goes.md、05-candidates.md、DESIGN-CONTRACT.md。docs/perf/2026-12-24/apply-check.md。前の調査 `docs/perf/2026-12-23/01-where-time-goes.md` と `02-candidates.md`（コミット `f13a54d9`。GitHub には無く、KJPC の手元のブランチ `perf-study-20261223` にあれば `git show` で読む。無ければ docs/optimize の 04・05 の引用で足りる）。docs/perf/budget.json と tools/perf/check_budget.py。docs/race-spectator-frame-pacing.md。
3. 最近の重さの記録: docs/course-ground/2026-12-29/02-sparse.md の「重さの余りが無い」、notes.md の重さの節。HANDOFF.md の F1 の節（ビデオメモリ）と会場の改修の節（GPU +2.36 ms、観客の姿勢）。docs/venue/notes.md。
4. 測る道具: tools/diagnostics/course_vfx/scenes.py、bench.py、metrics.py。tools/diagnostics/visual_check/（visual_check.py、compare_images.py、shots.json、app_checks.py）。tools/perf/startup.py。tools/check/run_checks.py（speed、visual-quick、budget-form）。`RaceReports.h` の `FRaceFrameRow` と `-SimAppTimingReport`。
5. 毎コマの CPU: `RaceSpectatorGameMode.cpp` の `Tick`、`RaceField.cpp`（`ApplyPlayback`、`MoveCarParts`、`UpdateEffects`）、`RoadCarGrid.cpp`、`FormulaGrid.cpp`、`GT3Cockpit.cpp`、`PitCrewPlayback.cpp`、`VenueCrowdAnimation.cpp`、`VenueFacilities.cpp` の `UpdateCrowd`、`VenuePaddockActivity.cpp`、`RaceDust.cpp`、`RaceWetVisuals.cpp`、`CourseSmoke.cpp`、`BrakeLockSmoke.cpp`、`RaceImpactFx.cpp`、`RaceHud*.cpp`、`RaceHudDesk.cpp`、`HudDesk.UpdateVenueScreens`、`RacePipWindow.cpp`、`RaceBattlePip.cpp`、`SimWorker.cpp`。
6. 描画の仕組み: `ue/Config/DefaultEngine.ini`、`TrackMesh.cpp`、`VenueScene.cpp`、`VenueLandscape.inl`、`VenueBackdropWoods.inl`、`VenueBackdropBuildings.inl`、`VenueFacilities.cpp`、`VenueRoadDetail.cpp`、`VenueScreens.cpp`、`VenueCrowdMesh.cpp`、`RaceSurfaceEffects.cpp`、`RaceRainAppearance.h`、`ClearSkyAppearance.h`、`SmallView.h`、`RaceGarageRoom.cpp`（ガレージだけの VSM の設定）。

## 読む場所（2026-12-31 に origin/master `5cbd5b10` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む。パスは `ue/Source/RaceSpectator/` から）
- 毎コマの順番と区間の時計: `RaceSpectatorGameMode.cpp` 149 行 `ARaceSpectatorGameMode::Tick`（192 行 `FRaceFrameTimer`、199 行 Scan、210 行 Parts、221 行 Effects の印）。区間の型は `RaceReports.h` 5 行 `FRaceFrameRow`（12 行に Scan・Parts・Director・Effects・Audio・HUD）。起動オプションは `SimAppOptionTable.inl` 270 行 `SimAppTimingReport=`。
- 車の部品（K2、K7）: `RaceField.cpp` 489 行 `FRaceField::UpdateEffects`、539 行 `ApplyPlayback`、651 行 `MoveCarParts`。
- 毎コマ形を作り直す物（K1、R4）: 土ぼこり `RaceDust.cpp` 129 行 `ReorientBillboards`（143 行 `UpdateMeshSection_LinearColor`）、190 行 `FRaceDust::Update`（218 行 `CreateMeshSection_LinearColor`）。濡れた路面 `RaceWetVisuals.cpp` 84 行 `Draw`（87 行）。煙 `CourseSmoke.cpp` 454 行（消す）と 479 行（作り直す）。PMC を作る所は 30 行・84 行・179 行など（下の一覧）。
- PMC を作る所（`NewObject<UProceduralMeshComponent>` の最初の行。R1〜R3、R5、R6 の数え上げはここから）: `TrackMesh.cpp` 759 行（3 か所）、`VenueScene.cpp` 357 行、`VenueLandscape.inl` 381 行、`VenueBackdropWoods.inl` 37 行、`VenueBackdropBuildings.inl` 145 行、`VenueFacilities.cpp` 893 行（2）、`VenueRoadDetail.cpp` 125 行（3）、`VenueScreens.cpp` 126 行（2）、`VenueCrowdAnimation.cpp` 325 行、`RaceYellowFlags.cpp` 92 行、`CourseHeatShimmer.h` 58 行、`GT3CabinShapes.inl` 239 行、`GT3Effects.cpp` 27 行、`BrakeLockSmoke.cpp` 22 行、`RaceImpactFx.cpp` 262 行（2）、`RaceDust.cpp` 179 行（2）、`RaceWetVisuals.cpp` 30 行、`CourseSmoke.cpp` 84 行（2）、`PitCrewMesh.cpp` 310 行、`PitCrewStage.h` 184 行、`SpectatorBodyMesh.h` 170 行。市販車とフォーミュラの部品は `RoadCarGrid.h`、`FormulaGrid.h`。
- 動き方（R1）: `SetMobility` は `Movable` の 8 か所だけ（`PitCrewMesh.cpp` 315 行、`PitCrewStage.h` 186 行、`RaceGarageStudio.cpp` 102・126・142 行、`RaceSurfaceEffects.cpp` 112・140 行、`SpectatorBodyMesh.h` 174 行）。
- 観客（K6）: `VenueFacilities.cpp` 349 行 `FVenueFacilities::UpdateCrowd`（旗は 1050 行の注）、形は `VenueCrowdMesh.cpp`、姿勢は `VenueCrowdAnimation.cpp`。
- 画面と小窓（K4、R8）: `RaceHudDesk.cpp` 269 行 `UpdateVenueScreens`。小窓の写しは `RacePipWindow.cpp` 212 行 `CaptureScene`、バトルの小窓は `RaceBattlePip.cpp` 155 行。
- レースの計算のスレッド（K5）: `SimWorker.cpp` 25 行 `FRunnableThread::Create(…, TPri_Normal)`、458 行 `FSimWorker::Run`。
- 描画の設定（L1）: `ue/Config/DefaultEngine.ini` 64 行 `r.Lumen.HardwareRayTracing.LightingMode=2`。雨のぼかし（L3）は `RaceRainAppearance.h` 33 行 `SetTrailFix`。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: 測り直して、使い道と案の表を作る（コードは変えない）
1. docs/render-perf/YYYY-MM-DD/00-inventory.md に、準備 4 の結果と、「前の軽量化でやったこと」を今の master で確かめた表を書く（入っているか、スイッチ、くり返さない案）。
2. 今の master の Development のパッケージ（無ければ作る。ビルドの再利用の決まりに従う）で、基準を測る。静かなときに:
   - `scenes.py timing` で S1〜S5 を 1 回ずつ（約 6〜7 分の見込み。10 分を超えそうなら 2 回に分ける）。`check_budget.py --partial` に当て、上限との差を表にする。
   - 場面ごとに ProfileGPU を 5 コマ（`-SimAppTimingReport` の回の中で、または短い QA の台本で）。段ごとの時間（影、光の計算と反射、Lumen の間接光と反射、後処理と TSR、不透明、半透明、動きの速さ、小窓、場面の外）を表にする。別の列で動く Lumen の計算も、`stat gpu` か Unreal Insights の短い記録（`-trace=gpu,cpu,frame` で 20 秒以内）で出す。
   - CPU: ゲームと描画のスレッドの時間、`FRaceFrameRow` の区間ごとの平均と p95、描く回数（`stat scenerendering` の draw calls、影の地図の描く回数を含む）、三角形の数。
   - ビデオメモリ: `rhi.DumpMemory` などで、S2 と S3 の上限を超えている分の中身。
3. 機能を 1 つずつ切ったときの差を、今の master で測り直す（前の調査の表を土台に、既にあるスイッチと console の値だけで。1 つあたり 1 場面 × 交互 2 回、10 分以内）。とくに: 会場の改修の物（観客の土手、スポンサー、立ち見、駐車場、テント、旗、奥の林と建物、順位の画面）、地面の直し（`-SimAppLegacyGroundSeams`）、雨の光のぼかし（S4）、小窓、観客。会場の改修の +2.36 ms がどこから来たかを、ここで 1 段深く調べる（影の地図の描く回数、毎コマ集め直す形の数、動きの速さの描画）。
4. 描く物の数を数える（コードと、第1段の目録の前の手作業で分かる範囲）: PMC を作る所ごとに、作る数、区画の数、材料の数、影を落とすか、レイトレーシングに入るか、動き方（Mobility）、毎コマ形を作り直すか、遠くで消す距離。毎コマ値を書く材料（`SetScalarParameterValue`、`SetVectorParameterValue`）の数と、値が変わらなくても書いている所。
5. docs/render-perf/YYYY-MM-DD/01-where-time-goes.md に 2〜4 を書き、docs/render-perf/YYYY-MM-DD/02-candidates.md に案の表を作る。案ごとに: 何を、どのファイル、効く数（GPU の段、CPU の区間、ビデオメモリ）、見込みの大きさとその根拠（測った数）、絵が変わる心配、確かめ方と時間、ほかの作業とぶつかるか、どの段か。下の「案の候補」を土台にし、測って効かないと分かった案は理由を書いて外す。見込みの大きい順に並べる。
6. docs/render-perf/YYYY-MM-DD/DESIGN-CONTRACT.md に、決めたことを書く: やる案と順番、スイッチの名前、合格の値（検証の決まり 5、既定の値 1・2）、画像の基準の取り方（既にある基準を使えるか、撮り直すならその時間）、測る場面、後に回す案とその理由。
7. ここで止まり、KJ に 3 つの数（今の上限との差、GPU の段ごとの内訳の大きい 3 つ、見込みの大きい案 5 つ）を報告する。KJ が「進めて」と言ったら第1段へ（「止まらずに最後まで」なら止まらない）。

### 案の候補（第0段で測って、残すか外すかを決める）
計算の仕方（第2段。絵は 1 画素も変えない）:
- K1 毎コマ形を作り直す物（土ぼこり、濡れた路面、煙、ブレーキの煙、衝突の効果）: 形が変わらないコマは書かない。配列を毎コマ作らずに使い回す。形の並びが同じなら作り直しではなく更新にする。画面に写らない物は計算しない。
- K2 動かない部品の動かし直し: GT3 の部品、市販車とフォーミュラの部品、ピットの作業員、観客の区画、旗、順位の画面。位置が変わらない部品の `SetWorld…` を呼ばない。車ごとに親を 1 回動かして部品を付いてこさせる形にできるか（描く位置が同じになるか）を確かめる。
- K3 材料の値: 毎コマ同じ値を書いている `SetScalarParameterValue`・`SetVectorParameterValue` を、値が変わったときだけにする。
- K4 HUD と画面の文字: 毎コマ同じ文字を作り直している所を、変わったときだけにする。Slate の作り直しの回数を数える。
- K5 レースの計算のスレッド: 観戦では最後まで止まらずに計算して 1 コアを使い続ける。優先度を下げる、または再生より十分先まで計算したら少し休む（既定の値 7。レースが始まるまでの時間、途中から再開、巻き戻し、リプレイを悪くしない）。結果は同じ（S1 のダイジェストで確かめる）。
- K6 観客の姿勢: 20 Hz の格子と区画分けのあとに残っている時間を測り、写らない区画・遠い区画の計算をさらに減らす。
- K7 毎コマの読み出し: 記録の 2 コマの間を、車ごと・部品ごとに同じ計算を何度もしていないか（`PlaceCar` と各クラスの `Apply`）。
描画の仕組み（第3段。絵は基準どうしの揺れの中）:
- R1 動かない会場を Static にする: コース、地面、林と建物、施設、路面の細部、看板、土手など、作ったあと一度も動かない PMC と部品の動き方を Static にする（作って登録する前に）。動きの速さの描画と、影の地図の毎コマ描き直す側から外れる見込み。木の揺れ（材料で揺らしている）、画面、観客など、動く物や毎コマ形が変わる物は除く。Lumen と影の当たり方が変わらないことを画像で確かめる。
- R2 毎コマ集め直す形を、描く命令を使い回せる形にする: 一度作ったら変わらない会場の PMC を、実行時に `UStaticMesh`（Nanite なし、`BuildFromMeshDescriptions` など、Shipping で動く方法）に作り直して `UStaticMeshComponent` で描く。同じ形が多い物（木、柱、旗、フェンス、観客席の部品）は同じ形を使い回し、まとめて描く仕組み（auto instancing、または instanced の部品）を効かせる。頂点と材料は同じにする。レイトレーシングと影に入る形も同じになることを確かめる。作る時間（起動）とメモリを測る。
- R3 コース本体を区画に分ける（#88 の G2）: 見えない区画を描かない、影の地図に入る範囲を小さくする。R2 と一緒にやるか、R2 のあとにするかは第0段で決める。
- R4 レイトレーシングに入れる物の選び方: 毎コマ形を作り直してレイトレーシングの形も作り直している物（土ぼこりなど）で、反射に写っていない物は外す。外して反射の画像が揺れの中かを確かめる。レイトレーシングの形の置き場（F1 で 512 MB）の中身を数え、写らない小物が入っていないか見る。
- R5 影を落とす物の選び方: 小さすぎて影が見えない物、ほかの物の影の中にしか無い物、地面に貼り付いた物（路面の印、ゴムの跡、水たまり）が影を落としていないか。外して画像が揺れの中かを確かめる。
- R6 遠くで消す距離: 小物（コース脇の設備、看板、旗、フェンス、テント）に、大きさに合った消す距離を付ける。固定カメラのどれにも写らない距離から始める。
- R7 半透明の重なり: 雨、水しぶき、煙、ほこり、熱のゆらぎ、窓の重なりの描画の時間を測り、同じ所を何枚も重ねて描いている物を減らす（見た目が同じになる範囲で、並べ方と大きさを直す）。
- R8 小窓（P キー、バトルの小窓）: 隠れている間と、写す物が変わらない間に写していないか。写す設定（show flags）に、小窓に要らない段が残っていないか。
- R9 影の地図の描き直し: VSM の「描き直した頁」の数を場面ごとに数え（`r.Shadow.Virtual.Cache` の統計、`stat VirtualShadowMapCache`）、R1〜R5 の前後で比べる。毎コマ描き直している物の上位を表にする。
絵がわずかに変わりうる案（第4段。既定にしない）:
- L1 Lumen の光の計算の方式（`r.Lumen.HardwareRayTracing.LightingMode` 2 → 1 か 0、反射だけ、間接光だけ）。PMC にはカードが無いので、会場の反射と間接光が暗くなる心配。測った差と画像を残す。
- L2 反射を辿るざらつきの上限（`r.Lumen.Reflections.MaxRoughnessToTrace` など）。前の「反射を半分の解像度」とは別のやり方。
- L3 雨の光のぼかし（`SetTrailFix` のぼかし 8 回を 6・4 に）。地面の直しの G の指標（ちらつき）と車の後ろの跡が戻らないことを、雨の固定カメラで確かめる。
- L4 会場の形を、ビルドのときに焼いた素材（Nanite とカードあり）にする設計: 何を焼くか、手順（`tools/ue_python`）、素材の大きさ、起動とメモリ、L1 と組み合わせたときの見込み、`ue\Content` の扱い。ここでは設計と見込みだけ（作るのは KJ が選んでから）。
- L5 第0段で見つかったほかの案（影の地図の設定、TSR の設定、`r.Lumen` の細かい設定など）。前の軽量化で外した案と同じやり方のものは入れない。

## 第1段: 測る道具（QA の部品だけ。絵も結果も変わらない）
1. 描く物の目録: 起動オプション `-SimAppRenderInventory`（「検証」の分類）で、レースが始まって 10 秒後に、場面の全部の描く部品（PMC、静的な形、観客、効果）を CSV に書く: 持ち主の部品、種類、動き方、影、レイトレーシング、動きの速さ、毎コマ集め直すか、区画の数、三角形の数、材料の数、遠くで消す距離、主画面に写っているか。QA の部品に置き、ほかの部品の状態は読むだけ。
2. 1 コマの CPU の内訳: `FRaceFrameRow` に足りない区間（観客、効果ごと、ピットの作業員、小窓、画面の文字）を足し、`-SimAppTimingReport` の CSV に出す。時計を測っても描く物と結果が変わらないこと（時計なしと同じ画像、S1 のダイジェスト）。
3. 前と後をまとめて比べる道具（例 `tools/perf/compare_runs.py`）: scenes.py timing の 2 つの結果と目録の CSV から、検証の決まり 5 の合否、段ごとの差、描く回数の差を 1 枚の表にする。試験 `tools/test_compare_runs.py`。
4. 確かめる: UE のビルドと `run_checks.py --level quick --changed`、道具の試験、目録を S1 と S2 で 1 回ずつ（第0段の数え方と合っているか）。
5. docs/render-perf/YYYY-MM-DD/03-stage1-report.md に目録の要点（種類ごとの数、Movable の静的な物の数、毎コマ集め直す形の数、レイトレーシングと影に入る数）を書き、第0段の案の表を直す。ここで止まる。

## 第2段: 計算の仕方を直す（絵は 1 画素も変えない）
1. 案の表の第2段の案を、見込みの大きい順に 1 つずつ。1 案 1 コミット、戻すスイッチ付き。ほかの作業とぶつかるファイルの案は後に回す（止まる条件）。
2. 1 案ごとに確かめる: UE のビルドと `run_checks.py --level quick --changed`。案が効く場面の速さ（検証の決まり 5、狙うのはゲームの p95 と CPU の区間）。画像（案が触った物が写る固定カメラ、同じ種・同じコマ）が基準と同じか揺れの中。`SimWorker.cpp` か記録の読み方に触れたら S1 のダイジェスト。
3. 外れた案は戻し、理由と数を表に残して次へ。
4. docs/render-perf/YYYY-MM-DD/04-stage2-report.md に案ごとの前→後の表、合否、スイッチを書き、ここで止まる。

## 第3段: 描画の仕組みを直す（絵は基準どうしの揺れの中）
1. 案の表の第3段の案を、見込みの大きい順に 1 つずつ。R1 と R4・R5 のように小さく確かめやすい案を先に、R2・R3 のように大きい案を後に。1 案 1 コミット、戻すスイッチ付き。
2. 1 案ごとに確かめる: UE のビルドと `run_checks.py --level quick --changed`。案が効く場面の速さ（狙うのは GPU の段の時間と GPU 平均・p95、ビデオメモリ）。目録で数が狙いどおり変わったか（例: Movable の静的な物が 0、毎コマ集め直す形の数）。固定カメラの画像（案が描き方を変えた物が写る場面だけ、雨の案は雨の固定カメラも）が基準どうしの揺れの中。R2 と R3 はレースが始まるまでの時間も測る（`tools/perf/startup.py`、2 回）。
3. 画像が揺れの外に出たら、2 回まで直す。直らなければ案を外して記録し、次へ（止まる条件）。わずかな違いが見えるが価値が大きい案は、外さずに第4段へ回す（既定にしない）。
4. docs/render-perf/YYYY-MM-DD/05-stage3-report.md に案ごとの前→後の表、画像の判定、目録の変化、スイッチを書き、ここで止まる。

## 第4段: 絵がわずかに変わりうる案を測る（既定にしない）
1. 案の表の L1〜L5 と、第3段から回ってきた案を、1 つずつスイッチの裏に作る（既定は今の描き方のまま）。L4 は設計と見込みだけ。
2. 1 案ごとに: 効く場面の速さ（交互に 2 回）と、前と後の固定カメラの画像（縮小版を docs\render-perf\YYYY-MM-DD\img\ に、左が前、右が後）。違いが出る場所を一言で書く（例「濡れた路面に映る観客席が少し暗い」）。
3. docs/render-perf/YYYY-MM-DD/06-stage4-choices.md に、KJ が選ぶための表を書く: 案、軽くなる量、絵の違い、画像、戻し方、入れるときにすること。ここで止まる（「止まらずに最後まで」のときは、選ぶのは KJ があとで行い、既定は変えないまま第5段へ）。

## 第5段: まとめの測定と報告
1. 第2段と第3段で合格した案を全部入れた状態で、S1〜S5 の通しの測定（`scenes.py timing --a 今の master --b このブランチ`、S1・S5 は 3 回ずつ、ほかは 1 回ずつ）と `check_budget.py`、レースが始まるまでの時間（`startup.py`）。見込み 約 25〜30 分なので、走らせる前に時間を書いて KJ に聞く（KJ が時間を書いて許していればそのまま）。
2. 変えた入力に関わる検査だけ（`run_checks.py --level merge --changed`。10 分を超えるなら先に聞く）。S1〜S4 のダイジェストが同じこと。Shipping のビルドと起動を 1 回（配布版とデスクトップには反映しない）。
3. 上限の見直し: 速くなった数だけ、通しの測定の値と今の余白で `budget.json` を下げる（about と measured を書き直す）。上げない。
4. HANDOFF.md と docs/render-perf/YYYY-MM-DD/REPORT.md に、場面ごとの前→後（GPU 平均・p95、ゲーム p95、ビデオメモリ、33 ms 超、起動）、案ごとの効果と合否、スイッチ、外した案と理由、第4段の選ぶ表、あとの作業（L4 の焼いた会場、master に入れたあとに取り直すもの）、ほかの作業との順番（サーキット #108 の新しいコースにも同じ直しが効くか）を書く。
5. ここで止まって報告する。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 数の表（前→後、合格の値、合否）。測ったときのほかのプロセスの負荷。
- 走らせた確認と時間、走らせなかった確認と理由。UE の起動とビルドの回数と時間。捨てた回と理由。
- 気づいたが直していないこと（ほかの作業の範囲のもの、絵が変わるので第4段に回したもの）。

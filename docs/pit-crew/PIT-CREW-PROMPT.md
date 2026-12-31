# ピットの作業員の体と動きをリアルにするプロンプト（変な体勢と現実離れした動きを直す）

2026-12-28 作成。KJ の依頼「ピットの人と動きも改善したいです。今はへんな体勢の人がいたり、現実離れした動きをしています。」を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

## これは何か
観戦アプリ（UE の RaceSpectator）のピットで、車のタイヤを替える人、車を上げる人、合図を出す人の体と動きを、本物のピット作業に近づける。KJPC の AI に次をさせる。

1. 今の作業員を決めた停止・決めたカメラで撮り、短い連番にし、体勢のおかしさを数で測る（何も変えない）。
2. ドライバーの作り直し（PR #99）が作る骨組みつきの体を作業員に着せ、今の動きのまま並べて撮る。→ **止まって KJ が見た目を見る**
3. 動きを作り直す（実際の停止の長さに合わせた段取り、骨の長さを守る体の解き方、手で持つ道具とタイヤ、歩き方、待つ間の動き、給油）。→ **止まって KJ が動きを見る**
4. Road と Formula に広げる（Formula は F1 の作り直しのあと）。→ 止まる
5. 重さ、遠くの簡略形、Shipping、最後のまとめの確認。→ 止まる。既定にするのは KJ が言ってから

レースの計算と結果は変えない（作業員は記録の値を読んで動くだけ）。push もマージもしない（KJ が言うまで）。

## 今の作業員（2026-12-28、origin/master `a2289e55` で読んだ）
- **体**: `PitCrewMesh.h/.cpp` の `RacePitCrew::FRig`。16 個の硬い部品（胴、骨盤、頭、首、上腕、前腕、手袋、もも、すね、靴）をコードで作り、毎フレーム関節の位置から置き直す。骨組みもスキンも無い。部品は関節の間の長さに合わせて X 方向に伸び縮みさせている（`Limb` の `Delta.Size()*.01`、胴も `Spine.Size()*.01`）。
- **姿勢**: `PitCrewStage.h` の `Walk`（歩く）、`ApronStance`（待つ）、`Service`（しゃがんで作業）、`Blend`（2 つの姿勢の関節の位置を直線で混ぜる）、`Bend`（2 本の骨の IK、もも・すね 43 cm、上腕・前腕 27 cm）。
- **段取り**: 時刻が決め打ちの表。GT3 は停止から 0.18〜2.05 s で入る、1.52〜1.97 s で上げる、2.18〜3.24 s で前、3.38〜4.39 s で後ろへ移る、5.25〜6.40 s で後ろ、7.01〜7.53 s で下ろす、9.02 s から引き上げる（`PitCrewStage.h` の定数、`RoadPitTimeline.h`、`docs/spectator-pit-crew-animation.md`）。Formula は 2.95 s で作業が終わる（`PitCrewFormula.cpp`、10 人）。
- **役割**: GT3 と Road は、左右に 1 人ずつのタイヤ係（前を替えてから後ろへ走る）、エアジャッキ（Road は油圧の台と手元のスイッチ）の係、リリースの合図の係（`Controller`）。Formula は各角に 2 人とジャッキ 2 人、合図は路面の信号灯。**給油の係はいない**。
- **記録から読む値**: 箱に止まった区間（`Scan` が `ParkedBay` から `FStop` を作る）、`pit_phase`、車体と 4 輪の位置。`SimCarStatus` には `fuel_kg`、`stint_laps`、`compound_id` もあるが、作業員は使っていない。
- **シミュレーションの停止の長さ**（`crates/sim-session/src/lib.rs`、`mixed.rs`、`race_setup.rs`）: GT3 と Road の短い作業は 9.5〜11.3 s（車ごとに違う）に、給油のあるレースでは燃料の量に応じた秒数が足される（`refuel_s_per_kg × kg`）。Formula は 3.0〜3.6 s。そのあと、ピットレーンが空くまで待ってからリリース。
- **調べる道具**: `-SimAppPitCrewReport=`、スクリプトの `pitseek:N,秒` と `pitcrewstate`、`-SimAppFixedPitProbe`、`tools/ue_build/probe_pit_release_crew.ps1`、`check_pit_release_crew.py --anatomy`、`check_gt3_four_wheel_pit.py`、`check_formula_pit_fixture.ps1`、`tools/diagnostics/crew_motion_test.cpp`。

## 変な体勢と現実離れした動きの原因の候補（コードを読んで見つけたもの。画面では見ていない）
第0段で、どれが実際に画面に出ているかを数と画像で確かめてから直す。

1. **IK のあとから膝と足だけを押し出している**（`PitCrewPlayback.cpp` の GT3 の作業の中）。車線の線から離す押し出し（`P.Foot += Left*Under`、膝は 0.45 倍）、タイヤの円柱から離す `Clear` と `ClearCombinedTread`、タイヤを転がす道からの押し出しが、もも・すねを解き直さずに関節を動かす。部品は長さに合わせて伸び縮みするので、**脚が伸びたり縮んだり、膝が逆に曲がったように見える**原因になりうる。今の脚の長さの確認（`--anatomy`）は、見ている車の決めた時刻だけで、全員・全フレームではない。
2. **はまらないときに遠くへ付け替える・消す**（`GuardCrew`）。体が車体にめり込むと、最大 3.46 m（GT3 は車の前後に 4.8 m）先の床を探して、腕を下げて立つ別の姿勢に**1 フレームで置き換える**。毎フレーム選び直すので、行ったり来たりもありうる。それでも収まらなければ `SetVisible(false)` で**作業の途中に消える**。
3. **姿勢を関節の位置の直線で混ぜる**（`Blend`）。胴（骨盤と胸）の間が混ぜる途中で縮み、向き（`Forward`）が逆向きどうしだと途中で 0 になって**一瞬で反対を向く**。
4. **部品の向きの決め方**（`FRig::Pose`）。腕と脚の回りの向きを、どれも胴の右向き（`ActualRight`）から決めている。腕を横に伸ばすとその向きと重なり、**前腕や手袋がくるっと回る**。骨盤は傾かず、胴は 1 本の硬い部品なので、しゃがむと腰から折れた板のように見える。靴はいつも骨盤の向き。
5. **手が持つ物に届いていない**。手は肩から 53 cm で止める（`GetClampedToMaxSize(53.)`）。`Service` の手の目標は床の高さにある。タイヤはタイヤで決めた道（`Off`、`On`、床に沿って滑る `KeepGrounded`）を動き、手はそこから 44 cm 離れた点を目指すだけなので、**タイヤが勝手に動き、手が宙に浮く**ことがありうる。
6. **段取りが実際の停止と合っていない**。表の時刻は決め打ちで、停止の長さを見ていない。GT3 では 7.5 s で車を下ろし、9 s で全員が引き上げるが、シミュレーションの停止は 9.5〜11.3 s＋給油の秒数で、そのあとレーンが空くまで待つ。**車が上がったまま・下りたまま誰もいない数秒**ができる。給油のあるレースでも給油の人は来ない。
7. **速さの合格の線が緩い**。骨盤の速さの上限が 6.5 m/s（全力で走る速さ）で、前に 3 フレームで 129.66 cm 動いた例がコメントに残っている。歩く・小走りの速さの上限、足の滑り、手と道具の距離は測っていない。

## KJ が撮るとよいもの（あれば第0段がすぐ当たりを付けられる）
- おかしな人が写った画面の写真（F12）か、数秒の画面の録画（Windows の Win+Alt+R）。
- そのときのクラス（GT3・Road・Formula）、何周目か、どの車（番号）か、カメラ（中継・ピットのカメラ・車内など）、雨か晴れか。
- どの場面か: 車が来る前、上げたところ、前のタイヤ、後ろへ移るところ、後ろのタイヤ、下ろしたあと、車が出ていくところ、戻るところ。
- 写真や録画は `docs\pit-crew\from-kj\` に置き、プロンプトを貼るときに「この写真の人」と一言添えればよい。無くても第0段は進む。

## ドライバーのプロンプト（PR #99）との関係
- 体は 1 つにする。#99 は、Blender のスクリプトで自分で作る骨組みつきの体（UE の SkeletalMesh、全クラスで 1 つの骨組み）と、C++ で毎フレーム記録から骨の姿勢を計算する仕組み（`RaceDriverFigure.*`、`RaceDriverMotion.h` の例の名前）を作る。このプロンプトは**同じ骨組みと同じ体の作り方**を使い、作業員用の服（つなぎ、手袋、ヘルメット、靴）を足すだけにする。2 つ目の体の仕組みは作らない。
- 共通にするもの: 骨組み、体を作るスクリプト（`tools/blender/` の #99 のもの。作業員の服は引数か別の小さいスクリプトで）、取り込みのスクリプト、骨の姿勢を骨に入れる部品、2 本の骨の IK と曲線（`AthleteKinematics.h`、`RaceCrewMotion.h`）、姿勢の記録（QA）、素材の出どころの表（`docs/driver/ASSETS.md`）、似せないものの決まり。
- **順番**: #99 を先に貼る。このプロンプトの第1段（作業員に体を着せる）は、**#99 の第1段（見た目）を KJ が決め、その体が master に入ってから**。第0段（何も変えない調べ）は、#99 の作業と並べて先に走らせてもよい（ただし重さの測定は、ほかのセッションが UE をビルド・実行していないときに）。
- #99 の第2段以降（動き）と、このプロンプトの第2段以降は、どちらも `AthleteKinematics.h`・`RaceCrewMotion.h` と共通の体の部品を変えるので、**同時に別の作業フォルダで動かさない**（片方が master に入ってから、もう片方を取り込み直して続ける）。
- KJ が「作業員を先に」と言った場合だけ、このプロンプトが共通の体（立つ人の形）を先に作り、#99 はあとからそれを使う。その場合も骨組みと置き場所は #99 の設計どおりにする。

## 走っている作業との関係と、貼る時期
- **すでに master にあるもの**: レースの設定の画面（PR #98。周回数、ピットの決まり、給油の秒数）、途中から再開する仕組み（`docs/snapshot/README.md`）、最適化と整理（起動オプションの登録表 `SimAppOptionTable.inl`、作業フォルダ `tools/worktree`）、車のパネル、車の音、走行ロジックの作り直し。このプロンプトはそれらの決まりの上で書いた。給油の秒数がレースの設定で入ったので、原因 6 が目立つようになっている。
- **ドライバー（PR #99、貼れる状態）**: 上の節のとおり。#99 の第1段が master に入ってから、このプロンプトの第1段。
- **F1（PR #71、KJPC で実行中）**: Formula の車とタイヤの寸法が変わり、Formula の作業員の位置はその寸法から決まる。**Formula の段（第3段の後半）は F1 が master に入ってから**。まだなら飛ばして止まり、KJ に聞く。F1 のプロンプトは `PitCrewPlayback.cpp` の Formula の値を変えないと書いているので、ファイルはぶつからない。
- **個性（#93）、途中から再開の続き（#91）、ペナルティ（#96）**: 再開中。どれも主に crates の中か HUD・実況で、作業員のファイルには触らない。並べてよい。ペナルティでストップ＆ゴーのように「止まるが作業しない」停止が入った場合も、このプロンプトの第2段は記録の燃料とタイヤの変化で作業の有無を決めるので、作業員は手を出さない。
- **作戦（#94）、セーフティーカー（#95）、コースの地面（#102）、時刻と天気（#97）**: 貼れる状態。作戦は停止の中身（コンパウンド、2 回の停止）と時間を変えるが、第2段は記録から段取りを決めるので合わせ直しは要らない（作戦が先に入れば、替えるタイヤの色をコンパウンドで変えるのは KJ が言えば足せる）。セーフティーカーは同時に何台も止まるが、箱ごとに動くので問題ない。地面と天気は描き方と素材を変えるので、**重さと画像の基準を取る時間が重ならないようにする**（同じ時刻に UE を動かさない）。
- **予選（PR #103、貼れる状態）**: 予選の走行はレースの前に裏で計算し、ピットの作業員のファイルには触らない。予選でピットに入るが作業しない停止が増えても、第2段の作り方なら作業員は記録どおり手を出さない。触るファイルは準備で調べる。
- まとめ: 第0段はいつでも貼れる。第1段以降は **#99 の第1段が master に入ったあと**。Formula は F1 のあと。1 回目に止まるのは見た目の確認（第1段の終わり）なので、KJ が画面を見られる時間に貼るとよい。

## このプロンプトが触るファイル
- 新しく作る: `ue/Source/RaceSpectator/` に、作業員の新しい体を置いて骨に姿勢を入れる部品（例 `PitCrewFigure.h/.cpp`。#99 の共通の部品を呼ぶ）、記録から 1 回の停止の段取りを作る部品（例 `PitStopPlan.h`: 停止の始まり、作業の終わり、給油の始まりと終わり、リリースを記録から読み、各役割の動きの区間に割り付ける）、骨の長さを守って体を解く部品（例 `PitCrewSolve.h`）。`tools/blender/` に作業員の服（#99 のスクリプトの引数か小さい追加）。`docs/pit-crew/`（設計、測った数字、前後の画像の一覧）。
- 変える（呼び出しを足す、スイッチで分ける）: `PitCrewPlayback.*`、`PitCrewFormula.cpp`（F1 のあと）、`PitCrewSetup.cpp`（レポートの欄）、`PitCrewStage.h`・`RoadPitTimeline.h`（今の動きはそのまま残す。v2 は新しい部品から）、`AthleteKinematics.h`・`RaceCrewMotion.h`（共通の曲線。今の姿勢は変えない）、`SimAppOptionTable.inl`（スイッチ 1 行）、QA の部品（`RaceSpectatorQa.cpp` の `pitcrewstate`、姿勢の記録）、`tools/ue_build/check_pit_release_crew.py`（新しい合格の値）。
- 素材: `ue/Content/Driver/`（#99 のフォルダ）の中に作業員の服を足す。作業フォルダの `ue\Content` は本体とつながった 1 つの実物なので、変える前に `tools/worktree/content_lock.py take` で印を取る。
- 触らない: crates の全部（sim-ffi も。作業員に要る値は記録 `FSimFrame` にすでにある）、`assets/**`、`ue/Config/*.ini`、`RaceAudio.*`、HUD、車体の形、ピットの建物と路面の表示、Formula の信号灯の柱（`docs/formula-pit-fixtures.md`）。

## 段の一覧
- 準備: 作業フォルダ `build\wt-pitcrew-YYYYMMDD` とブランチ `pitcrew-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 今の作業員の部品と段取りの表、決めた停止とカメラの画像と短い連番、体勢のおかしさの数、実際の停止の長さと作業の時間のずれ、重さとダイジェストの基準（何も変えない）
- 第1段: 設計、全員・全フレームの姿勢の記録、#99 の体を作業員に着せて今の動きで動かす（スイッチの裏）→ **止まって KJ が見た目を見る**
- 第2段: GT3 で段取りと動きを作り直す → **止まって KJ が動きを見る**
- 第3段: Road と Formula（F1 のあと）に広げる → 止まる
- 第4段: 遠くの簡略形、重さ、Shipping、最後のまとめの確認 → 止まる。既定にするのは KJ の言葉で

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing のフォルダ（`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダを作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイルは同じ中身。
3. 第1段のあと、今の作業員と新しい作業員の画像を見て「これで進めて」「つなぎの色はこう」のように答える。第2段のあとは連番の画像（または動画）を見て動きを決める。
4. UE のビルドが要る（Development、最後に Shipping）。Blender は #99 と同じもの。レースを頭から最後まで走らせるのは、第4段の最後のまとめの 1 回だけ。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **体**: 既定は #99 の骨組みつきの体と骨組みを使い、作業員用に服を替える（耐火のつなぎ、手袋、靴、ヘルメット）。体格は 3 通りほど（背の高さと肩幅）を役割と箱の番号で決まった順に割り当てる。
2. **服と色**: 既定は、そのチームの車の色を差し色にしたつなぎ（今の `FRig::SetTeam` と同じく暗い地に差し色）、ヘルメットは GT3 と Formula はバイザー付き、Road も同じ。実在のチームの配色、ロゴ、文字、メーカーの印は入れない。
3. **人数と役割**: 既定は今の人数のまま（シミュレーションの停止の時間がそれに合っている）。GT3 と Road は左右のタイヤ係 2 人（前から後ろへ）、ジャッキの係、合図の係。**給油の係を 1 人足す**: 記録の `fuel_kg` が止まっている間に増えた停止だけ出てきて、増え始めから増え終わりまで給油口に付く（給油口の位置は架空の決まった位置。クラスごとに 1 か所）。Formula は今の 10 人と信号灯。人数を本物のチームに合わせて増やす（各角 3 人、消火器の係など）のは KJ が言ってから。
4. **段取り**: 既定は記録に合わせる。始まり＝両方のフレームで箱に止まった時刻、作業の終わり＝記録でタイヤが替わった時刻（第0段でどの値が変わるか確かめる。`stint_laps` が 0 に戻る、など）、給油の終わり＝`fuel_kg` が増えなくなった時刻、リリース＝`pit_phase` が RELEASED になった時刻。前後のタイヤの作業はこの間に割り付け、車を下ろすのは作業の終わりに合わせ、合図はリリースに合わせ、作業員は車が箱を出てから引き上げる。記録にまだ無い先の時刻（表示が記録の先端に近いとき）は待つ姿勢でつなぐ。第0段で、表示が記録の先端からどれだけ遅れているかを測る。
5. **動きの中身**: 既定は、骨の長さを守る体の解き方（あとから関節だけを押さない）、足を床に固定して滑らせない、骨盤と背中と首を曲げてしゃがむ、手は道具とタイヤの取っ手に付けて離さない（タイヤは持っている間は手が動かし、転がすときは床を転がる）、歩く速さと小走りの速さに上限、止まる・曲がるときに足を踏み替える、待つ間は体重を移し車と隣を見る、人ごとに少しずつ時刻をずらす（箱と役割から決まる値で。乱数は使わない）。はまらない人は、その停止では最初から来ない（途中で消したり飛ばしたりしない）。
6. **スイッチ**: `-SimAppPitCrewFigure=legacy|body|v2`（既定 `legacy`）を登録表に足す。`body` は新しい体と今の動き（第1段の見比べ用）、`v2` は新しい体と新しい動き。入れた日と、消してよい条件（KJ が v2 を既定にすると言い、1 回配布したあと）を書く。
7. **重さの上限**: 既定は `docs/perf/budget.json`（`tools/perf/check_budget.py`）の S1〜S4 を通すことに加え、ピットで作業している場面で game の p95 が +0.3 ms 以内、GPU の平均が +0.5 ms 以内、VRAM が +40 MB 以内（#99 の体を共有するので小さめ）、配布の大きさが +0.5% 以内。遠くの作業員は簡略形（#99 の LOD）を使う。
8. **push**: 既定はしない。KJ が言ったら作業ブランチを push して下書き PR にする。

## リポジトリで確かめた前提（2026-12-28、origin/master `a2289e55`）
- 決まりの正本は `CLAUDE.md`（5 節の不変条件、9 節の検証の進め方、10 節の観戦アプリの作り方）、`AGENTS.md`、`docs/ue-architecture.md`、`docs/worktrees.md`。新しい機能は GameMode に足さず部品にし、起動オプションは登録表に足し、1 ファイル 1,200 行・1 関数 150 行を目安にし（`PitCrewPlayback.cpp` はすでに 1,086 行なので、新しい処理は新しいファイルに置く）、描画を変える作業は master の前に `check_budget.py` を通す。
- 作業員は今も「記録の値だけで決まり、早送り・巻き戻し・一時停止で同じ姿勢」の決まりで作られている（`docs/pit-crew-playback.md`）。v2 もこれを守る。
- CI は既知の失敗（`tools/known-failing-tests.txt`）を数えずに緑。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE の RaceSpectator）で、ピットの作業員（タイヤを替える人、車を上げる人、合図の人）の体と動きを、本物のピット作業に近づけてください。KJ の言葉は「ピットの人と動きも改善したいです。今はへんな体勢の人がいたり、現実離れした動きをしています。」です。この KJPC で作業し、対象は今の origin/master です。レースの計算と結果は変えません（作業員は記録の値を読んで動くだけ）。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 今の作業員の部品と段取りの表を作り、決めた停止とカメラで撮り、短い連番にし、体勢のおかしさと段取りのずれを数で測り、重さとダイジェストの基準を取る（何も変えない）。
- 第1段: 設計、全員・全フレームの姿勢の記録、ドライバーの作り直し（PR #99）が作った体を作業員に着せ、今の動きのまま動かし、今の作業員と並べて撮る。→ 止まって KJ に見た目を見てもらう。
- 第2段: GT3 で段取りと動きを作り直し、同じ停止の連番で前後を並べる。→ 止まって KJ に動きを見てもらう。
- 第3段: Road と Formula に広げる（Formula は F1 の作り直しが master に入ってから）。→ 止まる。
- 第4段: 遠くのときの簡略形、重さ、Shipping、最後のまとめの確認。→ 止まる。製品の既定を新しい作業員にするのは KJ が言ってから。
KJ が「止まらずに最後まで」と言ったら、第1段と第2段のあとの確認でも止まらず、第4段の報告まで続けます（画像と連番は各段の報告に並べ、KJ があとで見る。止まる条件に当たったら、そこで止まります）。

KJ が docs\pit-crew\from-kj\ に写真や録画を置いていたら、第0段の最初に見て、写っている人のクラス・停止・時刻・役割を特定し、その場面を場面の一覧に足してください。

## 検証の決まり（KJ の指示 2026-12-26、2026-12-28 改訂。CLAUDE.md の 9 節と AGENTS.md の中身。どの段もこれに従い、この文書のほかのどの行よりも優先する）
- 確かめるのは、変えた所だけ（KJ「変更していない部分については検証の必要はない」）。走らせる前に `git diff --stat origin/master...HEAD`（直している間は前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（crates、音、HUD、コース、車）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分（KJ「検証なんか数分で終わらない？」）。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、`run_checks.py --level merge` の全部、画像の全部、速さの測定、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
- `cargo test --release` の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す。このプロンプトは crates を変えないので、Rust の試験は走らせない。
- UE の C++ を変えたら、ビルドと `run_checks.py --level quick --changed`。画像は、描き方を変えた画面（ピット）だけ。素材を変えたら、その素材が写る固定の視点だけ。
- ゲートの基準は緩めない。差分がダイジェストや見た目に触れたら、そのゲートを 1 回回す。触れていなければ回さない。スイッチの既定（legacy）で今とビット一致すること、早送り・巻き戻しで姿勢が同じことは省かない。
1. 先に決める: UE を動かす前に、何をどの値で確かめるか、使う停止（クラス・天気・seed・何回目の停止・車の番号・停止からの秒・カメラ・解像度）を docs/pit-crew/YYYY-MM-DD/notes.md に書く。決まっていないうちは動かさない。
2. ログを詳しく残す: 走らせた回は target\pitcrew-YYYYMMDD\runs\<連番>_<名前>\ に、起動の引数、コミット、画像、-SimAppPitCrewReport の出力、姿勢の記録（第1段で足す）、-SimAppTimingReport の CSV、起動のログを残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。走らせ直さない。
3. 長いフルレースはしない: ピットの確認に、レースを最後まで走らせる必要はない。`pitseek:N,秒` で決めた停止の決めた秒に飛び、一時停止して撮るか、そこから数秒だけ再生して連番を撮る。docs/snapshot/README.md の保存と復元が使えれば、停止の少し前から再開する。
4. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切り、原因を特定して 1 回で直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
5. 最後にまとめて 1 回: 製品プリセットのダイジェスト 7 種と SIMAPP のダイジェスト（S1〜S4）は、UE の C++ を変えた段の終わりに 1 回だけ（作業員は計算に触らないので、変わらないことを確かめる）。基準の値は tools/check/digests.json にあるので、基準のコミットでは取り直さない。フルレースの一括の確認は第4段の最後、master に入れる前の 1 回だけで、見込みの時間を書いて KJ の「はい」のあと。
6. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由、UE を起動した回数と時間、ビルドの回数と時間、Blender を動かした回数と時間を書く。

## 言葉の意味
- 停止の場面（seed と何回目の停止は notes.md に書いた固定の値。秒は停止からの秒、マイナスは止まる前）:
  - P1 GT3 晴れ 8 周（デスクトップのショートカットと同じ -SimAppVenueWalls を付ける）の 1 回目の停止: -3.0 s から、車が出て 3 s まで。
  - P2 GT3 の給油のある停止: レースの設定で燃料の計画が出る周回数とピットの決まり（どの設定でそうなるかは docs/race-setup と crates/sim-session/src/race_setup.rs で確かめ、起動の引数を notes.md に書く）。記録の fuel_kg が止まっている間に増える停止を 1 つ。
  - P3 GT3 の隣の箱に車が出入りする停止: 第0段のレポートで付け替え（chassis_adjusted_samples）か消えた数（blocked_poses）が多かった停止。
  - P4 Road（-SimAppRoad）8 周の 1 回目の停止（油圧の台）。
  - P5 Formula（-SimAppFormula）8 周の 1 回目の停止。第0段で撮り、直すのは第3段の Formula の分（F1 のあと）。
  - KJ の写真や録画があれば、その場面を P6 以下に足す。
- カメラ: ピットの作業を写す中継のカメラ（pitseek が使うもの）、-SimAppFixedPitProbe の固定のカメラ、車の横の低い視点、真上から（足の位置とタイヤの道が分かる）。自動の中継カメラは -SimAppNoDirector で切る。前後の画像は、同じ停止・同じ秒・同じカメラ・同じ解像度（既定 1080p）で撮る。
- 決めた秒: GT3 と Road は -3.0、-0.6、0.3、1.0、1.7、2.5、2.9、3.8、5.7、6.0、7.3、7.8、9.0、リリースの直前と直後、車が出て 2 s。Formula は -1.7、-0.5、0.2、0.7、1.3、1.9、2.5、3.0、リリースの直後。第2段からは段取りが記録に合わせて動くので、同じ「出来事」（上げ終わり、前の作業、後ろへの移り、下ろし、合図）の秒も別に記録する。
- 連番: 決めた秒から 3〜6 秒を 30 コマ/秒の画像で撮ったもの。ffmpeg が KJPC にあれば mp4 にもする（無ければ入れずに、連番と縮小して並べた 1 枚で見せる）。
- 姿勢の記録: 決めたフレームでの、作業員全員の各関節（または骨）の位置と向き、骨の長さ、膝と肘の曲がりの角度、足が床に付いているか、手と持つ物（工具、ホース、タイヤの取っ手）の距離、見えているか、付け替えたか、を CSV に書き出す QA の機能（第1段で足す。Shipping には入れない。#99 が同じ機能を作っていればそれを使う）。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。写したファイルは終わったら消し、コミットしない（master の docs に新しい取り方が書かれていればそれに従う。`run_checks.py --only product-digests` があればそれ）。
- SIMAPP のダイジェスト: Development 版を基準の場面の引数（GT3 晴れ・Road・Formula・GT3 雨）で起動したときに出る `SIMAPP digest=`。

## 合格の基準（第0段で notes.md に具体的な数として写し、第2段・第3段で測る）
- 骨の長さ: 全員・全サンプルで、どの骨も決めた長さとの差 0.5 cm 未満（今の部品の作りでも、もも 43・すね 43・上腕 27・前腕 27 cm）。部品を伸び縮みさせない。
- 曲がり: 膝と肘が逆に曲がらない（0〜150 度の中）。首は左右 70 度、上下 45 度まで。
- 足: 床に付いている間の滑り 1 cm 未満。床にめり込まない、浮かない（2 cm 以内）。
- 跳び: 骨盤の速さは歩きで 1.8 m/s、小走りで 3.5 m/s まで。どの関節も 1 フレーム（60 Hz）で 12 cm 以上動かない（工具の打ち込みの手だけは別の値を notes.md に書く）。
- 付け替えと出し消し: 作業の途中で 30 cm を超えて飛ぶ回数 0、作業の途中で消える回数 0。はまらない人は、その停止では最初から来ない。
- 手と持つ物: 持っている間の手と取っ手の距離 2 cm 以内。タイヤは持っている間は手と一緒に動く。
- めり込み: 今のレポートの体・タイヤ・車体・車線の確認（min_chassis_clearance_cm、wheel_body_clip_samples、chassis_clip_samples、min_lane_margin_cm、min_worker_separation_cm）が今より悪くならず、負のサンプルが 0。隣を通る車ともぶつからない。
- 段取り（第2段から）: 車が止まっているのに誰も作業も見張りもしていない時間 0.5 s 以下。車を下ろし終わるのは記録の作業の終わりから 0.3 s 以内。合図はリリースの記録の時刻から 0.2 s 以内。給油の人は fuel_kg が増えている間だけ給油口に付いている。タイヤを替えない停止（記録で替わっていない）では誰もタイヤに触らない。
- 再現: 同じフレームの姿勢のハッシュ（pitcrewstate）が、一時停止、巻き戻し、早送り、別の停止を見てから戻る、で同じ。
- 計算: スイッチが legacy のとき、今とビット一致（ダイジェスト、画像）。v2 でも、レースの計算のダイジェストは変わらない。
- 重さ: docs/perf/budget.json の S1〜S4 を通し、ピットで作業している場面で game の p95 +0.3 ms 以内、GPU の平均 +0.5 ms 以内、VRAM +40 MB 以内、配布の大きさ +0.5% 以内。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。製品の既定（ue/Config/*.ini、登録表のスイッチの既定）を新しい作業員にすること。
- レースの計算を変えること。crates/ の全部の変更（sim-ffi も。要る値は記録 FSimFrame にある。足りないと分かったら止まって聞く）。
- assets/**、RaceAudio.*、HUD の部品、車体の形と色、ピットの建物と路面の表示、Formula の信号灯の柱の変更。F1 の作り直しが master に入る前の PitCrewFormula.cpp の変更。
- 2 つ目の体の仕組みを作ること（#99 の体と骨組みを使う。#99 の体が master に無ければ止まる条件を見る）。
- 実在の人の顔や体つき、実在のチームとスポンサーの配色・ロゴ、服・ヘルメット・工具のメーカーのロゴを写すこと。文字やロゴを体と道具に入れること。
- 許諾の分からない素材を入れること。外から素材、ソフト、ツール、プラグイン、モーションキャプチャ、MetaHuman を取ってくる・入れること（要るなら止まって聞く）。
- 乱数や壁の時計で動きを決めること（記録のフレームの値と、箱・役割・停止の番号から決まる値だけを使う）。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが通らない（自分の変更の前から）。
- 準備 4 で、まだ master に入っていない作業が PitCrew*.h/.cpp、RoadPitTimeline.h、AthleteKinematics.h、RaceCrewMotion.h、SimAppOptionTable.inl、RaceSpectatorQa.cpp、#99 の共通の体の部品、ue/Content/Driver/ を変えている。特にドライバーの作り直し（driver-*、PR #99）の第2段以降が動いているとき。このときは第0段（何も変えない）まで進めて止まり、「先にそちらを master に入れるか」を聞く（既定は入るのを待つ）。ほかのセッションが UE をビルド中か動かしている間は、重さを測らずに待つ。
- 第1段の最初で、#99 の骨組みつきの体が master に無い。第0段の結果を報告して止まり、「#99 を待つか、この作業で共通の体を先に作るか」を聞く（既定は待つ）。
- 基準を同じ条件で 2 回取って、ダイジェストか姿勢のハッシュが違った（決定性が崩れている）。
- 自分の変更で、製品プリセットのダイジェストか SIMAPP のダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第1段の終わり（見た目の確認）と第2段の終わり（動きの確認）。KJ の返事を待つ。KJ が「止まらずに最後まで」と言ったときは、ここでは止まらない。
- 記録の値だけでは、作業の終わりかリリースの時刻が分からない、または表示が記録の先端に近すぎて待つ姿勢が長くなる（第0段の測定で、1 回の停止の中で 1 s を超える）。案を 2 つ書いて止まる。
- 早送り・巻き戻しで同じフレームの姿勢が変わり、2 回直しても揃わない。
- 重さかメモリの上限を、2 回直しても超える。
- 10 分を超える確認が要る。何を・なぜ・見込みの時間を書いて止まる。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）、`py -I tools/worktree/content_lock.py status`。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、止まる条件に挙げたファイルに入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に、ドライバー（driver-*、PR #99）、F1（f1-*、PR #71）、作戦（strategy-*、PR #94）、セーフティーカー（safety-car-*、PR #95）、ペナルティ（penalty-*、PR #96）、時刻と天気（weather-time-*、PR #97）、コースの地面（course-ground-*、PR #102）、予選（qualifying-*、PR #103）。いま UE のビルドやゲームが動いているかも見る（読むだけ。止めない）。結果は docs/pit-crew/YYYY-MM-DD/00-inventory.md の最初の節に書く。止まる条件に当たったら、第0段まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない。
   - `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name pitcrew -Branch pitcrew-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり、作業フォルダに移って `.session-env.ps1` を読み込む。`ue\Content` などはスクリプトがジャンクションでつなぐ（実物は 1 つなので、素材を変える前に印を取る）。
   - 続けて `git fetch origin pit-crew-prompt-2026-12-28` と `git checkout origin/pit-crew-prompt-2026-12-28 -- docs/pit-crew/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
6. 結果の置き場所: target\pitcrew-YYYYMMDD\（git の外。ログ、CSV、画像、連番）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下。連番は並べた 1 枚にして）だけを docs\pit-crew\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節の不変条件、7 節、9 節の検証の進め方、10 節の観戦アプリの作り方）、AGENTS.md、HANDOFF.md、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と起動オプションの登録表 ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 今の作業員: ue/Source/RaceSpectator/ の PitCrewMesh.h・PitCrewMesh.cpp（FRig の Build と Pose）、PitCrewStage.h（Walk、ApronStance、Service、Blend、Bend、GuardCrew、時刻の定数）、PitCrewPlayback.h・PitCrewPlayback.cpp（Apply の中の GT3 と Road の作業、膝と足の押し出し、SetVisible(false) の所）、PitCrewFormula.cpp、PitCrewSetup.cpp（Scan、FindService、レポート）、PitCrewHull.h、RoadPitTimeline.h、RoadPitDimensions.h、RaceCrewMotion.h、AthleteKinematics.h。
3. 経緯: docs/pit-crew-playback.md、docs/spectator-pit-crew-animation.md、docs/spectator-athlete-motion.md、docs/spectator-pit-air-jack.md、docs/formula-pit-stance.md、docs/formula-pit-fixtures.md、docs/phase-6b-pit-procedure.md、docs/pit-team-strategy.md。tools/diagnostics/crew_motion_test.cpp、tools/ue_build/probe_pit_release_crew.ps1、check_pit_release_crew.py、check_gt3_four_wheel_pit.py。
4. 停止の長さ（読むだけ）: crates/sim-session/src/lib.rs の GT3_TYRE_SERVICE_MIN_S と tyre_time_s と refuel_s_per_kg の所、mixed.rs の min_stop、race_setup.rs の refuel_kg と REFUEL_MAX_KG、crates/sim-race/src/pit.rs（止まってからリリースまでの決まり）、crates/sim-vehicle/src/consumable.rs の ServiceRequest。
5. 記録: SimRecording.h（FSimFrame）、crates/sim-ffi/include/sim_ffi.h の SimCarStatus（pit_phase、stops、compound_id、stint_laps、fuel_kg）と SimTyreState。
6. 体: ドライバーの作り直し（PR #99）の docs/driver/ の設計と、master に入っている共通の体の部品、tools/blender/ と tools/ue_python/ のスクリプト、docs/driver/ASSETS.md。
7. 撮る・測る: RaceSpectatorQa.cpp（pitseek、pitcrewstate、shot など）、RaceQaViews.*、docs/race-spectator-frame-pacing.md、docs/perf/budget.json と tools/perf/check_budget.py、tools/check/run_checks.py、docs/snapshot/README.md。

## 読む場所（2027-01-01 に origin/master `ba3d388e` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む。UE のパスは `ue/Source/RaceSpectator/` から）
- 体: `PitCrewMesh.cpp` 285 行 `FRig::Build`、344 行 `FRig::Pose`（向きの `ActualRight` は 354 行、胴の伸び縮み `Spine.Size()*.01` は 355〜356 行、手足の `Delta.Size()*.01` は 366〜367 行、手袋は 378 行）。
- 姿勢と時刻: `PitCrewStage.h` 29〜30 行（`Gt3ParkedWorkEnd`、`FormulaWorkEnd`、`SettleTime`、`Gt3WithdrawStart`）と 42 行（`LiftBegin`、`LiftTop`、`DropBegin`、`DropDone`）の定数、63 行 `Bend`、329 行 `Walk`、358 行 `ApronStance`、388 行 `Service`、476 行 `GuardCrew`、527 行 `Blend`。Road の時刻は `RoadPitTimeline.h`、寸法は `RoadPitDimensions.h`、車体の形は `PitCrewHull.h`。
- 毎フレームの作業: `PitCrewPlayback.cpp` 158 行 `FPitCrewPlayback::Apply`。この中で、消す所 `SetVisible(false)` は 261・494・505・536 行、`GuardCrew` を呼ぶのは 532 行、タイヤの道 `KeepGrounded` と `Off`・`On` は 694〜696 行、手の 53.8 cm の上限は 740 行、車線から足と膝を押し出すのは 794〜796 行、`Clear` は 822 行、`ClearCombinedTread` は 861 行。Formula は `PitCrewFormula.cpp` 9 行 `FormulaService`（69〜70 行 `FormulaWorkEnd`）。
- 停止の見つけ方: `PitCrewSetup.cpp` 186 行 `ParkedBay`、200 行 `Scan`、221 行 `FindService`。
- 停止の長さ（読むだけ）: `crates/sim-session/src/lib.rs` の `RaceSession::new_from_resolved` の中 2061 行 `GT3_TYRE_SERVICE_MIN_S`、`PitWiring::update`（657 行）の 766 行 `tyre_time_s + refuel_s_per_kg * refuel_kg`、628 行 `refuel_s_per_kg`。`crates/sim-race/src/pit.rs` 937 行 `tyre_time_s`、453 行 `update_running`、715 行 `release`（717 行で `Released`）。`crates/sim-session/src/mixed.rs` 691 行 `min_stop`。`crates/sim-session/src/race_setup.rs` 302 行 `REFUEL_MAX_KG`。`crates/sim-vehicle/src/consumable.rs` 345 行 `ServiceRequest`。
- 記録: `SimRecording.h` 42 行 `FSimFrame`。`crates/sim-ffi/include/sim_ffi.h` 384〜457 行 `SimCarStatus`、462〜475 行 `SimTyreState`。
- 第1段で着せる体（master に入ったドライバーの体。読むだけ）: `OfficialDriverRuntime.h`（`Enabled`、`DataRoot`）、`SimAppOptionTable.inl` 57 行 `SimAppDriverFigure=`（既定 official）、`CC0DriverReplayDiagnostic.h` と `CC0DriverReplayDiagnostic.cpp` 264 行 `FCC0DriverReplayDiagnostic::Bind`（骨に姿勢を入れる `UPoseableMeshComponent`）・398 行 `ApplyCC0RecordedPedals`・525 行 `ApplyCC0GT3TeamMotion`。素材は `/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial`（50 本の骨、座った姿勢用のモーフ `CrestHipSeated15`・`CrestBrakeDelta`・`CrestGasDelta`）と `ue/Content/OfficialDriverData`、一覧は `tools/ue_build/content-manifest.json`。経緯と出どころは `docs/driver/DRIVER-PRODUCTION-INTEGRATION-20270101.md`、`docs/driver/CC0-SINGLE-ADULT-UE-IMPORT-20261230.md`、`docs/driver/BLENDER-CC0-MALE-CALIBRATION-20261230.md`、`docs/driver/ASSETS.md`。
- 撮る・測る: `RaceSpectatorQa.cpp` 702 行 `pitseek`、864 行 `pitcrewstate`。`SimAppOptionTable.inl` 250 行 `SimAppFixedPitProbe`、279 行 `SimAppPitCrewReport=`。骨盤の速さの線 650 cm/s は `tools/ue_build/check_pit_release_crew.py` 71 行と 82 行。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
CLAUDE.md の役割の名前は、使っている AI に読み替える。点検を別のセッションや別のモデルに頼めない道具なら、自分で点検の項目表を作って 1 項目ずつ確かめ、そのことを報告に書く。

## 第0段: 今の作業員を調べて撮り、数で測る（何も変えない）
1. notes.md に、停止の場面、seed、何回目の停止、車の番号、決めた秒、カメラ、解像度、合格の値（上の「合格の基準」を数にしたもの）を書く。
2. 部品と段取りの表: クラスごとの役割と人数、1 人の部品と三角形の数、使う姿勢の関数、段取りの時刻の表、道具とタイヤの小道具、見えなくする条件と付け替える条件。今の作業員が読む記録の値と、読んでいない値（fuel_kg、stint_laps、compound_id、タイヤの摩耗）。
3. 段取りのずれ: P1〜P5 の停止と、8 周のレースの全部の停止（記録を読むだけでよい。UE で撮らない）について、止まった時刻、記録でタイヤが替わった時刻（どの値がどのフレームで変わるかを確かめる）、fuel_kg が増え始めて増え終わった時刻、RELEASED になった時刻、今の作業員が下ろす時刻（7.53 s）と引き上げる時刻（9.02 s）を表にし、「車がいて誰も作業していない秒」と「作業員が先に終わった秒」を出す。表示が記録の先端からどれだけ遅れているか（ふつうに見ているときのピットの停止の間）も測る。
4. 体勢のおかしさの数: P1〜P5 を決めた秒と、停止の始まりから終わりまで 60 Hz の全フレームで -SimAppPitCrewReport を取り（今のレポートで取れない値は、レポートの読み方の小さいスクリプトを target\ に書いて計算する。アプリのコードは変えない）、次を出す: 骨の長さの差の最大（全員）、逆に曲がった膝と肘の数、付け替え（chassis_adjusted_samples）と消えた数（blocked_poses、main_track_rejected_workers）とそのときの役割と秒、1 フレームの骨盤の跳びの最大、めり込みのサンプル数。今の確認で全員・全フレームが取れなければ、取れる範囲を書き、第1段の姿勢の記録で取り直すと書く。
5. 見た目の弱いところの表: 撮った画像を見て、関節の継ぎ目、部品の伸び縮み、前腕と手袋の回り、腰の折れ方、首と頭、靴の向き、手と工具・タイヤの離れ、服とヘルメットを、カメラごとに書く。上の「原因の候補」の 1〜7 のどれが画面に出ているかを、画像の名前と秒で対応づける。本物の映像と比べるときは文で書くだけにし、画像は持ってこない。
6. 前の画像と連番: P1〜P5 の決めた秒の画像と、P1・P3・P4 の連番（来るところ、前の作業から後ろへ、下ろしてから引き上げ）を撮る。
7. 重さ: check_budget.py の S1〜S4 を基準のコミットで取る（ほかのセッションが UE を動かしていないときに。2 回取って揺れを書く）。P1 の作業中の 10 秒を -SimAppTimingReport で 1080p で 2 回取り、frame・game・render・GPU の p50・p95・p99、VRAM、作業員の部品を置き直す時間（取れなければ game の中の parts の時間）を表にする。
8. 基準のダイジェスト: 製品プリセットの 7 種と SIMAPP の 4 種は、tools/check/digests.json の値を基準として書き写す（取り直さない）。姿勢のハッシュ（pitcrewstate）は同じ秒で 2 回取り、同じことを確かめる。crew_motion_test.cpp の結果も記録する。
9. 結果を docs/pit-crew/YYYY-MM-DD/00-inventory.md に書き、前の画像の縮小版を docs/pit-crew/YYYY-MM-DD/before/ に置く。止まる条件に当たっていなければ、止まらずに第1段へ進む。

## 第1段: 設計と、新しい体を着た作業員（動きは今のまま）
1. 設計を docs/pit-crew/YYYY-MM-DD/01-design.md に書く: #99 の体と骨組みの使い方（作業員の服の作り方、体格 3 通り）、今の FPose の関節から骨の姿勢への写し方、新しい部品の置き場所と呼ぶ順番、スイッチ -SimAppPitCrewFigure=legacy|body|v2（既定 legacy、登録表に 1 行、入れた日と消してよい条件）、遠くの簡略形、合格の値。
2. 姿勢の記録を QA に足す（Shipping には入れない）: 全員・全フレームの関節、骨の長さ、曲がりの角度、足の接地、手と持つ物の距離、見えているか、付け替えたか。第0段で取れなかった値をここで取り直し、00-inventory.md に足す。
3. 作業員の服を作る: #99 のスクリプトに引数か小さい追加で、つなぎ、手袋、靴、ヘルメット（バイザー付き）を作る。作った物はコミットしない（スクリプトと寸法の表をコミットする）。素材を変える前に content_lock.py take。色はチームの車の色を差し色に、暗い地。文字とロゴは入れない。
4. body のとき、今の動き（FPose）をそのまま新しい体の骨に入れる。部品の伸び縮みは無くなるので、骨の長さが合わない所が見えるようになる。その数を記録する（直すのは第2段）。
5. 確かめる（変えた所だけ）: legacy でビット一致（ダイジェスト 7 種と SIMAPP、P1 の画像）、ビルドと run_checks.py --level quick --changed、P1〜P4 の決めた秒の画像を legacy と body で並べる、姿勢のハッシュの再現、重さ（P1 の 10 秒）。
6. 報告して止まる: 今と新しい体の並べた画像（来るところ、作業、待つ、引き上げ）、服と色と体格、重さ、見えるようになった骨の長さのずれ。KJ の返事を待つ。

## 第2段: GT3 で段取りと動きを作り直す
1. 1 回の停止の段取りを記録から作る部品（例 PitStopPlan.h）: 停止の始まり、作業の終わり、給油の始まりと終わり、リリース、箱を出た時刻を記録から読み、各役割の動き（来る、構える、上げる、前のタイヤ、後ろへ移る、後ろのタイヤ、下ろす、合図、見送る、タイヤを持って戻る）の区間に割り付ける。記録にまだ無い先の時刻は待つ姿勢でつなぎ、記録に出た時点からの姿勢は、あとから同じフレームを見ても同じになるようにする（どのフレームも、そのフレームまでの記録と停止の番号だけで決まる）。タイヤを替えない停止、給油だけの停止、作業しない停止（記録で何も変わらない）も扱う。
2. 骨の長さを守る体の解き方（例 PitCrewSolve.h）: 足を床に固定して置き、骨盤の高さと傾きを足と手の目標から決め、背中と首を曲げ、脚と腕を 2 本の骨の IK で解く。膝の向きは足の向きから、肘の向きは作業の向きから決める。あとから関節だけを押す処理は使わない。車体・タイヤ・車線から離すのは、立つ位置と構えを停止の前に決める段で行い、その停止の間は変えない。はまらない役割は、その停止では来ない。
3. 部品の向き: 骨の回りの向きは、#99 の骨組みの元の向きからの回し方（スイング・ツイスト）で決め、胴の右向きに頼らない。
4. 手と道具とタイヤ: 工具（インパクトレンチ）、エアジャッキのホース、合図の板、給油のノズルは手に付ける。タイヤは、持っている間は両手の取っ手（トレッドの上の 2 点）で決まり、置く・転がすときは床を転がる。外したタイヤは置いた場所に残り、作業員が戻るときに持って帰る（Road も同じ。Formula は第3段で）。
5. 動き: 歩きと小走りの速さに上限、止まる・曲がる前に足を踏み替える、走り出しと止まりに加速と減速を持たせる、構えに入る前に体を沈める、レンチを当てる前に手を伸ばして合わせる、ジャッキの係は車が上がるのを見る、合図の係はレーンを見てからリリースで板を上げる、待つ間は体重を移し車と隣の箱を見る、人ごとに少しずつ時刻をずらす（箱・役割・停止の番号から決まる値）。給油の係は fuel_kg が増えている間だけ給油口に付く。
6. 確かめる（変えた所だけ）: ビルドと run_checks.py --level quick --changed、legacy でビット一致、P1〜P3 の決めた秒の画像と連番を legacy と v2 で並べる、上の「合格の基準」を P1〜P3 の全フレームで測る、姿勢のハッシュの再現（一時停止、巻き戻し、早送り、別の停止を見てから戻る）、重さ（P1 の 10 秒）。crew_motion_test.cpp に新しい曲線の試験を足して回す。
7. 報告して止まる: 前後の連番（来るところ、上げる、前、後ろへ、後ろ、下ろす、合図、見送る、戻る）、給油のある停止、合格の基準の表、段取りのずれが無くなったこと（第0段の表と並べる）、重さ。動きの強さや速さの値は 1 か所の表にまとめ、KJ が変えたい値を言えるようにする。KJ の返事を待つ。

## 第3段: Road と Formula に広げる
1. Road（全車種の寸法は RoadPitDimensions の JSON から）: 油圧の台と手元のスイッチ、5 本のボルトを回る手、狭い箱。P4 で第2段と同じ確かめをする。
2. Formula（F1 の作り直しが master に入ってから。まだなら飛ばして止まり、KJ に聞く）: 各角 2 人とジャッキ 2 人、3 秒の作業を記録に合わせる、信号灯は今のまま。P5 で同じ確かめをする。
3. 報告して止まる。

## 第4段: 仕上げ
1. 遠くの作業員は #99 の簡略形を使う。24 箱で同時に作業する場面（セーフティーカーの作業が master にあれば、その下の停止も）で重さを測る。
2. Shipping をビルドし、P1・P4・P5 を撮って Development と同じことを確かめる。check_budget.py の S1〜S4。
3. master に入れる前の確認は run_checks.py --level merge --changed と CI。フルレースの一括の確認は、見込みの時間を書いて KJ の「はい」のあと 1 回だけ。
4. 報告して止まる: 全部の段のまとめ、残った弱いところ、スイッチを既定にするかどうかの判断材料。既定にするのは KJ が言ってから。

## 報告の形（どの段も）
- 最初の 1 文に、その段で分かったことと KJ にしてほしいこと。
- 前後の画像の縮小版の場所、合格の基準の表、走らせた確認と時間、走らせなかった確認と理由。
- 準備で記録したもの（ブランチ、master、ショートカット）が変わっていないこと。
- 最後に HANDOFF.md の書き方で、次のセッションが続けられるよう、作業フォルダ、ブランチ、基準のコミット、次の段、止まっている理由を書く。
```

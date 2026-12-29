# 性格の違うサーキットを足すプロンプト

2026-12-29 作成。KJ の依頼「異なる特性のサーキット：高速型、テクニカル、市街地、起伏の激しいコース。車やドライバーの相性によって結果が変わる」を受けて書いた。Claude Code、Codex、ほかの AI のどれに貼ってもよい 1 つの文書。KJPC の Racing のフォルダで、下の「プロンプト」の節を貼る。プロンプトは自分でこのブランチ（`circuits-prompt-2026-12-29`）を取りに行く。

同じ日に KJ が頼んだほかの 3 つ（チーム代表モード、メカニカルトラブル、ドライバーの能力の個性）は別のプロンプト。このプロンプトはコースだけを扱い、ドライバーの新しい能力（雨に強い、予選が得意など）は足さない。

## これは何か
今の Racing のコースは青山リング 1 本だけ。架空のコースを 4 本（高速型・テクニカル・市街地・起伏）足し、構成の画面で選べるようにする。相性は、車とドライバーの数字をコースごとに足し引きして作らず、コースの形そのもの（直線の長さ、ブレーキの回数、角の速さ、壁の近さ、坂）から、今のシミュレーションの中で自然に出るようにする。

1. 第0段: 青山リングに結びついている所を全部調べ、Design Contract と 4 本の設計図を書く（コードは変えない）。→ 止まる
2. 第1段: コースを差し替えられる土台（Rust と道具）。青山リングの結果は 1 ビットも変えない。→ 止まる
3. 第2段: 1 本目（既定は高速型）のデータ、走行ラインの焼き込み、ピット、グリッド。Rust だけで走らせて確かめる。→ 止まる
4. 第3段: 観戦アプリでコースを選んで映す（構成の画面の行、会場、カメラ、ピット、文字）。→ 止まる
5. 第4段: 残りの 3 本（テクニカル → 市街地 → 起伏）。→ 止まる
6. 第5段: 相性を測って表にし、画面に 1 行ずつ出す。→ 止まる
7. 第6段: まとめと master の前の確認。→ 止まる

KJ が「止まらずに最後まで」と言ったら、段の終わりでは止まらず第6段の報告まで続ける（KJ 2026-12-29）。安全と失敗の止まる条件（ダイジェストが変わった、測った値が外れた、10 分を超える確認、ほかの作業とぶつかる）では止まる。push もマージもしない（KJ が言うまで）。

## 今のコードで分かったこと（2026-12-29 に origin/master `17703f3` を読んだ。KJPC では動かしていない）
- **シミュレーションの入口はコースを選べる形**: `RaceSession::new*`、FFI の `sim_race_create*`、WASM の `RaceView::from_json` は、コース・ピット・会場の JSON を文字列で受け取る。コースを選ぶ仕組み（コースの番号、構成の `track` の項目、起動オプション）はどこにも無い。
- **走行ラインの焼き込みが無いと、どのクラスのレースも作れない**: `crates/sim-core/src/racing_line.rs` の `from_baked_geometry` は、`baked_lines.rs` に（コースの形のハッシュ、車の形のハッシュ）の組が無いとエラーを返し、`world.rs` の `attach_baked_route_lines` を通る GT3・Road・Formula・混走のすべてで、レースの作成が止まる。焼き込みの道具 `tests/bake_lines.rs` は青山リングを読み、`LINES` の配列を丸ごと書き直す（2 本目を焼くと青山の分が消える）。ブレーキの踏み込みの上限 `baked_dive_limits.rs`（`ZONE_CAPS` は青山の 3 コーナー）は、無くても止まらない（その車は 1.00）。
- **青山リングの名前で分けている所**: `sim-session/src/lib.rs:1810, 1815`（Formula と Road の専用グリッド）、`sim-driver/src/driver.rs:913, 2093`（スタートの列と並びの通り道）、`sim-driver/src/rejoin.rs:792`（グラベルからの這い出し）。ほかのコースではこれらが黙って off になり、スタートが今と違う動きになる。監査（`docs/audit/2026-12-21/findings-2ab.md`、`findings-2cd.md`）も指摘済み。
- **青山の距離が数字で書いてある所**: `lateral.rs` の `AOYAMA_PAIRED_TURN_EXIT_S = 280` と `BLEND = 180`、`incident_history.rs:371` の 1 コーナーの出口 273 m、`lib.rs` の `race_rules()` のピットに入る合図 `call_s: 3300.0`（pit.json には無い）、`START_YIELD_RANGE_M` 1000、`IncidentCapture::supported_layout`（青山と 1 ビット同じ形でないと、出来事の記録と罰則が動かない）。
- **青山で測った 1 周あたりの表**: `race_setup.rs` の `measured()`（タイヤの寿命、燃料、`NOMINAL_LIFE_LAPS = 104`）、`mixed.rs` の `field_lap_s`、`lib.rs` の Road の並び（「乾いた青山で測った速さの遅い順」）。周の長さが違うと作戦と混走の周回数がずれる。
- **観戦アプリはファイルの名前が決め打ち**: `RaceStartup.cpp:591-599`、`RaceVenueStage.cpp:122, 150`、`RaceCameraRig.cpp:216`、`RaceAudioAcoustics.cpp:32`、`TrackMesh.cpp:76, 126`、`RaceQualifying.cpp`（予選 #103、コースの JSON を渡す）。`FTrackGeometry::IsAoyamaRing()`（長さ 4139.087 と S/F 0 で見分ける）で、観客席の配置表、景色、スポンサー、看板、草刈りの区画、ゴムの跡（`VenueLineT.inl`）を青山だけに出している。観客の大きいスタンド（`VenueFacilities.cpp:680`、`s = 3937 + 83 × 段`）だけはこの印が無く、ほかのコースでは変な所に立つ。
- **地形の大きさの上限**: `VenueScene.cpp:193-197` の格子の上限（320 × 14 m、まわりに 660 m）で、コースの外形はおよそ 3.1 km 四方まで。青山は 1.5 × 0.9 km。
- **地図は 1 枚**: `L_Expanded`（手で作った地図。太陽、空、青山の 600 m の切れ端）。`RaceStartup.cpp:325, 339` は地図の名前でグリッドの動きを変えている。
- **声と文字**: 場内放送（`tools/ue_build/render_venue_pa.py`）と実況（`render_race_speech.py`、`phase456_texts.py`）は録音済みで、青山の名前と形を話す。`RaceBroadcastIntro.cpp:51`、`RaceStartMenu.cpp:352` は「AOYAMA RING」と出す。角の話の表 `CornerTable.h` は曲がり具合から作るので、どのコースでも使える。
- **配布**: `tools/ue_build/distribution.json:38-43` と `package_app.ps1:173-179` が青山の 5 つのファイルを SimAssets に写す。
- **相性の元はもうある**:
  - 車: GT3 の 5 車種は本当に違う（`assets/vehicles/*.spec.json`。Ridge 620 Nm・空気抵抗 0.60・長いホイールベース、Flare 495 Nm・9250 rpm・後ろのダウンフォース 1.62・短いホイールベース）。Road は 17 車種（GR86 250 Nm から 1100 Nm 超まで）。BoP は無い。`variants.rs` の直線向き・角向き・軽量の組（青山で同じタイムに合わせたもの）も使える。
  - ドライバー: `DriverModel` の `pace`、`cornering_skill`、`braking_skill` は走りの計画に効いている（`planner.rs`）。ブレーキの多いコースでは `braking_skill`、角の多いコースでは `cornering_skill` が、新しいコード無しで効くはず。`wet_skill` はどこにも効いていない（能力の個性のプロンプトの範囲）。
  - タイヤと燃料: 滑りの仕事と熱から計算しているので、ブレーキと角の多いコースほど減る（コースごとの係数は無い）。
  - 坂: 車は 3 次元の剛体で、上りの重さ、頂上で浮く、谷で沈むは物理で出る。ただし速さの計画（`sim-line/src/speed.rs`）には坂が入っていない（`planner.rs:6-8` に「下りのブレーキは少し甘い」と書いてある）。青山の坂は最大およそ 4%。
  - 壁: `venue.json` の壁は当たる面として入っている（製品では on）。ただしドライバーは壁を見ていない。

## KJ が変えられる既定の値（プロンプトの「既定の値」の節が正本）
1. 足す順: 高速型 → テクニカル → 市街地 → 起伏。高速型を先にするのは、形が素直で土台の確かめに向き、車の違い（力と空気抵抗）が一番はっきり出るから。起伏を最後にするのは、速さの計画に坂が入っていないため。
2. 名前（すべて架空。第0段で同じ名前の実在のコースが無いか確かめる）: 高速型「Hayakaze Speedway」（約 5.2 km）、テクニカル「Tsuzura Park」（約 3.6 km）、市街地「Akarimachi Street Circuit」（約 3.3 km）、起伏「Yamabiko Ridge」（約 4.4 km、高低差 約 60 m、坂は最大 7%）。
3. 相性の作り方: 車とドライバーの数字はコースごとに変えない。相性はコースの形から出す。相性が小さすぎたら、車ではなく新しいコースの形を直す。
4. 市街地: 壁が近く（白線の外 1.5〜3 m）、退避路はほぼ無い。路面のグリップは少し低い（アスファルト 0.97、新しいコースだけ）。ドライバーは壁を見ていないので、当たりが多ければ止まって KJ に聞く（走りの判断を変えるのは KJ の「はい」のあと）。
5. 起伏: 坂は最大 7%。下りのブレーキで行き過ぎが出たら止まって KJ に聞く（速さの計画に坂を足すと、青山の結果も変わりうるため）。
6. 構成の画面: RACE のまとまりの Laps の前に「Track」の行。既定は青山リング。保存は `RaceSetup.json` の `"track": "aoyama_ring"`（無い古いファイルは青山）。起動オプション `-SimAppTrack=<id>`（その回だけ）。行の下に、コースの性格を 1 行（例「High speed · 5.2 km · 3 long straights」）。
7. 周回数: 3〜30 周の選び方は今のまま。コースごとの既定の周回数は、GT3 のレースの時間が青山 8 周に近くなる数。
8. 会場: 新しいコースには、どのコースにも共通の物（路面、縁石、壁、地形、ピットの建物とガレージ、スタートの門、旗の係の小屋、S/F の観客席 1 つ、木）を自動で置く。市街地は建物の箱とフェンス（看板の文字とロゴは無し）、起伏は地形をコースの高さに合わせる。青山の手で置いた物は青山だけ。
9. 声と文字: 新しいコースでは青山の名前と形を話す録音を流さない。コースの名前と性格は字幕と画面の文字だけ（声を作るのが 10 分以内に収まるなら声も）。
10. シリーズ: 全ラウンド同じコース（今のまま）。ラウンドごとにコースを変えるのは、あとの作業。
11. 製品の既定: 青山リングのまま。デスクトップの配布に入れるのは KJ が言ってから。

## ほかの作業と、いつ貼るか（2026-12-29 時点）
- **今すぐ貼ってよい**。第0段は読むだけ。
- **予選 #103 は master に入った**（`17703f3`、ABI 11）。このプロンプトは予選が使うコースも同じに切り替える（`RaceQualifying.cpp`）。
- **コースの地面 #102（KJPC で動いている）**: 第0〜2段は Rust と assets と道具だけなので並べてよい。第3段（`VenueScene.cpp`、`VenueGround.h`、`TrackMesh.cpp`、`VenueFacilities.cpp`、`RaceField.cpp`、`VenueLandscape.inl`、`VenueTracksideSites.h`、`VenueBackdropSites.h`、`CourseLook.h`、`bake_aoyama_aggregate.py`、`package_app.ps1` が重なる）は、#102 が master に入ってから。プロンプトが自分で調べて止まる。
- **ドライバーの姿 #99（KJPC で動いている）**: 第0〜2段は並べてよい。第3段の FFI と `SimWorker.cpp` は、#99 の動きの段（sim-ffi と `SimWorker.cpp`）と同時にしない。ABI はあとから入る方が次の番号。
- **まだ貼っていないもの**: セーフティカー #95（`lib.rs`、`incidents.rs`、`driver.rs`、`SimWorker`）と天気と時刻 #97（`lib.rs`、`incidents.rs`、`driver.rs`、`CourseLook.h`、`VenueMotion.h`、`aoyama_environment.py`）は、第1段（名前と距離の決め打ちを外す所が `lib.rs`、`driver.rs`、`incidents` と重なる）と同時にしない。どちらかを先に。ピットの作業員 #104（`PitCrewSetup.cpp`、`race_setup.rs`、`lib.rs`）は、第1段と第3段を同時にしない。

## KJPC で確かめるとき KJ ができること
- 既定の値を変えたいときは、プロンプトの後ろに一言足して貼る（例「市街地を先に」「名前は〇〇」「シリーズでコースを回して」）。
- 第3段のあと、構成の画面で新しいコースを選び、映り方を見る（止まらずに最後までのときは、各段の報告の画像をあとで見る）。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）に、性格の違う架空のサーキットを 4 本足し、観戦アプリで選べるようにしてください。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2026-12-29 の master `17703f3` を読んで書いた。そこには予選 #103（ABI 11）、作戦 #94、個性 #93、罰則 #96、途中から再開 #91 が入っている）。KJ の依頼は次のとおりです（2026-12-29）。
- 「異なる特性のサーキット：高速型、テクニカル、市街地、起伏の激しいコース。車やドライバーの相性によって結果が変わる。」
コースの名前、足す順、市街地の壁の近さなどは決まっていません。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進めてください。ドライバーの新しい能力（雨に強い、予選が得意、スタートが上手いなど）は別のプロンプトが足すので、ここでは足しません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 青山リングに結びついている所を全部調べ、Design Contract と 4 本の設計図を書く（コードは変えない）。→ 止まる
- 第1段: コースを差し替えられる土台（Rust と道具）。青山リングの結果は 1 ビットも変えない。→ 止まる
- 第2段: 1 本目（既定は高速型）のデータ、走行ラインの焼き込み、ピット、グリッド。Rust だけで短く走らせて確かめる。→ 止まる
- 第3段: 観戦アプリでコースを選んで映す。→ 止まる
- 第4段: 残りの 3 本。→ 止まる
- 第5段: 相性を測って表にし、画面に出す。→ 止まる
- 第6段: まとめと master の前の確認。→ 止まる
KJ が「止まらずに最後まで」と言ったら、段の終わりでは止まらず、第6段の報告まで続けます（KJ 2026-12-29）。画像と数は各段の報告に残し、KJ があとで見ます。下の「止まる条件」に当たったときは、そこで止まります。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（車の形、音、ほかの crate、青山の見た目）は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。Rust → 変えた crate の試験だけ（`cargo test --release -p sim-track -- <名前>` のように関わる試験に絞る）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。sim-* のレースの計算か assets のコースに触れたら、製品プリセットのダイジェスト 7 種を 1 回（`py -I tools/check/run_checks.py --only product-digests`、前回は約 322 秒）。FFI → `cargo test --release -p sim-ffi --test header` と、足した関数の試験だけ。UE の C++ → ビルドと `run_checks.py --level quick --changed`。画像は描き方を変えた画面と、新しいコースの固定視点だけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、visual-all、速さの測定 speed の全部、長い組、走行ラインの焼き込みが 10 分を超えるとき）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: 新しいコースは、1 台の 2 周（1 周目は助走）、スタートから 1 コーナーの先まで（60 秒）、ピットの入口から出口まで、の短い場面で確かめる。レースを頭から最後まで走らせない。途中から見たいときは docs/snapshot/README.md の保存と復元を使う。
5. ログを詳しく残す: 走らせた回ごとに target\circuits-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、コース、ログ、CSV（1 周と 3 区間のタイム、最高速、ブレーキの回数、コースの外に出た回数、壁に当たった回数と強さ、坂での行き過ぎ、接触、タイヤの減りと燃料）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、速さを測らない（数字が使えなくなる）。同じ確認を 2 回走らせない。
8. ゲートは緩めない: 青山リングのダイジェスト（race_digest、製品プリセット 7 種、SIMAPP の S1〜S4、ネイティブと WASM の一致）と、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。新しいコースのダイジェストは、`tools/check/digests.json` に新しい名前で足す（青山の値は書き換えない）。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. 足す順: 高速型 → テクニカル → 市街地 → 起伏。
2. 4 本の姿（すべて架空。実在のコースの形をなぞらない。DECISIONS.md の ADR-0006 と IP Policy を守る。第0段で、同じ名前か、見て分かるほど似た形の実在のコースが無いか確かめ、あれば名前か形を変える）:
   - 高速型「Hayakaze Speedway」: 約 5.2 km。長い直線 3 本（最長 1.1 km 前後）、高速の曲がり、強いブレーキ 2〜3 か所、ゆるい傾斜 1 つ。高低差 10 m 以下。幅 14〜16 m。
   - テクニカル「Tsuzura Park」: 約 3.6 km。角 14〜16、最長の直線 450 m 前後、S 字、ヘアピン 2、ブレーキからすぐ曲がる角が多い。高低差 15 m 以下。幅 11〜13 m。
   - 市街地「Akarimachi Street Circuit」: 約 3.3 km。直角の角が多い、短い直線、幅 10〜12 m、壁は白線の外 1.5〜3 m、退避路はほぼ無し（大きいブレーキの先だけ逃げ道を残す）。平ら（高低差 5 m 以下）。路面のグリップは少し低い（アスファルト 0.97。新しいコースのデータに持たせ、青山には入れない）。
   - 起伏「Yamabiko Ridge」: 約 4.4 km。高低差 約 60 m、坂は最大 7%、見通しの悪い頂上 2、谷の底のブレーキ 1、下りのヘアピン 1。幅 12〜14 m。
   - どれも、外形は地形の上限（約 3.1 km 四方）に収める。S/F の後ろに 24 台のグリッドが入る直線（約 220 m 以上）と、24 の箱が入るピット（箱の間 15 m）を持つ。
3. 相性の作り方: 車（`assets/vehicles`）とドライバーの数字は、コースごとに足し引きしない。相性はコースの形と路面（新しいコースのデータ）から出す。第5段で相性が小さすぎたら、新しいコースの形（直線の長さ、角の速さ、ブレーキの数）を直す。車の値を変えると青山の結果が変わるので、変えない。
4. 市街地の壁: ドライバーは壁を見ていない（sim-driver）。短い場面で壁に当たる回数を測り、1 台 1 周あたり 0.05 回を超えたら、壁を離すか角を広げる。それでも直らなければ止まって KJ に聞く（走りの判断を変えるのは KJ の「はい」のあと）。
5. 起伏の坂: 速さの計画（`sim-line/src/speed.rs`）に坂は入っていない。下りのブレーキで白線の外に 1 m 以上はみ出す回数が、平らな所の 1.5 倍を超えたら、坂をゆるめる。それでも直らなければ止まって KJ に聞く（計画に坂を足すと、坂のある青山の結果も変わるので、足すなら新しいコースだけのスイッチの裏にする案を、時間の見込みと一緒に出す）。
6. 構成の画面: RACE のまとまりの Laps の前に「Track」の行（青山リングと 4 本。まだできていないコースは出さない）。既定は青山リング。保存は `RaceSetup.json` の `"track": "aoyama_ring"`（無い古いファイルは青山として読む）。起動オプション `-SimAppTrack=<id>`（その回だけ、保存しない。SimAppOptionTable.inl と docs/simapp-options.md に 1 行）。行の下に、コースの性格を 1 行（英語。例「High speed · 5.2 km · 3 long straights」）。予選 #103 も同じコースで走る。今の自動の起動・試乗・ガレージは、起動オプションで渡したときだけ別のコースにする。
7. 周回数: 3〜30 周の選び方は今のまま。コースごとの既定の周回数は、GT3 のレースの時間が青山の 8 周に近くなる数（コースのデータに持たせる）。今の `Plan.Laps == 8` でピットを決めている所（RaceStartup.cpp:582）は、コースごとの既定の周回数で読み替え、青山では今と同じ動きにする。
8. 会場: どのコースにも共通の物を、コースのデータから自動で置く（路面、縁石、壁、地形、ピットの建物とガレージ、スタートの門、旗の係の小屋、S/F の観客席 1 つ、木）。市街地は建物の箱、フェンス、歩道、街灯（看板の文字、ロゴ、実在の店や会社の名前は無し）。起伏は地形をコースの高さに合わせ、木を多めに。テクニカルと高速型は、ヘアピンと長い直線の終わりに観客の土手。青山の手で置いた物（`IsAoyamaRing()` の中のもの）は青山だけ。印の無い大きいスタンド（VenueFacilities.cpp:680）は青山の印の中へ入れる（青山の見た目は 1 画素も変えない）。手で作った地図 L_Expanded の青山の切れ端は、ほかのコースでは隠す。重さの上限（docs/perf/budget.json）は緩めない。
9. カメラ: `tools/tracks/make_cameras.py` で作る（今と同じ道具）。視線の検査（tools/check_trackside_sight.py など）をコースを選べるようにして通す。
10. 声と文字: 新しいコースでは、青山の名前と形を話す録音（場内放送と実況の、コースの話と角の説明）を流さない。コースの名前と性格は、放送の始まりの画面と字幕と画面の文字だけ。声を今の手順で作るのが 10 分以内に収まるなら、コースの名前の 1 行だけ声も作る。
11. 作戦と混走: 青山で測った 1 周あたりの表（タイヤの寿命、燃料、1 周の時間）は、コースごとに測ってコースのデータに持たせる。青山の値はそのまま写す（1 ビットも変えない）。
12. シリーズ: 全ラウンド同じコース（今のまま）。シリーズの記録にコースの名前を残すだけ。ラウンドごとにコースを変えるのは、あとの作業。
13. 製品の既定: 青山リングのまま。配布版、デスクトップのショートカットには入れない（KJ が言ってから）。
14. 名前と数字の場所: コースごとの決まり（グリッドの形、ピットに入る合図の位置、1 コーナーの出口、スタートの通り道の区間、周回数、測った表、路面のグリップ、性格の 1 行、会場の置き方）は、新しいファイル `assets/tracks/<id>.rules.json` に置く案を土台にする（今のコースの JSON の形は変えない。変えるとスキーマの版が上がる）。コースの一覧は `assets/tracks/tracks.json`。どう持たせるかは第0段で決める。

## 言葉の意味
- コースのファイル: `assets/tracks/<id>.{track,pit,venue,frames,cameras}.json`（今と同じ 5 つ）と、足す `<id>.rules.json`。
- 走行ラインの焼き込み: `crates/sim-core/src/baked_lines.rs` の表と、それを作る `tests/bake_lines.rs`。コースの形のハッシュ（racing_line.rs の `track_hash`）と車の形のハッシュの組で引く。
- 青山の決め打ち: 上の「今のコードで分かったこと」に挙げた、名前の比べ、距離の数字、1 周あたりの表、ファイルの名前、`IsAoyamaRing()`、地図の名前。
- 相性: 同じ車・同じドライバーが、コースによって速さの順が入れ替わること。
- 製品プリセットのダイジェスト 7 種、S1〜S4: tools/check/run_checks.py と tools/check/digests.json のもの。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1 を走らせること（新しいコースのファイルを distribution.json に書き足すのはよい）。製品の既定のコースを変えること。
- 青山リングのレースを変えること。製品プリセット 7 種、S1〜S4、ネイティブと WASM のダイジェストは 1 ビットも変えない。青山の 5 つのファイル、`baked_lines.rs` の青山の行、`baked_dive_limits.rs` の青山の行を書き換えること（新しいコースの分は別のファイルか、後ろに足す）。
- 走りの判断と車の計算（crates/sim-driver の判断、crates/sim-vehicle、sim-line の速さの計画）の中身を変えること。名前の比べを「コースのデータの印」に置き換えるのはよい（青山で同じ値・同じ分かれ方になること）。
- 車（assets/vehicles）、タイヤ（assets/tyres）、ドライバーの数字を、相性のために変えること。
- 新しい crate や外のライブラリを足すこと。
- ue\Content の今ある物を上書きすること（必要なら写しで作り、`py -I tools\worktree\content_lock.py take` の手順に従う）。
- 実在のコースの名前と形、実在の街や店や会社の名前とロゴ、実在の人の名前を出すこと。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4 で、まだ master に入っていない作業が、crates/sim-session/src/lib.rs（race_rules、Formula と Road のグリッド、IncidentCapture）、incident_history.rs、incidents.rs、race_setup.rs、mixed.rs、crates/sim-driver/src/driver.rs・rejoin.rs・lateral.rs、crates/sim-core/src/racing_line.rs・baked_lines.rs・baked_dive_limits.rs・world.rs、crates/sim-ffi/、ue/Source/RaceSpectator/ の RaceStartup.cpp、RaceVenueStage.cpp、RaceCameraRig.cpp、RaceAudioAcoustics.cpp、RaceQualifying.cpp、TrackMesh.*、RaceFiles.h、Venue*.*、RaceField.cpp、PitCrewSetup.cpp、RaceSetup*.*、SimWorker.*、RaceBroadcastIntro.*、RaceStartMenu.cpp、RaceAudio*.*、CourseLook.h、tools/ue_python/*aoyama*、bake_aoyama_*.py、tools/ue_build/distribution.json を変えている。とくに:
  - コースの地面（course-ground-*、#102）が走っているか master に入っていなければ、第0〜2段まで進め、第3段の前で止まる。
  - セーフティカー（safety-car-*、#95）か天気と時刻（weather-time-*、#97）が走っていたら、第0段まで進めて止まり、どちらを先にするか聞く。
  - ドライバーの姿（driver-*、#99）は、sim-ffi と SimWorker.cpp を変える段と、第3段の FFI を同時にしない（どちらかが master に入ってから。ABI の番号もあとから入る方が次の番号にする）。
  - ピットの作業員（pit-crew-*、#104）が走っていたら、第1段と第3段の前で止まって聞く。
- 青山リングのダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 同じ種・同じコースで 2 回走らせた結果が 1 tick でも違う。
- 新しいコースの走行ラインの焼き込みが、1 車種あたり 10 分を超える見込み（先に時間を書いて聞く）。
- 新しいコースの短い場面で、1 台の 2 周を走りきれない車種がある、スタートから 60 秒の接触が青山の 1.5 倍を超える、ピットに入れない・出られない車がいる。2 回直しても直らない。
- 市街地の壁、起伏の坂が、既定の値 4・5 の直し方で直らない。
- 重さの上限を 2 回直しても超える。上限を緩めたくなったとき。
- 第0〜5段の終わり（KJ が「止まらずに最後まで」と言ったときは、ここでは止まらない）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。コースの地面 #102、ドライバーの姿 #99、セーフティカー #95、天気と時刻 #97、ピットの作業員 #104 が master に入ったかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE を動かしているほかのセッションがあるかも書く（時間を測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name circuits -Branch circuits-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin circuits-prompt-2026-12-29` と `git checkout origin/circuits-prompt-2026-12-29 -- docs/circuits/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\circuits-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\circuits\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、6 節の座標、7 節、9 節、10 節、ビルドの再利用）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR-0006 と IP Policy、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. コースのデータ: assets/tracks/README.md（制御点の間隔の決まり 2 つ、`crates/sim-track/tests/io.rs` が検査する）、青山の 5 つのファイル、crates/sim-track（definition.rs、pit.rs の PitLaneDef と is_valid、venue.rs、venue_surface.rs、surface.rs、coord.rs）、`crates/sim-track/examples/track_frames.rs`、tools/tracks/make_cameras.py と densify_corners.py。
3. 走行ラインと焼き込み: crates/sim-core/src/racing_line.rs（from_baked_geometry、track_hash）、baked_lines.rs、baked_dive_limits.rs、tests/bake_lines.rs、tests/bake_dive_limits.rs、world.rs の attach_baked_route_lines。
4. 青山の決め打ち: sim-session/src/lib.rs（race_rules、1450〜1484 の IncidentCapture、1810〜1815、ROAD_GRID、REAL_GRID_POSITION_M、GRID_D_LAT_M）、incident_history.rs:371、race_setup.rs（measured、NOMINAL_LIFE_LAPS、LAPS、pit_window）、mixed.rs（field_lap_s）、sim-driver の driver.rs:913・2093・START_YIELD_RANGE_M、rejoin.rs:792、lateral.rs:245〜325、sim-ffi の D_LAT_M、docs/penalty/2026-12-28/DESIGN-CONTRACT.md の 1 コーナーの区間、docs/audit/2026-12-21/ の findings-2ab.md と findings-2cd.md。
5. 相性の元: assets/vehicles/*.spec.json、sim-core/src/variants.rs、docs/phase-5-car-variation.md、docs/overtaking-v3-step1.md、sim-driver/src/model.rs と planner.rs（pace、cornering_skill、braking_skill、6〜8 行目の坂の注意）、sim-session/src/personas.rs、sim-vehicle/src/consumable.rs、sim-line/src/speed.rs、sim-core/src/venue_wall.rs。
6. 観戦アプリ: RaceFiles.h、RaceStartup.cpp（ReadRaceFiles、325・339 の地図の名前、582 の周回数）、RaceVenueStage.cpp、RaceCameraRig.cpp、RaceDirector、RaceAudioAcoustics.cpp、RaceQualifying.cpp、TrackMesh.*（IsAoyamaRing、隣のファイルを探す所、464 のゴムの跡）、VenueScene.cpp（193〜197 の地形の上限、366〜394）、VenueFacilities.cpp（181、207、597、680、749、782〜1077）、VenueLandscape.inl、VenueGround.h、VenueTracksideSites.h、VenueBackdropSites.h、VenueSpectatorBanks.h、VenueSponsors.h、VenueLocalLandmarks.inl、PitCrewSetup.cpp、RaceField.cpp、RaceSetup.*・RaceSetupTable.inl・RaceSetupDesk.*・RaceSetupScreen.*・RaceSetupSelfTest.*、SeriesStore.h、RaceSeriesDesk.*、RaceAudio.h の bAoyama、RaceAudioSpeechTopics.cpp、RaceBroadcastIntro.cpp、RaceStartMenu.cpp、RaceGridShow.cpp、RaceHudDesk.cpp の地図、RoadConsoleArt.h。tools/ue_python/build_scene.py と build_aoyama_*.py、aoyama_environment.py、tools/ue_build/content-manifest.json、distribution.json、tools/ue_build/corner_table.py。docs/perf/budget.json、docs/optimize/structure-baseline.json（大きい関数は大きくしない）。
7. 予選と構成（同じ所を触る）: docs/qualifying/、docs/race-setup/2026-12-27/DESIGN-CONTRACT.md（「将来の項目は 1 行足す」）。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: 調べて、Design Contract と設計図を書く（コードは変えない）
1. docs/circuits/YYYY-MM-DD/00-inventory.md に、準備 4 の結果と、青山の決め打ちの表を書く（ファイルと行の番号、何をしているか、ほかのコースでどうなるか、どう置き換えるか、青山で同じになる理由）。「今のコードで分かったこと」は 2026-12-29 の master で調べたもの。今の master で 1 つずつ確かめ直し、増えた所・消えた所を書く。名前で探す（`aoyama`、`Aoyama Ring`、`IsAoyamaRing`、`bAoyama`、`4139`、`3300`、`273`、`280`、`3937`）だけでなく、距離の数字で決め打ちしている所も探す。
2. docs/circuits/YYYY-MM-DD/DESIGN-CONTRACT.md を書く。決めること（「既定の値」を土台に、調べた結果で直す。直したら理由を書く）:
   - コースの一覧と決まりのファイルの形（既定の値 14）。読み込むのはどこか（sim-session、FFI、WASM、UE、道具）。決まりのファイルが無いときは、青山の今の値（青山の決まりのファイルにも同じ値を書く）。
   - 青山の決め打ちを 1 つずつ、どの印・どの数字に置き換えるか。青山の値が 1 ビットも変わらないこと（浮動小数点の値は同じ書き方、分かれ方は同じ順）。
   - 焼き込み: 新しいコースの分を別の表（例 `baked_lines_<id>.rs`）に置き、引くときは全部の表から探す。焼き込みの道具にコースを選ぶ引数を足し、青山の行を書き換えない。1 車種あたりの焼き込みの時間の見込み。
   - FFI: コースの決まりを渡す方法（足すだけ。ABI は 12、ほかの作業が先に上げていればその次）。UE はコースの id からファイルを選ぶ。
   - 4 本の設計図: 各コースの中心線を作る道具の案（例 `tools/tracks/make_track.py`。曲がりの列（直線の長さ、角の半径と角度、傾き、坂）から中心線と断面を作り、制御点の間隔の決まり 2 つを満たす）。それぞれの平面図と高さの図（画像）、長さ、角の数、最長の直線、高低差、最大の坂、幅、退避路、壁、ピットの入口と出口、グリッドの直線の長さ、外形の大きさ。実在のコースに似ていないことの確かめ方。
   - 相性の測り方と合格の値（第5段）: C1 GT3 の 5 車種の 1 台の 1 周のタイムの順が、5 本のうち少なくとも 2 本で青山と違う。C2 高速型で最高速の高い車種が、テクニカルより順位を上げる（GT3 と Road で）。C3 `braking_skill` と `cornering_skill` を ±0.1 動かしたときのタイムの差が、テクニカルと市街地で高速型の 1.5 倍以上。C4 同じ車と同じドライバーで、コースごとのタイヤの減りと燃料の差を表にする（合格の値は置かず、数を出す）。測る前に値を書いておく。
   - 合格の値（新しいコース）: T1 青山のダイジェストが全部同じ。T2 同じ種で 2 回同じ。T3 各クラスの全車種が 1 台の 2 周を走りきる、白線の外に 1 m 以上はみ出すのが 1 周 1 回以下。T4 スタートから 60 秒の接触（1 kN 以上の始まり）と止まった車が、青山の 1.5 倍以内（3 つの種、クラスごと）。T5 24 台がピットに入って出られる（ピットの入口から出口までの短い場面）。T6 市街地の壁、起伏の坂（既定の値 4・5）。T7 重さの上限の中（第3段と第4段で、新しいコースの固定視点 3 つ）。
   - 観戦アプリ: 構成の行、ファイルの選び方、`IsAoyamaRing()` の中と外、共通の会場の物の置き方、地図の切れ端を隠す方法、声と文字、予選との合わせ方。大きい関数を大きくしない置き場所（新しいファイル）。
3. ここで止まり、KJ に 00-inventory.md と DESIGN-CONTRACT.md の要点と、4 本の平面図を報告する。KJ が「進めて」と言ったら第1段へ（「止まらずに最後まで」なら止まらない）。

## 第1段: コースを差し替えられる土台（青山の結果は 1 ビットも変えない）
1. コースの一覧と決まりのファイル（青山の分）を作り、読み込む道を作る。青山の決め打ち（名前の比べ、距離の数字、1 周あたりの表、IncidentCapture の形の比べ）を、決まりのファイルの値に置き換える。青山では同じ値・同じ分かれ方になる。
2. 焼き込みの道具にコースを選ぶ引数を足し、新しいコースの分を別の表に書くようにする。青山の表を作り直して、1 バイトも変わらないことを確かめる（10 分を超えるなら先に聞く）。
3. 中心線を作る道具（Design Contract の案）と、その試験。
4. 確かめる: 変えた crate の試験だけ、製品プリセットのダイジェスト 7 種を 1 回、ネイティブと WASM の race_digest を 1 回（同じこと）。
5. docs/circuits/YYYY-MM-DD/01-stage1-report.md に書き、ここで止まる。

## 第2段: 1 本目（既定は高速型）を Rust で走らせる
1. コースの 5 つのファイルと決まりのファイルを作る（track は道具で、frames は track_frames、cameras は make_cameras.py、pit と venue は設計図から）。`crates/sim-track/tests/io.rs` の決まりを新しいコースにも当てる。
2. 全クラスの車の形の走行ラインを焼き、ブレーキの上限も焼く（1 車種あたりの時間を記録）。
3. 短い場面で確かめる（記録を残す）: T2、T3（GT3 5 車種、Formula、Road の 17 車種の 1 台の 2 周）、T4、T5。1 周あたりの表（タイヤの寿命、燃料、1 周の時間）を測って決まりのファイルに書く。既定の周回数を決める。
4. 新しいコースのダイジェストを digests.json に新しい名前で足す。青山の 7 種を 1 回。
5. 02-stage2-report.md に書き、ここで止まる。

## 第3段: 観戦アプリでコースを選んで映す
1. ファイルの名前の決め打ちを、コースの id から選ぶ形にする（RaceFiles.h に 1 か所）。RaceStartup、RaceVenueStage、RaceCameraRig、RaceAudioAcoustics、RaceQualifying、TrackMesh の隣のファイルの探し方。
2. 構成の行（既定の値 6）、保存と読み込み、起動オプション、RaceSetupSelfTest に往復を足す。
3. 共通の会場の物（既定の値 8）、印の無いスタンドを青山の印の中へ、地図の切れ端を隠す、カメラ、ピットの建物とガレージと作業員、放送の始まりの画面と開始のメニューのコースの名前、声と文字（既定の値 10）、HUD の地図。
4. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。青山の SIMAPP のダイジェスト（S1〜S4）が同じこと、青山の固定視点の画像が今と同じこと。新しいコースで 1 回起動し、スタートから 60 秒、ピットの入口から出口、固定視点 3 つの画像、重さ（GPU と起動の時間、10 分以内の短い測り方で）。
5. 構成の画面と新しいコースの画像を docs に置き、03-stage3-report.md に書き、ここで止まる。

## 第4段: 残りの 3 本（テクニカル → 市街地 → 起伏）
1. 1 本ずつ、第2段と第3段の手順（データ、焼き込み、短い場面、1 周あたりの表、ダイジェスト、アプリでの起動と画像）。市街地は既定の値 4、起伏は既定の値 5 を測る。
2. 1 本が終わるたびに docs に短い報告を足す。3 本が終わったら 04-stage4-report.md にまとめ、ここで止まる。

## 第5段: 相性を測って表にし、画面に出す
1. 5 本のコースで、GT3 の 5 車種、Formula、Road の 17 車種の 1 台の 1 周のタイム（同じドライバーの値）と、`braking_skill`・`cornering_skill`・`pace` を ±0.1 動かしたときの差を測る（1 回 10 分以内に分け、記録を残す）。各コースで 3 つの種の短いレース（GT3、8 周）を走らせ、車種ごとの平均の順位を出す（10 分を超えるなら種を減らすか先に聞く）。
2. C1〜C4 に当てる。外れたら、新しいコースの形を直す（既定の値 3）。直したら、そのコースの焼き込みと短い場面だけをやり直す。
3. 決まりのファイルに、コースの性格の数（直線の割合、強いブレーキの数、角の速さの幅、壁の近さ、高低差）を書く。能力の個性のプロンプトがあとで読めるように、意味を docs に書く。
4. 画面: 構成の行の下の性格の 1 行、放送の始まりの画面に「コースの名前・種類・長さ」の 1 枚。
5. docs/circuits/YYYY-MM-DD/FIT.md に相性の表（コース × 車種のタイムと順位、能力の差の表、タイヤと燃料の差）を書き、05-stage5-report.md に書き、ここで止まる。

## 第6段: まとめと master の前の確認
1. 変えた入力に関わる検査だけ（`run_checks.py --level merge --changed`）。青山のダイジェスト（7 種、S1〜S4、ネイティブと WASM）が同じこと。
2. Shipping のビルドと、新しいコースの起動を 1 回ずつ（`distribution.json` に新しいコースのファイルを足したので、パッケージに入ることを確かめる。配布版とデスクトップには反映しない）。
3. HANDOFF.md と docs/circuits/YYYY-MM-DD/REPORT.md に、段ごとの結果、4 本の姿、既定の値（KJ が変えたものはその言葉と日付）、スイッチ、数、相性の表の要点、やめたこととその理由、あとの作業（シリーズでコースを回す、能力の個性との合わせ方、速さの計画に坂を足すか）を書く。
4. ここで止まって報告する。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 数の表（前→後、合格の値、合否）。新しいコースの平面図と固定視点の画像。
- 走らせた確認と時間、走らせなかった確認と理由。UE の起動とビルドの回数と時間。
- 気づいたが直していないこと（ほかの作業の範囲のもの）。

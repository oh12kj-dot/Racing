# レースの前に予選を入れるプロンプト

2026-12-28 作成、同じ日に改訂、2026-12-29 に master `ead95abe` に合わせて書き直した。KJ の決定「キー押下で飛ばせるようにして」「やっぱり予選は結果のみで良いです」を受けて書いた（最初の版の「最後の区間だけ映す」は KJ が取り下げた）。Claude Code、Codex、ほかの AI のどれに貼ってもよい 1 つの文書。KJPC の Racing のフォルダで、下の「プロンプト」の節を貼る。プロンプトは自分でこのブランチ（`qualifying-prompt-2026-12-28`）を取りに行く。

## これは何か
観戦アプリのレースの前に予選を足す。各車がレースと同じシミュレーションで 1 台ずつタイムアタックを走り、そのタイムの順でグリッドを決める。計算は裏で速く済ませ、画面には結果の表だけを出す（走りは映さない）。Enter で表を閉じてすぐグリッドへ進める。

1. 第0段: 今のグリッドの決め方、構成、記録と再生、カメラ、順位表、実況を調べ、Design Contract を書く（コードは変えない）。→ **止まる**
2. 第1段: Rust の予選の計算と、その順で作るレース（off は今とビット一致）。→ **止まる**
3. 第2段: FFI、構成の画面と保存、アプリの流れ、結果の表と先へ進むキー。→ **止まって KJ が見る**
4. 第3段: 実況の数行（スイッチの裏）。→ **止まる**
5. 第4段: まとめ。→ 止まる。製品の既定で予選を on にするのは KJ が言ってから

push もマージもしない（KJ が言うまで）。走りの判断と車の計算（sim-driver、sim-vehicle）は変えない。

## 今のコードで分かったこと（2026-12-28 に origin/master `a2289e55`、2026-12-29 に `ead95abe` を読んだ。KJPC では動かしていない）
- **12-29 の master**: ドライバーの個性 #93（ABI 8）、罰則 #96（ABI 9）、タイヤと燃料の作戦 #94（ABI 10、構成の `strategy_v2`、RULES の「Race Strategy」）、F1 の作り直し、構成の画面からのスタート（`21c08663`、`2bd2d0da`）が入った。ドライバーの並びは `lib.rs` の `race_drivers`（個性が on なら `personas::seated`）に、作戦のスタートのタイヤは `resolve` の最後の `team_strategy_v2::select_initial` にある。`select_initial` はクラスの中の位置でチームの好みを決めるので、予選の並べ替えはその前に入れ、燃料とスタートのタイヤを予選の順の枠で作り直す決まりにした。
- **今のグリッドは「予選の揺らぎ」で決まっている**: `crates/sim-session/src/lib.rs` の `seeded_field` が、ドライバーの能力の pace に `N(0, QUALI_NOISE = 0.06)` を足した値の順に並べ、車の番号 = グリッドの位置にしている。車種の並びは `race_setup.rs` の `grid_of`（GT3 は決まった並び、Road は `ROAD_GRID` で遅い車種が前、Formula は全車同じ）。予選が on のときは、この並べ替えを実際のタイムに置き換える。
- **レースの構成（#98）は master にある**: `RaceSetup`（構造体の末尾に 1 項目足す決まり）、`RaceSetupTable.inl`（画面の行）、`Saved\RaceSetup.json`、`SimRaceSetupV2`（`size` で版を見分ける）、`sim_race_setup_field`（UE は車を作る前に枠ごとの車種をこれで得る）。予選はこの上に 1 行と 1 項目を足す。
- **1 台のアタックの先例がある**: `examples/road_clean_pace.rs` が 1 台をスタートの 20 m 手前から走らせ、1 周目を捨てて計っている。構成は 1 台のレースも作れる。区間のタイムは `sim-race` の `lap_timer.rs` にあり、青山リングは 3 区間（長さの 34%・68% で区切る）。
- **計算は実時間より速い**: UE のワーカーは 60 Hz の tick を「できるだけ速く」進めて記録に書き、描画はそれを再生する（`SimWorker.h`）。24 台のレースで 1 tick 約 1〜4 ms（`docs/sim-speedup.md`）。1 台だけならずっと軽いので、24 台の予選は数秒〜十数秒の見込み（第1段で測る）。
- **1 周の時間**: 1 台の晴れの 1 周は GT3 85.5〜89.7 秒、Formula 70.7 秒、Road 105〜117 秒（`docs/race-setup/2026-12-27/03-stage2-measurements.md`）。予選は 1 台 2 周を裏で計算するだけなので、画面で待つのは計算の数秒〜十数秒と結果の表の 10 秒の見込み。
- **先へ進むキー**: レースの再生では Enter は使っていない（Space 一時停止、左右で 10 秒、上下で速さ、Esc、F8 など）。今のグリッドの場面は「決まったキー以外のどれでも始まる」（`RaceGridShow.cpp`）。予選は Enter にした。
- **途中から再開（#91）は master にある**: 予選の順を `Resolved` に足すと、保存の入力（`ResumeInputs`、`checkpoint_schema.rs`）にも入る。プロンプトに書いた。

## KJ が変えられる既定の値（プロンプトの「既定の値」の節が正本）
1. 予選の形: 1 台ずつ単独、アウトラップ 1 周 + 計測 1 周、1 回だけ。
2. 燃料とタイヤは全車同じ（クラスの今の開始の燃料、新品）。レースの燃料の作戦は、決まったグリッドの上で今の決まりで立てる。
3. タイムの出ない車はグリッドの後ろ。
4. 混走は構成の画面の「Mixed grid」で「予選順」（今と同じく速いクラスが前）と「遅いクラスが前」（速いクラスが後ろから追い上げる）を選べる。既定は予選順。どちらもクラスの間に 1 列あけ、各クラスの中は予選のタイム順（KJ 2026-12-28「遅いクラスを前に」）。第1段で最初の 2 周の接触を両方で測り、危なければ止まって KJ に聞く。Road もタイム順（今は遅い車種が前なので、抜き合いが減る。第1段で数を出す）。
5. 結果の表: 全車の順位、番号、名前、車種、タイム、ポールとの差を 1 枚に。計算のあいだはタイムが順に入っていく。
6. 結果の表は 10 秒、押さなければグリッドの場面へ進む。
7. 先へ進むキー: Enter（結果の表で押すとすぐグリッドへ。計算中に押すと、終わりしだい表を出さずにグリッドへ）。
8. 予選の既定は off。構成の画面に「Qualifying」の 1 行、`-SimAppQualifying=on|off`、`-SimAppQualifyingBoard=0..60`（秒）。
9. シリーズでもレースごとに予選、ポールに点は付けない。
10. 実況は最大 4 行、結果の表のあいだ（第3段）。

## ほかの作業と、いつ貼るか（2026-12-28 時点）
- **第0段は今すぐ貼ってよい**（読むだけ。ほかの作業とぶつからない）。
- **全段、今すぐ貼ってよい**（2026-12-29）。待っていた個性 #93 と作戦 #94 は master に入った。罰則 #96 と F1 も入っている。
- **コースの地面（#102）とは、どの段も並べてよい**。変えるファイルが重ならない。
- **ドライバーの姿（#99）とは、第0段と第1段は並べてよい**。第2段（sim-ffi に関数を足し、`SimWorker` を変える）は、#99 の動きの段（sim-ffi にハンドルの読み出しを足し、`SimWorker.cpp` と `SimRecording.h` を変える）と同時にしない。先に master に入った方のあとに進め、ABI はあとの方が次の番号にする。
- **セーフティカー（#95）とは、第2段を同時にしない**（どちらも `sim-ffi`、`SimWorker.*`、`RaceHud.*`）。**天気と時刻（#97）** とは並べてよい（予選は天気と時刻を読むだけ）。どちらもまだ master に入っていない。
- プロンプトの準備 4 が、まだ master に入っていない作業と、その作業が変えているファイルを調べ、ぶつかるときは第0段で止まって KJ に順番を聞く。

## 個性・作戦との分け方と、あとで予選を使う作業
- 個性 #93（master にある）: エントリーの中身（誰が乗るか）を個性が決め、並べ替えは予選が決める。第1段で `race_drivers` と `persona_lineup` が同じ順になることを試験にする。
- 作戦 #94（master にある）: スタートのタイヤは予選の順の枠で選ぶ。予選のタイヤを選ぶこと、決勝のスタートを予選のタイヤにする決まりは、あとの作業（作らない）。
- 罰則 #96: 予選のあとのグリッドの降格。
- シリーズ: ポールの点。

## KJPC で確かめるとき KJ ができること
- 結果の表の秒数、キー、既定の on・off を変えたいときは、プロンプトの後ろに一言（例「表は 5 秒」「キーは End」）を足して貼る。
- 第2段で止まったら、結果の表の見た目を見る。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリに、レースの前の予選を足してください。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2026-12-29 の master `ead95abe` に合わせて書き直した。そこにはドライバーの個性 #93、罰則 #96、タイヤと燃料の作戦 #94（ABI 10）、F1 の作り直し、構成の画面からのスタートが入っている）。KJ が決めたことは次のとおりです（2026-12-28）。
- 予選はレースと同じシミュレーションで走る。各車がタイムアタックを走り、そのタイムの順でレースのグリッドを決める。
- 予選は裏で速く計算し、画面には結果の表だけを出す。走りは映さない（KJ「やっぱり予選は結果のみで良いです」。最後の区間だけを映す案は KJ が取り下げた）。
- キーを押せば先へ進める（KJ「キー押下で飛ばせるようにして」）。結果の表をキーで閉じて、すぐグリッドへ進める。
どのキーにするか、結果の表を何秒出すか、予選を既定で on にするかは決まっていません。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進めてください。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 今のグリッドの決め方、レースの構成、記録と再生、カメラ、順位表、実況を調べ、Design Contract を書く（コードは変えない）。→ 止まる
- 第1段: Rust で予選の計算と、その順でレースを作る道（スイッチの裏。off なら今とビット一致）。→ 止まる
- 第2段: FFI、構成の画面と保存、アプリの流れ、結果の表と先へ進むキー。予選を計算してグリッドに使い、結果の表を出す。→ 止まって KJ に見てもらう
- 第3段: 実況と場内放送の数行（スイッチの裏）。→ 止まる
- 第4段: まとめと master の前の確認。→ 止まる。製品の既定で予選を on にするのは KJ が言ってから。
KJ が「止まらずに最後まで」と言っても、第2段の結果の表の確認では必ず止まります（見せ方は KJ が決めるので）。走りを映す場面、予選のためのカメラやディレクターの変更は作りません（KJ が取り下げた）。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（ほかの crate、音、材質、車の形、コースの見た目）は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。Rust → 変えた crate の試験だけ（`cargo test --release -p sim-session -- qualifying` のように関わる試験に絞る）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。sim-session のレースの作り方に触れたら、製品プリセットのダイジェスト 7 種を 1 回（`py -I tools/check/run_checks.py --only product-digests`、前回は約 322 秒）。FFI → `cargo test --release -p sim-ffi --test header` と、足した関数の試験だけ。UE の C++ → ビルドと `run_checks.py --level quick --changed`。画像は描き方を変えた画面だけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、visual-all、速さの測定 speed の全部、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: 予選は 1 台ずつ独立に走るので、確かめたい 1〜3 台だけを走らせる。レースは、予選の順で作った最初の数十秒（スタートと 1 コーナー）だけで足りる。レースを頭から最後まで走らせない。途中から見たいときは docs/snapshot/README.md の保存と復元を使う。
5. ログを詳しく残す: 走らせた回ごとに target\qualifying-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、CSV（車ごとのアタックのタイム、3 つの区間、計算にかかった時間、グリッドの順）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、計算の時間や画面の速さを測らない（数字が使えなくなる）。同じ確認を 2 回走らせない。
8. ゲートは緩めない: レースのダイジェスト（race_digest、製品プリセット 7 種、SIMAPP の S1〜S4）の一致と、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. 予選の形: 1 台ずつ、コースに自分しかいない状態で走る（ほかの車とぶつからず、順番の運も無い）。スタートの線の約 20 m 手前から走り出し、1 周目は助走（アウトラップ）、2 周目の 1 周を計る。アタックは 1 回だけ。ピットは使わない。先例は crates/sim-session/examples/road_clean_pace.rs（1 台、20 m 手前から、1 周目を捨てる）。
2. 何で走るか: レースと同じクラス、同じ車、同じドライバー（能力の値）、同じ天気（小雨のレースなら小雨の予選）、同じ路面。燃料とタイヤは全車同じ（そのクラスの今の開始の燃料と、作戦が off のときと同じ新品のタイヤ）。作戦が on（構成の `strategy_v2`、画面の RULES の「Race Strategy」）でも、予選のタイヤは同じにする（予選のタイヤを選ぶのは、あとで作戦の作業が決める）。レースの燃料とタイヤの計画は、予選で決まったグリッドの上で立てる: race_setup.rs の resolve の中で、予選の並べ替えを resolve_class / resolve_mixed（plan_tyres_and_fuel を含む）のあと、`team_strategy_v2::select_initial` の前に入れ、グリッドの位置で決まるもの（plan_tyres_and_fuel の後ろほど軽いスタート、select_initial の preferences が使うクラスの中の位置 `i - part.cars.start`）を、予選の順の位置で決め直す。燃料の計画とスタートのタイヤは、並べ替えた枠に対して今と同じ関数で作り直す（並べ替える前の値を車と一緒に動かさない）。
3. 種: 予選のアタックの乱数は、レースの種から `derive("qualifying")` とその車の入る前の番号で作る。同じ種なら同じ予選、同じグリッド、同じレースになる。
4. タイムが出ない車（スピン、コースの外で止まる、リタイア）: グリッドの後ろ。タイムの無い車どうしは、今の並べ方の順（下の「エントリー」の番号の順）。
5. 並べる単位: GT3、Formula（画面の名前は F1）、Road はクラスの中でタイムの順。混走は、クラスごとに予選をして、それぞれのクラスの中だけを並べ替える（既定では、速いクラスが前、クラスの間に 1 列、という今の混走の決まりのまま）。混走だけは、クラスの並べ方を 2 つから選べる（KJ 2026-12-28「混合レースについては、予選順と、早い車の逆順のどちらか選べるようにしたい」、そのあと「遅いクラスを前に」）: 「予選順」（今と同じく速いクラスが前、遅いクラスが後ろ）と「遅いクラスが前」（遅いクラスを丸ごと前に、速いクラスを丸ごと後ろに置き、速いクラスがスタートから追い上げる）。既定は「予選順」。どちらでも、クラスの間に 1 列（2 枠）あけるのは今のまま、各クラスの中は予選のタイムの速い順。タイムの無い車は、どちらの並べ方でもそのクラスの最後尾。Road も実際のタイムの順にする。今の Road は、遅い車種を前に並べている（lib.rs の ROAD_GRID。抜き合いが増える）ので、Road で予選を on にすると速い車が前になり、抜き合いが減る。この違いは第1段の報告に数で書く（同じ種の短い比較で、1 周目の順位の入れ替わりの数など。10 分以内で）。
6. 結果の表: 「QUALIFYING RESULT」の 1 枚。全車の順位、車の番号、名前、チームの色、車種（混走ならクラス）、タイム、ポールとの差、タイムなしの車は「NO TIME」。24 台が 1 画面に入る大きさ（2 列でよい）。ポールの車は 1 行目を大きく。字の形と色は今の順位表（RaceHud、RaceText::LapClock の `1:08.867` の書式）に合わせる。走りの映像は出さず、背景は今の放送の始まりの画面（RaceBroadcastIntro）か、グリッドの場面の最初の画に重ねる。
7. 計算のあいだ: 「QUALIFYING」の表に、裏で出たタイムが順に入っていく（計算の進み具合）。計算は数秒〜十数秒の見込み（第1段で測る）。
8. 結果の表を出す長さ: 10 秒。押さなければ 10 秒でグリッドの場面へ進む。
9. 先へ進むキー: Enter。計算のあいだに押すと、計算が終わりしだい結果の表を出さずにグリッドへ進む。結果の表で押すと、すぐグリッドの場面に移る。Esc（メニュー）、Space（一時停止）、F8（設定）、M・J・K（音・無線・実況）は今のまま。今のグリッドの場面の「どのキーでも始まる」（RaceGridShow.cpp の Keep の表）は変えない。表の下に小さく「Enter: continue」と出す。押しても押さなくても、結果とグリッドとレースは 1 ビットも違わない（計算は先に済んでいる）。
10. 予選の on と off: 既定は off（今の製品と同じ）。構成の画面の RACE のまとまりに「Qualifying  [Off] On」の 1 行（RULES の個性・罰則と同じ RACE_ROW_FEATURE の形が合えばそれを使う。どちらにするかは第0段で決める）、RaceSetup.json に `"qualifying": false`（無い古いファイルは off として読む）、起動オプション `-SimAppQualifying=on|off`（その回だけ上書き、保存しない）、結果の表を出す秒数は `-SimAppQualifyingBoard=0..60`（0 は表を出さずにグリッドへ）。混走の並べ方は、構成の画面の CARS のまとまりに「Mixed grid  [Qualifying order] Slow class first」の 1 行（クラスが Mixed で予選が on のときだけ選べる。ほかのときは暗くし、理由を 1 行「Needs qualifying」「Mixed races only」）、RaceSetup.json に `"mixed_grid": "qualifying"`（無い古いファイルは qualifying として読む）、起動オプション `-SimAppMixedGrid=qualifying|slow_first`。予選が off のときは、この値は何も変えない（ダイジェストは今と同じ）。今の自動の起動・試乗・ガレージ（構成の契約 7 章の「そのほか全部」）では、起動オプションで on を渡したときだけ予選をする。
11. シリーズ: シリーズのレースでも、レースごとに同じ予選をする。ポールに点は付けない（シリーズの点の決め事は今のまま）。
12. 文字: 画面の文字は英語（構成の画面と同じ）。「QUALIFYING」「QUALIFYING RESULT」「POLE POSITION」「NO TIME」「Enter: continue」など。実況の行は第3段で、字幕の設定（英語 / 日本語）に合わせる。

## 言葉の意味
- エントリー: 予選の前の、1 台ぶんの組（車種、ドライバーの能力の値、その車に付く名前）。番号 e は、予選が off のときのグリッドの位置と同じ並べ方（race_setup.rs の grid_of の車種の並び、lib.rs の race_drivers が返すドライバーの並び。個性が on なら personas::seated の人物と能力、off なら abilities() と seeded_field）で付けた番号。予選はエントリーをタイムの順に並べ替え、レースの枠 i に「i 番目に速いエントリー」を置く。
- 車の番号とチームと車の色: 今と同じく、レースの枠（グリッドの位置）に付いたまま（今も seeded_field が「予選の揺らぎ」で人を並べ、車の番号 = グリッドの位置になっている）。結果の表は計算が済んでから出すので、表に出る車は、すでにレースでの番号・色・名前を付けている。UE の「枠 → 車種」の表（構成の契約 8 章、sim_race_setup_field）と、個性が on のときの「枠 → 人物」（lib.rs の persona_lineup と、それを UE に渡す FFI）が予選の順を反映していれば、UE のほかの所（色、名前、音、ピットの人、個性の表示）は今のまま枠で引ける。race_drivers と persona_lineup が同じ並べ替えを 1 か所から受け取り、ずれないことも確かめる。これが第0段で確かめる要点。
- 今の「予選の揺らぎ」: lib.rs の seeded_field（個性が on なら personas::seated の `seeded`）は、能力の pace に `N(0, QUALI_NOISE = 0.06)` を足した値の順にドライバーを並べている。予選が on のときは、この並べ替えの代わりに実際のタイムで並べる（揺らぎの乱数の引き方は変えない）。off のときは 1 文字も変えずに今の道を通す。
- 結果の表: 全車の順位とタイムと差を並べた 1 枚の画面（既定の値 6）。
- 製品プリセットのダイジェスト 7 種、S1〜S4: tools/check/run_checks.py と tools/check/digests.json のもの。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。製品の既定（ue/Config/*.ini、登録表の既定、RaceSetup の既定）で予選を on にすること。
- 予選が off のときのレースを変えること。製品プリセット 7 種と S1〜S4 のダイジェストは 1 ビットも変えない。
- 走りの判断と車の計算（crates/sim-driver、crates/sim-vehicle、sim-core の world.rs の走りの部分）を変えること。予選のアタックは、今の 1 台の走行をそのまま使う。速く走らせるために、アタックだけ別の走り方にしない（「レースと同じシミュレーション」なので）。
- 新しい crate や外のライブラリを足すこと。並べて計算するなら std::thread::scope か、sim-core の pool.rs の先例を使う。
- ue\Content の今ある物を上書きすること（必要なら写しで作り、`py -I tools\worktree\content_lock.py take` の手順に従う）。
- 実在の人の名前、実在のチームやスポンサーの名前とロゴを画面に出すこと。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4 で、まだ master に入っていない作業が、crates/sim-session/src/lib.rs（build、race_drivers、abilities、seeded_field、persona_lineup）、personas.rs、race_setup.rs、mixed.rs、team_strategy_v2.rs、strategy_tyres.rs、checkpoint_schema.rs、crates/sim-ffi/（lib.rs と include/sim_ffi.h）、ue/Source/RaceSpectator/ の SimWorker.*、RaceStartup.cpp、RaceMenuFlow.cpp、RaceSetup*.*（RaceSetupTable.inl を含む）、RaceGridShow.*、RaceBroadcastIntro.*、RaceHud*.*、RaceRoster.h、CommentaryMemory.h、RaceAudioSpeechBank.cpp を変えている。とくにセーフティカー（safety-car-*、#95。sim-session、sim-ffi、SimWorker、順位表）と天気と時刻（weather-time-*、#97。構成の conditions）が走っていたら、第0段（何も変えない）まで進めて止まり、どちらを先にするか聞く。ドライバーの姿（driver-*、#99）は、sim-ffi に読み出しの関数を 1 つ足し、SimWorker.cpp と SimRecording.h を変える段があるので、第0段と第1段はそのまま進めてよいが、第2段（FFI と SimWorker）は #99 のその段と同時にしない（どちらかが master に入ってから。ABI の番号もあとから入る方が次の番号にする）。コースの地面（course-ground-*、#102）は変えるファイルが重ならないので、どの段も並べてよい。
- 予選が off のときに、ダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 同じ種・同じ構成で 2 回計算した予選の結果が 1 tick でも違う（同じシミュレーションの決定性が崩れている）。
- 24 台の予選の計算が、KJPC で 30 秒を超え、2 回直しても縮まらない。
- 予選の順で作ったレースが、スタートで今より多くぶつかる・止まる（第1段の短い比較で、今の並びの 1.5 倍を超える）。
- Enter や、ほかに選んだキーが、予選の計算中と結果の表のあいだに今の別の働きとぶつかる。
- 第0段〜第4段の終わり。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。個性 #93、作戦 #94、罰則 #96、途中から再開 #91 が master に入っていること（2026-12-29 の ead95abe で入っている）、セーフティカー #95、天気と時刻 #97、ドライバーの姿 #99 がまだかどうかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE を動かしているほかのセッションがあるかも書く（時間を測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name qualifying -Branch qualifying-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin qualifying-prompt-2026-12-28` と `git checkout origin/qualifying-prompt-2026-12-28 -- docs/qualifying/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\qualifying-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\qualifying\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md の 1 章と 10 章、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. レースの構成: docs/race-setup/2026-12-27/DESIGN-CONTRACT.md（とくに 1 章の表と「将来の項目は 1 行足す」、2 章の顔ぶれと並び、6 章の保存、7 章の起動の区分、8 章の FFI、14〜18 章の変わった所）と REPORT.md。コードは crates/sim-session/src/race_setup.rs（RaceSetup、grid_of、resolve、resolve_class、plan_tyres_and_fuel）、mixed.rs、ue/Source/RaceSpectator/RaceSetup.*、RaceSetupDesk.*、RaceSetupScreen.*、RaceSetupTable.inl、RaceSetupSelfTest.*。
3. グリッドとドライバー: crates/sim-session/src/lib.rs の CARS、ROAD_GRID、QUALI_NOISE、GRID_LINE_CROSSINGS、seeded_field、abilities、build（グリッドの座標、models、Road の席のくじ、driver_rng(VehicleId)）、new_from_resolved。crates/sim-race の lap_timer.rs（区間のタイム）と grid の作り方、sim-track の sector_of と sector_boundaries、assets/tracks/aoyama_ring.track.json の sector_splits。1 台の走行の先例: crates/sim-session/examples/road_clean_pace.rs、solo_hash.rs、tickrate.rs、setup_probe.rs。
4. 途中から再開: docs/snapshot/README.md、docs/snapshot/2026-12-28/DESIGN-CONTRACT.md、crates/sim-session/src/checkpoint_schema.rs（Pb2Config の項目の表）と ResumeInputs。Resolved にグリッドの順を足すと、保存の中身にも入る。
5. FFI と UE の流れ: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION は 10、SimRaceSetupV2、sim_race_setup_field、sim_race_create_from_setup）、include/sim_ffi.h。UE の SimWorker.*（FSimRaceInputs、Run、CreateRace）、RaceStartup.cpp（StartWorker、PrepareCars と枠ごとの車種）、RaceMenuFlow.cpp（QueueBroadcastIntro、ShowPreroll）、RaceBroadcastIntro.*、RaceGridShow.*（GridShowLength 25 秒、どのキーでも始まる所）、RaceControls.cpp（今のキーの割り当て）、RaceField.cpp（枠ごとの車の actor）。
6. 結果の表の見た目: RaceHud.*、RaceHudDesk.*（順位表。RaceText::LapClock の書式）、docs/hud/2026-12-27/、RaceRoster.h（名前・チーム・色。表示だけ）。
7. 実況: docs/commentary/design-contract.md、design-contract-2.md、notes.md、CommentaryMemory.h、RaceAudioSpeechBank.cpp、声の作り方（notes.md にある手順）。
8. master に入った個性・作戦・罰則（予選と同じ所を触る）: docs/personality/、crates/sim-session/src/personas.rs（seated、ASSIGNMENT）、lib.rs の race_drivers と persona_lineup、その FFI（ABI 8）。docs/strategy/、team_strategy_v2.rs（select_initial、preferences、new）、strategy_tyres.rs（InitialCompound）、Resolved の initial_compounds と strategy_catalog（ABI 10）。docs/penalty/（ABI 9。グリッドの降格は無い）。構成の画面の RULES の行（RACE_ROW_FEATURE の Driver Personality と Penalties、RACE_ROW_TOGGLE の Race Strategy）と、構成の画面からのスタート（RaceSetupScreen.cpp の StartSelected、21c08663）。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: 調べて、Design Contract を書く（コードは変えない）
1. docs/qualifying/YYYY-MM-DD/00-inventory.md に、準備 4 の結果と、次を書く（ファイルと行の番号を付ける）。
   - 混走で遅いクラスを前にする方法: mixed.rs は速いクラスを枠の先頭（`parts[0]`、車の番号 0..）に置き、`share_drivers`、`pace`、青旗、クラスの順位、UE の表が「先頭の番号 = 速いクラス」を前提にしていないか。車の番号の並びは今のまま（速いクラスが先）にして、グリッドの座標だけ遅いクラスを前にできるか、それとも番号も並べ替える必要があるか。スタートの準備（`prepare_road_grid`、Formula の並び）と、車の番号 = グリッドの位置の前提（タワー、紹介）がどう変わるか。
   - 今のグリッドの決め方: クラスごと（GT3 拡張・GT3 3 車種・Formula・Road・混走）に、車種の並び（grid_of、ROAD_GRID、spectator_gt3_grid_style）、ドライバーの並び（seeded_field の揺らぎと並べ替え、Road の席のくじ、混走の share_drivers）、枠の座標（real_grid、Formula の専用の並び）、枠の番号で決まる乱数（driver_rng(VehicleId)）。
   - 枠の番号に付いているもの: 車の番号、チーム、色、名前（RaceRoster::SetSeed）、無線の声、ピットの枠、作戦の燃料の選び方（後ろほど軽い）、シリーズの記録。予選で並べ替えると、どれが一緒に動き、どれが枠に残るか。
   - 1 台だけのアタックをどう作るか: 1 台のレース（構成の field_size = 1 の道）を使えるか、新しい入口が要るか。1 台のアタックで、ドライバーの値・車種・燃料・タイヤ・天気をエントリーのものにできるか。1 周目（アウトラップ）と 2 周目の計測を lap_timer から取れるか。1 台 2 周の計算にかかる時間（1 回だけ測る。数秒のはず）。
   - アプリの流れ: メニューの Start から、車を作る（PrepareCars）・レースを作る・先読み（preroll）・グリッドの場面・スタートまでの順と、それぞれのスレッド。予選の計算をどこに入れれば、車を作る前に順が分かるか。結果の表を出しているあいだに、レースの先読みを進められるか。
   - 結果の表: 今の順位表の部品（行、色の帯、旗、タイムの書式）で 24 行の表を描けるか。どの画面の上に重ねるか。
   - 実況: 予選の結果（ポール、上位 3 台、タイムの出なかった速い車）を、今の実況の仕組みに足せるか。声を作る手順と、その時間の見込み。
   - キー: 予選の計算中と結果の表のあいだに、Enter と、ほかの候補のキー（End、Backspace など）が何に使われているか。
2. docs/qualifying/YYYY-MM-DD/DESIGN-CONTRACT.md を書く。決めること（「既定の値」を土台に、調べた結果で直す。直したら理由を書く）:
   - Rust の形の案: `crates/sim-session/src/qualifying.rs`。`run(track, spec, pit, seed, &Resolved) -> Result<Qualifying, ..>`（エントリーごとのアタックの結果: 1 周の tick 数、3 つの区間の tick 数、タイムが無い理由。グリッドの順）と、`apply(&mut Resolved, &Qualifying)`（field、ドライバーの並び、燃料とタイヤの計画を予選の順にする。resolve の中で select_initial の前に呼ぶ。既定の値 2）。Resolved に「ドライバーの並べ方」を足す（今の揺らぎの順 / 予選の順）。今の Pb2Config と今の入口は変えない（足すなら構成の契約 2 章の `length_rules` と同じ形で、既定は今のまま）。
   - 決定性: 同じ種・同じ構成で、予選の結果とレースは毎回 1 ビットも同じ。並べて計算しても結果は順番に計算したときと同じ（車ごとに独立した World、乱数は車ごとに派生）。
   - FFI の案: 足すだけ。例 `sim_qualifying_run(track, spec, pit, const SimRaceSetupV2*, SimQualifyingEntry* out, cap, *written)`（エントリーの番号、車種、1 周と 3 つの区間の tick、グリッドの位置、タイムなしの理由）と、レースの作成と `sim_race_setup_field` に予選の順を渡す方法（SimRaceSetupV2 の末尾に `qualifying` とグリッドの順を足し、`size` で見分ける、など）。ABI は 11 に上げる（ほかの作業が先に上げていればその次）。
   - 途中から再開: 予選の順が Resolved に入るので、保存の入力（ResumeInputs、checkpoint_schema）にも入れる。予選そのものは保存しない（レースの入力の一部として順だけを持つ）。古い保存は、合わないので断る（今の決まりと同じ）。
   - アプリ: 流れの図（メニュー → 予選の計算（「QUALIFYING」の表にタイムが入っていく）→ 車を作る → レースを作って先読みを始める → 結果の表 → グリッドの場面 → スタート）、各段の時間の見込み、キーで先へ進んだときの道。
   - 結果の表: 「既定の値」6〜9。表の並び、字の大きさ、色、重ねる画面。
   - 合格の値: Q1 off で製品ダイジェスト 7 種が同じ。Q2 同じ種で予選を 2 回計算して結果が同じ、並べた計算と順の計算が同じ。Q3 24 台の計算が KJPC で 15 秒以内（測る前に書いておく値。超えたら第1段の報告に書き、30 秒を超えたら止まる）。Q4（取り下げ。走りは映さない）。Q5 予選の順のレースで、スタートから 60 秒の接触（1 kN 以上の始まり）と止まった車の数が、今の並びの 1.5 倍以内（3 つの種、クラスごと。10 分に入らなければ種を減らすか聞く）。Q6 キーで先へ進んでも、結果の表、グリッド、レースのダイジェストが同じ。Q7 メニューの Start からグリッドの場面までの時間が、予選 off より何秒延びるか（クラスごと。計算の時間 + 結果の表の 10 秒が目安）。
   - 個性と作戦との分け方（両方 master にある）: 個性が on のとき、エントリーは「人物 + 車」で、誰がどのエントリーかは personas::seated が決め、並べ替えは予選が決める。作戦が on のとき、スタートのタイヤは予選の順の枠で select_initial が選ぶ。
   - あとで使う所（作らない）: 作戦（予選のタイヤと燃料を選ぶ、決勝のスタートのタイヤを予選のタイヤにする決まり）、罰則 #96（予選のあとのグリッドの降格）、シリーズ（ポールの点）。それぞれ、どの関数のどの引数で受け取れるかを 1 行ずつ書く。
3. ここで止まり、KJ に 00-inventory.md と DESIGN-CONTRACT.md の要点を報告する（決めたこと、既定の値で変えたもの、ほかの作業とぶつかるファイル、各段の時間の見込み）。KJ が「進めて」と言ったら第1段へ。

## 第1段: Rust の予選（スイッチの裏。off は今とビット一致）
1. qualifying.rs と、Resolved への足し算と、race_setup の `qualifying` の項目（構造体の末尾に 1 項目。既定 false）を作る。off の道は 1 文字も変えない（`if` で分けた外は触らない）。
2. 試験（sim-session に、名前に qualifying を含める。各 1 分以内）: 1 台のアタックが 2 周で終わりタイムが出る、同じ種で 2 回同じ、並べた計算と順の計算が同じ、グリッドがタイムの順、タイムなしの車が後ろ、混走がクラスの中だけで並ぶ、「遅いクラスが前」で遅いクラスの全車が速いクラスの全車より前の枠に並び、クラスの間に 1 列あき、各クラスの中はタイムの順、予選が off なら混走の並べ方の値を変えても Resolved と field が同じ、off の Resolved と field が今と同じ、個性が on で race_drivers と persona_lineup が予選の順で一致する、作戦が on でスタートのタイヤと燃料の計画が予選の順の枠で作られる（select_initial を並べ替えのあとに呼ぶ）、構成の 12 通り（契約 2 章）が off で今と同じ。
3. 測る（記録を残す）: 24 台の予選の計算時間（GT3・Formula・Road の各 1 回）、クラスごとのポールと最下位のタイムの差、Q5 のスタートの比較（10 分を超えそうなら先に聞く）。Road は、予選の順と今の遅い順で、1 周目の入れ替わりの数も書く。混走（GT3 12 + Road 12、8 周、3 つの種）は、予選順と「遅いクラスが前」で、最初の 2 周の接触（1 kN 以上の始まり）、コースの外に出た車、クラス違いの追いつきの数を書く。「遅いクラスが前」は、構成の契約 11 章の混走の基準（追いつき 1 回あたりの接触 0.05 以下、遅いクラスが線を外れた回数 0.1 以下、速いクラスが後ろで待たされた時間の中央値 3 秒以下）にも当てる。接触が予選順の 1.5 倍を超えるか、11 章の基準を 1 つでも外れたら、そこで止まって KJ に数を見せて聞く。直すために走りの判断（sim-driver の道を譲る動きなど）を変えたくなっても、変えずに止まる（構成の契約 11 章と同じく、sim-driver は KJ の「はい」が先）。10 分に入らなければ種を減らすか先に聞く。
4. 製品ダイジェスト 7 種を 1 回（off で同じこと）。
5. docs/qualifying/YYYY-MM-DD/01-stage1-report.md に書き、ここで止まる。

## 第2段: FFI、構成、アプリの流れ（結果の表だけ）
1. FFI の関数と、ヘッダの作り直し（`cargo test --release -p sim-ffi --test header`）。
2. 構成: RaceSetupTable.inl に 1 行、RaceSetup の保存と読み込み（`qualifying`、古いファイルは off）、`-SimAppQualifying=` と `-SimAppQualifyingBoard=`（SimAppOptionTable.inl と docs/simapp-options.md に 1 行ずつ）、RaceSetupSelfTest に on と off の往復を足す。
3. アプリ: 予選が on のとき、車を作る前に予選を計算し、枠ごとの車種と、レースの作成に予選の順を渡す。計算のあいだは「QUALIFYING」の表にタイムが入っていく画面（裏の計算の進み具合）。終わったら結果の表（既定の値 6、10 秒、Enter で次へ）、それからグリッドの場面。グリッドの場面の紹介の行（SetGridLine）に「Grid set by qualifying」と、ポールの車を出す。
4. 先へ進むキー: 既定の値 9 のとおり。計算中と結果の表で押した場合の 2 回だけ、結果とグリッドとレースの最初の 30 秒が押さないときと同じこと（Q6）を確かめる。
5. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。予選 on の起動を 1 回（GT3、1 つの種）で、結果の表の順とレースのグリッドの順と、ログの予選の順が同じこと、車の色・番号・名前・車種がグリッドの枠と合っていること、レースの最初の 30 秒が問題なく動くこと。off の起動で SIMAPP のダイジェスト（S1）が同じこと。
6. 結果の表と構成の画面の画像（GT3 の結果、混走の予選順と「遅いクラスが前」の結果、混走の並べ方の行の 4 枚）を docs に置き、Q7 の時間と一緒に 02-stage2-report.md に書き、ここで止まって KJ に見てもらう。

## 第3段: 実況と場内放送（スイッチの裏）
1. 結果の表のあいだに、予選の結果だけで話す: ポール 1 行、2 番手と 3 番手 1 行、ポールとの差が小さかったとき 1 行、タイムが出なかった速い車 1 行（最大 4 行）。予選の記録にある結果だけを話す。今の実況の言葉の決まり（design-contract.md）と、名前の読み方の仕組みを使う。
2. 声: 今の手順で作る。作る時間の見込みが 10 分を超えるなら、先に時間を書いて聞く。声が無い行は字幕だけにする。
3. スイッチ `-SimAppNoQualifyingCommentary`（既定は実況あり。ただし予選そのものが off なら何もしない）。
4. 確かめる: 結果の表のあいだの実況の行のログ（どの出来事で、どの行が出たか）と、1 回だけ聞く。03-stage3-report.md に書き、ここで止まる。

## 第4段: まとめと master の前の確認
1. 変えた入力に関わる検査だけ（`run_checks.py --level merge --changed`）。予選が off のときの製品ダイジェスト 7 種が同じこと（第1段のあとで sim-session を変えていれば、もう一度）。
2. Shipping のビルドと、予選 on の起動を 1 回。
3. HANDOFF.md と docs/qualifying/YYYY-MM-DD/REPORT.md に、段ごとの結果、既定の値（KJ が変えたものはその言葉と日付）、スイッチ、数、やめたこととその理由、あとで使う所（個性・作戦・罰則・シリーズ）を書く。
4. 製品の既定で予選を on にするか、結果の表を何秒出すかは KJ が決める。このプロンプトでは既定を off のままにする。ここで止まって報告する。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 数の表（前→後、合格の値、合否）。予選の時間（計算と画面）。
- 走らせた確認と時間、走らせなかった確認と理由。UE の起動とビルドの回数と時間。
- 気づいたが直していないこと（ほかの作業の範囲のもの）。

# ドライバーの能力の得意・不得意を出すプロンプト

2026-12-29 作成。KJ の依頼「性格だけでなく能力の個性：雨に強い、予選が得意、スタートが上手い、タイヤを長持ちさせるなど、ドライバーごとの得意・不得意を表現する」を受けて書いた。Claude Code、Codex、ほかの AI のどれに貼ってもよい 1 つの文書。KJPC の Racing のフォルダで、下の「プロンプト」の節を貼る。プロンプトは自分でこのブランチ（`abilities-prompt-2026-12-29`）を取りに行く。

## これは何か
master にあるドライバーの個性（#93、6 つの型。レースの運びだけに効き、素の速さには効かない）の上に、人物ごとの「得意」と「苦手」を足す。個性は「どう戦うか」、能力は「どの場面で速いか・遅いか」。能力は、その場面のときだけ効く: 雨のレース、予選のアタック、スタートの合図への反応、タイヤの減り方。

1. 第0段: 棚卸しと、4 つの能力のてこ（効かせる値）が今どれだけ結果に出るかの短い測定。Design Contract。
2. 第1段: Rust（sim-session だけ）。人物ごとの得意・苦手の表、4 つの場面での効かせ方、スイッチ（off は今とビット一致）。
3. 第2段: 短い場面での効き方の測定と、偽の比較。範囲の中での値の調整。
4. 第3段: FFI、構成の画面の 1 行、グリッドの紹介と見ている車のパネルの表示。
5. 第4段: 実況（記録にある出来事だけ）。
6. 第5段: まとめと master の前の確認。

各段の終わりで報告して止まる。KJ が「止まらずに最後まで」と言ったら、第5段の報告まで続ける（止まる条件に当たったときだけ止まる）。push もマージもしない（KJ が言うまで）。走りの判断と車の計算（sim-driver、sim-vehicle、sim-core の world.rs）は変えない。

## 今のコードで分かったこと（2026-12-29 に origin/master `17703f31` を読んだ。KJPC では動かしていない）
- **能力の値の入れ物はある**: `crates/sim-driver/src/model.rs` の `DriverModel`（14 項目）。個性が on のとき、64 人それぞれの値は `crates/sim-session/src/personas.rs` の `people()` が人物の番号から決める（型で決まる 8〜9 項目と、型に依らない本人の値: pace、braking_skill、cornering_skill、wet_skill、reaction_time、多くの人の spatial_awareness）。同じ人は毎レース同じ値。
- **雨**: `wet_skill` は今も **どこにも使われていない**（sim-driver に読む所が無い。個性の棚卸し `docs/personality/2026-12-27/abilities-use.csv` と同じ）。雨のレースは開始時の路面 `SurfaceCondition::LightRainWithWets` で決まり（`lib.rs` の build、`race_setup.rs`）、レースの途中で天気は変わらない。sim-driver を変えずに雨の得意を出すには、雨のレースの車を作るときに、sim-session が `wet_skill` を雨の中の操作の値（braking_skill、cornering_skill、error_rate など、走りに効く「原因」の値）へ写すしかない。
- **予選**: `crates/sim-session/src/qualifying.rs`（#103、master にある）は各車を 1 台ずつ本当に走らせてタイムを取る。アタックのドライバーは `entrant()` の中で `race_drivers(...)[car]` から取っている。ここでアタックの時だけ値を変えれば、レースの値は変えずに「一発が速い人」を作れる。予選が off のときのグリッドは `seeded_field` / `personas::seated` の「pace + 予選の揺らぎ」の順。
- **スタート**: スタートの合図から車が動き出す時刻は `sim-race/src/state.rs` の `RaceControl` が `reaction_times_s` から決める。sim-session は `lib.rs` の build（`RaceControl::new(&reaction_times, …)`、約 2047 行）と `mixed.rs`（約 447 行）で、車の `reaction_time` を集めて渡している。ここに「スタート用の反応時間」を別に渡せば、走りの中の反応（見て動くまでの遅れ、perception の遅れ）は本人の値のままにできる。発進の上手さ（ホイールスピン、クラッチ）は sim-driver の controller の中なので、この作業では触らない。
- **タイヤ**: `tyre_management` は sim-driver の中で使われている（`driver.rs` の tyre_save。タイヤが最適より熱いとき、ブレーキとアクセルを少し緩める。World の `tyre_skill_enabled` は既定で on）。個性の第2段の測定で「タイヤの達人は摩耗が少ない」が出ている（`docs/personality/2026-12-28/03-stage2-report.md`）。能力はこの値に足し引きするだけで効く。
- **途中で値を変える道は pace だけ**: World には `set_pace_bias`（作戦の PUSH/SAVE が使う）しかなく、ほかの値をレースの途中で変える口は無い（world.rs を変えないと作れない）。だから能力は「車を作るとき」「予選のアタックを作るとき」「スタートの合図」の 3 か所で効かせる。
- **見せる場所はある**: 個性の型はグリッドの紹介、見ている車のパネル（`RaceHudCarPanel.cpp`）、接戦の小窓に出ている（`docs/personality/2026-12-28/04-stage3-report.md`）。構成の画面の RULES に「Driver Personality」の行、起動オプション `-SimAppPersona` / `-SimAppNoPersona`（`SimAppOptionTable.inl`）。FFI は `sim_persona_count` / `sim_persona_lineup` / `sim_persona_lineup_from_setup`、ABI は 11。個性の実況（#93 の第4段）はまだ作られていない。

## KJ が変えられる既定の値（プロンプトの「既定の値」の節が正本）
1. 能力は 4 つ: 雨、予選の一発、スタート、タイヤの持ち。
2. 1 人に得意 1 つと苦手 1 つ（違う能力）。残りの 2 つは普通。各能力の得意 16 人・苦手 16 人。同じ国の 4 人は得意がみな違う。表は手で書いて固定（毎レース同じ）。タイヤの達人の型の人にはタイヤの苦手を付けない。
3. 雨: 雨のレースのときだけ、車を作るときに効く。得意は wet_skill 0.90、苦手は 0.20、普通は本人の値。wet_skill から braking・cornering を最大 ±0.08、ミスの率を 0.6〜1.3 倍に写す。晴れのレースでは何も変わらない。
4. 予選の一発: 予選のアタックのときだけ。得意は pace +0.03・ミスの率 0.5 倍、苦手は pace −0.03・ミスの率 1.5 倍。決勝の値は変えない。予選が off のときは、グリッドを決める点（pace + 揺らぎ）に ±0.03 を足すだけ。
5. スタート: スタートの合図への反応だけ。得意 0.15〜0.18 秒、苦手 0.30〜0.35 秒、普通は本人の値。走りの中の反応時間は本人のまま。
6. タイヤの持ち: tyre_management に得意 +0.15、苦手 −0.15（型の値に足し、0〜1 に収める）。レースの間ずっと効く（タイヤが熱いときだけ）。
7. 個性の 6 つの型、型の値、個性の決まり（型は素の速さに効かない）は変えない。能力は型とは別の層。
8. スイッチ: 構成 `abilities`（既定 off、個性が on のときだけ読む）、構成の画面の RULES に「Driver Abilities」1 行、`-SimAppAbilities=on|off`、表示だけ消す `-SimAppNoAbilities`。off なら製品のダイジェスト 7 種も、個性 on のレースも 1 ビットも変わらない。
9. 表示: グリッドの紹介に 1 行（「得意 雨 · 苦手 スタート」/「Strong: Rain · Weak: Starts」）、見ている車のパネルに 1 行。順位表と接戦の小窓には出さない。言葉は字幕の設定（英語 / 日本語）に合わせる。
10. 実況: 能力が実際に効いた場面が記録にあるときだけ、1 レース最大 4 行。英語の声と日本語字幕。
11. 製品で on にするのは、第5段のあと KJ が言ったときだけ。

## ほかの作業と、いつ貼るか（2026-12-29 21:00 JST 時点）
- **今すぐ貼ってよい。** 第0段〜第2段（読む・sim-session・測定）は、KJPC で走っている **コースの地面 #102**（UE の素材と雨の見た目だけ）と **ドライバーの姿 #99** と並べてよい。
- **ドライバーの姿 #99**: 第3段（sim-ffi に関数を足し、ABI を上げ、`SimWorker.*` を変える）は、#99 の動きの段（sim-ffi にハンドルの読み出しを足し、`SimWorker.cpp`・`SimRecording.h` を変える）と同時にしない。先に master に入った方のあとに進め、ABI はあとの方が次の番号にする。
- **予選 #103**: master に入っている（`bef7f4b1`「qualifying is pushed, in master and on the desktop」）。KJPC で予選の続きの作業がまだ走っていたら、第1段（`qualifying.rs`、`personas.rs`、`lib.rs` の race_drivers を変える）はそれが終わってから。
- **セーフティカー #95**（まだ貼っていない）: `sim-race/src/state.rs`（RaceControl。この作業はスタートの反応時間を渡す所を使う）、`lib.rs`、`sim-ffi` が重なる。同時にしない。どちらを先にしてもよい。
- **天気と時刻 #97**（まだ貼っていない）: `conditions.rs`、`surface.rs`、`lib.rs`、`sim-ffi` が重なり、雨の得意はレースの途中の雨に関わる。**この能力の作業を先にする**のがおすすめ（今は雨がレースの始めに決まるので、そこで効かせる）。#97 があとで途中の雨を入れるときに、雨の得意を雨の降り方に合わせて効かせ直す（そのとき world.rs に値を変える口が要るかを、#97 の作業で決める）。
- **ピットの人 #104**（まだ貼っていない）: ほとんど UE。第0段〜第2段は並べてよい。第3段は #104 が `race_setup.rs` や `lib.rs` を変える段と同時にしない。
- プロンプトの準備 4 が、まだ master に入っていない作業と、その作業が変えているファイルを調べ、ぶつかるときは止まって KJ に順番を聞く。

## KJPC で確かめるとき KJ ができること
- 既定の値を変えたいときは、プロンプトの後ろに一言（例「能力は 5 つ目に『終盤に強い』も」「苦手は無しで得意だけ」「効き方はもっと強く」）を足して貼る。
- 「止まらずに最後まで」と足せば、止まる条件に当たらない限り第5段まで進む。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）のドライバーに、性格（個性の型）だけでなく、能力の得意・不得意を持たせてください。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2026-12-29 の master `17703f31` に合わせて書いた。そこにはドライバーの個性 #93（ABI 8）、罰則 #96、作戦 #94（ABI 10）、予選 #103（ABI 11）、途中から再開 #91 が入っている）。KJ の依頼は次のとおりです（2026-12-29）。
- 「性格だけでなく能力の個性：雨に強い、予選が得意、スタートが上手い、タイヤを長持ちさせるなど、ドライバーごとの得意・不得意を表現する」

今の master の個性（personas.rs の 6 つの型）は、レースの運び（抜く・守る・攻め方・ミス・タイヤのいたわり）だけに効き、素の速さには効かないように作られています。この作業はその上に、人物（RaceRoster.h の 64 人の 1 人、pool の番号）ごとの得意と苦手を足し、それが効く場面でだけ結果に出るようにします。型、型の値、型の決まりは変えません。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進めてください。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第5段の報告まで続けます（下の「止まる条件」に当たったときだけ、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、4 つの能力のてこが今どれだけ結果に出るかの短い測定。Design Contract（コードは変えない。測定の道具は target の下か、コミットしない example）。→ 止まる
- 第1段: Rust（sim-session だけ）。得意・苦手の表、4 つの場面の効かせ方、スイッチ（off は今とビット一致）、試験。→ 止まる
- 第2段: 短い場面での効き方の測定と偽の比較。範囲の中での値の調整（2 回まで）。→ 止まる
- 第3段: FFI、構成の画面と保存、起動オプション、グリッドの紹介と見ている車のパネルの表示、シリーズの記録。→ 止まる
- 第4段: 実況（記録にある出来事だけ）。→ 止まる
- 第5段: まとめと master の前の確認（差分が触れたものだけ）。→ 止まる。製品の既定で能力を on にするのは KJ が言ってから。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（ほかの crate、音、材質、車の形、コースの見た目）は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。Rust → 変えた crate の試験だけ（`cargo test --release -p sim-session -- abilit` のように関わる試験に絞る）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。sim-session のレースの作り方に触れたら、製品プリセットのダイジェスト 7 種を 1 回（`py -I tools/check/run_checks.py --only product-digests`、前回は約 322 秒）。FFI → `cargo test --release -p sim-ffi --test header` と、足した関数の試験だけ。UE の C++ → ビルドと `run_checks.py --level quick --changed`。画像は描き方を変えた画面だけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、visual-all、速さの測定 speed の全部、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: 雨は 1 台の雨の 1〜2 周、予選は 1〜3 台のアタック、スタートは合図から 1 コーナーの先まで（約 20 秒）、タイヤは 1 台の数周の摩耗の傾き（伸ばしたいときは傾きから計算する）。レースを頭から最後まで走らせない。途中から見たいときは docs/snapshot/README.md の保存と復元を使い、場面の少し前から始める。
5. ログを詳しく残す: 走らせた回ごとに target\abilities-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、CSV（車ごと・人物ごとに後で集計できる列: 車、人物の番号、型、得意、苦手、場面、周のタイム、区間、合図からの発進の tick、1 コーナーの先での順位、周ごとの摩耗、ミスの数）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、速さを測らない（数字が使えなくなる）。同じ確認を 2 回走らせない。
8. ゲートは緩めない: レースのダイジェスト（race_digest、製品プリセット 7 種、SIMAPP の S1〜S4）の一致と、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. 能力の種類は 4 つ。画面の名前（日本語 / 英語）: 雨 / Rain、予選 / Qualifying、スタート / Starts、タイヤ / Tyres。どれも架空の人物の架空の能力で、実在のドライバーの評判を思わせる書き方はしない。
2. 1 人に得意を 1 つ、苦手を 1 つ（違う能力）。残りの 2 つは普通。64 人の表を手で書いて固定する（personas.rs の ASSIGNMENT と同じく、式や乱数に頼らず読める形）。各能力の得意 16 人・苦手 16 人。同じ国の 4 人（personas.rs の試験の NATIONS）は、得意がみな違い、苦手もみな違う。型「タイヤの達人」の人にはタイヤの苦手を付けない。表の能力の番号は、個性の型と同じく「後ろに足すだけ、並べ替えない・消さない」。毎レース同じ人は同じ得意・苦手。
3. 雨（雨のレースのときだけ。今は開始時の路面 LightRainWithWets）: 車を作るときに、wet_skill を得意 0.90、苦手 0.20 にする（普通は本人の値 0.3〜0.8）。そこから `d = wet_skill − 0.5` として、braking_skill と cornering_skill に `+0.20 × d`（得意 +0.08、苦手 −0.06）、error_rate に `× (1 − 1.0 × d)`（得意 0.6 倍、苦手 1.3 倍）を掛け、どれも DriverModel の検査の範囲（0〜1、error_rate は 0〜0.2）に収める。晴れのレースでは 1 ビットも変えない。これは「雨の中での操作の正確さ」という原因に効かせるもので、タイムやグリップを直接変えるものではない（CLAUDE.md 5 節）。
4. 予選の一発（予選のアタックのときだけ。qualifying.rs の entrant）: 得意は pace +0.03、error_rate 0.5 倍。苦手は pace −0.03、error_rate 1.5 倍（範囲に収める）。決勝の値は変えない。予選が off のときは、グリッドを決める点（seeded_field / personas::seated の `pace + N(0, QUALI_NOISE)`）に得意 +0.03、苦手 −0.03 を足すだけ（乱数の引き方は変えない）。Road の席のくじは今のまま（Road はグリッドが車種で決まる）。
5. スタート（スタートの合図への反応だけ）: RaceControl に渡す反応時間を、得意は 0.15〜0.18 秒、苦手は 0.30〜0.35 秒（人物の番号から決まる固定の値。新しい乱数の流れを足すなら、ほかの値の引き方を動かさない）、普通は本人の reaction_time にする。車の DriverModel の reaction_time（見て動くまでの遅れ）は本人の値のまま。発進そのもの（ホイールスピン、クラッチ）は変えない。
6. タイヤの持ち: tyre_management に得意 +0.15、苦手 −0.15 を足す（型の値とばらつきのあとに足し、0〜1 に収める）。レースの間ずっと（タイヤが熱いときだけ効く今の仕組みのまま）。
7. 強さの目安（第2段で測って確かめる。目安から外れたら、範囲の中で係数を直してよい。直した値と理由を Contract に書く。範囲の外に出したくなったら止まって聞く）:
   | 能力 | 測る場面 | 得意と苦手の差の目安 | 場面の外 |
   | 雨 | 1 台の雨の計測 1 周（GT3・Formula・Road） | 0.5〜1.5 %（GT3 で約 0.4〜1.3 秒） | 晴れで差 0（ビット一致） |
   | 予選 | 1 台のアタック | 0.2〜0.6 % | 決勝の値は変わらない |
   | スタート | 合図から 1 コーナーの先まで | 発進の差 0.12 秒以上、1 コーナーの先の順位の平均で得意が苦手より 0.5 以上前 | 合図のあとは走りの反応が同じ |
   | タイヤ | 1 台の数周の摩耗の傾き（同じ走り方の周で比べる） | 得意の摩耗が苦手より 8 % 以上少ない。新品のタイヤの 1 周のタイムの差は 0.3 % 以内 | — |
8. 釣り合い: 1 人に得意 1 つと苦手 1 つなので、どの人も全部の場面で得をすることはない。1 人の得意が強すぎて全レースで勝つ形にしない（第2段で、晴れ・雨、予選 on・off の 4 通りの短い場面で、人物ごとの得失を表にして確かめる）。
9. 個性との関係: 個性の 6 つの型、型の値、型のばらつき、個性の決まり（型は素の速さに効かない、ADR-0019、docs/personality/2026-12-27/DESIGN-CONTRACT.md）は変えない。能力は型のあとに掛ける別の層。個性が off（Pb2Config::personas が None）なら、能力は読まない（人物がいないので）。Road の倍率（aggression ×0.80 など）とレースごとの調子の揺らぎ（day_form）は今のまま、能力を掛けたあとの値に掛かる順にするか、前にするかを第0段で決め、Contract に書く（どちらでも off の道は変えない）。
10. スイッチ: Pb2Config の末尾に `abilities: bool`（既定 false）。製品プリセット（app、app_gt3、app_road、app_road_laps）は false のまま。構成（RaceSetup）の末尾に `abilities`、構成の画面の RULES のまとまりに「Driver Abilities  [Off] On」の 1 行（Driver Personality が off のときは暗くし、理由を 1 行「Needs personality」）、RaceSetup.json に `"abilities": false`（無い古いファイルは off として読む）、起動オプション `-SimAppAbilities=on|off`（その回だけ上書き、保存しない）、表示だけ消す `-SimAppNoAbilities`（走りは変えない）。試乗・ガレージ・自動の起動は、起動オプションで on を渡したときだけ。
11. 見せる場所: グリッドの紹介カードの個性の行の下に 1 行（「得意 雨 · 苦手 スタート」/「Strong: Rain · Weak: Starts」）、見ている車のパネルの型の行の下か右に 1 行（パネルの幅を超えるなら短い形「雨◎ スタート△」/「Rain+ Starts−」）。雨のレースでは、雨が得意・苦手な人の表示を少し目立たせてよい（色だけ。第3段で決める）。順位表（タワー）、接戦の小窓、予選の結果の表には出さない。
12. 実況: 能力が実際に効いた場面が記録にあるときだけ話す。1 レースに最大 4 行（雨のレースの紹介で、映っている車の雨の得意・苦手 1 人 1 回・最大 2 行。スタートで、得意な人が 1 コーナーの先で 2 つ以上上げた・苦手な人が 2 つ以上落とした 1 行。予選が on で、予選が得意な人がポールか上位 3 番の 1 行（予選の結果の表のあいだ）。タイヤが得意な人が、記録の上で同じタイヤで最も長く走った 1 行）。記録に無い「今日の調子」を作らない。同じ人について続けて話さない（個性の文、経歴の文と合わせて数える）。英語の声と日本語字幕。日本語の声は、実況の作業の決定に合わせる（まだ決まっていなければ作らない）。個性の実況（#93 の第4段）がまだ無いので、能力の文の置き場所は、個性の文があとで入る形で作る。
13. シリーズ: 能力の有無を、個性と同じく Series.setup.json の横の記録に残す（個性の第3段の形。旧ファイルは off と読む）。
14. 製品のプリセットと構成の画面の既定で能力を on にするのは、第5段のあと KJ が言ったときだけ。それまではスイッチを切ったまま master に入れられる形にする。

## 言葉の意味
- 人物: RaceRoster.h の 64 人の 1 人。番号（pool の番号、0 始まり）が同一性。personas.rs の people() と ASSIGNMENT の番号と同じ。
- 能力: 既定の値 1 の 4 つ。人物ごとに「得意」「普通」「苦手」のどれか。
- てこ: 能力を効かせるために変える値（雨は wet_skill から写す braking・cornering・error_rate、予選はアタックの pace と error_rate、スタートは RaceControl に渡す反応時間、タイヤは tyre_management）。
- 場面: 能力が効くとき（雨のレース、予選のアタック、スタートの合図、レースの間のタイヤ）。場面の外では、その能力は値を 1 ビットも変えない。
- 製品プリセットのダイジェスト 7 種、S1〜S4: tools/check/run_checks.py と tools/check/digests.json のもの。
- 個性 on・能力 off の基準: 個性を on にしたレース（例: sim-session の persona の試験や checkpoint の試験が使う personas: Some(31) の構成、GT3 と Road と雨の 3 つ）を、能力の作業の前のコミットで取ったダイジェスト。能力が off なら、これも 1 ビットも違わないこと。
- 偽の比較: 同じ値の組のまま、得意・苦手の名札だけを人物の間でくじで入れ替えて同じ集計をしたもの。本物の差がこれを超えることを確かめる（個性の第2段と同じ方法）。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力にだけ使い、ショートカットを変えない。
- crates/sim-driver/**・crates/sim-vehicle/**（凍結クレート）と crates/sim-core/src/world.rs の変更。sim-race の RaceControl の形の変更（今ある `new` に渡す値を変えるだけにする）。走りの判断を変えたくなったら、案として報告に書く。
- 能力で v_max、ラップタイム、グリップ、エンジンの出力、摩耗の式を直接変えること（DriverModel のコメントと CLAUDE.md 5 節）。能力が変えるのは DriverModel の値と、スタートの合図への反応時間だけ。
- 個性の 6 つの型、TYPES の値、ASSIGNMENT、型のばらつき、people() の乱数の引き方を変えること。RaceRoster.h の 64 人の表・チーム・車の色、DriverBios.h と driver_bios.py の経歴の文の変更。
- 車の諸元（assets/vehicles/*.spec.json）、コース、走行ライン、タイヤの素材の値（consumable.rs）。
- FFI の今ある関数と構造体の形を変えること。足すのは新しい関数と、`size` で見分ける構造体の末尾の項目だけ。
- 実況で、記録に無い出来事を語ること。実在の人物やチームを思わせる呼び名や話。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ。「止まらずに最後まで」のときも、これに当たったら止まる）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4 で、まだ master に入っていない作業が、crates/sim-session/src/ の lib.rs（Pb2Config、race_drivers、day_form、seeded_field、build の RaceControl::new、persona_lineup）、personas.rs、qualifying.rs、mixed.rs、race_setup.rs、checkpoint.rs、checkpoint_schema.rs、crates/sim-race/src/state.rs、crates/sim-ffi/（lib.rs と include/sim_ffi.h）、ue/Source/RaceSpectator/ の SimWorker.*、RaceSetup*.*（RaceSetupTable.inl を含む）、SimAppOptionTable.inl、RacePersonaPolicy.h、RaceCarPanel.h、RaceHudCarPanel.cpp、RaceHudDesk.cpp、RaceStartup.cpp、SeriesStore.h、RaceSeriesDesk.cpp、RaceAudioSpeech*.cpp、CommentaryMemory.h を変えている。とくにセーフティカー（safety-car-*、#95。state.rs、lib.rs、sim-ffi）と天気と時刻（weather-time-*、#97。conditions、surface、lib.rs、sim-ffi）が走っていたら、第0段（何も変えない）まで進めて止まり、どちらを先にするか聞く。予選の続きの作業（qualifying-*）が走っていたら、第1段はそれが終わってから。ドライバーの姿（driver-*、#99）は、第0段〜第2段は並べてよいが、第3段（sim-ffi と SimWorker）は #99 の動きの段と同時にしない（どちらかが master に入ってから。ABI の番号もあとから入る方が次の番号にする）。コースの地面（course-ground-*、#102）は、SimAppOptionTable.inl に 1 行ずつ足すだけなら並べてよい。
- 能力が off のときに、製品ダイジェスト 7 種か「個性 on・能力 off の基準」のどれかが 1 ビットでも変わった。すぐ戻し、原因を記録してから止まる。
- 第0段か第2段で、あるてこを範囲の端まで動かしても、測った結果に差が出ない（例: 雨の braking・cornering が雨の周のタイムに出ない、スタートの反応の差が 1 コーナーの先で消える）。sim-driver を直さずに止まり、どのてこがどの判断に効いていないかと、sim-driver か world.rs をどう変えれば効くかの案を報告する。
- 得意と苦手の差が偽の比較を超えず、範囲の中で 2 回直しても届かない。合格の基準を緩めたくなったときも止まる。
- 能力を on にすると、スタートの最初の 60 秒の接触（1 kN 以上の始まり）が off の 1.5 倍を超える（3 つの種、クラスごと。スタートの反応の差が混雑を生むため）。
- 1 人の得意が強すぎる（第2段の 4 通りの表で、1 人がどの通りでも上位 3 番に入る、など）と分かり、範囲の中で直せない。
- 第0段〜第5段の終わり（KJ が「止まらずに最後まで」と言ったときは、ここでは止まらずに次の段へ進む）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。個性 #93、予選 #103、途中から再開 #91 が master に入っていること、セーフティカー #95、天気と時刻 #97、ドライバーの姿 #99、コースの地面 #102、ピットの人 #104 がまだかどうかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE を動かしているほかのセッションがあるかも書く（時間を測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name abilities -Branch abilities-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin abilities-prompt-2026-12-29` と `git checkout origin/abilities-prompt-2026-12-29 -- docs/abilities/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\abilities-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\abilities\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md の 6 章（能力値の表）、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 個性: docs/personality/ の全部（2026-12-27 の 00-inventory.md、abilities-use.csv、effect-correlation.csv、DESIGN-CONTRACT.md、2026-12-28 の 03-stage2-report.md、04-stage3-report.md、05-battle-investigation.md）。コードは crates/sim-session/src/personas.rs（TYPES、ASSIGNMENT、people、people_of、seated、試験の NATIONS）、persona_tests.rs、examples/persona_scenes.rs と persona_battle.rs（短い場面の先例）、lib.rs の day_form、seeded_field、race_drivers、road_manners、persona_lineup、Seat。
3. 能力のてこ: crates/sim-driver/src/model.rs（DriverModel と validate。読むだけ）、driver.rs の tyre_save（約 2675 行）と corner_mistake_step・maybe_make_mistake（読むだけ）、crates/sim-race/src/state.rs の release_tick と RaceControl::new、lib.rs の build（RaceControl::new、雨の consumables、driver_rng）、mixed.rs（RaceControl::new）、crates/sim-track/src/surface.rs（LightRainWithWets）、crates/sim-vehicle/src/consumable.rs（摩耗の式。読むだけ）。
4. 予選: docs/qualifying/2026-12-29/DESIGN-CONTRACT.md と REPORT.md、crates/sim-session/src/qualifying.rs（entrant、attack、run、grid）、race_setup.rs の resolve と resolve_with。
5. 途中から再開: docs/snapshot/README.md、crates/sim-session/src/checkpoint.rs と checkpoint_schema.rs（Pb2Config の項目の表）。Pb2Config に項目を足すと保存の中身にも入る。
6. FFI と UE: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION は 11、sim_persona_*、SimRaceSetupV2）、include/sim_ffi.h。UE の RacePersonaPolicy.h、RaceRunConfig.h、RaceSetup.*、RaceSetupTable.inl、RaceSetupScreen.cpp、RaceSetupDesk.*、RaceSetupSelfTest.cpp、RaceStartup.cpp、SimWorker.*、RaceCarPanel.h、RaceHudCarPanel.cpp、RaceHudDesk.cpp、SeriesStore.h、RaceSeriesDesk.cpp。
7. 実況: docs/commentary/design-contract.md、design-contract-2.md、notes.md、CommentaryMemory.h、RaceAudioSpeechBank.cpp、RaceAudioSpeechRace.cpp、声の作り方（notes.md にある手順）。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: 棚卸しと短い測定、Design Contract（コードは変えない）
1. docs/abilities/YYYY-MM-DD/00-inventory.md に、準備 4 の結果と、次を書く（ファイルと行の番号を付ける）。
   - 4 つのてこが、今のコードのどこで読まれ、どの判断に効くか（abilities-use.csv を今の master で確かめ直す。とくに wet_skill がまだ使われていないこと、雨のときに braking_skill・cornering_skill・error_rate がどこで効くか、tyre_management の tyre_save がどの条件で効くか、RaceControl の反応時間がスタートのあとに使われないこと）。
   - 能力を掛ける 3 か所: 車を作るとき（race_drivers のあと、build の spawn の前）、予選のアタック（qualifying.rs の entrant）、スタートの合図（build と mixed.rs の RaceControl::new）。persona_lineup（UE に渡す値）と race_drivers が同じ値を返すために、能力をどこで 1 回だけ掛けるか。予選が off のときのグリッドの点に足す所（seated の quali）。
   - day_form（調子の揺らぎ）と road_manners（Road の倍率）との順番。
   - Pb2Config に `abilities` を足したときに、保存（checkpoint_schema）、構成の 12 通り（race-setup の契約 2 章）、FFI の構成の作り方のどこに 1 行ずつ要るか。
   - UE の個性の表示（紹介カード、パネル）に 1 行足せる場所と、文字の幅。
2. 短い測定（コードを変えない。測定の道具は examples の写しを target の下で使うか、コミットしない example にする。どれも 1 回 10 分以内）: persona_scenes.rs の作り方で、普通の値の人を基準に、てこを既定の値の得意・苦手の値にした 2 人を比べる。
   - 雨: 1 台の雨の計測 1 周（GT3、Formula、Road。各 3 つの種）。
   - 予選: 1 台のアタック（GT3。3 つの種）。
   - スタート: 合図から 1 コーナーの先まで（GT3 24 台、得意・苦手を入れ替えた 2 組。3 つの種）。
   - タイヤ: 1 台の 5 周の摩耗の傾き（GT3、Formula）。
   測った値を 01-measure.csv に残し、既定の値 7 の目安に届きそうか、てこを範囲の端まで動かしても届かないかを書く。届かないものは「止まる条件」に当たるので、止まって報告する。
3. docs/abilities/YYYY-MM-DD/DESIGN-CONTRACT.md を書く。決めること（「既定の値」を土台に、調べた結果で直す。直したら理由を書く）:
   - 64 人の得意・苦手の表（既定の値 2 の決まりを満たすもの）と、その決まりを確かめる試験の項目。
   - 4 つの能力の効かせ方の式と係数、範囲、かける順番（day_form、road_manners との前後）。
   - Rust の形の案: `crates/sim-session/src/abilities.rs`（ABILITIES の名前の表、ASSIGNMENT、`fn apply_race(model, pool, rain) -> DriverModel`、`fn apply_attack(model, pool) -> DriverModel`、`fn start_reaction(model, pool) -> f64`、`fn grid_bonus(pool) -> f64` など）。Pb2Config の末尾に `abilities: bool`、RaceSetup の末尾に `abilities`。
   - 決定性: 同じ種・同じ構成で毎回 1 ビットも同じ。能力が off のときは、今の道を 1 文字も変えない（`if` で分けた外は触らない）。
   - FFI の案: 足すだけ。例 `sim_ability_count()`、`sim_ability_lineup(…)`（車ごとの人物の番号、得意の番号、苦手の番号。persona_lineup と同じ入口の 2 つ）。SimRaceSetupV2 の末尾に `abilities`（`size` で見分ける）。ABI は 12（ほかの作業が先に上げていればその次）。
   - 合格の値: A1 off で製品ダイジェスト 7 種と「個性 on・能力 off の基準」が同じ。A2 晴れのレースで、雨の能力だけを入れ替えても 1 ビットも同じ。A3 予選のアタックの能力は決勝の値を変えない（決勝の DriverModel が能力 off と同じ）。A4 スタートの反応だけを変えたとき、車の DriverModel の reaction_time は同じ。A5 既定の値 7 の目安に、短い場面で届き、偽の比較を超える。A6 能力を on にしたスタートの最初の 60 秒の接触が off の 1.5 倍以内。A7 第2段の 4 通りの表で、1 人がどの通りでも上位 3 番に入ることがない。
   - あとで使う所（作らない）: 天気と時刻 #97 の途中の雨（雨の得意を降り方に合わせて効かせ直す。world.rs に値を変える口が要るか）、セーフティカー #95 の再スタート（スタートの得意を再スタートにも使うか）、作戦（タイヤの得意の人のピットの周を延ばすか）、5 つ目以降の能力の候補（終盤に強い: pace_bias の持ち主が作戦と重なる、夜に強い: #97 の夜のあと、混戦の 1 周目: world.rs の口が要る）。それぞれ、どの関数で受け取れるかを 1 行ずつ書く。
4. ここで止まり、KJ に 00-inventory.md、測定、DESIGN-CONTRACT.md の要点を報告する（決めたこと、既定の値で変えたもの、効かないてこ、ほかの作業とぶつかるファイル、各段の時間の見込み）。

## 第1段: Rust（sim-session だけ。off は今とビット一致）
1. 「個性 on・能力 off の基準」のダイジェストを、変える前のコミットで取って記録する（3 つ、各数分）。
2. abilities.rs と、Pb2Config・RaceSetup への 1 項目ずつ、race_drivers / persona_lineup / qualifying の entrant / build と mixed.rs の RaceControl::new / seated の quali への足し算、checkpoint_schema への 1 行、構成の resolve への 1 行を作る。off の道は 1 文字も変えない。
3. 試験（sim-session に、名前に abilit を含める。各 1 分以内）: 表の決まり（1 人に得意 1・苦手 1、違う能力、各 16 人、同じ国の 4 人で得意も苦手もみな違う、タイヤの達人にタイヤの苦手が無い、番号が範囲の中）、能力を掛けた値が DriverModel::validate を通る、off で race_drivers と persona_lineup と Resolved が今と同じ、on で race_drivers と persona_lineup が同じ値、晴れのレースで雨の能力が値を変えない、予選のアタックの値だけが変わり決勝の値は変わらない、スタートの反応時間だけが変わり reaction_time は変わらない、同じ種で 2 回同じ、構成の 12 通りが off で今と同じ、保存と復元で abilities が戻る。
4. 製品ダイジェスト 7 種を 1 回と、「個性 on・能力 off の基準」3 つ（off で同じこと）。
5. docs/abilities/YYYY-MM-DD/02-stage1-report.md に書き、ここで止まる。

## 第2段: 効き方の測定と調整
1. 第0段と同じ短い場面を、今度は実際の能力の表（人物の得意・苦手）で走らせる。人物ごとの CSV を残す。
2. 能力ごとに、得意の人たちと苦手の人たちの差を、既定の値 7 の目安と、偽の比較（名札を人物の間でくじで入れ替えた 20 回）と比べる。目安に届かない、または偽の比較を超えないときは、範囲の中で係数を直す（2 回まで）。直した値と理由を Contract に書く。
3. 釣り合いの表: 晴れ・雨 × 予選 on・off の 4 通りで、24 台の短い場面（予選のアタックと、スタートから 1 コーナーの先まで、雨と晴れの計測 1 周）から、人物ごとの得失を並べる（A7）。
4. スタートの接触（A6）: 能力 on と off で、スタートの最初の 60 秒（3 つの種、GT3・Formula・Road）。
5. 製品ダイジェスト 7 種は、この段で sim-session のレースの作り方を変えたときだけ 1 回。
6. 03-stage2-report.md に、測った値の表、直した値、偽の比較、釣り合いの表を書き、ここで止まる。

## 第3段: FFI、構成、表示
1. FFI の関数と、ヘッダの作り直し（`cargo test --release -p sim-ffi --test header`）、足した関数の試験。
2. 構成: RaceSetupTable.inl に 1 行（Driver Personality の下）、RaceSetup の保存と読み込み（`abilities`、古いファイルは off）、`-SimAppAbilities=` と `-SimAppNoAbilities`（SimAppOptionTable.inl と docs/simapp-options.md に 1 行ずつ）、RaceSetupSelfTest に on と off の往復と「個性が off なら暗い」を足す。古い DLL（ABI 11）では行を暗くし、能力の関数を呼ばない（個性の第3段と同じ動的取得の形）。
3. 表示: グリッドの紹介カードと見ている車のパネルに 1 行（既定の値 11）。字幕の設定に合わせた日本語 / 英語。`-SimAppNoAbilities` で消える。記録に `SIMAPP ability car=… pool=… strong=… weak=…` の行を残し、画面と一致することを確かめる。
4. シリーズ: Series.setup.json の横の記録に能力の有無（既定の値 13）。
5. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。能力 on の起動を 1 回（GT3 の雨、1 つの種）で、紹介カードとパネルの画面（英語と日本語、各 1 枚）、ログと画面の一致、レースの最初の 30 秒が問題なく動くこと。off の起動で SIMAPP のダイジェスト（S1）が同じこと。
6. 画面の画像を docs に置き、04-stage3-report.md に書き、ここで止まる。

## 第4段: 実況（記録にある出来事だけ）
1. 既定の値 12 の 4 種類の文を、今の実況の仕組み（design-contract.md の言葉の決まり、名前の読み方、同じ人について続けない決まり）に足す。話す条件は、レースの計算の記録（予選の結果、1 コーナーの先の順位、スティントの周回）にあるものだけ。記録に無いときは話さない試験を足す。
2. 声: 今の手順で英語の声を作り、日本語字幕を付ける。日本語の声は実況の作業の決定に合わせる。
3. 確かめる: 声の数と長さ、条件の試験、能力 on の起動を 1 回（1 つの種）で、実況の記録と出来事の記録が合うこと。耳での確認は KJ に頼む行を報告に書く。
4. 05-stage4-report.md に書き、ここで止まる。

## 第5段: まとめと master の前の確認
1. `git diff --stat origin/master...HEAD` を見て、差分が触れたものだけ: `run_checks.py --level merge --changed`、製品ダイジェスト 7 種と「個性 on・能力 off の基準」（第4段のあとにレースの計算を変えていなければ、第1段・第2段の結果を使い回す）。
2. 全部の段のあとの、フルレースの一括の確認（GT3・Formula・Road、晴れと雨、能力 on。完走、リタイヤ、接触、得意・苦手の表）は 10 分を超えるので、見込みの時間を書いて KJ の「はい」のあとに 1 回だけ。
3. HANDOFF.md、docs/abilities/YYYY-MM-DD/REPORT.md（何を作ったか、既定の値と直した値、測った値、走らせた確認と時間、走らせなかった確認と理由、あとで使う所）を書く。
4. 準備 3 で記録したもの（master、origin/master、dist のコミット）が変わっていないことを確かめ、ここで止まる。push と master への取り込みと製品で on にするのは KJ が言ってから。

## 報告の書き方（どの段も）
- はじめに、その段で分かったこと・作ったことを 3 行で。次に、KJ が決めることがあれば 1 つずつ（選べる形で）。
- 走らせた確認とそれぞれの時間、走らせなかった確認とその理由。
- 止まる条件に当たったときは、どの条件か、何を見たか、どうすれば進めるか。
- 日本語で、短く。ファイルの場所は相対パスで。

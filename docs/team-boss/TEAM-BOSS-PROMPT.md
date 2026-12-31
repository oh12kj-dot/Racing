# チーム代表モードのプロンプト

2026-12-29 作成。KJ の言葉「チーム代表モード：お気に入りのチームにピット指示や攻め・温存の指示を出し、監督として観戦する」を受けて書いた。Claude Code、Codex、ほかの AI のどれに貼ってもよい 1 つの文書。KJPC の Racing のフォルダで、下の「プロンプト」の節を貼る。プロンプトは自分でこのブランチ（`team-boss-prompt-2026-12-29`）を取りに行く。

## これは何か
観戦アプリに「チーム代表モード」を足す。レースの前に好きなチームを 1 つ選び、レースのあいだ、そのチームの車に「攻める・普通・温存」と「この周でピットに入る・まだ入らない・次のタイヤ」の指示を出しながら観戦する。指示は、ほかのチームの作戦係（AI）が出せるのと同じ種類・同じ強さだけ。結果は今までどおり、毎 tick の計算の積み重ねから出る。

1. 第0段: 作戦、ピットの呼び出し、走りの計算と再生の関係、キー、無線、順位表、シリーズを調べ、Design Contract を書く（コードは変えない）。
2. 第1段: Rust で、指示の記録と、その効き方（スイッチの裏。off なら今とビット一致）。台本の指示で短い場面を走らせて確かめる。
3. 第2段: FFI、アプリのワーカー（表示より先に進みすぎない、指示を渡す、記録する）、構成の画面の 1 行と保存と起動オプション。
4. 第3段: 画面と音: 指示のキー、チームの板、順位表の強調、自分の車を追うカメラ、無線の返事、レースの終わりのチームの結果。
5. 第4段: シリーズでの扱い、まとめ、master の前の確認。製品の既定で on にするのは KJ が言ってから。

各段の終わりで止まって報告する。KJ が「止まらずに最後まで」と言ったら、止まる条件に当たらない限り、各段の報告を書いて次の段へ進み、第4段まで続ける（KJ 2026-12-29）。push もマージもしない（KJ が言うまで）。走りの判断と車の計算（sim-driver、sim-vehicle）は変えない。

## 今のコードで分かったこと（2026-12-29 に origin/master `17703f3` を読んだ。KJPC では動かしていない）
- **指示の受け口は、作戦の中にもうある**: 作戦が on（構成の `strategy_v2`、画面の RULES の「Race Strategy」）のとき、`crates/sim-session/src/team_strategy_v2.rs` の作戦係が、車ごとに速さの段（`PaceMode` の Push / Normal / Save）を決め、`world.set_pace_bias` でドライバーの速さに ±0.10 の偏りを足している（503〜536 行、`lib.rs` 251〜253 行の `PACE_BIAS_PUSH` と `PACE_BIAS_SAVE`）。ピットは `sim-race/src/pit.rs` の `call_for_team_strategy`（367 行。呼んでよい場所 `at_call_gate` と窓の周の中だけ受ける）と、2 回目からの `begin_extra_cycle`（386 行）、次のタイヤは `called_compound` で決まる。指示はここに「作戦係の判断の代わり」として入れられる。攻めると速くなり、タイヤと燃料も減る（結果ではなく原因に効く。不変条件 3 のとおり）。
- **作戦が off のとき**: `team_pit.rs` の `TeamPit` が窓の中でピットの周を決め、速さの段は使っていない（`lib.rs` 2144 行）。off でも指示を受けられるかは第0段で決める（既定の値 3）。
- **作戦係が見てよいもの**: `sim-race/src/strategy.rs` の冒頭のとおり、ピットの壁から見えるもの（自分の車の計器と、公の計時）だけ。チーム代表の板もこれに合わせる（ほかのチームの作戦やタイヤの減りは出さない）。
- **いちばんの壁: 計算は表示よりずっと先に進む**: `ue/Source/RaceSpectator/SimWorker.h` のワーカーは、60 Hz の tick を「できるだけ速く」進めて記録に書き、画面はそれを再生する。「描く側からシミュレーションへは何も戻らない」と書いてある。レースはふつう表示より何十秒も何分も先まで計算済みなので、今のままでは、見ている時点で出した指示を、もう計算した未来に入れられない。例外は試乗だけで、`bPlayerDrive` のときは実時間で 1 tick ずつ進め、毎 tick 最新の入力を読む（SimWorker.cpp 535〜551 行）。チーム代表モードでは、ワーカーが表示より決まった秒数（既定 2 秒）より先へ進まないようにし、指示を次の tick から効かせる。再生の「最新」（`LiveEdgeSeconds`、RacePlayback.cpp 205 行、L キー）の考え方はもうある。
- **決定性**: 指示を「(tick, 車, 種類, 値)」の記録として残せば、同じ種・同じ指示の記録で、毎回同じレースになる。指示が無ければ今と同じレース。途中から再開（#91、`docs/snapshot/README.md`）の保存にも、この記録を入れる。
- **チーム**: GT3 と Road は 1 台 1 チーム（`RaceRoster.h` 184〜195 行、24 の架空のチーム名、車の番号に付いたまま）。Formula は 2 台で 1 チーム（`FormulaRoster.h` の `Slot/2`、11 チーム）。チーム代表は GT3 と Road では 1 台、Formula では 2 台を受け持つ。
- **ピットの枠**: 各車に自分の枠がある（`lib.rs` の `plan.box_index`）。Formula の 2 台を同じ周に入れたとき、待ち（ダブルスタック）が起きるかは第0段で確かめる。
- **無線**: 自分のチームの無線に、もう「攻めて」「温存して」「ボックス」の行がある（`RaceAudio.h` の `RadioPush`、`RadioSave`、`CastRadioBox` など）。指示への返事は、まずこれを使う。
- **キー**: レースの再生では、Space 一時停止、左右 10 秒、上下で速さ、Home、L 最新、N、M・J・K、Esc、C・V・I・R、Tab、A・X・P、H・B・T・G、0〜9（車の番号）、F8〜F10、F12 が使われている（RaceControls.cpp 286〜326 行）。W・S・D・E・Q・F はレースの再生では空いている（E・Q は試乗だけで使う）。
- **構成の画面**: 行は `RaceSetupTable.inl` に 1 行足す決まり。RULES のまとまりに「Driver Personality」「Penalties」「Race Strategy」がある。予選（#103）は master に入った（`bef7f4b`、ABI 11）。

## KJ が変えられる既定の値（プロンプトの「既定の値」の節が正本）
1. チームは 1 つ。構成の画面の RULES に「Team boss  [Off] / チーム名」の 1 行。GT3・Road は 1 台、F1 は 2 台。前に選んだチームを覚える。
2. 速さの指示は「攻める（Push）・普通（Normal）・温存（Save）」と「チームに任せる（Auto）」。強さはほかのチームの作戦係と同じ（±0.10）。モードの人だけ強くしない。
3. ピットの指示は「この周で入る（Box）」「まだ入らない（Stay out）」「次のタイヤ（作戦が on のときだけ。S・M・H のうち決まりで許されるもの）」。決まり（義務のピットの窓、最後の周、雨）は今のまま。窓の前に「入れ」と言ったら窓の最初の周に入り、「まだ入らない」と言っても義務のピットは窓の最後の周に入る。作戦が off のときも窓の中の周を動かせるようにする（第0段で無理なら、off では速さの指示だけにして理由を書く）。
4. 指示が効く時: 速さは次の tick から（ただし黄旗、コース復帰、ピットの道、冷えたタイヤのあいだは、作戦係と同じく Normal のまま待つ）。ピットは、呼んでよい場所（コース上の決まった点）より前なら、その周の終わりに入る。過ぎていたら次の周（板に「Box next lap」）。
5. 指示を出せるのは「最新」を見ているときだけ。ワーカーは表示より 2 秒先まで計算して待つ。巻き戻して見るのはよいが、そのあいだ指示は受けず、板に「L: go live to give orders」。最新より先へは早送りできない。
6. キー（レースの再生のとき）: W 一段攻める、S 一段温存、D チームに任せる、E ピットに入る・取り消す、Q 次のタイヤを替える、F 自分の車を追う（F1 は押すたびに 2 台を替える。指示は追っている車に出る）。
7. 画面: 左下にチームの小さな板（順位、前と後ろとの差、タイヤの種類と周回数、燃料で走れる周回、今の速さの指示、ピットの状態、キーの案内）、順位表でチームの行を強調、指示を出したときの 1 行の帯。文字は英語。自分のチームの無線は、指示への返事をいつも流す（J で切れる）。
8. 板に出すのは、ピットの壁から見えるもの（自分の計器と公の計時）だけ。
9. 既定は off。起動オプション `-SimAppTeamBoss=off|<車の番号>`（その回だけ）と `-SimAppTeamBossLead=0.5..10`（秒）。
10. レースの終わりに、チームの結果を 1 枚（順位、スタートからの上げ下げ、出した指示の数）。シリーズではチームを最後まで同じにし、点の決まりは変えない。
11. 指示の記録は、レースのログ（CSV）と途中から再開の保存に入る。台本の指示のファイル（`--team-orders`）で、アプリ無しで同じ場面を何度でも走らせられる。

## ほかの作業と、いつ貼るか（2026-12-29 時点）
- **準備と第0段は今すぐ貼ってよい**（読むだけ）。
- **コースの地面 #102（KJPC で走っている）**: 変えるファイルが重ならない。どの段も並べてよい。
- **ドライバーの姿 #99（KJPC で走っている）**: `sim-ffi`（読み出しを 1 つ足して ABI を上げる）、`SimWorker.cpp`、`SimRecording.h`、`SimAppOptionTable.inl` が重なる。第0段と第1段は並べてよい。第2段（FFI とワーカー）は #99 のその段と同時にしない。ABI の番号は、あとから master に入る方が次の番号にする。
- **予選 #103**: もう master に入っている（`bef7f4b`）。ぶつからない。
- **ピットの人 #104（まだ）**: ピットの人の動きは記録のピットの出来事を読むだけ。ファイルは重ならない。並べてよい。
- **セーフティカー #95（まだ）**: `sim-session` の `lib.rs`、`team_pit.rs`、`sim-race` の `strategy.rs`・`pit.rs`、`sim-ffi`、順位表、無線が重なり、セーフティカーのあいだのピットと速さの扱いも重なる。第1段から第3段は #95 と同時にしない。どちらを先にするかは KJ が決める（あとの方が合わせる）。
- **天気と時刻 #97（まだ）**: `lib.rs`、`sim-race` の `strategy.rs`、`sim_ffi.h`、構成の行が重なる。第1段と第2段は #97 と同時にしない。
- **プロンプトの中の止まる条件**: 準備で、まだ master に入っていない作業がこれらのファイルを変えていたら、第0段まで進めて止まり、どちらを先にするか聞く。第2段の前にもう一度調べる。

## KJPC で確かめるとき KJ ができること
- 構成の画面の RULES で「Team boss」を選び、チームを決めてスタートする。レース中に W・S・D・E・Q・F を押す。
- 起動オプション `-SimAppTeamBoss=<車の番号>` で、構成を変えずにその回だけ試せる。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリに「チーム代表モード」を足してください。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2026-12-29 の master `17703f3` を読んで書いた。そこには作戦 #94（ABI 10）、個性 #93、罰則 #96、途中から再開 #91、構成の画面 #98、予選 #103（ABI 11）が入っている）。KJ の言葉は「チーム代表モード：お気に入りのチームにピット指示や攻め・温存の指示を出し、監督として観戦する」です。
- 観戦する人が好きなチームを 1 つ選び、レースのあいだ、そのチームの車に速さの指示（攻める・普通・温存・チームに任せる）とピットの指示（この周で入る・まだ入らない・次のタイヤ）を出す。
- 指示は、ほかのチームの作戦係（AI）が出せるのと同じ種類・同じ強さだけ。結果は今までどおり tick の積み重ねから出る（CLAUDE.md 5 節）。
細かいこと（キー、板の中身、指示が効く時、既定で on にするか）は決まっていません。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進めてください。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 作戦、ピットの呼び出し、走りの計算と再生の関係、キー、無線、順位表、シリーズを調べ、Design Contract を書く（コードは変えない）。→ 止まる
- 第1段: Rust で、指示の記録と効き方（スイッチの裏。off なら今とビット一致）。台本の指示の短い場面で確かめる。→ 止まる
- 第2段: FFI、アプリのワーカー（先へ進みすぎない、指示を渡す、記録する）、構成の 1 行と保存と起動オプション。→ 止まる
- 第3段: キー、チームの板、順位表の強調、自分の車を追うカメラ、無線の返事、レースの終わりのチームの結果。→ 止まる
- 第4段: シリーズでの扱い、まとめ、master の前の確認。→ 止まる。製品の既定で on にするのは KJ が言ってから。
KJ が「止まらずに最後まで」と言ったら、止まる条件に当たらない限り、各段の報告を書いて次の段へ進み、第4段の報告まで続けます（画像と数は各段の報告に並べ、KJ があとで見る）。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（ほかの crate、音、材質、車の形、コースの見た目）は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。Rust → 変えた crate の試験だけ（`cargo test --release -p sim-session -- team_boss` のように関わる試験に絞る）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。sim-session のレースの計算に触れたら、製品プリセットのダイジェスト 7 種を 1 回（`py -I tools/check/run_checks.py --only product-digests`。初回は時間を測って報告に書く）。FFI → `cargo test --release -p sim-ffi --test header` と、足した関数の試験だけ。UE の C++ → ビルドと `run_checks.py --level quick --changed`。画像は描き方を変えた画面だけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、visual-all、速さの測定 speed の全部、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: 指示の効き目は、指示を出す少し前から、効いたのが分かるところまでだけ走らせる。docs/snapshot/README.md の保存と復元で、確かめたい周の少し前から始める（例: 3 周目の頭で保存し、そこから 1〜2 周）。台本の指示のファイル（下の既定の値 11）を使い、アプリ無しで同じ場面を走らせる。レースを頭から最後まで走らせない。
5. ログを詳しく残す: 走らせた回ごとに target\team-boss-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、台本の指示、ログ、CSV（指示ごとの: 出した tick、受けた tick、効いた tick、断った理由。車ごとの周のタイム、速さの段、ピットの周、タイヤ、燃料）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、計算の速さや画面の速さを測らない（数字が使えなくなる）。同じ確認を 2 回走らせない。
8. ゲートは緩めない: レースのダイジェスト（race_digest、製品プリセット 7 種、SIMAPP の S1〜S4）の一致と、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. チーム: 1 つだけ選ぶ。GT3 と Road は 1 台 1 チーム（RaceRoster.h の Teams、車の番号に付いたまま）、F1（Formula）は 2 台で 1 チーム（FormulaRoster.h の `Slot/2`）。混走では、どちらのクラスのチームも選べる。予選が on でも、チームは車の番号（ドライバー）に付いているので、グリッドの位置が変わってもチームは変わらない（予選の契約 第2版 `fa7b891`）。最初の既定のチームは 1 番の車のチーム。一度選んだら覚える。
2. 速さの指示: 攻める（Push）・普通（Normal）・温存（Save）の 3 段と、チームに任せる（Auto）。強さは今の作戦係と同じ偏り（`PACE_BIAS_PUSH` 0.10、`PACE_BIAS_SAVE` -0.10）で、新しい段や大きい偏りは足さない（モードの人だけが強いチームにしない）。Auto のときは今の作戦係がそのまま決める。指示した段は、取り消すか Auto に戻すまで続く。攻めればタイヤと燃料の減りが速くなるのは、今の物理の結果としてだけ起きる（足し算で罰を作らない）。
3. ピットの指示: 「この周で入る（Box）」「まだ入らない（Stay out。出した Box の取り消しと、作戦係のこの周の呼び出しを止める）」「次のタイヤ（作戦が on のときだけ。strategy_tyres.rs の allowed で許されるものを Q で順に替える）」。今の決まりは変えない: 義務のピットの窓（`PitCallPolicy`）、最後の周、2 種類のタイヤの決まり、雨のタイヤ、3 回までの追加のピット（`begin_extra_cycle`）、燃料の締め切り。窓の前の Box は窓の最初の周まで待つ（板に「Box at lap N」）。義務のピットを「まだ入らない」で窓の外へは延ばせない（窓の最後の周で今の決まりのとおり呼ばれる。板に「Must stop by lap N」）。作戦が off のとき（team_pit.rs の TeamPit）も、窓の中の周を Box と Stay out で動かす。off では速さの段がいま使われていないので、速さの指示も `set_pace_bias` で同じ強さに効かせる。第0段で、off の道に入れると off のダイジェストが変わる、または TeamPit の形に合わないと分かったら、off では「Team boss」の行を暗くして理由を 1 行（「Needs Race Strategy」）出す形にし、理由を Design Contract に書く。
4. 指示が効く時: 速さは、受けた次の tick から。ただし作戦係が Normal に固定する場面（`pace_mode_with_preference` の最後の引数: 全体の緑旗でない、走っていない、その区間の黄旗、コース復帰、リタイア、ピットの道、近くの車の安全、アウトラップの冷えたタイヤ）では、指示を持ったまま Normal で待ち、場面が終わってから効かせる（板に「Push (held: yellow)」など）。ピットは、呼んでよい場所（`at_call_gate`、`call_for_team_strategy` の条件）を今の周でまだ過ぎていなければその周の終わりに入り、過ぎていたら次の周に入る（板に「Box next lap」）。F1 の 2 台を同じ周に入れると待ちが起きうるが、止めない（本物と同じく代表の判断）。待ちの秒数は記録に残す。
5. 最新のときだけ指示を受ける: チーム代表モードでは、アプリのワーカーが表示より先へ進むのを、決まった秒数（既定 2.0 秒、`-SimAppTeamBossLead=0.5..10`）までにする。指示は、ワーカーが次に計算する tick から効く（キーから効き目まで最大でこの秒数 + 1 tick）。巻き戻して過去を見ているあいだ（表示が最新から 3 秒より前）は指示を受けず、板に「L: go live to give orders」。最新より先へは早送りできない（右キーの 10 秒は最新で止まる）。再生の速さ（上下キー）は今のまま使えるが、計算が追いつかないと待ちになる（第2段で 1 倍と 4 倍の待ちを測る）。一時停止のあいだもワーカーは秒数の上限で止まる。指示が無くても、この上限は結果を変えない（計算の順番が同じなので）。
6. キー（レースの再生のときだけ。試乗とガレージは今のまま）: W 一段攻める（Save → Normal → Push）、S 一段温存（Push → Normal → Save）、D チームに任せる（Auto）、E この周で入る・もう一度で取り消す（Stay out）、Q 次のタイヤを替える、F 自分の車を追う（F1 は押すたびに 2 台を替え、指示は追っている車に出る）。第0段で、これらが今の別の働きとぶつからないか、ほかの候補とあわせて確かめる。ヘルプ（H）にも並べる。
7. 画面: 左下にチームの小さな板。チーム名と色、車の番号と名前、順位（クラスの中）、前の車と後ろの車との差、タイヤの種類と周回数、燃料で走れる周回（作戦が on のとき）、今の速さの指示（PUSH / NORMAL / SAVE と、AUTO か ORDER）、ピットの状態（Box this lap / Box next lap / Box at lap N / Must stop by lap N / In pit / Stopped）、キーの案内 1 行。F1 は 2 台を 2 行で。順位表（タワー）でチームの行を強調する（色の帯を太く）。指示を出したとき、画面の下に 1 行の帯（例「ORDER  #12  PUSH」）を 2 秒。字の形と色は今の順位表と作戦の表示（RaceHud、作戦の tower の列）に合わせる。文字は英語。今の車の板（#92）やほかの表示と重ならない置き場所を第0段で決める。
8. 板に出すのは、ピットの壁から見えるものだけ: 自分のチームの車の計器（タイヤ、燃料、温度）と、公の計時（順位、差、周回、ピットに入ったか）。ほかのチームのタイヤの減り、燃料、作戦の計画は出さない（strategy.rs の冒頭と同じ決まり）。
9. on と off: 既定は off（今の製品と同じ）。構成の画面の RULES に「Team boss  [Off] / チーム名」の 1 行（左右でチームを替える。チームの数はクラスで変わる）。RaceSetup.json に `"team_boss": 0`（0 は off、1 から車の番号。無い古いファイルは off）。起動オプション `-SimAppTeamBoss=off|<車の番号>`（その回だけ上書き、保存しない）と `-SimAppTeamBossLead=`。今の自動の起動・試乗・ガレージ（構成の契約 7 章の「そのほか全部」）では、起動オプションで渡したときだけ on。
10. 無線と実況: 自分のチームの無線は、指示への返事をいつも流す（J で切れるのは今のまま）。返事は今ある行（`RadioPush`、`RadioSave`、`CastRadioBox` など、RaceAudio.h）を先に使い、足りない返事（「Copy, staying out」「Box next lap」など）は字幕だけにする（声を作るのは、時間の見込みが 10 分以内のときだけ。超えるなら先に聞く）。実況は、記録にある出来事だけを話す今の決まりのまま。新しく話すのは、代表の指示でピットに入ったときの 1 行だけ（最大）。
11. 指示の記録: 指示は `(tick, 車, 種類, 値)` の並びとしてレースの入力になる。レースのログに CSV で残し、途中から再開の保存（`ResumeInputs`、`checkpoint_schema.rs`）にも入れる（保存の時点までの記録と、受けて待っている指示）。台本の指示のファイル（`--team-orders <file.csv>`、列は tick または「lap,s」、car、kind、value）を drive_review と snapshot の例に足し、アプリ無しで同じ指示の場面を走らせる。同じ種・同じ指示の記録なら、毎回 1 ビットも同じレースになる。
12. レースの終わり: チェッカーのあと、今の結果の表の前か横に、チームの結果を 1 枚（順位、スタートからの上げ下げ、ピットの回数とタイヤ、出した指示の数、指示で入ったピットの数）。シリーズでは、選んだチームを最後のレースまで同じにし（途中で替えられない）、シリーズの表でチームの行を強調する。点の決まりは変えない。
13. ほかのチーム: ほかのチームの作戦係は今のまま。ほかのチームが代表の動きに反応するのは、今の公の計時を通してだけ（アンダーカットやカバーの判断が変わるのは自然な結果）。

## 言葉の意味
- 指示: 代表が出す 1 つの命令。速さの指示（Push / Normal / Save / Auto）、ピットの指示（Box / Stay out）、次のタイヤ（タイヤの番号）。
- 指示の記録: 指示を受けた tick と、効いた tick と、断った理由の並び。レースの入力の一部。
- 呼んでよい場所: `PitControl::at_call_gate` が真になる、コース上の決まった点の近く（`rules.call_s` から `CALL_GATE_M` の中）。
- 最新: 再生の `LiveEdgeSeconds`（ワーカーが記録に書いた最後の tick）。
- 作戦係: 作戦が on なら `TeamStrategyV2`、off なら `TeamPit` と `PitControl` の今の決め方。
- 製品プリセットのダイジェスト 7 種、S1〜S4: tools/check/run_checks.py と tools/check/digests.json のもの。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。製品の既定（ue/Config/*.ini、登録表の既定、RaceSetup の既定）でチーム代表モードを on にすること。
- モードが off のときのレースを変えること。製品プリセット 7 種と S1〜S4 のダイジェストは 1 ビットも変えない。
- 走りの判断と車の計算（crates/sim-driver、crates/sim-vehicle、sim-core の world.rs の走りの部分）を変えること。指示は、今の作戦係が使っている口（`set_pace_bias`、`call_for_team_strategy`、`begin_extra_cycle`、`called_compound`）だけから入れる。位置・速度・姿勢を書き換えない。順位やタイムを指示で直接動かさない（不変条件 1、2、7）。
- 作戦係が持っていない強さを代表に与えること（大きい偏り、決まりの外のピット、ほかのチームの見えない情報）。
- 新しい crate や外のライブラリを足すこと。
- ue\Content の今ある物を上書きすること（必要なら写しで作り、`py -I tools\worktree\content_lock.py take` の手順に従う）。
- 実在の人の名前、実在のチームやスポンサーの名前とロゴを新しく画面に出すこと（今の F1 のチーム名の表示はそのまま）。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが自分の変更の前から通らない。
- 準備 4（と第2段の前の調べ直し）で、まだ master に入っていない作業が、crates/sim-session/src/lib.rs、team_strategy_v2.rs、strategy_planner.rs、team_pit.rs、strategy_tyres.rs、race_setup.rs、checkpoint_schema.rs、crates/sim-race/src/pit.rs、strategy.rs、crates/sim-ffi/（lib.rs と include/sim_ffi.h）、ue/Source/RaceSpectator/ の SimWorker.*、SimRecording.h、RacePlayback.*、RaceControls.*、RaceSetup*.*（RaceSetupTable.inl を含む）、SimAppOptionTable.inl、RaceHud*.*、RaceAudio*.*、RaceSeriesDesk.*、SeriesStore.h を変えている。とくにセーフティカー（safety-car-*、#95）と天気と時刻（weather-time-*、#97）が走っていたら、第0段（何も変えない）まで進めて止まり、どちらを先にするか聞く。ドライバーの姿（driver-*、#99）は、第0段と第1段はそのまま進めてよいが、第2段（FFI とワーカー）は #99 の sim-ffi と SimWorker を変える段と同時にしない（どちらかが master に入ってから。ABI の番号もあとから入る方が次の番号にする）。コースの地面（course-ground-*、#102）とピットの人（pit-crew-*、#104）は変えるファイルが重ならないので、どの段も並べてよい。
- モードが off のとき、または on で指示が 1 つも無いときに、ダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 同じ種・同じ指示の記録で 2 回走らせたレースが 1 tick でも違う。途中から再開したレースが、続けて走らせたレースと 1 tick でも違う。
- 指示を効かせるために、sim-driver、sim-vehicle、world.rs の走りの部分を変えたくなった（変えずに止まる）。
- 攻めの指示で、接触やコースの外が、作戦係の攻めのときより明らかに増える（第1段の合格の値 T5 を外れる）。
- ワーカーの先読みの上限で、1 倍の再生で待ち（画面が止まる）が起きる。または 2 回直しても、4 倍の再生の待ちが合格の値に入らない。
- 選んだキーが、今の別の働きとぶつかる。
- 第0段〜第4段の終わり（KJ が「止まらずに最後まで」と言ったときは、ここでは止まらず、各段の報告を書いて次の段へ進む）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。セーフティカー #95、天気と時刻 #97、ドライバーの姿 #99、コースの地面 #102、ピットの人 #104 が master に入っているか、走っているかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE を動かしているほかのセッションがあるかも書く（速さを測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name team-boss -Branch team-boss-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin team-boss-prompt-2026-12-29` と `git checkout origin/team-boss-prompt-2026-12-29 -- docs/team-boss/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\team-boss-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\team-boss\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md の 1 章と 10 章、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 作戦: docs/phase-6c-strategy.md、docs/strategy/（STRATEGY-PROMPT.md と 2026-12-29 の契約と報告）。コードは crates/sim-race/src/strategy.rs（PaceMode、PublicCar、OwnReading、「ピットの壁から見えるもの」の決まり）、crates/sim-session/src/team_strategy_v2.rs（new、update の速さの段とピットの呼び出し、request、called_compound、StrategyCarStatus、StrategyEvent）、strategy_planner.rs（pace_mode_with_preference、Decision、Rules）、strategy_tyres.rs（allowed、rain）、team_pit.rs（TeamPit、decide、Stint）、lib.rs の PACE_BIAS_PUSH / PACE_BIAS_SAVE と PitWiring（2127 行と 2147 行あたり）と step。
3. ピット: crates/sim-race/src/pit.rs（PitControl、at_call_gate、call_for_team_strategy、begin_extra_cycle、advance_for_strategy、is_called、called_tick、PitCallPolicy の窓）、docs/gt3-pit-timing.md、docs/desktop-pit-formats.md。
4. 途中から再開: docs/snapshot/README.md、docs/snapshot/2026-12-28/DESIGN-CONTRACT.md、crates/sim-session/src/checkpoint_schema.rs と ResumeInputs、crates/sim-session/examples/snapshot.rs と drive_review.rs。
5. 構成と予選: docs/race-setup/2026-12-27/DESIGN-CONTRACT.md（1 章の表と「将来の項目は 1 行足す」、6 章の保存、7 章の起動の区分、8 章の FFI）、docs/qualifying/2026-12-29/（契約 第2版: 番号はドライバーに固定）、race_setup.rs（RaceSetup の末尾、Resolved）、ue/Source/RaceSpectator/RaceSetup.*、RaceSetupDesk.*、RaceSetupScreen.*、RaceSetupTable.inl、RaceSetupSelfTest.*。
6. FFI と UE の流れ: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION は 11、sim_race_create_from_setup_with_strategy、sim_race_strategy_status、sim_race_strategy_events、sim_race_set_player_input の先例）、include/sim_ffi.h。UE の SimWorker.*（FSimRaceInputs、Run、試乗の bPlayerDrive の実時間の進め方、SetPlayerInput の受け渡し）、SimRecording.h、RacePlayback.*（LiveEdgeSeconds、待ち、試乗の表示）、RaceControls.*（今のキーの割り当て、GoLive、SkipSeconds）、RaceStrategyAbi.h。
7. 画面: RaceHud.*、RaceHudDesk.*（順位表と作戦の列）、docs/hud/、車の板（#92、docs/hud/ の 2026-12-26 以降）、RaceRoster.h、FormulaRoster.h、カメラのディレクター（docs/director-v1.md、どこで「追う車」を決めているか）。
8. 無線と実況: RaceAudio.h（無線の行の一覧、RadioPush、RadioSave、CastRadioBox、どの車の無線を流すか）、RaceAudioSpeech*.cpp、docs/commentary/design-contract.md、design-contract-2.md、notes.md（声の作り方）。
9. シリーズ: RaceSeriesDesk.*、SeriesStore.h、構成の「Race mode」と「Series results」の行。

## 読む場所（2026-12-31 に origin/master `5cbd5b10` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む）
- 速さの段: `crates/sim-session/src/team_strategy_v2.rs` の `TeamStrategyV2::update`（367 行〜。`world.set_pace_bias` は 525 行）、`request`（544 行、`called_compound` は 147 行の項目で 484 行で入り 548 行で使う）、`new`（175 行）、`StrategyCarStatus`（10 行）、`StrategyEvent`（25 行）。値は `crates/sim-session/src/lib.rs` 251 行 `PACE_BIAS_PUSH`、253 行 `PACE_BIAS_SAVE`。ドライバー側の受け口は `crates/sim-core/src/world.rs` 1068 行 `World::set_pace_bias`（読むだけ）。
- 作戦が off のときの速さ: `crates/sim-session/src/lib.rs` 818 行 `struct StrategyWiring` と 831 行の `update`（`StrategyAi` の `mode` を変えるのは 862〜864 行）。
- ピットの配線: `crates/sim-session/src/lib.rs` 615 行 `struct PitWiring`、637 行 `impl PitWiring`（`update` 657 行。作戦 on の道 680 行と 772 行、TeamPit の道 691 行）。組み立ては `RaceSession::new_from_resolved`（1700 行）の中で、`PitWiring::new` 2127 行、`strategy_v2` を付ける 2128 行、`TeamPit::new` 2147 行、枠 `plan.box_index` 2116 行。tick は `RaceSession::step`（2292 行）。
- ピットの呼び出し: `crates/sim-race/src/pit.rs` 222 行 `PitControl`、185 行 `PitCallPolicy`、341 行 `at_call_gate`、348 行 `advance_for_strategy`、367 行 `call_for_team_strategy`、386 行 `begin_extra_cycle`、902 行 `is_called`、922 行 `called_tick`。
- 作戦が off の窓の判断: `crates/sim-session/src/team_pit.rs` 51 行 `decide`、106 行 `Stint`、159 行 `TeamPit`。
- 見てよいもの: `crates/sim-race/src/strategy.rs` 14 行 `PaceMode`、34 行 `PublicCar`、47 行 `OwnReading`。`strategy_planner.rs` 33 行 `Rules`、109 行 `Decision`、1037 行 `pace_mode_with_preference`。`strategy_tyres.rs` 26 行 `allowed`、35 行 `rain`。
- 構成と保存: `crates/sim-session/src/race_setup.rs` 84 行 `RaceSetup`、205 行 `Resolved`、616 行 `resolve`。途中から再開の入力は `crates/sim-session/src/checkpoint/inputs.rs` 7 行 `ResumeInputs`、項目の表は `crates/sim-session/src/checkpoint_schema.rs`。例は `crates/sim-session/examples/snapshot.rs` と `drive_review.rs`。
- FFI: `crates/sim-ffi/src/lib.rs` 777 行 `SIM_FFI_ABI_VERSION`（今は 11）、1354 行 `sim_race_set_player_input`（先例）、2638 行 `sim_race_create_from_setup_with_strategy`、2734 行 `sim_race_strategy_status`、2793 行 `sim_race_strategy_events`。
- ワーカーと再生（`ue/Source/RaceSpectator/`）: `SimWorker.h` 48 行 `FSimRaceInputs`。`SimWorker.cpp` 40 行 `SetPlayerInput`、458 行 `FSimWorker::Run`（試乗の道 `bPlayerDrive` は 506 行と 535 行）。`RacePlayback.cpp` 205 行 `LiveEdgeSeconds`。`RaceControls.cpp` 144 行 `SkipSeconds`、150 行 `GoLive`、222 行 `BindKeys`（試乗の E・Q 253〜254 行、ガレージ 273〜275 行、レースの再生 286〜326 行）。
- 画面・カメラ・無線: 順位表は `RaceHudDesk.h` 25 行 `FillTower` と 27 行 `PlaceClasses`。追う車は `RaceDirectorDesk.cpp` 611 行 `KeyDigit` と `RaceDirectorDesk.h` 50 行 `FocusCar`（`RaceDirector.h` 128 行にも `FocusCar`）。チーム名は `RaceRoster.h` 185 行 `Teams[]`、`FormulaRoster.h` 24 行 `Teams[]`。無線の行は `RaceAudio.h` 184〜213 行、どの車の無線を流すかは `RaceAudioSpeechRace.cpp` 245 行 `TakeRadioInserts`（`BroadcastMask`、Push / Save は 267〜268 行、Box は 262 行）と 281 行 `DispatchRadioInsert`、作戦の声は 335 行 `DispatchStrategyV2`。構成の行は `RaceSetupTable.inl` 51〜55 行（RULES の行）。シリーズは `SeriesStore.h` 21 行 `namespace RaceSeries`（71 行 `FRace`、73 行 `FStore`）。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。点検を別のモデルに頼めない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。

## 第0段: 調べて、Design Contract を書く（コードは変えない）
1. docs/team-boss/YYYY-MM-DD/00-inventory.md に、準備 4 の結果と、次を書く（ファイルと行の番号を付ける）。
   - 速さの段: 作戦が on のとき、作戦係がいつ（毎 tick か、周ごとか）、どの条件で段を決め、`set_pace_bias` を呼ぶか。代表の指示を「作戦係の判断の代わり」に入れる 1 か所はどこか。Normal に固定する場面の一覧。作戦が off のとき、速さの段が使われているか（lib.rs 862 行あたり（`StrategyWiring::update`）の StrategyAi の `mode` が生きているか）。
   - ピットの呼び出し: 呼んでよい場所（at_call_gate）が 1 周のどこにあり、ピットの入口まで何メートル・何秒か。代表の Box を `call_for_team_strategy` で入れる時、窓の外・最後の周・2 回目からの道。Stay out で、作戦係のこの周の呼び出しを止める方法（呼んだあとに取り消せるか、呼ぶ前に止めるだけか）。作戦が off の TeamPit で同じことができるか。次のタイヤを `called_compound` に入れる時の決まり（allowed、2 種類の決まり、雨）。F1 の 2 台を同じ周に入れたときの枠と待ち。
   - 走りの計算と再生: ワーカーが表示よりどれだけ先に進むか（クラスごとに 1 回、1 tick の時間と、レース全体を計算し終わる時間を測る。各 1 分以内）。試乗の実時間の道の作り方。先読みを決まった秒数までにする方法（ワーカーが表示の tick を読む道。今は描く側から何も戻らない）。巻き戻し・早送り・速さの変更・一時停止・L が、上限とどう付き合うか。
   - 指示の記録: どこに置けば決定性と途中から再開が保てるか（session の入力として持ち、各 tick の頭で効かせる）。保存の項目の表（checkpoint_schema）への足し方。
   - キー: W・S・D・E・Q・F と、ほかの候補が、レースの再生・メニュー・設定・ヘルプ・試乗・ガレージで何に使われているか。
   - 画面: チームの板を置ける場所（今の順位表、車の板 #92、作戦の表示、ヘルプ、字幕、PiP と重ならない所）。順位表でチームの行を強調する方法。自分の車を追うカメラ（数字のキーの車の選択、ディレクター）をどう使うか。
   - 無線: どの車の無線を流しているか（追っている車だけか）。自分のチームの返事をいつも流す方法。今ある行で足りる返事と、足りない返事。
   - シリーズ: シリーズの保存（SeriesStore）にチームを持たせる方法と、表の強調。
2. docs/team-boss/YYYY-MM-DD/DESIGN-CONTRACT.md を書く。決めること（「既定の値」を土台に、調べた結果で直す。直したら理由を書く）:
   - Rust の形の案: `crates/sim-session/src/team_boss.rs`。`TeamOrder { car, kind, value }`、`OrderLog`（受けた tick、効いた tick、断った理由）、`TeamBoss`（受け持つ車、車ごとの今の指示と待っている指示、`apply(world, pit, strategy, tick)`）。session に `submit_order(order) -> OrderReceipt`（受けた / 待つ / 断る、理由）と `order_status(car)`（板に出す今の状態）を足す。作戦係の中では、代表の車の速さの段とピットの呼び出しだけを、代表の指示があるときにその値で置き換える（Auto なら今のまま）。モードが off、または指示が 1 つも無いときは、今の道を 1 文字も変えずに通す（`if` で分けた外は触らない）。
   - 決定性: 指示は tick の頭で効かせる。同じ種・同じ指示の記録で毎回同じ。ワーカーの先読みの上限は結果に入らない（いつ計算したかでなく、どの tick に入れたかだけが入る）。
   - FFI の案: 足すだけ。例 `sim_race_team_boss_enable(race, team_cars*, n)`、`sim_race_team_order(race, const SimTeamOrder*, SimTeamOrderReceipt* out)`、`sim_race_team_boss_status(race, SimTeamBossStatus* out, cap, *written)`、`sim_race_team_orders(race, from, out, cap, *written)`（記録を読む）。ABI は 12 に上げる（ほかの作業が先に上げていればその次）。
   - ワーカー: チーム代表モードのとき、ワーカーは記録の tick が「表示の tick + 上限」に届いたら待つ（表示の tick は原子変数で描く側から渡す。これは時刻の情報で、結果には入らない）。指示は試乗の入力と同じく、鍵で守った列で渡し、ワーカーが次の tick の前に取り出して `sim_race_team_order` で入れる。受けた tick と結果を記録（SimRecording）に書き、画面はそれを読む。
   - 合格の値（測る前に書いておく値）:
     - T1 off で製品ダイジェスト 7 種と S1〜S4 が同じ。
     - T2 on で指示が 1 つも無いとき、ダイジェストが off と同じ（先読みの上限と記録の道が結果を変えない）。
     - T3 同じ種・同じ指示の記録で 2 回走らせて同じ。途中から再開（指示のあとで保存し、復元して続ける）が、続けて走らせたものと同じ。
     - T4 Box の指示: 呼んでよい場所より前に出した Box は、その周の終わりに入る（台本の場面で、窓の中の 3 つの周 × 3 つの種で 9 回中 9 回）。過ぎてから出した Box は次の周に入る。窓の前の Box は窓の最初の周に入る。Stay out は作戦係の呼び出しを止める（義務のピットは窓の最後の周に入る）。次のタイヤは、許されるものだけが付く。
     - T5 速さの指示: Push で、その車の周のタイムが作戦係の Push と同じ向き・同じくらい変わる（同じ場面で Normal との差の比が 0.7〜1.3）。Save で遅くなり、タイヤの減りが減る。黄旗などの場面では Normal で待つ。Push を 3 周続けたときの接触（1 kN 以上の始まり）とコースの外が、作戦係の Push と同じ場面の 1.5 倍以内（3 つの種）。
     - T6 キーから効き目まで: 速さは上限の秒数 + 1 tick 以内に記録に出る。
     - T7 再生の待ち: 上限 2 秒で、1 倍の再生で待ち 0 回、4 倍の再生で 1 分あたりの待ちのフレームが 5% 以下（GT3・F1・Road の各 1 回、各 2 分）。
     - T8 板の中身が、記録の状態（StrategyCarStatus と代表の状態）と毎フレーム同じ。
   - ほかの作業との分け方: セーフティカー #95 が入ったとき（ピットの扱い、速さの固定）、天気と時刻 #97 が入ったとき（途中で雨になったときのタイヤ）に、代表の指示がどの関数で受け取れるかを 1 行ずつ書く（作らない）。
3. ここで止まり、KJ に 00-inventory.md と DESIGN-CONTRACT.md の要点を報告する（決めたこと、既定の値で変えたもの、ほかの作業とぶつかるファイル、各段の時間の見込み）。KJ が「進めて」と言ったら第1段へ。KJ が「止まらずに最後まで」と言っていたら、止まる条件に当たらない限り、報告を書いて第1段へ進む。

## 第1段: Rust の指示の記録と効き方（スイッチの裏。off は今とビット一致）
1. team_boss.rs と、session への足し算と、race_setup の `team_boss` の項目（構造体の末尾に 1 項目。既定 0 = off）を作る。作戦が on のときと off のとき（既定の値 3 の結論どおり）の両方の道。
2. 台本の指示のファイル（既定の値 11）を drive_review と snapshot の例で読めるようにする。
3. 試験（sim-session に、名前に team_boss を含める。各 1 分以内）: off の Resolved と最初の数百 tick が今と同じ、on で指示が無ければ同じ、同じ指示の記録で 2 回同じ、Box が呼んでよい場所の前ならその周・後なら次の周、窓の前の Box が窓の最初の周、Stay out で作戦係の呼び出しが止まり義務のピットは窓の最後の周、許されないタイヤは断る、Push と Save で `set_pace_bias` の値が作戦係と同じ、黄旗などで Normal に待つ、Auto で作戦係に戻る、F1 の 2 台の指示が別々に効く、途中から再開で指示の記録と待っている指示が戻る。
4. 測る（記録を残す。各 10 分以内。超えそうなら先に聞く）: T3、T4、T5 を、保存と復元で窓の少し前から始める短い場面で。GT3 と F1 と Road で各 1 つの種から始め、T4 と T5 の 3 つの種はクラスごとに 10 分に入る分だけ（入らなければ種を減らすか聞く）。
5. 製品ダイジェスト 7 種を 1 回（off で同じこと）と、on で指示が無い製品プリセット 1 つ（T2）。
6. docs/team-boss/YYYY-MM-DD/01-stage1-report.md に書き、止まる（「止まらずに最後まで」なら第2段へ）。

## 第2段: FFI、ワーカー、構成
1. 第2段の前に、準備 4 をもう一度（とくに #99 の sim-ffi と SimWorker の段、#95、#97）。ぶつかるなら止まって聞く。
2. FFI の関数と、ヘッダの作り直し（`cargo test --release -p sim-ffi --test header`）と、足した関数の試験。
3. ワーカー: 先読みの上限、指示の受け渡し、記録への書き込み（受けた tick、効いた tick、断った理由、代表の状態）。モードが off のときは今の道（できるだけ速く進む）を 1 文字も変えない。
4. 構成: RaceSetupTable.inl に 1 行（クラスを替えたらチームの候補も替わる。作戦が off で受けられないなら暗くし理由を 1 行）、RaceSetup の保存と読み込み（`team_boss`、古いファイルは off）、`-SimAppTeamBoss=` と `-SimAppTeamBossLead=`（SimAppOptionTable.inl と docs/simapp-options.md に 1 行ずつ）、RaceSetupSelfTest に on と off の往復を足す。
5. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。on の起動を 1 回（GT3、1 つの種、最初の 3 分。台本でなく、決まった時刻に指示を出す QA のスイッチを使ってよい）で、記録の指示と Rust の台本で同じ指示を出したレースが同じこと、T6 と T7（1 倍と 4 倍）。off の起動で SIMAPP のダイジェスト（S1）が同じこと。F1 と Road の T7 は各 2 分。
6. 02-stage2-report.md に書き、止まる（「止まらずに最後まで」なら第3段へ）。

## 第3段: キー、画面、無線、終わりの結果
1. キー（既定の値 6）、チームの板（既定の値 7、8）、順位表の強調、指示の帯、F で自分の車を追うカメラ、ヘルプの行。巻き戻しているあいだは指示を受けず、板に案内を出す。
2. 無線と実況（既定の値 10）。足りない返事は字幕だけ。声を作るなら、時間の見込みを先に書く（10 分を超えるなら聞く）。
3. レースの終わりのチームの結果（既定の値 12）。
4. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。on の起動を 1 回（GT3 と F1、各 3 分）で、キーを全部 1 回ずつ押し、板の中身と記録が同じこと（T8）、キーがほかの働きとぶつからないこと、巻き戻しのあいだに指示を受けないこと。画像は板、強調した順位表、指示の帯、チームの結果（GT3 と F1）の縮小版。off の起動で S1 が同じこと。
5. 03-stage3-report.md に書き、止まる（「止まらずに最後まで」なら第4段へ）。

## 第4段: シリーズ、まとめと master の前の確認
1. シリーズ: チームをシリーズの保存に持たせ、途中で替えられないようにし、シリーズの表でチームの行を強調する。点の決まりは変えない。シリーズの短い確認（1 周のレースを 2 つ。10 分以内）。
2. 変えた入力に関わる検査だけ（`run_checks.py --level merge --changed`）。モードが off のときの製品ダイジェスト 7 種が同じこと（第1段のあとで sim-session を変えていれば、もう一度）。
3. Shipping のビルドと、on の起動を 1 回（3 分）。
4. HANDOFF.md と docs/team-boss/YYYY-MM-DD/REPORT.md に、段ごとの結果、既定の値（KJ が変えたものはその言葉と日付）、スイッチ、数、やめたこととその理由、あとで使う所（セーフティカー、天気の変化、チームの指示「順位を守れ」など）を書く。
5. 製品の既定で on にするか、先読みの秒数を何秒にするかは KJ が決める。このプロンプトでは既定を off のままにする。止まって報告する。

## 報告の書き方（どの段も）
- 最初の 1 行に、その段で分かったこと・できたことと、KJ にしてほしいこと。
- 数の表（前→後、合格の値、合否）。指示から効き目までの時間、再生の待ち。
- 走らせた確認と時間、走らせなかった確認と理由。UE の起動とビルドの回数と時間。
- 気づいたが直していないこと（ほかの作業の範囲のもの）。

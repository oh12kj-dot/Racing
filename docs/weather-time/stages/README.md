# 段ごとに読む（WEATHER-TIME-PROMPT.md のプロンプト、2026-12-30）

このフォルダは docs/weather-time/WEATHER-TIME-PROMPT.md の「プロンプト」の節を段ごとのファイルに分けたものです。文は 1 文字も変えていません（manifest.json の順につなぐと元の節に戻る）。全部を一度に読むと返事のたびにそれを読み直すことになるので、決まりと今の段だけを読みます。ファイルは作業フォルダのブランチには無いので、`git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/<ファイル名>` で読みます。

1. 00-shared.md（全部の段の決まり: 進め方、検証の決まり、既定の値、絶対にしないこと、止まる条件、報告の書き方など）を最初に読み、どの段でも守る: `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/00-shared.md`
2. 01-start.md（準備と最初に読むもの）は、始めるときに 1 回だけ読む: `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/01-start.md`
3. 段のファイルは、今の段のものだけを読む:
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-00.md` : 第0段: 棚卸しと、今の速さの差の数（何も変えない）
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-01.md` : 第1段: 設計（Design Contract）
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-02.md` : 第2段: レースの計算（スイッチの後ろ）
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-03.md` : 第3段: タイヤとピット
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-04.md` : 第4段: 設定と受け渡し
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-05.md` : 第5段: 画面 その1（時刻、夜、ライト）
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-06.md` : 第6段: 画面 その2（雨の変わり目、音）
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-07.md` : 第7段: 順位表・帯の表示と実況
   - `git show origin/weather-time-prompt-2026-12-26:docs/weather-time/stages/stage-08.md` : 第8段: 全体の確認
   各段のファイルの先頭に、全段の目次（段の見出し）がある。後の段とぶつかる作り方をしないよう、今の段の作業を決める前に目次で後の段を確かめ、要るときはその段のファイルを読む。
4. 進み具合: 作業フォルダ（準備で作るもの）の target\stage-progress\weather-time.md に、段を 1 つ終えるたびに書き直す（今の段、終わった段と報告の場所、作業フォルダとブランチ、次にすること、測った値の要点。30 行まで）。書いたら次の段のファイルを読む。前の段のファイルは読み直さない（一節が要るときは、その節だけ。例: 第2段の「準備 4 をもう一度」は 01-start.md のその項だけ）。
5. 会話が要約されたあとや、新しい会話で続けるときは、この README、00-shared.md、進み具合、今の段のファイルの 4 つを読んで続ける。
6. 「止まらずに最後まで」と言われていたら、元のプロンプトのとおり、止まる条件に当たらない限り最後の段の報告まで続ける。

# 段ごとに読む（MECH-TROUBLE-PROMPT.md のプロンプト、2026-12-30）

このフォルダは docs/mech-trouble/MECH-TROUBLE-PROMPT.md の「プロンプト」の節を段ごとのファイルに分けたものです。文は 1 文字も変えていません（manifest.json の順につなぐと元の節に戻る）。全部を一度に読むと返事のたびにそれを読み直すことになるので、決まりと今の段だけを読みます。ファイルは作業フォルダのブランチには無いので、`git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/<ファイル名>` で読みます。

1. 00-shared.md（全部の段の決まり: 進め方、検証の決まり、既定の値、絶対にしないこと、止まる条件、報告の書き方など）を最初に読み、どの段でも守る: `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/00-shared.md`
2. 01-start.md（準備と最初に読むもの）は、始めるときに 1 回だけ読む: `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/01-start.md`
3. 段のファイルは、今の段のものだけを読む:
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-00.md` : 第0段: 棚卸しと、負荷の量（何も変えない）
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-01.md` : 第1段: 設計と独立した点検
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-02.md` : 第2段: 見積もりだけ（走りには効かせない）
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-03.md` : 第3段: 効き目とチームの対応
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-04.md` : 第4段: FFI と画面と音
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-05.md` : 第5段: 実況と字幕
   - `git show origin/mech-trouble-prompt-2026-12-29:docs/mech-trouble/stages/stage-06.md` : 第6段: まとめ
   各段のファイルの先頭に、全段の目次（段の見出し）がある。後の段とぶつかる作り方をしないよう、今の段の作業を決める前に目次で後の段を確かめ、要るときはその段のファイルを読む。
4. 進み具合: 作業フォルダ（準備で作るもの）の target\stage-progress\mech-trouble.md に、段を 1 つ終えるたびに書き直す（今の段、終わった段と報告の場所、作業フォルダとブランチ、次にすること、測った値の要点。30 行まで）。書いたら次の段のファイルを読む。前の段のファイルは読み直さない（一節が要るときは、その節だけ。例: 第2段の「準備 4 をもう一度」は 01-start.md のその項だけ）。
5. 会話が要約されたあとや、新しい会話で続けるときは、この README、00-shared.md、進み具合、今の段のファイルの 4 つを読んで続ける。
6. 「止まらずに最後まで」と言われていたら、元のプロンプトのとおり、止まる条件に当たらない限り最後の段の報告まで続ける。

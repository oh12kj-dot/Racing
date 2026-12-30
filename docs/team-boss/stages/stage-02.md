<!-- toc:begin -->
全段の目次（▶ が今の段。後の段とぶつかる作り方をしないため。後の段の中身が要るときは、その段のファイルを読む。止まるかどうかは 00-shared.md の決まりのとおり）
- 第0段: 調べて、Design Contract を書く（コードは変えない）
- 第1段: Rust の指示の記録と効き方（スイッチの裏。off は今とビット一致）
- ▶ 第2段: FFI、ワーカー、構成
- 第3段: キー、画面、無線、終わりの結果
- 第4段: シリーズ、まとめと master の前の確認
<!-- toc:end -->

## 第2段: FFI、ワーカー、構成
1. 第2段の前に、準備 4 をもう一度（とくに #99 の sim-ffi と SimWorker の段、#95、#97）。ぶつかるなら止まって聞く。
2. FFI の関数と、ヘッダの作り直し（`cargo test --release -p sim-ffi --test header`）と、足した関数の試験。
3. ワーカー: 先読みの上限、指示の受け渡し、記録への書き込み（受けた tick、効いた tick、断った理由、代表の状態）。モードが off のときは今の道（できるだけ速く進む）を 1 文字も変えない。
4. 構成: RaceSetupTable.inl に 1 行（クラスを替えたらチームの候補も替わる。作戦が off で受けられないなら暗くし理由を 1 行）、RaceSetup の保存と読み込み（`team_boss`、古いファイルは off）、`-SimAppTeamBoss=` と `-SimAppTeamBossLead=`（SimAppOptionTable.inl と docs/simapp-options.md に 1 行ずつ）、RaceSetupSelfTest に on と off の往復を足す。
5. 確かめる: UE のビルドと `run_checks.py --level quick --changed`。on の起動を 1 回（GT3、1 つの種、最初の 3 分。台本でなく、決まった時刻に指示を出す QA のスイッチを使ってよい）で、記録の指示と Rust の台本で同じ指示を出したレースが同じこと、T6 と T7（1 倍と 4 倍）。off の起動で SIMAPP のダイジェスト（S1）が同じこと。F1 と Road の T7 は各 2 分。
6. 02-stage2-report.md に書き、止まる（「止まらずに最後まで」なら第3段へ）。


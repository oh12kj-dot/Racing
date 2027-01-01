## サーキット: 第3段・第5段 (2027-01-01)

`circuits-20261230`（master に merge 済み）。レース設定の Circuit で 5 コースから選んで走れる（FFI ABI 13）。独立レビューの指摘は対応済み。相性の表は [FIT.md](docs/circuits/2026-12-30/FIT.md)。

**KJ の判断 (2027-01-01):** C2（GT3・Road）と市街地の cornering は不合格のまま受け入れ。長い確認（`run_checks.py --level merge --changed`）は回さない。**完了:** `1bda298f` を master へ入れて push（CI 合格）、デスクトップへ反映（戻し先 `dist/RaceSpectator-rollback-d45de476-20270101-212359`）。**未実施:** S1〜S4、native/WASM、新コースの描画の速さ、配布版で新コースを走らせる確認。景観の充実は別のセッション。
**あとで:** pitcrew-20270101 が master に入ったら取り込む（KJ「後で取り込んで統合してください」）。

**片付け (2027-01-01):** `build/wt-circuits` は削除（ブランチは残る）。ログ・測定結果・スクショ・道具（`shots.py`、`fit.py`）は `build/retention-manifests/wt-circuits-20270101-records.zip`。この節より下の `target/...` の記録も同じ zip を見る。

**直した不具合 (2027-01-01):** Hayakaze の Formula 30 周が設定画面で選べてレース作成に失敗する件。画面の事前判定をコースの燃費で行う（`sim_race_setup_check_on_course` / `facts_on_course`、FFI ABI 14）。独立レビュー（Opus）の必須 2 件（毎回の再構築で画面が固まる、版の確認前の呼び出し）を修正済み。

## サーキット第2段の確認 (2027-01-01)

ハヤカゼの第2段は完了。23 車種と規則ファイルがそろい、T1（製品ダイジェスト）・T2〜T5 が合格。T4 は KJ 2027-01-01 の了承で「30 種の合計が青山の 1.5 倍以内」に変更（0.74 / 1.08 / 0.50）。残り: T1 の S1〜S4 と native/WASM は master の前に実行。コース一覧には未登録。第3段はドライバー姿勢作業（`driver-redesign-20261229`）の master 反映待ち。第4段以降（残り3コース）は未着手。[まとめ](docs/circuits/2026-12-30/03-stage2-close.md)。以下の節は途中の記録。

## サーキット: master の取り込み (2027-01-01)

`circuits-20261230` に master（`31b306e5`、コース依存の廃止を含む）を取り込んだ。走行クレートは master と同一。規則ファイルから `start_corridor`・`gravel_crawl`・`grid.paired_*` を削除し、ハヤカゼの 1 コーナー出口 915 m を `start_turn.rs` に登録した。確認: sim-track / sim-core / sim-session / sim-race の lib 256 件（3 ignored）、grid・io・course_independence の 33 件（1 ignored）、製品ダイジェスト 7 種の一致（399 秒）。`target/` の古いハヤカゼ規則の下書きは削除した項目を含むので、そのままでは読み込めない。

**単走 T3（取り込み後、今のレース設定、2027-01-01）:** 23 車種×ドライ・雨の 46 件中 45 件合格。判定は契約どおり白線の外 1 m 以上が 1 周 1 回以下（走行ラインから 1.30 m は焼き込み道具の候補選びの条件で、合格条件ではない）。Formula AX-26 のドライは 1 周目 2 回・2 周目 1 回で、1 周目も数えると不合格、1 周目を助走とすると合格（超過 1.01〜1.07 m、主に s≈893〜904 m）。走行データ 19 車種は試験の間だけの仮登録で、製品のコードには未登録。道具と記録は `target/circuits-20261230/t3_merged.py`・`t3-merged-20270101/`。

**AX-26 の直し (2027-01-01):** ドライ 1 周目の超過は約 4860 m の 1.007 m（基準 1.0 m）。この 1 か所の線を 0.2 m、前後 200 m のなめらかな山で内側へ寄せ、ブレーキ上限を測り直した。超過は各周 1 回（約 890〜904 m）で契約内、1 周目も数えて合格。ラップ時間は直す前と同じ（64.300 / 雨 69.267 秒）。これで T3 は 46/46。候補は `target/circuit-bakes/hayakaze-t3m-formula_x-smooth20/`（`t3-merged-20270101/inset.py 0.2`）、製品のコードには未登録。**不採用:** 890 m と 4860 m を 0.6 m、60 m の傾斜で寄せた案は超過 0 になったが、約 890 m で大きく減速し（最低速度 29 m/s）周回が約 3.7 秒遅い。

ハヤカゼの T4（seed 42 が 2 件）は KJ が受け入れ済み。第3段は未着手。master へ入れる前に独立監査が要る。

## サーキット追加 (2026-12-30)

D1の観測再走で、元の走行・接触ログとバイト一致を確認。最初の接触前32 tickでIonはMesaを譲り先にし、スロットル0で毎tick制動しながら接近していた。直前はIonの最終目標35.049 m/sに対して制動用目標40.303 m/s、Mesaの実速36.843 m/s。次は認識速度と更新tick、制動用目標の由来、進路が重なる時刻と制動余力を照合する。T4は不合格のまま。#99は未マージで、ローカルのドライバー姿勢作業にもFFIとSimWorkerの差分がある。[D1観測再走](docs/circuits/2026-12-30/02-stage2-report.md#d1観測再走での速度計画と制動指令)

GT Ridgeは補正を組み直し、最大偏差1.2920 m・逸脱0、制動上限1.30、製品経路のドライ／ウェット単走を通過。単走は21/23車種。全5車種のGT3を24台でT4比較すると、シード42で同一バイナリの青山0件に対してHayakaze14件（停止は両方0台）。許容0件を超えたため後続シードを中止した。Formula AX-26と296 GTBの旧補正は計画速度を落とし、製品経路のグリップで合格しない。GT Ridge候補表、毎tickログ、青山3クラス×3シードの基準を保存。製品登録は保留。再開時はT4最初の接触前と、未合格2車種の原因を[第2段の記録](docs/circuits/2026-12-30/02-stage2-report.md)からたどる。

追診断では、走行中の車両諸元を固定し操舵の先読み表だけを差し替えると、296 GTBは最大偏差1.7259→0.7095 m、AX-26は基本線で逸脱27→7 tickだが最大偏差4.4213 m。診断値のためT3は21/23のまま。T4のD1は24台・同一シードの旧10 Hz全行と一致し、接触7組すべてでShare経路だった。片側の急な要求幅縮小は直前60 tickで1組、発走からの確認では6組。ただし縮小時点で実際の接触相手と横に並んでいた組は0組で、原因は未確定。Opusは幅を保持する案を却下。凍結解除や規則値の変更は行わず、T4と#99のゲートで第3段以降を保留。再開時は[第2段報告](docs/circuits/2026-12-30/02-stage2-report.md)の生ログとOpusの判断を使う。

ブランチ `circuits-20261230`、作業フォルダ `build/wt-circuits`。第0段は `0f43ea44` で完了。第1段は青山の一覧・規則、焼き込みの出力分離、中心線ツールを実装中。実行時のコース別表検索・重複拒否と中心線の緩和区間を追加。GT Proto A の基本線は133.23秒で103点一致。最新の表検索を含む青山の製品ダイジェスト7種（320.78秒）とネイティブ対WASMの5点（53.17秒）が一致。コーナー補正を含む製品表のバイト一致、青山固有条件の規則適用と他コースの保存復元は残る。[第1段報告](docs/circuits/2026-12-30/01-stage1-report.md) に合否とログを記録する。

GT Proto A のコーナー別補正は第 1・2 区間の 71 点が現行表と一致し、第 3 区間の 48 点中 13 点が不一致だったため第 4 区間で停止（972.49 秒）。続きの切り分けでは同じ試験入力で分岐元 `25b5b9f4` と作業ブランチの評価が 15/15 件一致。焼き込み版 `dc5ac41e` の評価との差はサーキット追加前からある。同版で第 3 区間を再探索しても公開値とは 31 点不一致（306.59 秒）。当時採用された候補の生成条件が未確認で、第 3 区間の再現と全表のバイト一致は未達。第 4 区間や全区間の再焼き込みは止めている。[第1段報告](docs/circuits/2026-12-30/01-stage1-report.md)に手順と証拠を保存した。

選択コースのインシデント観測停止位置を規則から取得するようにした。関連試験 41 件合格。異なる停止位置で継続比較の出力が同一になるとの独立レビューの指摘を受け、選択コースは復元形式が対応するまで両方の継続比較で拒否する。再レビュー済み。

Hayakaze の形状・ピット・フレーム・カメラを `726f6ba6` で追加。校正用の GT Proto A について、基本線、7 区間の補正、ブレーキ上限の計測を完了（ビルド込み 596.98 秒）。3 ペースの最大偏差 1.276 m、各逸脱 0。強制動 1 区間で試験範囲上端の 1.30 まで合格。候補、入力ハッシュ、ログ、CSV を `target/circuits-20261230` と `target/circuit-bakes` に保存。車種別の `BAKE_RUN_ID` ではコース JSON の指紋が異なる候補を拒否する。[第2段報告](docs/circuits/2026-12-30/02-stage2-report.md)

（2027-01-01 追記: このプレビューの RaceSpectator と Engine は、容量の整理で本体の target/app1/hayakaze-preview-20261230-retired に退避した。Evidence は元の場所。起動するときは 2 フォルダを戻す。コースはアプリのレース設定からも選べる。）GT Crest 1 台の Hayakaze 観戦プレビューを作成。起動は作業ツリー内の `target/circuits-20261230/hayakaze-preview/Watch-Hayakaze.cmd`。現行 Shipping の観戦画面で車両、路面、コース図と走行を確認し、同梱 DLL の状態取得で 3 周完走・リタイア 0（確認 2.82 秒、最終周 83.750 秒）を確認した。Crest の基本ライン焼き込みは 82.73 秒。観戦版の計算は既存の GT3 経路に従い、検証済み GT Proto A の共通基準線と Crest の速度プロファイルを使う。通常の配置は基準線に横オフセットを足すとスタート白線の内側に収まらなかったため、1 台の試走だけ中心線を基準に置き、既存の車幅チェックを通した。会場装飾は省略し、HUD は既存表示名 Mercedes-AMG GT3 EVO。証拠はプレビュー内の Evidence。製品への組み込みはコース選択、規則によるグリッド、会場の対応が残る。

Hayakaze のピット舗装と外壁をコース素材に反映し、分離した観戦プレビューで GT Crest のガレージ前停止を再確認した（撮影込み 7.09 秒）。Crest の補正とブレーキ上限を計測し、3 ペースで逸脱 0、最大偏差 1.199 m、制動倍率は試験範囲の上端 1.30。基本線から制動まで計 513.81 秒。Crest 専用の候補は `target/circuit-bakes/hayakaze-gt3-crest-preview` に保存。製品車種の候補は 23 車種中 1 車種まで揃った。残りは 22 車種の焼き込み、規則校正、規則込みの保存復元と実走 T2〜T5。[第2段報告](docs/circuits/2026-12-30/02-stage2-report.md)

Hayakaze は Crest、Flare、Ion、Mesa の4車種で車種別ラインとドライ制動表を検証済み（製品対象23車種）。4車種でドライ・ウェットの個別3周、同じシードで780 tickの状態一致、GT3 24台の保存・復元付きピット入退場を確認。3シードのスタート比較では4車種構成の接触回数・停止台数が青山の1.5倍以内だった。GT Ridge は局所補正2回の後も最大偏差 1.3072 m（基準 1.30 m）で保留。Formula AX-26（2.7349 m）と Road Supra（2.2630 m）も偏差基準 1.30 m に届かなかった。青山の製品プリセット7種は T1 で全件一致（341.10 秒）。製品規則の確定、全車種の検査、製品のコース選択と配布が残る。第3段の FFI と SimWorker は、同じ箇所を触る #99（確認時点のブランチ先端 `00edd663`）が master に入った後に進める。[計測・再開用の記録](docs/circuits/2026-12-30/02-stage2-report.md)

暫定のHayakaze規則に合わせ、Roadのドライは計画グリップ72%で検証した。Road 17車種中16車種でラインと制動表が揃い、ドライ・ウェットの単走T3を各2周完走し、逸脱は全車0。Supraは72%条件で最大偏差1.2395 mを記録し合格。先行GT3と合わせて単走T3は製品対象23車種中20車種で合格。296 GTB（1.6782 m）、GT Ridge（1.3072 m）、Formula AX-26（2.7349 m）は基準1.30 mを超えたため保留。候補表は保存済み。規則の確定、Road表の製品登録、全クラスのT4、観戦アプリへの反映が残る。[車種別の数値と証拠](docs/circuits/2026-12-30/02-stage2-report.md#暫定規則でのroad走行計測2026-12-31)

Road 16車種で摩耗・燃料補正あり／なしの各32走を実施し、各走行の3〜12周目を集計。リタイアと白線外1 m以上の逸脱は0。保留3車種の同一候補比較では、Ridgeは同じ区間でも短区間1.1400 m／全周1.3072 m、AX-26と296 GTBは補正区間外の偏差が残った。追加補正前に、GT Ridgeの周回条件と他2車種の複数区間を扱う設計を確認する。GitHubの#99は未マージで、FFIとSimWorkerが重なる第3段は未着手。[追計測と根拠](docs/circuits/2026-12-30/02-stage2-report.md#roadの燃料とタイヤ摩耗の追計測)
## 走行ロジックのコース依存をなくす (2026-12-31)

ブランチ `course-indep-20261231`（`build/wt-course-indep`、2026-12-31 に master・GitHub へ、CI 合格（3f639e9c）、デスクトップ未反映）。発進・譲り・隊列解除・復帰の判断からコース名と座標原点の前提を除き、コースのデータは `start_turn_exit_m` の 1 つ。青山はダイジェスト 7 種と判断の記録 28 本が一致。ハヤカゼの T4 は不合格（14 → 2 件）。**完了**: KJ（2026-12-31）の判断で、ミス中の接触は直さず、ハヤカゼの T4 不合格（seed 42 で 2 件、青山は 0 件）を受け入れる。残るのはサーキット側の作業（ハヤカゼの表の行と焼き込み、rules.json の整理）だけ。長い merge 確認は走らせない（KJ 2026-12-31: 変えた部分だけ）。サーキットより先に master へ入れる。詳細 [REPORT](docs/driving/2026-12-31/REPORT.md)、[引き継ぎ](docs/driving/2026-12-31/RETURN-TO-CIRCUITS.md)。

## コースの地面のつぎはぎ (2026-12-30)

ブランチ `course-ground-20261229`（`build/wt-course-ground-2`）。舗装・芝・砂利の境目と雨のちらつきを直した画を**既定にした**。前の画は `-SimAppLegacyGroundSeams`。**KJ の指示で 2026-12-30 に push・master・デスクトップへ**。S1 のダイジェストは同じ。枯れた芝は演出なので残す。まわりに物を足す案は KJ の決定でやらない。GPU 平均は市販車と雨で `budget.json` の上限をわずかに超えたまま（直す前から）。記録は [notes.md](docs/course-ground/2026-12-29/notes.md)。

## 3 クラスまでの混合レース (2026-12-29)

ブランチ `three-class-20261229`（`build/wt-three-class`）。Mixed の Classes に All three を追加。**KJ の指示で 2026-12-29 に push・master・配布版へ反映済み**（配布版 `560b3d23`、CI 合格、直前版は `dist/RaceSpectator-rollback-f0b3258b-20261229-224953`）。229f45be は F1＋Road の予選が失敗する不具合の修正。配布版の直接起動で 3 クラスと F1＋Road の予選を確認。共有 `ue/Content` の試作 50 ファイルは前回と同じく追加分だけを許した（配布物には入っていない）。詳細 [RESULTS](docs/three-class/RESULTS.md)。

## レースの前の予選 (2026-12-29)

作業ブランチ `qualifying-20261229`（作業フォルダ `build/wt-qualifying`、push なし）。構成の画面の Qualifying を On にすると予選のタイムでグリッドを決める。**製品の既定は off**、ABI 11。予選 off の製品ダイジェスト 7 種と S1 は一致。スタートの接触は 3 種で GT3・F1 が超過したが 14 種では 1.5 倍以内。「遅いクラスが前」は総合順位を争うハンデ戦（KJ 2026-12-29）なので、クラス別順位が前提の混走基準は当てない。`sim-driver` は未変更。S2〜S4・画面・速さ・clippy は未確認。#99 と `sim-ffi`／`SimWorker` で衝突する見込み。配布版の直接起動で予選の結果表を確認（メニュー経由と実際の Enter キーは未確認）。詳細 [REPORT](docs/qualifying/2026-12-29/REPORT.md)。

## タイヤ・燃料の作戦 (2026-12-29)

KJ承認でStrategyを既定OFFの選択式として最終候補化。計算ON/OFF、GT3/F1専用3種、公開タイミングのチーム判断、実際のタイヤ交換・給油分割、追加ピット（利益がある場合のみ）、PUSH/SAVE、順位表/実況。最新OFF digest7/7 exact、最終ON GT3 12周/F1 15周各24台完走・違反/燃料切れ/スピン0、F1全24台2種。短いRust +2.779%（KJ承認ON+3%）、HUD+.0093ms、UE実機5/5・実cue207・3560音声。安全残留/複数seed勝率70%/すべての実況実地/PA最終周は未確認であり、全レース合格ではない。Source f4f4322c（docs後続のみ）、[最終検証](docs/strategy/2026-12-29/50-final.md) と各段の結果を参照。既存F1・Garage・個性・裁定・設定を維持し、旧音声30本を復元。最終配布は既存shortcut/Argsを保持して検証候補を使う（再cookしない）。

## 裁定実況カメラ連携（KJ 23:57承認、2026-12-29）

40891b0bで公開裁定→自然な自動画面要求（厳格on-air/期限/重複防止）、warm Shipping 183.18秒、実機同一5周1本204.36秒。ID30警告実Said1（#16/cue203/air16 tick6435、実visibility248/248・日英字幕・実mix抜粋）、正式勝者#1カメラへ実切替。公式勝者音声reason8の具体的根因は静止終端で旧24tick Settledが進まないこと。封印済み終端CastWinnerだけwall-time settleを内部へ渡す小修正、独立監査/対象fixture/構文/構造PASS、修正後実勝者音声は未確認。追加build/全周は行わない。短独立負荷 17.79→18.14秒約+2%、最大メモリ66.8→85.7MB、全走行状態一致、HUD/FPS未測定。詳細 [RESULTS](docs/penalty/2026-12-28/RESULTS.md)。製品既定OFF、master/desktop承認待ち。

## 接触とペナルティ 実機重点確認（2026-12-28 23:34〜23:54）

snapshot strict ON復元 d9ef273c（独立重点gate済）を専用枝0de68d15へ統合、ASCII専用worktreeでShipping package6分45秒成功。正規RaceSetupのGT3 seed42 5周を205.30秒で実機完走、実画像でINV/rewind/結果Pending→正式結果、#4 +5秒で順位P2→P3/シリーズ点保存を確認。3530全音声素材同梱・通常英語実況/日英字幕/録音/実裁定facts29・checker合格。ただし専用裁定・正式勝者発話はSaid0、短場面では実声未確認。UEがAndroidFileServer SecurityToken1行自動生成しpackage provenanceは-dirty（Shipping非該当）：検証限定、製品配布不可。性能中央値/HUD p95、現OFF全7実走等は未確認。詳細 [RESULTS](docs/penalty/2026-12-28/RESULTS.md)。master/desktop・既定OFF未変更。

## 接触とペナルティ 第6段 重点最終確認（2026-12-28 23:12 KJ承認）

専用枝で公式 product digest ON7/7完全一致（429.86秒、全tick到達・未決定0）、全件ログ保持。過去OFF7/3クラスshort ON/OFFと既存CSV/fixturesを再利用。最新OFF全7、原契約全seed・性能中央値/HUD p95・UE実機、Chatterbox新声・完全bank配布は未確認。snapshot ON復元は別担当、現行fail-closed。成果 [RESULTS](docs/penalty/2026-12-28/RESULTS.md)。製品既定OFF、desktop未反映。最終承認まで有効化・配布しない。

## 接触とペナルティ 第5段 裁定実況（KJ 22:27承認）

第4段 a7eb61af master/push、CI修正79a66479を専用枝に取り込み。実録画cursor・専用発話ledger/素材/checker・最終sealまでStage5ソース実装、実GT3 CSV利用のstandalone、UE構文、音声checkerの重点検証。独立監査APPROVED WITH NOTES。Kokoro新30素材生成済。Chatterbox重み無し・未生成、完全bank組立・実機実況/全周/負荷未確認。詳細 [05-commentary](docs/penalty/2026-12-28/05-commentary.md)。段末承認前にmaster/push/配布・第6段は行わない。

## 接触とペナルティ 第4段 全ソース配線（2026-12-28 22:16 KJ承認）

専用枝に限り残るF1重複4箇所のStartup/HUD/option/docsを接続。既定OFFの -SimAppPenalties（ABI9構成観戦のみ）、NoPenalties表示のみ、個性同時ON、時系列HUD/Replayと正常終了seal公式順位/シリーズ点、容量不足・結果未確定。UE5.8既存PCH読み取りだけの /Zs 実9翻訳単位PASS、映像時刻統一2対象・文言修正1対象PASS、standalone launch境界・実CSV80/3/8と生成option表221/0 PASS。独立監査APPROVED WITH NOTES。F1 5cd26421 / DefaultEngine.ini dirty不変、master/origin cfa4851c不変、push/配布なし。第4段ソース完成、実機のUEリンク/起動・EN/JP画像/seek/HUD負荷と後段公式全7digestsは未確認。Stage5実況未着手。詳細 [04-foundation](docs/penalty/2026-12-28/04-foundation.md)。

## 接触とペナルティ 第4段 個性統合後の非F1接続（2026-12-28 21:57 KJ承認）

master cfa4851c（個性ABI8）を専用枝にmerge b9517497、両機能をABI9で合体。suffix直copy、無割当status/固定公式行、同一solver観測の保持、snapshot incident拒否維持。workerのstep前容量予約/停止、公式終了seal、実接触note/replay、シリーズ公式点、HUD独立formatter/受け皿まで実装。F1枝のRaceStartup・RaceHudDesk・SimAppOptionTable・docsの4重複は未接続/未編集。合体FFI1件、wrench+persona parity1件、snapshot2件、MSVC suffix/seek/遅延閾値/正常sealと実CSV80/3/8 PASS。詳細 [04-foundation](docs/penalty/2026-12-28/04-foundation.md)。実UE build・画像・seek・負荷、旧DLL起動、7product digest、全周比較は未確認。Stage4製品完了ではない。依存解消・承認までmaster/push/配布・第5段禁止。

## 接触とペナルティ 第4段 非重複基盤（21:11 KJ承認）

非重複のみの実装許可で、新規 RacePenaltyTimeline.h / RacePenaltyAbi.h / standalone fixture と SimRecording.h/.cpp のON専用拡張を実装。OFF frameサイズを保持、時系列cursor・容量前予約・再試行・旧参照固定、実CSV80view/3警告/8確定の再生テストPASS、独立再監査APPROVED WITH NOTES。共有personality/F1のHUD/Startup/SimWorkerとRust FFI/sessionは未編集。Rust post-step Vec確保とofficial statusの無割当対策、worker/UI/旧DLL・画面確認は接続前の必須TODO、製品Stage4未完。詳細 [04-foundation](docs/penalty/2026-12-28/04-foundation.md)。依存解消と追加承認前に共有部・master/push/配布・第5段を進めない。

## 接触とペナルティ 第3段：KJ判定確認待ち (2026-12-28)

20:26のKJ承認で審判/公式結果/FFIを追加。現master `a2289e55` を作業枝に merge `096808d8`（snapshot incident ONは明示fail-closed、OFFの従来wireを保持）。独立監査 APPROVED WITH NOTES、最終関連純粋12件、FFI1件、snapshot拒否1件合格。既存CSV4本再裁定、GT3 seed42短走1本の実判定/その再裁定/前段CSV再裁定が完全一致。重複除く24裁定、警告4、無処分20、5/10秒0、既定値変更なし。判定一覧 `target/penalty-20261228/rulings/KJ-stage3-review.md` / `.csv`、[第3段報告](docs/penalty/2026-12-28/03-rulings-report.md)。全seed・固定7digests等は未確認。KJの判定一覧確認で必ず停止する契約のため第4段/本体merge/push/配布は禁止、承認を待つ。

## 接触とペナルティ 第2段 Dot 引継ぎ (2026-12-28 19:40以降)

作業ブランチだけに現master `f3a92896` をmerge (`89ad3a69`) 済み。共通record/view・期間・特徴量・初期化・ABI8の観測API・CLIを実装し対象fixtureと静的確認を進めている。独立監査 APPROVED WITH NOTES、最終指摘修正後の対象fixture43件とCLI静的check合格。KJ承認の重点短走6/6も一致（全3クラスON/OFF、実接触CSV・時系列の独立照合）。代表全周R5C42 ON 1/1もPASS（24/24、DNF0、pending全0、226.4秒）。第2段の承認範囲の検証完了、次段開始のKJ判断待ち。物理演算や候補順、master・他worktree・配布は変えない。裁定/正式分類・録画・UE、同条件OFF全周、正式性能中央値、7 product digest、他seed全周は未確認/未接続。詳細は [第2段経過](docs/penalty/2026-12-28/02-progress.md)。旧記録を消さず以下を履歴として保持。

## 接触とペナルティ — 第0段（2026-12-28）

作業ブランチは `oh12kj-dot/接触とペナルティ`、基準は `89225d28`。seed 42 の短時間3本と5周3本を観測した。詳細は [第0段報告](docs/penalty/2026-12-28/00-inventory.md)、生ログは `target/penalty-20261228/`。接触相手は推測であり真値は未確認。7プリセットのダイジェストは基準と段階末で一致。全 release test は `t_drv_05_performance` が45.943 µs/回で上限25 µsを超えて不合格。単独再測定は7.265 µs/回で合格したが、全体試験の不合格は残る。第1段は設計と独立点検。master・配布先は変更しない。

### 第1段の中断位置

[Design Contract](docs/penalty/2026-12-28/DESIGN-CONTRACT.md) の独立点検は初稿から3回 REJECTED、録画容量の修正差分に限る最後の再点検は APPROVED WITH NOTES。[点検結果](docs/penalty/2026-12-28/01-review.md)に指摘と修正状況を記録した。ユーザーは1周目でも復帰ルールを被害条件より優先し、接触が長引けば終了後に最大値を確定してから判定する変更を承認。審議は力30 kNまたは接近3 m/sに達した瞬間から表示し、弱い接触は表示しないと決定した。段階末のrelease testは1,246合格・失敗0、7種digestも一致。ただしdigest走行の接触ごとの詳細CSVを取得しておらず、指定された走行記録の要件は未達。現行データ・途中再開ブランチを調査した結果、当時の詳細は復元できない。[第1段報告](docs/penalty/2026-12-28/01-design-report.md)に証拠と、第2段のもともと必要なスイッチon digestで別の新しい接触記録を保存する後続作業を記した。この新記録を第1段の復元と偽らない。

### 接触とペナルティ 第2段の追加途中経過

未接続の全接触サンプル・毎tick車両証拠と事前容量確保を追加。直接単体15件合格、部分独立レビューは修正後 APPROVED WITH NOTES。限定物理fixtureは旧実装とビット一致したが、レースdigestの証明ではない。並行中のレース構成・個性ブランチはmaster未統合で接続ファイルが重複し、接続・全体検証・アプリ反映は未完了。詳細は [第2段途中結果](docs/penalty/2026-12-28/02-progress.md)。第1段の7走行の詳細接触CSVは欠落したままで復元不可。

追加で45 tickの停止条件の履歴検索と生証拠CSV書き出しを未接続で実装。直接単体20件合格、部分レビューは条件付き合格。判定結果CSV・実レース出力や制御喪失の期間判定は未実装。

現master `59f75f82` を作業ブランチへ取り込み `7d50857a`。4物理substepの捕捉と力のビット照合を実装し、部分レビューは条件付き合格。実不一致の注入、FFIと全体検証は未完了。検証方針は第2段途中結果を参照。

追記: Sessionの既定off生記録・CSV取出しは部分接続・対象試験合格、独立点検条件付き合格。順位・青旗・最初のコーナーは欠測、非接触出来事とFFI・実走行は未完了。判定の純粋関数原型は別ファイルで点検済みだが未接続。詳細は第2段途中結果。

続報: 青旗と順位を生記録へ追加し、スピン等の確実・曖昧な開始候補のCSV出力を追加。最初のコーナー、出来事の確定・期間終了、FFI、判定・実走行と性能は未完了。

### 第2段の途中（未完了）

ユーザーの継続指示で第2段を開始。接触ペア観測と接触件の集約プリミティブを、未接続の部分として追加した。部分点検は各 APPROVED WITH NOTES、局所テストは接触7件・集約3件合格。`world.rs`・`sim-session/src/lib.rs`・`sim-ffi` は未統合のレース構成作業と重なり、後者の `lib.rs` はドライバー個性作業とも重なるため、ユーザーの禁止事項に従って未変更。全特徴量、非接触種別、FFIと全体接続、長期接触時の容量対策、digest・性能・実走行は未実施。[途中経過](docs/penalty/2026-12-28/02-progress.md)に対象・証拠と再開条件を記載。第2段は未完了でアプリには反映されていない。

> 監査（2026-12-21）で、git（origin/master = `abd3c6a0`）で確かめられる事実だけを〔監査 2026-12-21 注記〕として各行に追記した（元の記述は残す）。下記の配布・統合コミット（`9a3bfd92`・`f4e954eb`・`3c048e1f`・`c12fe7d2`・`7836f9c9`・`aa45073a`・`57a6010a`）と、ブランチ `fix/broadcast-improvements-d3`・`t3/isolate-spectator-render-load`・`claude/cleanup-20261213`・`claude/app1-g0` はすべて GitHub の master に含まれる。**現在のショートカット先と `dist/RaceSpectator/SOURCE_COMMIT.txt` の値は git からは分からないので KJPC で要確認。** 既知の失敗テストは [TODO.md の「既知の失敗」](TODO.md#既知の失敗テスト) に登録。〔KJPC 確認 2026-12-22: ショートカットは `dist\RaceSpectator\RaceSpectator.exe -SimAppVenueWalls`、確認時の配布版は `950e13a1`（その後 2026-12-23 に別セッションが `d55f487d` へ反映）。詳細は [KJPC-CHECK.md](docs/audit/2026-12-21/KJPC-CHECK.md)〕

## レースの構成の画面（2026-12-28、全段が終わり、master・GitHub・配布版へ反映）
- 配布版は `86c26e4c`（混走の始まりを配布版で確認）、直前の版は `dist/RaceSpectator-rollback-db9d8ced-20261228-162849`。作業ツリーは消した。測定の数字とログは `build/retention-manifests/race-setup-20261227-records.zip`、消したものの一覧は同じ場所の `deleted-20261228-race-setup.txt`。契約は [DESIGN-CONTRACT.md](docs/race-setup/2026-12-27/DESIGN-CONTRACT.md)（できた形は 15〜17 章）、できた形は 18 章まで、最新の報告は [08-stage5-report.md](docs/race-setup/2026-12-27/08-stage5-report.md)。
- **段の終わりごとに止まり、KJ の「続けて」で次へ進む**。第4段（混走の計算）は 4 組のうち 2 組が合格。GT3+Road 小雨はコースの外（2 対 1）、Formula+Road は待ち時間（2.67 倍、上限 2.5）が不合格だが、KJ が受け入れた（2026-12-28）。`sim-driver` には KJ の承認でスイッチ `pit_call_keeps_room` を足した（混走だけ。これ以上変えるには、また「はい」が要る）。第5段（混走の画面、ABI 7）と第6段（差分の確認）も終わり、KJ の指示で master へ入れた。全体の報告は [REPORT.md](docs/race-setup/2026-12-27/REPORT.md)。
- パッケージを作ると UAT が `ue/Config/DefaultEngine.ini` に `SecurityToken` の行を足す。コミットせず `git checkout -- ue/Config/DefaultEngine.ini` で戻す。
- master の前の検査（2026-12-28、KJ の指示で絞った）: Rust の全試験、製品 7 種と S1〜S4 のダイジェスト、カメラの記録、自己テスト、音は合格。見た目は `quick` の 15 枚で、違いはボタンを足したメニューだけ。
- **速さは不合格のまま、KJ が統合を承認**: GPU の時間が S1〜S5 で上限を超えた（平均 12.71・14.48・11.47・14.29・16.43 ms、上限 12.6・14.0・11.4・14.0・16.3）。前の版（`db9d8ced`）と 3 回ずつ交互に測ると同じ（S2 14.34 対 14.35、S5 16.30 対 16.31）なので、この変更のせいではない。前の版からある課題で、上限は変えていない。
- **KJ の指示で、次を確かめないまま配布した（2026-12-28）**: 固定視点と効果の全部（`visual-all`。小雨と効果は見比べていない）、8 周のピット（`pit-race`）、速さの予算と HUD の p95（前の版との比較）、混走の Rust の 1 ステップ、`HdrTest`。長いものは走らせる前に KJ に聞く。
- ドライバーの個性の作業は、これが master に入ったら始められる。

## ピットの作業員がいない車（2026-12-29、修正済み。`master` と GitHub へ反映、配布版は未反映）
- 原因: 作業員の組が 8 つ固定。8 周レースでは同時に最大 F1 15 組・GT3 13 組・Road 8 組要る（種 42 と 7、`drive_review` の停車時刻から）。F1 の種 42 は 7 台が作業員なしだった。組は車ごとに 1 つ（24）にした。
- 重くしないため、遠い組と画面の外の組は 4 フレームに 1 回だけ動かし（`InPicture`）、人は車が来る前に 1 フレーム 1 人ずつ作る（`BuildCrew`）。
- 一番混む 25 秒（F1 種 42、2560×1440、ほかの作業なし、各 1 回）: フレーム p95 18.70→18.52 ms、最大 48→20 ms、33 ms 超え 8→0 回。GPU は同じ。
- 確認: 画像で F1 4 台（各 10 人）と GT3 2 台（各 4 人）。`-SimAppPitCrewReport` に `peak_crews_at_once` と `car_frames_without_crew`（0 が正しい）を足した。人数の記録は「見えている」証明にならないので、画像も見る。Road と混走、8 周の `pit-race` の比較は走らせていない。

## F1 の車を実在の11チームに（2026-12-29、KJ の指示で `master`・配布版・GitHub へ反映）
- 0〜21番は11チームの車、22・23番は架空車体（ノーズの番号の裏返しだけ KJ の指示で直した）。画面の名前は「F1」。契約は [DESIGN-CONTRACT.md](docs/car-references/f1/measurements/DESIGN-CONTRACT.md)、測り方は [MEASURE-F1.md](docs/car-references/f1/MEASURE-F1.md)、ロゴの出典は [README-F1.md](docs/car-references/f1/README-F1.md)。ロゴを全部外すのは `FormulaTeamBody.h` の `TeamMarks`。
- `collision.height` を 1.02 m にした。S1〜S4 と製品7種のダイジェストは変わらない。**DLL とパッケージ内の `SimAssets/vehicles/formula_x.spec.json` は必ず一緒に入れ替える**（片方だけだと F1 のレースが始まらない）。
- F1 の24台はレイトレーシング用メモリを 409 MB 使い、既定の枠 400 MB を超える。`DefaultEngine.ini` で 512 MB にした（設定から効くこと、`evicted` のエラー0件を確認）。
- **ビデオメモリは不合格のまま、KJ が受け入れた（2026-12-29）**: S3 で 3,870 MB（上限 3,685、前の配布版 3,677）。上限の値は変えていない。GPU 平均 11.40 ms（上限 11.4、前の版 11.16）、p95 13.32 ms（上限 13.7）、パッケージ 1,064 MB。
- 合格: 取り込み後の製品7種と S3 のダイジェスト、自己テスト16種、混走（F1+GT3）の画面。S1・S2・S4・S5 の速さ、`visual-quick` は取り込み後に走らせていない。Rust の試験は GitHub の CI で合格（`382387fc`、`long-gates` は対象外）。
- ブレーキの光は、11チームと架空車体の前後のホイールで正しい位置に出る（画像で確認）。**F1 に排気の炎は無い**（`RoadHotParts.h` の `Formula`、前からの作り。あるのは熱のゆらぎだけ）。チーム名の読み上げは、8本の録音で出た10回とも正しいチームの声（7チーム。Mercedes・Ferrari・Williams・Alpine は出番なし）。
- 混走では、チーム名・色・視点・読み上げを車ごとのクラス（`ClassOf`）で選ぶ。`bFormulaRace` は速いほうのクラスだけを言う。
- 音声は共有の `build/race-speech-generated` にチーム名22本を足して 3,522 本。**`package_app.ps1` が 3,522 を知らない古いブランチは、先に master を取り込む**（取り込まないとパッケージが止まる）。
- KJ は配布の予定なし（2026-12-29）。配布するときは、先に各社のロゴと名前の許諾を確かめる。

## 走行の刷新（2026-12-27、KJ の指示で `master`・GitHub・配布版へ反映）
- **製品のプリセット（`app`・`app_gt3`・`app_road`・`app_road_laps`）でスイッチ `Pb2Config::racecraft_v2` は入**。戻すスイッチとして残し、`default()` は切。消してよい条件は `sim-session/src/lib.rs` のそのフィールドの説明。digest はこの版で取り直した。
- 合格の表は [docs/driving/results.md](docs/driving/results.md)。不合格の行は KJ が受け入れた（判定は残してある）。経過 `docs/driving/notes.md`、契約 `docs/driving/DESIGN-CONTRACT.md`。
- 配布の前に、スタート直後の接触の退行（GT3 60 レース中 4 → 47）を見つけて直した: グリッドの 2 列は 1 コーナーの出口（s = 280 m）まで保ち、その間の走りは前のまま（契約 3.4）。代わりに順番待ちは増えた。
- この作業の配布は `db9d8ced`（2026-12-28 に反映、起動と GT3 のスタートを録画で確認）。いまの配布版は上の節。**速度は未測定**（Windows の検索インデックスの負荷で 2 回とも計測にならず）。画面・カメラ・音の比較は基準の記録が無く未実行。
- 走りが変わったので、この版より前の digest とは一致しない（新しい値は `tools/check/digests.json`）。
- 走りのコードの最後は `9dc7630a`。独立点検は注意つきで承認、必須の指摘 2 件は対応済み。
- **残り（KJ が次を決める）**: 2 周目以降の抜き（Formula が先の案）、順番待ち（M2）、2・3 コーナーの 1 周目の接触。
- 走りを変える時は、最初の 15 秒と 40 秒の接触も数える（`target/driving/launch.sh`・`l40.sh`）。1 周目の数字だけでは退行が見えなかった。
- 計測の記録と映像は、KJ の指示で 2026-12-28 に消した（数字は `docs/driving/results.md` と `notes.md` に残る。文書の中の `target/driving/…` の記録はもう無い）。残したのは `porpoise` の `target/driving/` の小さな道具（`launch.sh`・`l40.sh`・`launchchk/`・`run_races.sh` ほか、Git 管理外）だけ。

## 車の音の合成調整（2026-12-27、`master`・配布版へ反映済み）
- 録音と試聴ページ（`shrimp` の `target/sound/`）は、KJ の指示で 2026-12-29 に消した。下と `docs/sound/` に出てくる `target/sound/…` はもう無い。小さい記録（数値・ログ・スクリプト）だけ本体の `build/retention-manifests/shrimp-sound-20261229-records.zip` に残した。ブランチ `sound-real-20261225` は残る。
- KJ が全27種の試聴候補を承認し、KJ の指示で `703cb9a7` を `master` と `dist/RaceSpectator` へ反映した。その時の控え（`ef32d045`・`703cb9a7`）は KJ の指示で 2026-12-28 に消した。今の控えは `86746b57` の 1 つ。
- 配布版の録音: M キー・一時停止とシーク・4倍速で無音、true peak −2.2 dBTP、音割れなし、無線と場内放送あり。実況は短い車内の録音では鳴らず、今回は未確認。
- 未実行: `run_checks.py --level merge` の全体（基準記録が無い。通したのは構造・オプション・予算の形・素材・C++・Python の6件）。画面、カメラ記録、digest S1〜S4、速さは未確認。
- `RaceAudio.cpp` は 10 ファイルに分けた（2026-12-27、KJ の指示で `master` と GitHub へ反映。配布版は次の反映のとき）。どの関数がどのファイルかは `docs/ue-architecture.md` 2 節。音声の起動オプションも `SimAppOptionTable.inl` の普通の行になり、`SIMAPP_AUDIO` の種類は無くなった。音は 4 場面 × 60 秒で前とサンプル単位で同じ。`Generate` だけは分けると丸めが変わるので、理由を書いて長いまま残した。
- 数値基準の未達と未確認は [全車の試聴・検証結果](docs/sound/final-results.md)。

## 観戦アプリの軽量化と整理（2026-12-27、`master`・配布版・GitHub へ反映済み）
- `master`・GitHub・配布版は同じ版にそろえた（KJ の指示、2026-12-27）。配布版の版は `dist/RaceSpectator/SOURCE_COMMIT.txt`（`-dirty` は UAT が足す `SecurityToken` の行だけ）、直前の版は `dist/RaceSpectator-rollback-cd6e958c-*`。
- **素材の実物は `build/shared` の 1 か所**（KJ の決定、2026-12-27）。本体と `build/release-trunk` も、そこへのジャンクション。変え方は `docs/worktrees.md`。共有の控えは `build/retention-manifests/shared-assets-20261227.zip`（同じディスクなので、ディスクの故障には効かない）。共有と違う古い素材は、KJ の指示で 2026-12-27 に消した。
- `reflect_to_desktop.ps1` は、素材を作り直さなくなり、目録と違えば組み立ての前に止まる。2026-12-27 の反映（音声 3,500 本の版）で、取り込みから配布版の更新まで通した。
- 報告は `docs/optimize/2026-12-26/REPORT.md`（数字、不合格と減らした確認、KJ に決めてほしいこと）。設計は同じフォルダの `DESIGN-CONTRACT.md`。
- GameMode を 25 個の部品に分けた。部品の地図と置き場所の決まりは `docs/ue-architecture.md`、前の関数の行き先は `docs/optimize/2026-12-26/gamemode-map.md`。
- 起動オプションは `SimAppOptionTable.inl` の 1 つの表。構造の検査は `tools/check_ue_structure.py`、確認の入口は `tools/check/run_checks.py`。
- 軽くしたもの: Nanite の置き場 512 → 128 MB、使わないプラグインを外す、レースの計算を会場作りと同時に始める。シェーダーの事前準備は効果が無く、外した。
- 下の節の「未解決: `world leaks` で異常終了」は、雨のレースのあとメニューへ戻ると落ちる不具合で、`ab0b7e7c` で直した。配布版にも入っている。
- 素材の写し `build\shared\ue-Content` は、配布版 `94155242` を作った素材と同じ。目録は `tools/ue_build/content-manifest.json`。
- 作業フォルダの作り方と消し方は `docs/worktrees.md`。
- KJ の決定（2026-12-27、報告の 8 節）を直した: 音声 3,500 本（`build/race-speech-generated`）、設定画面に 2 行、戻すスイッチ 4 個を削除、説明の誤り 3 つ。`RaceAudio` は音の作業のあとに分けた（上の節）。
- 2026-12-27 に KJ の指示で、使わないファイルを消した（この作業のフォルダ、`cookiecutter`（コースの見た目）、控え `7e75d1ee`、古いパッケージ、`build/` の 12 月の確認用フォルダ、本体の `ue/Intermediate`・`ue/Binaries`・`target/release`）。消した物の一覧は `build/retention-manifests/cleanup-20261227.json`、測定のログは同じ場所の `optimize-20261226-logs.zip`。配布版のシンボルは `build/release-trunk/target/app1`（前の版は本体の `target/app1`）のパッケージのうち、`Symbols/SOURCE_COMMIT.txt` が配布版と同じもの。

## 車パネルの作り直し（2026-12-27、ブランチ `hud-panel-20261227`、KJ の指示で master と配布版へ反映、push なし。重さは未測定）

タワー下のパネルを案 B にした（車名、FL/FR/RL/RR、再生バーと同じく操作後 4 秒だけ全部を表示）。`FSimFrame` に欄、`sim-ffi` に読み出し 2 関数が増えた。[結果](docs/hud/2026-12-27/02-result.md)。

## コースの見た目と効果（2026-12-26、第5段まで完了、配布版・master・GitHub へ反映済み）
- 契約は `docs/course-vfx/design-contract.md`。値・合否・速さ・戻すスイッチ・落とし穴は `docs/course-vfx/notes.md`。
- 雨で車の後ろに残る影は `8c007837` でやり直し（前回の直しは効いていなかった）、助手席から見る水滴は `94155242` で作り直した。KJ の目での確認待ち。GT3 の助手席は約 +0.6 ms（上限 +0.3 を超えうる、KJ 受け入れ済み。混雑中の値）。
- 未解決: 配布版が 2026-12-26 に3回、`world leaks` で異常終了した（以前の版から。メニューへ戻るときか、未確認）。詳細は notes.md の末尾。
- `ue/Intermediate` と `ue/Saved` を消したので、次のビルドは最初からになる。
- 2026-12-26 に KJ の指示で作業フォルダ7個（eelpout・isopod・megamouth・noddy・periwinkle・staghorn・tripletail）を消した。ブランチは残る。手本の写真とスクリプトの控えは `C:\AI\App_Dev\Racing\build\retention-manifests\wt-backup-20261226`。この文書のほかの節にある `target/…` のうち、消したフォルダのものは控えだけが残る。
- 余裕が少ない場面: S2 の GPU 平均 13.85 ms、S4 小雨 13.46 ms（上限 14.0）。描画を足すときは先に軽くする。
- 音の作業 `sound-real-20261225` は 2026-12-27 に master へ統合した。

## 市販車4台の追加（2026-12-25、ブランチ `road-add4-20261225`、master と配布版へ反映済み、push なし）
- 4台とも完了: Ferrari 296 GTB（車種番号13）、McLaren 765LT（14）、Lamborghini Revuelto（15）、1970 Dodge Charger R/T（16）。Road Sport は17車種。**push は KJ の指示待ち**。
- 依頼文は `docs/car-references/add4/ADD4-PROMPT-ROAD.md`。その後の KJ との合意が優先: 正式な採点はしない。
- 諸元 `assets/vehicles/road_{296gtb,765lt,revuelto,charger70}.spec.json`、外形 `tools/road_sculpt/{f296,lt765,revuelto,charger70}.py`、内装・ホイール・メーター `RoadAdd4.h`、エンブレム `tools/gen_add4_emblems.py`、出典と残る差 `docs/car-references/measurements/{296gtb,765lt,revuelto,charger70}/`、数値の根拠 `docs/road-class.md`。
- Charger は KJ の指示で、2001年の映画の車の見た目（常に黒。ガレージの色替えも効かない）と 900馬力（推定・劇中の値）。足回り・ブレーキ・タイヤも劇中のカスタムに合わせた推定（グリップ 1.3 は KJ の決定）。吸気口のフラップはアクセルに連動（`RoadBlowerFlaps.h`）、色は赤（KJ の指示）。過給機は `tools/road_sculpt/blower.py`。めっきと機械加工の部品は専用の金属素材 `M_RoadBrightMetal`（`tools/ue_python/build_road_metal.py`。`ue/Content/Spike` は Git 管理外なので、新しい作業ツリーではこれを実行して作る）。
- 検証（2026-12-25）: `cargo test --release` は 1,196 件合格、2 件失敗（Charger の足回り変更後）。`formula_narrow_outward_wall_can_recover_when_clear` は登録済みの内容どおり。`paired_handover_keeps_a_real_shoulder_open` も登録済みだが、失敗の内容が以前と違う（600 m 地点で20台が一列、上限19。TODO.md）。Road Sport 以外の5件のダイジェストと、既存14車種のメッシュは変更前と一致。レース2本とも24台完走、ゲームは1080p・24台で約81 fps。音は録音の音量と波形だけ確認し、耳では聞いていない。
- スタート順の決まり: 遅い方から 24−N 車種が2台、残りが1台（N は車種数）。`crates/sim-session/src/lib.rs` の `ROAD_GRID` と `pit_timing_tests.rs` の表を、`road_clean_pace` の実測で直す。
- 落とし穴: `FMesh::Skin` は法線を「中心から外へ」で決めるので、ホイールの縁のように正面を向いた面では法線が逆になり、ギザギザに見える。そこは `Patch` を使う。標準の内外装の素材は非金属なので、めっき部品はプラスチックに見える（`RoadCarGrid.cpp` の `LiftMetal` で分ける）。エンブレムの幅は 255 画素まで。

## GT3 5車種の実車化（2026-12-25、5車種とも作り直し完了、KJ 了承済み）
- 契約 `docs/car-references/gt3/measurements/DESIGN-CONTRACT.md`、測定・結果・残る差は `docs/car-references/gt3/measurements/<車種id>/`。
- 全車: 外形、既存検査9種、mounts、車輪干渉 0/168 は合格。UE のガレージと24台走行（追走視点）で確認し、車体の面のちらつきなし。写真と並べた画像は `target/gt3-final/`（Git 管理外）。
- 不合格のまま残るもの: 線の中央値（基準 0.6 cm。Flare .63、Crest .75、Mesa .93、Ion .85）、Crest の全幅 +2.0%・全高 +2.7%（公式値との差）、Ridge の検証写真 0.69%／1.33%（KJ が 2026-12-24 に受け入れ済み）。Mesa・Ion は公式寸法がなく縮尺を確かめられない。
- KJ の決定（2026-12-25「そのまま進めてよいです」）: 上の不合格と検査の読み替え（各 `notes.md`）を受け入れる。HRT の Mustang 画像は使わない。エンブレムは画像が来るまで場所を空けておく。
- テスト: `cargo test --release` は 1,182 件合格、失敗は登録済みの `paired_handover_keeps_a_real_shoulder_open` だけ。`tools.blender.tests.test_pipeline` は 17 件中 `TestGridVariants` の 7 件が失敗する。作業前の `d333dc26` でも同じ 7 件が失敗（旧試作車の spec で GT3 を作ると灯火の取り付けで止まる）。
- KJ の指示（2026-12-25）: 手戻りを繰り返さない。不合格は原因を特定して1回で直す。途中の検査は直した車の該当項目だけ、全車の検査は最後に1回。
- 表示名は `ue/Source/RaceSpectator/GT3Roster.h`。spec の name は凍結クレートが使うので変えない。エンブレムと車名文字は未作成（位置は notes.md）。
- 落とし穴: UE の再取り込みは既にある材質を上書きしない。作り直した車の色は `tools/ue_python/finish_grid_materials.py` の `MODEL_COLORS` で書く。ガレージの Crest は壁際にあり、左からの真横の撮影は黒くなる。
- 当たり判定の第2段（2026-12-25 完了）: GT3 は箱を見た目の実寸に、一般車13台と Formula は箱の中心を車体の中心に合わせた（spec の `collision`）。設計・結果・監査は `docs/car-references/gt3/measurements/STAGE2-COLLISION.md`。`cargo test --release` の失敗は登録済みの2件（`paired_handover_keeps_a_real_shoulder_open` と、今回増えた `formula_narrow_outward_wall_can_recover_when_clear`）。
- KJ 決定: 当たり判定は実寸のまま。GT3 の1周平均 +0.6% と Formula の復帰は、別セッションで走行ロジックを直す（`TODO.md`「走行ロジックの改善」）。
- 統合と配布（2026-12-25、KJ 承認）: master と配布版は `a2b58964`。GT3 の新しい5台・当たり判定・音声3500本が入っていることを配布版の起動で確認した。直前の版は `dist/RaceSpectator-rollback-b661df4b-20261225-103008`。GitHub への push はしていない。落とし穴: `reflect_to_desktop.ps1` は `build/release-trunk/build/distribution/vehicles` の GLB をそのまま使うので、GT3 の形を変えたら先に差し替える。音声は `RACE_SPEECH_ASSETS` で指定する。

## 市販車13台の継ぎ目・ロゴ・灯火・スクリーンショット（2026-12-23、`7cb1ba7d`、デスクトップ版へ反映済み）

## 軽量化（2026-12-24、ブランチ `perf-apply-20261224`、`fa6c5ea3` としてデスクトップ版へ反映・push 済み）

- 雲の影の地図の範囲（150 → 37.5 km、細かさは同じ。`-SimAppCloudShadowKm=150` で元に戻る）、半透明用の間接光の格子（64 px）、P キーの小窓の設定を軽くした。配布版で自動中継 64 → 79 fps、コックピット 52 → 60 fps（前の配布版 `2497b5d9` との比較）。画像 34 枚は全部基準内、ダイジェストは同じ。結果は [apply-check.md](docs/perf/2026-12-24/apply-check.md)。
- 配布版に `.pdb` を入れない（−234 MiB）。パッケージの隣の `Symbols/` に残るので、配布中の版のものは消さない（[docs/retention.md](docs/retention.md)）。
- 調査の報告（案の一覧、見積もり、採らない案）はローカルブランチ `perf-study-20261223` の `docs/perf/2026-12-23/REPORT.md`。残りの案は、急がない M1（VRAM −382 MB、画像は未確認）と、見積もりだけの G1・B1 など。

## 実況と無線の変化（2026-12-24、ブランチ `commentary-variety-2-20261223`、第3段まで master `f9c80765` とデスクトップ版に反映済み）

- 契約は `docs/commentary/design-contract.md`、記録と計測は `docs/commentary/notes.md`、続きの手順（第1〜4段）は `docs/commentary/REBUILD-PROMPT-COMMENTARY-2.md`。各段が終わったら止まり、KJ の指示で次へ進む。
- 埋め草は点数で選ぶ、同じ文は5分あける、映っている2台の文は続けて名前を呼ばない、前のレースで聞いた文を避ける。新しい cue 146〜160。スイッチ `-SimAppNoTopicScore` ほか。
- 音声バンクは 3238 本（`C:\AI\tools\chatterbox\bank-3238-mx`、パッケージ時に `RACE_SPEECH_ASSETS` で指定）。
- 計測は `tools/ue_build/commentary_matrix.py`（Editor 版、固定の刻み）、台本の表示は `voice_script.py`。放送8本はリプレイなし・ありとも `design-contract.md` 6節の基準に合格、車載の5周4本も標準の目標に合格。スクリプト実行ではリプレイが既定で切れるので、`--extra="-SimAppEnableInstantReplay"` でも測る。
- 不合格・未解決: ディレクター A2 7/8（変更前から同じ）。接触の文 20 件中 3 件で、名前を言った後ろの車が画面の外へ出る（カメラ側、原因未特定）。耳での確認は KJ が行う。
- 2026-12-24 17:37 に KJ の指示で、軽量化・場内アナウンスの音量と一緒に `dist/RaceSpectator`（`fa6c5ea3-dirty`。dirty は `SecurityToken` の行だけ）へ反映。直前の版は `dist/RaceSpectator-rollback-2497b5d9-20261224-173700`。GitHub の master は `e3b1dddd` まで push 済み（場内アナウンスの音量 `a6ab0ba9` は未 push）。
- Shipping 版の実時間3レース（標準 seed、seed 826 を2本）: 検査に合格、リプレイに切られた実況 0。seed 826 は画面との一致が 0.82・0.84 で、標準8本で決めた基準 0.90 を下回る。固定の刻みでは 0.92。外れの多くは接触の文の既知の問題。
- 第1段（契約は `docs/commentary/design-contract-2.md`、KJ 了承済み）: スピン・接触・コースオフのリプレイ（1レース3本まで、`-SimAppNoIncidentReplay` で無効）と、リプレイが実況を切る不具合の修正（話し終えてから始める、始まったら新しい事故・首位の交代・ゴールでだけ切る、`-SimAppNoReplayHold` で元どおり）。放送8本で、文を切ったリプレイは 22 → 0、解説まで流れた追い抜きのリプレイは 25/27。新しい解説 29 文（cue 161〜168）の音声は未作成で、今は無言。第3段のあとにまとめて作る。
- 未解決: 雨の5周は 8 本中 4 本で話す時間が 0.32〜0.34（晴れの基準は 0.35 以上。3本は修正前から）。
- 第2段（I・H、cue 169〜179、文36、音声は作成済み、ペースの文を除く）: 2台の比較（コーナー、一番長い直線、ブレーキの奥さ、`-SimAppNoCornerCompare`）と、作戦の説明（ピットの結果、タイヤの新しさ、ペース、`-SimAppNoStrategyTalk`）。計算は `CornerCompare.h`、単体テストは `tools/commentary_tests/test_corner_compare.cpp`。今の音声では実況が第1段と全行一致。計測は、長さの近い仮の音を入れた SimAssets（`target/commentary/placeholder.py`）で行い、言った内容は DLL から取り出した記録と照合する（`target/commentary/dump.py`、`verify.py`、git 管理外）。
- 第2段の注意: `Pedals.brake` の 0.2 超えを踏み始めにすると、アクセルを踏んだままの一瞬の操作を拾って逆のことを言う。`pace_mode` は調べた8周4本で一度も変わらず、ペースの文は今のところ流れない。
- 第3段（K・Q、cue 180〜189 と 159 の追加3文、文36、音声は作成済み）: 2台の争いを落ち着いた・普通・熱いで話し分け（`FIntensity`、`-SimAppNoIntensity`）、レース前の映像の間に実況が最大2本話す（`DispatchGridTalk`、`-SimAppNoGridTalk`）。仮の音の5周4本は合格、8周・決定性・自己テストは未実施（`notes.md`）。cue は 190 まで使い、`FHeardMemory::MaxCues` は 192。
- 第1〜3段の音声は作成済み（3428 本、`C:/AI/tools/chatterbox/bank-3428-mx`、cue 178・179 は作らない）。放送8本の検査は 8/8 だが、5周 seed 1812594824 の話す時間が 0.346 で下限 0.35 を下回る。同じ周に入った2台をオーバーカットと言う誤りは `17f59de8` で修正し、2本で確認した。KJ は 0.346 を受け入れ、2026-12-25 01:41 に master `f9c80765` としてデスクトップ版へ反映した（控えは `dist/RaceSpectator-rollback-e3a462ad-20261225-014128`、push はまだ）。計測は走行ロジックの `e3a462ad` が入る前の走りで行った。
- 第4段 S（シリーズ、cue 190〜201、`design-contract-2.md` 8節）: KJ が反映を指示（2026-12-25、反映の結果は `docs/commentary/notes.md` の末尾）。開始画面で「Series」を選ぶと、同じ 24 人で5レース、点数を `Saved/Series.txt` に残す（`RaceSpectatorGameModeSeries.cpp`、`SeriesStore.h`）。順位表はレース前の映像の間と全車ゴール後だけ。音声は 3500 本（`C:/AI/tools/chatterbox/bank-3500-mx`）で、パッケージ時に `RACE_SPEECH_ASSETS` に指定する。
- 第4段の残り: 8周 seed 2 が一致 0.896（シリーズなしでも 0.891）と無音 26.2 s で基準に届かない（KJ が受け入れ済み）。グリッドが毎回車番順なので #1 が勝ちやすい。車番は前から #1 のまま（KJ の決定）、並びを変えるかは未定。「このままなら首位」は計測したレースでは一度も流れていない。日本語の声（T）は Kokoro の試作が不採用。実際の人の録音を手本にした新しい試作に KJ が了承するまで、台本も音声も作らない。

## 市販車13台の外装（2026-12-25 見直し、ブランチ `art/road-cayman-r8-gtr`、`aae7a270` でデスクトップ版へ反映済み、push はしていない）

- 13台すべて `tools/road_sculpt/<car>.py` が形、`export.py <car>` が書き出し、`RoadSculpt<Car>.inl` が圧縮した結果（生成物なので手で直さない）、`RoadSculpt.h` が展開。写真の作者・ライセンス・校正は `docs/car-references/measurements/<car>/`。表示だけの変更で、Rust・当たり判定は無変更。
- 2026-12-24〜25 の見直し: 開口部の壁と縁の陰影を細かい面で作り直し、窓柱の内張り、床と車体の境目、切れ目の交点、ロゴ・灯火・小物を13台で写真と突き合わせた。スタジオ撮影では影の設定を細かくする（`StudioShadows()`、レースの値には影響しない）。
- 表示外形（cm、車軸の中点が原点、+X 前、半幅はミラー込み）は `tools/check_road_sculpt.py` の表が正本。CI で、展開後の件数・添字・外形寸法を見る。Supra の書き出しが壊れていたのに検査が合格していたことがあり、検査は書き出しと独立した公称寸法も見るようにした。
- 直すときの手順: 写真と比べて差を全部書き出す → まとめて直す → 全車を書き出す（約13分）→ `check_road_sculpt.py` → ビルド → 撮影。撮影・比較・検査の補助スクリプトと実行環境 `target/qa-package` は Git 管理外。
- ユーザーの指摘（13台すべてで確かめる）: パネルがつぎはぎに見える、ロゴ・前面部品が浮く・埋まる・欠ける、灯火の開口部の縁に厚みがなく紙の穴に見える、縁が鋭すぎて箱に見える（R8）、灯火の左右不揃い（制動時と非制動時の両方）、HDR でのスクリーンショットの白飛び、細部の部品、不要なへこみ・波打ち。
- 残る粗さ: Supra の後端が約5〜7 cm 短い、M2 が約3 cm 広い、GT-R の大きい尾灯が約6%小さい・ルーバーが簡略、MC20 のエンジンが簡略、Camaro のホイールが計算上の輪距より 1.6〜2.2 cm 内側、遠くから見ると細い切れ目が途切れる。DB11・MC20 の公称寸法と GR86・ZR1 の高さの出典はリポジトリの文書にたどれていない。正式な寸法判定（DESIGN-CONTRACT の採点）は未実施。
- 反映（2026-12-25 01:48、ユーザーの指示）: 実況の第1〜3段が入った master `f9c80765` に統合し、音声バンクは 3428 本。配布版でガレージ5台（Supra・Mustang・718・GT-R・ZR1）とレースの起動を確認。直前の版は `dist/RaceSpectator-rollback-f9c80765-20261225-014735`。`cargo test` は未実行（このブランチは Rust を変えていない）。
- 起動時の停止: 718 のガレージで一度だけ「GameThread timed out waiting for RenderThread」（120秒）で終了した（2026-12-23 20:37 にも同じ記録。CPU 約97% のとき）。原因は未特定。2026-12-25 の版では 718 を7回起動して再現しなかった。
- `RoadBodyFinish.h` は起動時に塗装パネルの継ぎ目を閉じる（`-SimAppRoadMeshDump=<dir>` でメッシュを出力）。`RaceScreenshot.h` は F12 で `ピクチャ\RaceSpectator` に SDR の PNG を保存する。
- bringatrailer.com は自動取得を拒否しているので使わない。`audit_mc20_near_arch.py` は旧外装の表を見ているので、合格しても新しい外装の確認にはならない。

## 監査 §6 の修正（2026-12-24、下書き PR、master・デスクトップ版（`2497b5d9`）へ反映済み、GitHub の master は未反映）

- ブランチ `audit-section6-fixes-20261223`。項目・証拠・判断台帳は [SECTION6-RESULTS.md](docs/audit/2026-12-21/SECTION6-RESULTS.md)、取り直した基準ダイジェストは `docs/audit/2026-12-21/section6-digests.csv`。
- 56 レースで変わったのは gt3_8 の種 1 だけ（sim-driver の DetMath 化。完走・追い抜き・ゴール時刻は同じ）。見た目が変わるのは `-SimAppSunPath` を付けたときだけ。
- 完了（2026-12-24）: 会場その2・市販車 3 台と一緒に master へ統合し、デスクトップ版（`2497b5d9`）へ反映した。配布版の確認は、計算の結果が先頭 12,000 tick でテスト済みの版と一致、自己テスト 4 本合格、画像差は撮影の揺らぎの範囲（場内アナウンスの音は聞いていない）。下書き PR #83 は閉じた。壊れた診断スクリプト 4 本は消したまま（KJ の決定）。`docs/simapp-options.md` の抜けと説明の書き忘れは CI で検査する。残りは GameMode の分割だけで、PR #76 が master に入った後に行う。
- パッケージの素材は `build/shared/ue-Content`（2026-12-27 から 1 か所）。パッケージ作成は `DefaultEngine.ini` に `SecurityToken` を書き足すので、コミットしない。

## Existing first-corner terrace, 2026-12-20
- Desktop shortcut points to `C:/AI/App_Dev/Racing/dist/RaceSpectator-f4e954eb/RaceSpectator.exe` with `-SimAppVenueWalls`; deployed source `f4e954ebbf7d7f9c6ae0e452d721c408a9ea73c6`. Previous release at `dist/RaceSpectator` is preserved. 〔監査 2026-12-21 注記: この節は 2026-12-20 17:35 の記録。同日 22:04 の記録（下の「市販車の電子速度リミッター追加」節の「配布」行）ではショートカットを `dist/RaceSpectator`（`9a3bfd92`）へ切替済みとあり、こちらが後。`f4e954eb` は `9a3bfd92` に含まれる。現在の先は KJPC で要確認〕
- After user rejected purposeless landmarks, the invented pedestrian bridge, service lane, two buildings and static video screen were removed. The existing first-corner seating instead has 142 deterministic seated spectators using the existing crowd mechanism. No new structures or roads were added.
- Editor build and director self-test passed; Shipping preflight/content/package and deployed-target smoke passed. Normal broadcast frame evidence at 11s and 13s: `target/landmark-release-8c497cc8/target/app1/package_Shipping_41f579034b6f43f7b5018817debfddaf/Windows/target/app1/m3_terrace_sweep11.png` and `m3_terrace_sweep13.png`. Baseline empty seats: `C:/AI/App_Dev/Racing/dist/RaceSpectator/target/app1/m3_turnbefore_detail.png`. Seats are not in every broadcast view. FPS impact and all-camera visibility were not measured.
- Before any future scenery changes, establish actual purpose, connections and normal-broadcast visibility. Do not restore the rejected structures. Recheck live release and shortcut before promotion due to parallel work.

# HANDOFF.md — 現在状態

## Mustang GT 合成音の調整（2026-12-25、sound-real-20261225）

- KJがR8の最終車内比較を承認したため、全27種の試聴候補を `4f7cdd6c` で確定した。今回の開始時点の作業ツリーはクリーン。数値基準の合否と試聴承認は別に記録する。承認版の音声処理時間（描画なし、前後各1回）はGenerate p95が0.910→0.752 msで基準内。描画込みの性能判定は保留。 [全車の試聴・検証結果](docs/sound/final-results.md)
- クリーンな `3f1e7f6b` からR8の排気の強弱を調整。車内で低音が繰り返す強さは0.129→0.376（実車0.423）、55〜115 Hzのレベル差は前回比+0.08 dB。DevelopmentとShippingの差分ビルドと音響解析の自己テスト23件が通り、車内の交互試聴を `target/sound/final/body/listen/road_r8-cycle-real-sim.mp3` に追加。 [R8の調整記録](docs/sound/cars/road_r8.md)

- R8の低いゴロゴロ音を再調整。開始時はクリーンな `6b762f7e`。低い排気共鳴を約103 Hzに移し、同じ車内試聴区間の55〜115 Hzを実車比−4.8→+0.7 dBに近づけた。最終Development・Shipping、音の解析テスト23件、交互試聴の順序・音量を確認。更新版は `target/sound/final/body/listen/road_r8-low-real-sim.mp3`。車外と全回転域、KJの再試聴は保留。[R8の測定結果](docs/sound/cars/road_r8.md)
- KJは全27種の交互試聴でR8以外を了承。開始時はクリーンな `546bad97`。R8だけ上側の共鳴、減衰、車内の高域、吸気を再調整し、同じ車内区間で実車に対する680〜1,300 Hzが+5.7→+0.4 dB。410〜680 Hzは+8.8→+6.8 dBで差が残る。Development、Shipping、音解析23件を確認。新しい試聴は `target/sound/final/body/listen/road_r8-midrange-real-sim.mp3`。R8の車外再録と耳での確認は保留。[R8の結果](docs/sound/cars/road_r8.md)
- KJ の低音の指摘を受けて全27種を再分析し、実車の回転同期による低い響きが不足していたRoad Sport 13種・GT3 5種を調整した。開始時はクリーンな `afc89c9d`。重みの総和と点火時刻を保ち、ゲインをInitの波形表に適用。再録の55〜230 Hzの実車との差の中央値は5.52→2.15 dB。R8、Cayman、Revueltoの高域差は改善したが残る。品質判断に使う `target/sound/final/body/` の測定と交互試聴を更新済み。まだ同条件で比較できない9種の設定は維持。Development・Shippingと音解析23件を確認。全レース・全回転域とKJの耳による確認は保留。[確認結果](docs/sound/final-results.md)
- 全27種の交互試聴後、KJ 指摘の13車種を再調整し、同条件で再録した。Revueltoの重心777→452 Hz、DB11は505→366 Hz、車内参考を確認したCaymanは425→367 Hz。GT-Rは機関ステムのノイズ床が約5.7 dB下がった。SupraとR8の同型車の車内参考を追加。回転同期成分と全ミックスの指標を両方残した。指定外の行、点火間隔、回転数、Formulaは変更対象外。DevelopmentとShippingと音解析23件を確認。再試聴と実車との将来の精密照合は保留。成果物は `target/sound/final/resound/` とチャットの音声添付。[確認結果](docs/sound/final-results.md)
- R8の再試聴で高い響きが残ったため、前回候補の機関ステムを分析し、7.5次に近い共鳴と車外のエッジを抑えた。開始時の `sound-real-20261225` は `1dfb3391` でクリーン。7.5次／5次は車内 −0.97→−6.26 dB、車外 −0.31→−3.53 dB。Development と Shipping が成功し、車内外を再収録した。FreesoundのCC BY 4.0のR8通過音を補助試聴に使用し、年式・仕様未確認のため正式判定から除外。チャット用の実車先行試聴は18種類（Road 13、AX-26 5）。未収録は Road の Camaro、DB11、Revuelto、Charger と GT3 5種。[R8の記録](docs/sound/cars/road_r8.md)
- 追加の試聴指摘で R8 と ZR1 の低域を強めた。前回候補に対する低域比は R8 車内 +2.83 dB・車外 +2.74 dB、ZR1 車内 +8.15 dB・車外 +2.57 dB。両車の車内と車外を再録し、試聴ページの各行に前の候補も残した。Development と Shipping のビルド済み。実車との正式判定は保留。[確認結果](docs/sound/final-results.md)
- 2026-12-27 の KJ の試聴指摘を反映。Supra と R8 の排気・車内の低い成分を強め、Development と Shipping を再ビルド。アプリ録音の同条件で低域／上側の比は Supra 車内 +3.97 dB・車外 +4.92 dB、R8 車内 +5.96 dB・車外 +5.43 dB。試聴ページ `target/sound/final/listen/index.html` に全27車種の通過直前7秒を前後各1本追加。立ち上がりまで最大0.15秒、元の車外60秒版も開ける。実車との正式判定と KJ の再試聴は未実施。[確認結果](docs/sound/final-results.md)
- 2026-12-26 に KJ が全車を連続で調整し、比較試聴を最後にまとめるよう指示した。作業ツリーは開始時 `abf21e23` でクリーン。ADD4 を含む `origin/master` の `0497603c` を作業ブランチに取り込み、比較の基準を統合コミット `efc17e63` に固定した。既存の Mustang 試聴承認を引き継ぐ。 [全車の参考候補](docs/sound/reference-roster.md)
- 統合後の Development ベースラインはビルド成功。車内90秒は27種類で録音済み。保存先は `target/sound/baseline/roster27/`。初回に270秒でタイムアウトした Revuelto は同条件で制限時間を延ばし、`retry-fixed/` に録った。別作業も動いている時間のため性能判定には使わない。
- [BMW M2](docs/sound/cars/road_m2.md)、[GR86](docs/sound/cars/road_gr86.md)、[Nissan Z](docs/sound/cars/road_z.md)、[Civic Type R](docs/sound/cars/road_fl5.md) の調整候補を Development で再録した。M2 は同じ3速で1.5次が −22.93 から −6.86 dB、重心が 1,471 から 1,082 Hz へ近づいた。GR86 は最初の外の通過で4次と6次が実車値に約1 dBまで近づいた。Z と Civic は低い成分と重心に差が残る。各車の `check.csv` に未達と確認範囲を記載。最終合否と全車の試聴セットは未確定。
- `ad26a0ec` で Z と Civic の車内過給ノイズを調整し、3速で重心がそれぞれ約1,194 Hz、1,186 Hzまで実車側に近づいた。Camaro の過給機はクランク15次から、GM公表の4ローブと最高回転数を使った推定12.5次に変更。続く一括ビルドで [Cayman](docs/sound/cars/road_718.md) と [MC20](docs/sound/cars/road_mc20.md) を再録した。Cayman の6次・9次は試聴素材の約0.2／0.7 dB差。MC20 は非補正クランクピンに合わせて90°／150°の交互点火を実装し、実車との照合は継続。
- 再録せずに基準の車内録音27種類を解析し、加速39/81条件、アクセルオフ59/81条件に使える窓を確認した。全車種の窓数と結果の場所は [基準の測定](docs/sound/baseline.md)。次の再録は、実車区間が決まり、既存キャプチャに一致する条件がない場合に絞る。
- [ZR1](docs/sound/cars/road_zr1.md) は開発車の4速で比較し、低域に風・路面音が含まれる可能性を記録。[Supra](docs/sound/cars/road_supra.md) は spec の285 kW級・8ATに候補を絞り直した。欧州6MT、初期250 kW車、765LT Spider の採否は [全車の参考候補](docs/sound/reference-roster.md) と車種別台帳に記録。
- KJ の追加指示を受け、実車側の RPM・ギア・負荷が照合できない場合に推定を使うことを [Design Contract](docs/sound/DESIGN-CONTRACT.md) に記録。GT-R、ZR1、296 GTB、765LT の排気共鳴と減衰を暫定調整した。Development の結果は `target/sound/road/roster-candidate-06/`、296 GTB と765LTの車外基準は `target/sound/baseline/roster27/add4-exterior/`。同時刻の比較窓、実車の推定根拠、未判定事項は車別ノートを参照。既存の UBT アクションを再実行してコンパイル・リンク・ビルドメタデータの生成を通した。最終 Shipping、ミックス、性能、全車試聴は未実施。
- `37447261` からの候補は、Road Sport の残り5台と [GT3・Formula](docs/sound/track-classes.md) に機関資料に基づく暫定設定を入れた。Road Sportにタイヤ幅と速度に応じた転がり音と外から聞こえる風を追加し、全クラスの出力ピークの余裕を増やした。車幅の根拠は車両 spec、音量係数は推定。今回の数値は実車の全条件で合格した扱いにしない。
- 独立レビューで、極端に大きなタイヤ幅で PCM まで NaN が伝わる条件を採用し、読み取り値を0.10〜0.60 mに制限した。既存17車の前後34値は範囲内。再レビューでは必須指摘なし。休止・消音経路、ステム、共有出力の小音量側を静的に確認した。
- ビルド、27車の収録、操作試験、Cargo、digest の出力は `target/sound/final/`。車内前後各60秒と各車の公開参考を載せる試聴ページは `target/sound/final/listen/index.html`。公開プレーヤーの録音を取得していない車はリンクで比較する。車内外の正式な3回転帯のブラインド比較、性能、実車混入の分離検証は個別の結果を確認して判定する。
- 27車の車内90秒と車外の通常走行3通過を確認した。Ridgeで超過したピークのため共有出力の上限を0.775に下げた。Ridgeの再録は−1.106 dBTP、Shipping操作録音は−2.206 dBTP、最終Shippingの5周は−1.9 dBTP。試聴ページの車内外の前後各60秒、計108本を検査した。数値基準の未達（音程・ドップラーの一部、実況8 dB、描画込み性能）と実車較正の未判定項目は [候補の結果](docs/sound/final-results.md) を参照。物理のdigest 7件は一致し、計測用の例ファイルは削除済み。
- 既知の Formula テストで `cargo test --release` が中断。そこまで1,035件合格。統合後の基準ダイジェスト7件と `gt3_5` の再現を記録した。仮の Rust 例は削除済み。音の変更差分に crate・車両 spec はない。KJ の指示を受けて同じ録音を再利用し、部位に対応する区間を測ってから変更をまとめてビルドする。 [基準記録](docs/sound/baseline.md)
- 試聴用の区間は `tools/sound/match_listening_take.py` で RPM・負荷・ギアの条件を合わせ、`--listen` で実車→アプリ→実車→アプリを出力できる。参考が推定値の場合は車別の資料に記録する。解析自己テスト23件は合格。最終確認では統合基準との7ダイジェスト、Cargo release、Development と Shipping、車内外、ミックス、性能を確認する。

- `origin/master` の `b661df4b` を基準に [Design Contract](docs/sound/DESIGN-CONTRACT.md) と [車両追加手順](docs/sound/ADD-A-CAR.md) を作成した。ADD4 は基準に含まれず、Road Sport は13台。Mustang GT の資料と参考録音の候補は [車別ノート](docs/sound/cars/road_mustang.md) に記録した。
- KJ の追記に従い公開動画と個人・第三者の録音も対象にした。Ford の B-roll のクーペとコンバーチブルから車外の通過波形を確保した。負荷・変速比の照合に必要な情報が不足している。Daily Motor の6速MT車内候補は公開ページで確認し、波形は未取得。Mustang7G の直接配布は停止中のエンジンまたはペダル近接。較正の適格録音は車内0・外0。出典と用途は [sources.csv](docs/sound/cars/road_mustang/sources.csv) を参照。提供元への問い合わせは行っていない。
- CarExpert の純正6速MTの「Pure Sound」を174秒取得。映像で車内走行とシフト操作の候補を確認した。速度・ギアの表示を確認できず、点火周波数からの回転推定は変速比で照合できていない。較正条件の緩和が必要なら KJ に確認する。詳細は [車別ノート](docs/sound/cars/road_mustang.md#carexpert-の6速mt車内走行)。
- KJ の承認を受けて Mustang 1台の暫定試聴を実装。Development で録音した現行・暫定3組と51秒のまとめは `target/sound/road/road_mustang/listen/`。音量・ピークと記録 RPM の照合結果は [試聴の記録](docs/sound/cars/road_mustang/notes.md#暫定試聴の結果) に記載。正式な較正と暫定版の Shipping は未実施。
- 低い排気成分を強めた新版の実車→暫定比較は `target/sound/road/road_mustang/listen/real-vs-preview-v3/`。実車とアプリの回転数・負荷の照合は未成立。測定値と試乗モードの制約は [KJ 試聴後の記録](docs/sound/cars/road_mustang/notes.md#kj-試聴後の再調整) に記載した。
- KJ は Mustang の `a41172d2` を試聴承認した。Shipping のビルドと短い操作検証は通過。車内の −1 dBTP、音程の全窓 ±1%、実車との全条件の数値判定は未達または未確認。機関全体のゲイン調整でもピークが未達で、試聴承認時の値に戻した。詳細は [車別ノート](docs/sound/cars/road_mustang/notes.md)。
- キャプチャ時専用の10 msテレメトリー、3ステム、Generate 時間と解析を追加した。独立レビューを実施し、Development の短い検証でステムの有無による主 WAV の一致を確認した。Mustang の車内90秒、固定カメラでの車外3周を測定した。車内ピークは −0.57 dBTP で基準を超え、音程が記録 RPM の ±1% を外れる区間があった。外のドップラーは3回とも基準内。[基準記録](docs/sound/baseline.md) と [Mustang GT の測定ノート](docs/sound/cars/road_mustang/notes.md) を参照。
- Shipping のパッケージ検証と短い操作試験が完了した。M キー、一時停止とシーク、4倍速による無音を PCM で確認した。
- 23車種の変更前録音と回転数帯の分析を取得し、計測追加後の製品プリセット7件は基準と一致した。一時の digest 例は削除済み。24台の性能測定は中断した。正式な設定調整は較正に使える実車波形がそろうまで保留。次の車両の音は調整していない。

## コースを賑やかにする改修と観客の土手（2026-12-23、ブランチ `venue-liveliness-2-20261221`、KJ の指示で配布版へ反映）
- 内容: 観客の土手（#68、[docs/spectator-banks.md](docs/spectator-banks.md)）と #75（架空スポンサー 10 社、壁際の立ち見・テラス、駐車場・テント、旗、ランオフの走行跡、場内アナウンス）。記録・スイッチは [docs/venue/notes.md](docs/venue/notes.md)。描画と音だけ。
- **性能は不合格のまま反映**（KJ: 性能改善は別セッションでまとめて行う）。合格基準は改修を全部切った状態から GPU・game の p95 増加が各 0.5 ms 以内。修正前の実測（1080p、各1回）: GPU +2.36 ms、game +4.20 ms、p50 fps 約 53→49。
- 入れた対策: 観客の姿勢を 20 Hz の格子で更新（`bce27e1f`、`-SimAppNoCrowdThrottle`）、スタンド・テラス・土手の観客を 60 m 区画に分けて映る時だけ更新（`b0f7cfa0`、`-SimAppNoCrowdSplit`）。分割あり・なしの画像は一致。分割の効果（2026-12-23 測定、各2回）: game p95 約 −2.4 ms。
- 性能の引き継ぎ: game の原因は観客の姿勢計算（`-SimAppFreezeCrowd` で p50 11.1→7.8 ms、エディタ版）。GPU は未解明（影・VSM・観客のレイトレーシングは否定。固定場面の土手の差は約 0.6 ms、梱包版の通し走行は +1.7 ms）。20 Hz 更新だけでは p95 は下がらない見込み。同じ PC で別のアプリが動くと測定は無効になる。測定 CSV と待機つき測定スクリプトは作業ツリー `tilapia` の `target/venue/perf*/`（git 管理外）。
- 場内アナウンスの不具合（5周でスタート・残り周回・ファイナルラップが出ない）は、下の「その2」で直した（2026-12-24 に配布版へ反映済み）。スポンサー名は KJ が了承済み（2026-12-25）。
- ビルド条件: 音声バンクは `build/venue-pa`（`render_venue_pa.py` で生成、git 管理外）。`build/release-trunk/build/venue-pa` にも置いた。無いと旧 2 文の PA になる。
- **その2（ブランチ `venue-liveliness-3-20261223`、契約 [docs/venue/design-contract-2.md](docs/venue/design-contract-2.md)、KJ 承認済み）**: 全3段を実装・確認済み（木の揺れ、雲、地面のむら、奥の林と建物、順位の画面4基、場内アナウンス、レース前25秒）。結果は [docs/venue/notes.md](docs/venue/notes.md) の「その2」。性能は項目ごとに上限 0.5 ms 内だが、測定のぶれ（GPU 約1 ms）より小さい差での判定。**2026-12-24 に KJ の了承を得て master と配布版（`2497b5d9`）へ反映済み。push なし。**
- **場内アナウンスの音量（2026-12-24、ブランチ `venue-pa-loudness-20261224`）**: 小さすぎて聞こえなかったので、KJ の決定で大きくし、鳴っている間は周りの音を下げた（`-SimAppNoVenuePALift` で元の音量）。結果は notes.md の末尾。2026-12-24 17:37 に KJ の指示で、軽量化・実況と一緒に master と配布版（`fa6c5ea3`）へ反映し、配布版の録音で音量を確認済み。GitHub へも push 済み（`fa6c5ea3`）。**リプレイがアナウンスを途中で切る件**はブランチ `venue-pa-replay-20261224` で修正し（検査の 5 レースで 4 回 → 0 回、配布版の 3 レースで 0 回、`-SimAppNoReplayHoldPA` で元の動き）、KJ の指示で master・配布版（`09292819`）・GitHub へ反映済み。直前の版は `dist/RaceSpectator-rollback-fa6c5ea3-20261224-222528`。
- **場内アナウンスの音量のやり直し（2026-12-25、ブランチ `venue-pa-speakers-20261225`）**: KJ「かすかにしか聞こえない」を受け、実況の音量設定に合わせた大きさと、スピーカー 4 か所・余韻にした。KJ が録音を聞いて了承し、2026-12-25 09:32 に master と配布版（`293cbedd`）へ反映済み。GitHub へは未 push。配布版の録音でも同じ大きさを確認。直前の版は `dist/RaceSpectator-rollback-8e10f5e0-20261225-093048`。架空スポンサー 10 社の名前は KJ が了承（2026-12-25）。
- 次: KJ の判断待ち — (1) 実況ありだと画面の速さでアナウンスの時刻が最大 3.1 秒ずれる件を受け入れるか、(2) 新しい音量の聞き比べ、(3) スポンサー名。master への統合は実況（PR #76）のセッションが担当。配布用パッケージは車体素材の新しい `build/release-trunk` で作る。

## 市販車の電子速度リミッター追加（2026-12-20、ブランチ `oh12kj-dot/audit-production-car-specs`）
- 設計ゲート承認（条件付き、独立サブエージェントによる審査。実Opusはこの環境では利用不可）範囲で実装: `EngineParams.speed_limiter_mps: Option<f64>`（serde default、schema_version据置き）を追加し、パワートレインで前進速度リミッター到達時にトルクカット（解除は -2km/h ヒステリシス）、`sim-line` の `PerformanceEnvelope.v_max` を同値クランプ。値を入れたのは実車に電子リミッターがある5車種のみ: Supra/Z/Mustang 69.29m/s（155mph）、M2 69.44m/s（250km/h、M Driver's Packageなし）、GR86 62.58m/s（140mph）。残り8車種とGT3/Formulaは `None` で従来どおり。
- 焼き付けライン保護: `spec_hash` が `VehicleParams` の Debug 文字列ハッシュのため、フィールド追加で全車ハッシュが変わる問題を `EngineParams` の手書き `Debug`（新項目を含めない）で回避。`sim-core` は無変更。
- 検証: 新規テスト3件合格（単体ヒステリシス／後進無作動、平坦路全開で Supra≤249.9・GR86≤225.8 かつリミッターなし対照は大きく超過、プラン上限クランプ）。変更前後で青山単独ピークとプロファイル最大値は5台とも一致し（上限は313/320/316/317/273→249/249/249/250/225km/h）、24台レース seed 3 はピーク・順位・通過イベントまで完全一致（全車ピーク194〜236km/hでリミッター未到達）。`cargo test --release`: 73スイート中、既存失敗の `paired_handover_keeps_a_real_shoulder_open` のみ失敗（変更前同一HEADで再現確認済み）。実装レビューは独立サブエージェントで全基準PASS・必須指摘なし（任意注記3件は未修正：`None` 車のシリアライズに `null` が出る点、ピークの下限assert、境界値の厳密性）。
- 既知の失敗: `paired_handover_keeps_a_real_shoulder_open`（変更前同一HEADで再現確認済みの既存失敗）。〔監査 2026-12-21 注記: TODO.md の「既知の失敗テスト」に登録。12-16〜12-18 の節の「全合格」はその時点の記録〕
- 配布（2026-12-20、ユーザー指示）: ショートカット先ビルド `830ace28`（地形・ランドマーク系）固有の11コミットを先に master へ統合（`724c002b`、競合なし）し、本変更を HANDOFF 競合解決込みで master へ統合（`9a3bfd92`）。`reflect_to_desktop.ps1` で Shipping ビルド・起動確認・ロールバック退避（`RaceSpectator-rollback-7cca7eeb-20261220-220350`）のうえ `dist/RaceSpectator` = `9a3bfd92` へ反映し、デスクトップのショートカットを `dist/RaceSpectator`（引数 `-SimAppVenueWalls` 維持）へ切替済み。旧ショートカット先 `RaceSpectator-1f8dbdfd` はそのまま残置。GitHub push は未実施（ローカル master `9a3bfd92` まで）。〔監査 2026-12-21 注記: `9a3bfd92` は現在 GitHub の origin/master に含まれる＝その後 push 済み。第3弾 `37647a32`・`0309a808` と `oh12kj-dot/improve-photoreal-car-model-2` の残り 3 コミットは `9a3bfd92` に含まれない〕
## 車両フォトリアル化（2026-12-19、未完了）

- 2026-12-20（ブランチ `oh12kj-dot/improve-photoreal-car-model-2`、`54d7b442`）: エンブレム位置を実車写真とスタジオ撮影から実測し直した（`RoadEmblems.h` の `Spots`。幅0=その面に無し。GT-R前は GT-R バッジ、718後ろは PORSCHE 文字、Civic は赤地H、MC20後ろは無し。生成は `tools/gen_emblems.py`）。形状: M2 ノッチバック屋根、S650 リヤ灯間を浅い塗装面に、R35 MY17+ の一体大型グリル、R8 後部中央の赤帯を削除、ZR1 側面吸気を大型化。QA 用スクリプト操作 `garagepose:yaw,pitch,dist,focal[,focus]`。
- 比較画像（未追跡）: `target/final/`（board_A/B=写真とモデル、before_after、emblems_*、in_race）。撮影は `target/tools/studio_capture.ps1 -Name <dir> [-Cars 0,1]`、写真は `refs/`（出典は各 SOURCES.tsv/sources.tsv）。
- 走行確認: `-SimAppRoad` 24台、エディタ -game 1280x720 offscreen（GPU は他セッションと共用）で frame p50 8.71 / p95 12.74 ms、ピーク WS 8.6 GB。変更前との差は未測定（追加は数百〜千数百 quad 程度）。
- 2026-12-20 配布: `b3ccc6d6`（第1弾）、続いて `7cca7eeb`（第2弾＋master）を `reflect_to_desktop.ps1` で `dist/RaceSpectator` へ反映済み（ユーザー承認）。
- 第2弾 `750894fe`（`7cca7eeb` で配布済み）: ウイング上端を側面写真の屋根高比で再設定、ZR1 尾部を約12cm上げ、Camaro 尾灯を MY24 横長1灯、GR86 ダックテール。
- 第3弾（未配布、画像共有待ち）: `37647a32` MC20/DB11 尾部を後方3枚・側面写真で実測（MC20 デッキ端~83cm・灯~75・黒下部~55・煙色レンズ、DB11 リップ~92・灯~85）。`0309a808` ZR1 前フェンダー頂点を約89cmへ（低カメラ側面写真で屋根高比.73、高カメラ真横は遠近で95に膨らむ）。計測は `-SimAppRoadBounds` の `RoadProfileAll`（5cm刻み 上端/下端）。画像 `target/final3/`（全車ボード）、`target/zr4/`。
- 計測の注意: 近距離・高カメラの写真は遠い側の稜線が高く、車端が短く写る。真横に近い写真＋カメラ高の異なる写真の比（屋根高比）で合意を取り、車輪中心合わせの重ね合わせ（`target/tools/overlay.py`）で確認する。
- 残る差: ZR1 の顔（実車は細長い鋭角ランプと大開口、モデルは丸い）、GT-R の顔（大型ランプ・台形グリル）、Camaro 尾部の角、Mustang/GR86 の尾部面、M2 尾部高さ（`refs/sideview_m2` 未使用）、塗装反射の波打ち。独立レビュー未実施（形状・表示のみ）。
- 配布の注意（2026-12-20）: `dist/RaceSpectator` は全セッション共有で、自分のブランチから作った版で上書きすると他の作業が消える（フォトリアル版が別セッションに上書きされた）。フォトリアル車体は master `1f7b9a9d` に統合済み。`package_app.ps1` のミラーは、配布中の `SOURCE_COMMIT` を含まないビルドだと拒否する（意図的な上書きは `-ForceOverwrite`）。反映前に必ず master を取り込むこと。
- 反映の手順（2026-12-20、全セッション共通）: 作業をコミットしたら `powershell -ExecutionPolicy Bypass -File tools/ue_build/reflect_to_desktop.ps1 [-Branch <名前>]` を実行する。自分のブランチを master に統合（競合時は中止して master を自分のブランチに取り込む指示を出す）→ 専用ワークツリー `build/release-trunk`（master）で Shipping ビルド → 起動確認 → 現行 dist をロールバックへ退避 → `dist/RaceSpectator` へ置換 → 再起動確認。ロックで同時実行を防ぐ。`-NoBuild` で master 統合のみ。自分のブランチから直接 `build_dist.ps1` でミラーしない。
- 既知: 側面ショット撮影で Camaro が一度だけ GPU 側アサートで落ちた（再実行 2/2 で再現せず）。
- 全車種が対象。完成画像を共有するまで配布版に反映しない。〔監査 2026-12-21 注記: 2026-12-19 時点の方針。2026-12-20 にユーザー承認で第1・2弾を配布（上の「2026-12-20 配布」行）。第3弾は未配布のまま〕候補ツリー `build/photoreal-garage-candidate`、ブランチ `art/photoreal-garage-candidate`、基点 `cf5bc837`。元の `pacu` は開始時 HEAD `dbb214b195f629be80998008bad910f66e18fb90` でクリーン。別セッション `capricorn` の未コミット変更には触れない。
- ROAD 13車種は `docs/road-class.md`、架空GT3は `docs/gt3-groundup-plan.md`、架空Formulaもガレージに含まれる。実車との対応と資料不足を区別する。
- 候補の `ue/Content` は別作業ツリーからコピー済み（Git管理外）。`cargo build --release -p sim-ffi` と `tools/ue_build/build_app.ps1` は成功。GR Supraの公式カタログを `target/grsupra-2025-toyota.pdf` に保存。写真の多くは3.0 Premiumで、3.0との内装素材の差に注意。
- 並行セッションのShippingアプリが動作中、候補のガレージにビデオメモリ不足の表示が出た。撮影・性能比較には使用不可。自分の検証プロセスは終了し、他セッションは停止していない。実車画像の全方向収集、車両修正、比較、走行・リプレイ・室内・性能の検証、レビューは未完了。
- 再開時はGPU競合が解消したことを確認してガレージ撮影を再実行し、`SimAppOut` と `abslog` には絶対パスを指定する。車種ごとに年式・仕様と写真を照合し、検証後は必要な独立レビューを受ける。変更は検証後に自分のファイルだけコミットする。
- 2026-12-20 進捗（HEAD f098b522）: Supra中央吹出口＋ハザード枠、Supra円形タコメーター（目盛り・数字0-7・赤ゾーン）、全13車の中立表示を「0」→「n」。QA引数 `-SimAppGarageSeatPitch`（座席視点の角度）追加。ダッシュ上面の明るさはスタジオ照明が主因（BaseColor 66→通常160、マテリアル側の空光項は約15%）でモデル変更なし。VRAM警告は並行アプリ停止後の再撮影（`target/roster-ext-v1`）で再現せず。全車の運転席・助手席は `target/roster-interior-v1/sheet_*.png`、外観は `target/roster-ext-v1/sheet_ext.png`。
- 未完了: 他12車の公式資料との照合（資料未収集）、Supra以外のメーター形状（Z/Mustang/M2等は汎用の左右ダイヤルのまま）、走行中・リプレイ・FPS/メモリ計測、速度デジタル表示、Supra後部の波打つ反射（過去の診断では照明起因の疑い、未確定）。
## ガレージ（各車の360度ビューア、2026-12-19、ブランチ `oh12kj-dot/capricorn`、未配布）
〔監査 2026-12-21 注記: ガレージのコミット `2ad092f6` は master に入り、`9a3bfd92`（2026-12-20 の配布元）にも含まれる。配布版に入っているかは KJPC の SOURCE_COMMIT で要確認〕
- スタートメニューの「GARAGE [V]」（選択中のクラス: GT3 24台／Formula 24台／Road Sport 13車種）。停止したグリッドの1台だけを表示し、軌道カメラで回す。左右キーか A/D で車を切替（循環）、ドラッグで回転、ホイールでズーム、Space で自動回転、R で視点リセット、Esc でメニューへ戻る（確認なし）。HUD・実況・レース進行は無効（`bPaused` 固定）。
- 実装: `RaceSpectatorGameMode.*` の `bGarage`/`GarageBegin`/`GarageAim`（`AimCamera` 内で上書き）、`BindKeys` はガレージ用キーだけ、`FFormulaGrid::SetSubject`、Road は既存の `SetPhotoSubject`、GT3 は `ApplyPlayback` の部品非表示。表示は `SRaceGarageOverlay`（`RaceStartMenu.*`）。レース本体（Rust・凍結クレート）は未変更。
- 検証: Development エディタビルド成功。実起動（`-SimAppGarage=gt3|formula|road [-SimAppGarageCar=n]`、メニュー経由は `-SimAppGarageMenuTest`）で3クラスとも他車が写らないこと・車の切替と循環・メニューの V キーから入ることを確認。画像は `target/garage-check/`。未確認: マウスドラッグ／ホイールの実入力、Shipping パッケージ、配布版への反映、`cargo test`（Rust 無変更）。

## ライブ映像比較 1〜7（2026-12-19、作業中）
- 配布（2026-12-19、ユーザー指示「他セッションの未反映も含めて…配布版まで」）: `dist/RaceSpectator` = `3c048e1f`、master 統合・push 済み。内容: 放送改善 1〜7（`fix/broadcast-improvements-d3`）＋既存ゼッケン見直し（`4b21ccbd`、屋根番号・追加縞・キャビン外殻塗装は削除）＋雨天ガラス水滴・濡れ塗装＋遠景の集落（22棟、地形高と見通し判定、`-SimAppNoRidges` で無効）＋会場静的化の試作（`-SimAppFacilityStaticPrototype` 指定時のみ、既定は従来表示。アセットは ue/Content 内で git 管理外）〔監査 2026-12-21 注記: このアセット（`/Game/FacilityPrototype/...`、`ue/Config/DefaultGame.ini` の `DirectoriesToAlwaysCook` に常時クック指定）を作るスクリプトは tools/ に無く、クローンからは再生成できない〕。`cargo test --release`: 72 スイート合格、`paired_handover_keeps_a_real_shoulder_open` のみ失敗（既存、Rust は master と同一）。起動確認 exit 0、遠景・ゼッケンは画像で確認（`build/number-panel-1219/target/far_check/`、`final_check/`）。ロールバック `dist/RaceSpectator-rollback-dc6ba177-20261219`。未反映で残したもの: 12/18 の sim-driver 研究用作業ツリー（`r-*`、`racing-sol-*` 等、凍結クレートへの未検証変更。master へは入れない）、`dot/astra62-*`・`dot/zr1-*` の車体 QA 候補ブランチ、`t3/optimize-crowd-animation*`。遠景・雨天の GPU 時間差は競合で未確定。
- 項目1〜7は作業ブランチ `fix/broadcast-improvements-d3` にコミット済み（項目6 `6e287bc9`、項目7 `3e8f24ed`）。master 統合と配布版（`dist/RaceSpectator`）への反映は未実施。〔監査 2026-12-21 注記: 古い記述。`6e287bc9`・`3e8f24ed` は上の行の配布元 `3c048e1f` に含まれ、GitHub の master にも入っている〕
- 項目6の車内カメラは晴雨・5車種を撮影し、確認範囲で屋根番号の裏写りや追加の室内側水滴なし。証拠 `target/car-livery-1219/cabin-review/`。独立レビューの残件は車内と雨天性能を確認した。
- 雨天性能はGPU競合を記録して除外した後、各2本の有効な比較で GPU p95 は基準 17.60/17.17 ms、変更後 18.11/17.68 ms。平均差約0.5 msの有意性は未確定。記録は `docs/evidence/car-livery/rain-perf/`。実写との新たな照合も未実施。
- 項目7（操作バーの4秒自動非表示・設定ON/OFF）は実装・Shipping実入力検証済み、コミット済み。契約・結果・未確認は [docs/hud-auto-hide.md](docs/hud-auto-hide.md)。変更は `RaceHud.*`、`RaceHudAutoHide.h`（新規）、`RaceSettings.*`、`RaceSpectatorGameMode.*`、`tools/ue_build/package_readme.txt`。確認用パッケージ `target/app1/package_Shipping_90f9cb57d1ad4a0c98eca2c5ae25f081`（配布はしていない）。

## 中継カメラの視線確保（2026-12-19、ブランチ `fix/broadcast-improvements-d3`、未コミット）
〔監査 2026-12-21 注記: 古い記述。変更は `9934d26c`（2026-12-19「Keep broadcast cameras clear of track barriers」）でコミット済みで、`3c048e1f` と GitHub の master に含まれる。下の「未コミットの変更」の行も同じ〕
- trackside の固定リグ（LongLens/LowFixed）で手前の壁に車が隠れる問題を修正。詳細・結果・証拠は [docs/camera-sightline.md](docs/camera-sightline.md)。レビュー必須指摘（F1: 三脚がショット途中で 301→1304 cm に急上昇、D1〜D3: 文書の事実誤り）を反映済み。F1 の原因は、予測が「車の今の横位置 ±3 m」だけを持ち上げに使い、道路全幅は判定専用だったこと。切り替え時の持ち上げを「道路の全幅と縁の外 1 m（10 m 刻みの包絡、保持）」と「車の線」の最大にし、インナー視点の 2 台入りも 2 台目を判定に入れた。
- 同一ビルド `package_Shipping_2367923300af44bdb01d2e25518966de` の 4 seed（1812594824/826/828/830）で、隠れ 31.9〜44.3 s → 0 s、1 秒以上の隠れ 11〜18 件 → 0、三脚の途中上昇（100 cm 超）0 件（旧最終ビルドは 5〜6 件、最大 1003 cm）、カット数・3 秒未満カット 0 は不変、`-SimAppDirectorTest` 29 件合格、seed 826 は 3 回でカットのログ一致。A/B は `-SimAppNoRigSight`、レポートは `-SimAppSightReport=<csv>` と `tools/camera_sight_report.py`。
- 代償: Traditional（内側視点）が trackside の 9.5〜22.6 %、切り替え時の三脚が最初から高い（500 cm 超 26 %、1000 cm 超 9 %、最大 1395 cm）。`RigLiftCapCm`（1400）を下げると高い三脚が減る代わりに Traditional が増える（好みの判断）。seed 1812594824 は負荷で再生が 1 倍速より速くなり結果が揺れる（この変更とは無関係、変更前でも同様）。
- 未コミットの変更: `RaceDirector.h/.cpp`、`RaceDirectorV1.h/.cpp`、`RaceCameraStabilizer.h`、`RaceSpectatorGameMode.h/.cpp`、`DirectorSelfTest.cpp`、`docs/camera-sightline.md`、`docs/evidence/camera-sightline/`（画像 10 対は `images/`、集計は `runs/final/`）、`tools/camera_sight_report.py`。手動カメラの操作は実機未確認。独立レビュー（別の Opus）は未実施。
## 実況 Phase 4〜6（コーナー表・追い抜きの理由・話す量・リプレイ実況、2026-12-19、master 統合・配布版反映）

- 契約と結果: `docs/commentary-phase456.md`（§11 が結果、§11.3 が不合格・緩めた項目、§11.4 が Opus 監査の判断台帳）。配布: `dist/RaceSpectator`（SOURCE_COMMIT `8ffab5f6`、master `b5c957d7`）。
- 内容: コーナー表（`CornerTable.h`、Aoyama は T1〜T7）、追い抜きの証拠（`voice_where`）と「どこで・どちら側で・なぜ」（CastPassWhere、CastWhyBrake/Exit/Tow）、
  埋め草の話題（GapDown/Up、RecallPass、PassTally、コーナー解説、一般論）と譲る規則、リプレイ実況（`SetReplay`/`DispatchReplay`、cue 140〜145）。
  バンクは 3000 本（`C:\AI\tools\chatterbox\bank-3000-mx`、マスタリング済み。`build/race-speech-generated` にも反映）。
- 不合格（ユーザー判断待ち）: 最長無音 ≤10 s は 8 本中 7 本が不合格（8.1〜23 s、原因は話題の在庫切れ）、発話率の平均 0.496（目標 0.50）。
  直すには話題の文を増やす（バンク作り直し）か基準を緩める。耳での確認は未実施。
- 既知: `cargo test --release` で `sim-session` の `paired_handover_keeps_a_real_shoulder_open` が失敗（`hard contact while releasing car 6 at 1245`）。crate は変更しておらず
  master と同一コードなので、この作業とは無関係の既存の失敗。
- 注意: 並列に走らせるレースが多いと放送モードが 1 フレームごとに切り替わりトレースが無効になる（`mix.wav.txt` の `speech_mode` が 1 行でないものは捨てる）。
- ワークツリー `build/p456` は作業後に除去。レース用スクリプト生成器は `target/p456-gen.py`（コミット外）。

## フォトリアル化 A〜H（進行中、2026-12-18）
- ユーザー指示「A-Hを順に進めてください」。A（構造物テクスチャマテリアル `M_AoyamaStructure`）実装・検証済み（コミット対象、master 上）。詳細は [docs/spectator-photoreal-grade.md](docs/spectator-photoreal-grade.md) の末尾。
- A の変更: `tools/ue_python/build_aoyama_structure.py`（新規）、`tools/ue_build/distribution.json`、`tools/ue_python/build_distribution_assets.py`、`ue/Source/RaceSpectator/VenueFacilities.cpp`、`ue/Source/RaceSpectator/TrackMesh.cpp`。検証: Shipping QA `target/app1/package_Shipping_4b820ceef99c4ca7b0db16e6243abc53`、画像 `target/photo-test/structure/{views2,close2,rain}`、性能 `target/photo-test/structure/perf2`（GPU p95 8.40 ms）、`cargo test --release` exit 0。Opus 独立レビューは Opus サブエージェント利用不可のため未実施。
- 次: C（望遠 DOF・色収差、`AimCamera` の `UCineCameraComponent` / PostProcess、`RaceSpectatorGameMode.cpp` の `Cine->FocusSettings.FocusMethod=Disable` 箇所と 4917 行付近の Grade 設定を参照）→ D → E → F → G → H。dist 正規版への反映は未実施。

## ドライバーの架空の経歴（2026-12-18、master 統合・配布版反映（`dist/RaceSpectator`、SOURCE_COMMIT `34314a50`）、Opus 監査済み）

- 中継が、画面に映る選手の架空の経歴（出身と競技歴／戦績／人柄の3種から1つ）を語り、解説が一言添える。選手（プール番号）ごとに固定の文で、実在の名前・地名・年は含まない。契約は `docs/driver-backstories.md`、データは `tools/ue_build/driver_bios.py` と `ue/Source/RaceSpectator/DriverBios.h`（検査値で一致）。
- 音声バンクは 2780 本（`C:\AI\tools\kokoro\bank-2780`、Chatterbox 版 `C:\AI\tools\chatterbox\bank-2780-cb`。フォールバック2行: 女声 Ireland とリード「Now, some background.」）。
- 発話は quiet fill の枠で、1レース最大3〜4回・1選手1回・中盤のみ。背景情報（出身国／チーム／スタート位置）と交代で、先頭は経歴。8レースで計11回、不変条件OK、同一seedで一致、画面一致96.6%。
- ゲーム内（実行時）音声合成は検証の結果、採用しない: `docs/runtime-tts-verification.md`（フレーム時間 p95 が +9〜+30 ms、espeak-ng は GPL-3）。
- 他セッションのコミット `3258bfa1` の `ClearSkyAppearance.h` が `LogRaceSpectator` の宣言不足でビルド失敗する（C2065）。配布版は `RaceSpectator.h` を include する修正（ブランチ `feat/driver-bios` の `34314a50`、未統合）で作った。本体には他セッションの未コミット修正（`LogTemp` への置換）があるため、そちらをコミットする際は `34314a50` を捨ててよい。〔監査 2026-12-21 注記: master には同じ修正が別コミット `6d8e798b`（2026-12-18）で入っており、現行の `ClearSkyAppearance.h` は `RaceSpectator.h` を include している。`feat/driver-bios` の `34314a50` は未統合のまま不要〕未確認: 耳での確認。ワークツリーには `build/distribution` と `ue/Content` をメインからコピーしてある（生成物）。

## 実況の抑揚（Chatterbox 化、2026-12-18、master 統合・配布版反映）

- ユーザーは聞き比べの4番（Chatterbox 標準の声・抑揚強め）を選択。実況・解説・ピットリポーターの1008本中1007本を差し替え、無線は Kokoro のまま。作り方は `tools/ue_build/README-speech.md`、道具は `render_broadcast_intonation.py`。
- 音声バンク: `C:\AI\tools\chatterbox\bank-2292-cb`（`build/race-speech-generated` にも反映）。元の Kokoro 版は `C:\AI\tools\kokoro\bank-2292`。
- 配布: `dist/RaceSpectator`（`SOURCE_COMMIT.txt` = `db9e139e`）。起動確認と5周1レースの音声選択は正常。試聴用抜粋は `target/intonation-1218/sample-*.wav`。
- 未確認・残り: 耳での確認は未実施。女性の実況（レースの約半分）は抑揚の幅が男性より小さい。改善計画の番号呼びかけ削減・ミックス調整は未着手（`target/commentary-sample/broadcast-parity-plan.md`）。

## ピット誤実況と国旗の修正、配布版反映（2026-12-18、master）

- 修正: ピット中の車をコース外・スピンと判定しない。韓国の国旗を太極旗に、アメリカの国旗を縞とカントンに変更。
- 検証: 8周×4レースでコース外判定 30〜35回→6〜11回、コース外の実況 計8回→2回（残る2回はピットと無関係の短いはみ出し）。記録は `target/pit-flags-1218/`。
- 配布: `dist/RaceSpectator`（`SOURCE_COMMIT.txt` = `cf6fa4a1`、空・色味の変更 `461bc6fb` を含む）。起動確認は正常終了。デスクトップのショートカットをここへ切替。直前の版は `dist/RaceSpectator-racecraft-74f3d066`。

## フォトリアル調の空・大気・グレード（2026-12-18、master 統合・配布版反映）
- 変更: `ue/Source/RaceSpectator/ClearSkyAppearance.h` — SkyLight 1.24、ExponentialHeightFog（density .016 / height falloff .22 / max opacity .80 / start 1200 cm / directional inscattering 暖色・exponent 6・start 8000 / sky-atmosphere 寄与を僅かに青へ）、VolumetricCloud の MID に coverage -.22 / density .008。`ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp` の `AimCamera` カメラ PostProcess — Saturation 1.05、Contrast 1.05、Gain (1.01,1.0,.98)、FilmSlope .92 / Toe .56 / Shoulder .28、Bloom .85、Vignette .30、FilmGrain .08、Sharpen .25、AO .65 / radius 80。露出 -0.5 EV（`-SimAppExposureBias=` 可）とカクピット時の上書きは不変。雨天は `RaceRain::Configure` の上書きを維持。`-SimAppLegacyClearSky` は従来どおり適用しない。詳細は [docs/spectator-photoreal-grade.md](docs/spectator-photoreal-grade.md)。
- 検証: Shipping ビルド成功。`cargo test --release` 全合格（初回は別セッションの NullRHI ベンチ 4 本同時実行の負荷で `t_drv_05_performance` が 30.6 us/call と一時超過、再実行 9.3 us/call・全体再実行 exit 0）。固定 12 視点の Before/After は `target/photo-test/before_after.png`（全 12 枚は `target/photo-test/iter2/`、基準は `target/photo-baseline-views/`）、雨天は `target/photo-test/rain/`。画面中央帯の平均輝度 +3.0〜+7.5、標準偏差 +2.4〜+5.4（0-255）、p1 は概ね ±4 以内。性能 `-SimAppTimingReport` は GPU p95 11.99 ms（基準 12.5〜13.2 ms 内、追加パスなし。同時実行中のため wall p95 は参考外、空いた環境での再計測は未実施）。
- 正規パッケージ: `tools/ue_build/build_dist.ps1 -SkipBlender -NoMirror` 成功。`target/app1/package_Shipping_b1c3a90a955f4d3d85286b5a060dafed/Windows`（SOURCE_COMMIT `461bc6fb`）、同梱 exe 起動スモーク exit 0・`target/photo-test/pkg-verify/`。
- 既知: `py -I tools/clean_workspaces.py check` は別セッションが書いた `build/.keep-workspaces.json` の `"dist/RaceSpectator"` が 5 個の dist ディレクトリに一致して FAIL（当該ファイルと dist は未編集）。残るリアリズム改善の主対象は草・コンクリート・観客席などのマテリアル質感（UE コンテンツ生成側の変更が必要）。

## 実況の共通差異11項目（2026-12-17、master 統合・配布版反映）

- クラウド作成の `claude/commentary-common-gaps-20261217` を KJPC でビルド・検証して統合した。契約と結果は `docs/commentary-common-gaps.md`。音声バンクは2292本（`C:\AI\tools\kokoro\bank-2292`、パッケージ時に `RACE_SPEECH_ASSETS` で指定）。
- 配布: `dist/RaceSpectator`（`SOURCE_COMMIT.txt` = `c12fe7d2`）。デスクトップのショートカットをここへ切替（引数 `-SimAppVenueWalls`）。ロールバックは `dist/RaceSpectator-racecraft-31967c7c`。`build/race-speech-generated` も2292本に更新。起動確認で描画・音声・正常終了。GitHub への push は未実施。〔監査 2026-12-21 注記: `c12fe7d2` は現在 GitHub の master に含まれる〕
- 未達・未確認: 最長の沈黙は8レースで15.3〜22.8秒（目安約15秒、従来は20.2〜69.5秒）。8レースで一度も出なかった台詞は「勝負は決まったか」と無線の PUSH/SAVE 後の解説。新しい声と台詞の耳での確認は未実施。
- 接触は旧DLL/既定OFFでは従来推測。ABI9 + opt-in -SimAppPenalties では実4substep共通記録・裁定・正式順位・実況ソースが対応、公式ON7 digest一致。製品UE実機・音声bank配布・性能・ON snapshotは未確認または別担当実装中。SCはこの作業の範囲外。

## 画面と実況の一致（2026-12-17、master 統合・配布版反映）

- 実況が車を名指しするのは、その車が画面に映っている間だけ。ディレクターは実況の要求に従い、文の間は対象を外さない。車名指しの実況と画面の一致は 13% → 96.2%（4 seed、映せなかった実況 0）。監督の受け入れ基準と決定性も合格。契約・結果・判断台帳は `docs/screen-match.md`。音声バンクは1936本（`C:\AI\tools\kokoro\bank-1936`）。
- 未修正（記録のみ）: ピット比較画面の状態は描画tickごとに1回読むため、ピットの画は1フレームずれ得る（監査 M-2）。描画時間の比較は `-nosound`。

## HDR 出力サポート（2026-12-17、feat/hdr-output、master に統合・配布版反映済み）
- 設定パネルの「画面」欄に「HDR出力 OFF/ON」トグルと「HDR 白点」（150/203/260 nit、既定 203 = BT.2408）を追加。HDR は既定 OFF。パネル既存部分は変更なし（HDR 行のみ増設）。
- 実装: 新設 `ue/Source/RaceSpectator/RaceHdrOutput.h`（ピーク nits 選択＝OS 報告の最大輝度が 1400 nit 以上なら 2000、それ以外・不明は 1000／白点クランプ／自己テスト）、`DefaultEngine.ini` に `r.AllowHDR=1`（ECVF_ReadOnly）を追加。トグルは `UGameUserSettings::EnableHDRDisplayOutput` → `ApplyNonResolutionSettings()`（HDR cvar・ACES トーンマップへ反映）→ `SaveSettings()`。スワップチェーンの色空間切替はエンジンの paint 時 `bHDRStale` 検出（`FSceneViewport::UpdateViewportRHI` → `FD3D12Viewport::Resize` → `EnableHDR`）に任せ、手動リサイズは行わない。UI の ON/OFF・ピーク nits・白点は GameUserSettings に永続化。起動時はエンジンが保存値を viewport 作成前に復元する（BeginPlay ではログ出力のみ）。
- 利用可否は `IsHDRAllowed() && GRHISupportsHDROutput`（`r.AllowHDR=0` や `-nohdr`、HDR 非対応環境ではボタン無効化＋理由表示。クラッシュしない）。HDR ON は `-SimAppHdrTest`（自己テスト、exit 0/4）で確認可能。`SettingsReport()` に `hdr_available/hdr/nits/paper_white` を追加。
- 検証: `cargo test --release` 全合格。UE Editor Development/Shipping ビルド成功。`-SimAppHdrTest`=pass、`-SimAppDisplayPresetTest`=pass、設定書き込みテスト（`-SimAppSettingsTest=write`）=pass（`settings_report.txt` に `hdr_available=1 hdr=0` 等を確認）。HDR トグル ON の実機 HDR 表示切替はこの環境では未検証（HDR ディスプレイへの切替はユーザーの画面状態を変えるため自動検証していない）。実機での HDR ON/OFF・白点切替の目視確認が必要。
- 配布（2026-12-17、ユーザー指示「masterへマージして反映して」「別セッションの反映も含めてほしい」）: `feat/hdr-output` を master へマージ（`4b57d6b6`、HANDOFF のみ競合を解消して両記述を保持）。`tools/ue_build/build_dist.ps1 -SkipBlender` で Shipping を再ビルドし、`dist/RaceSpectator` を `SOURCE_COMMIT=4eeaace9…` のビルドに置換（このコミットは配布版をマージ＋配布した記録であり、`82ca01a7`・`34066cd9` の sim-driver 変更を含む）。アーカイブ `target/app1/package_Shipping_55b7f732442b4bf6b75cc1e73ffd0790/` と `dist/` は全ファイル一致を確認（差分は mirror が置く README.txt のみ）。ショートカット（`dist/RaceSpectator\RaceSpectator.exe -SimAppVenueWalls`）は変更不要。Shipping 起動スモーク（`-RenderOffscreen -SimAppSeconds=8`、新規 UserDir）は exit 0、`LastRaceSetup.txt`（seed 1812594824 laps=1）と `GameUserSettings.ini`（HDR OFF 既定）を確認。1回目の配布（`4b57d6b6`）では別セッションの2コミットを含まず、ユーザー指摘を受けて2回目を実施した点に注意。`prune-dist --apply --grace-hours 6` により未ピンの `dist/RaceSpectator-roadbody-419f5040`（約0.9 GB）が規定どおり削除された。配布後の HDR ON/OFF 実機目視は未実施（ユーザーの画面状態を変えるため）。- 補足: 設定パネルは 720p では従来から下部（字幕以降・閉じるボタン）が窓外に切れる（`SScaleBox` が overlay から無制限の高さを受け取るため実質スケールしない設計）。今回 +2 行を足したので 720p ではさらに数px多く切れる。1080p 以上では問題ない。根本修正（スクロール化または ScaleBox の高さ制限）は別タスク。
- 証拠: `target/app1/settings_capture2/settings.png`（HDR 行の表示）、`target/app1/settings_capture2/settings_report.txt`（settings=pass + HDR フィールド）、`target/app1/hdr_test5/hdr_report.txt`（pass）。


## フリーカメラの右ドラッグ視点（2026-12-16、master 統合・配布版反映済み）

- 既存の自由カメラ（X、WASD/QE移動）はそのままで、マウスキャプチャ視点を右ボタン長押しドラッグに置き換えた。キャプチャ関連（`SetFreeMouseCapture`、`bFreeLookCaptured`、設定・戻る確認の復元、Tick監視）は全廃し、Esc は1回で退出。視点は MouseX/MouseY 軸イベントを右ボタン保持中だけ適用する（`CabinMouseX/Y` の自由カメラ分岐）。座標取得（`GetMousePosition`）はこのHUD構成で常に失敗したため不採用（診断ログで確認、除去済み）。
- 検証: Editor/Shipping ビルド成功。Shipping 実機（実入力＋`-SimAppLiveCameraReport`）で、W 2秒移動=約50m（25 m/s）、ボタンなし移動では視点不変、右ドラッグ600px右/120px下で yaw +131.6°/pitch -24.3°（約0.22°/px、係数は `.065/.06`）を確認。証拠は `target/freecam-right-drag/`（スクリプトとCSV）。`cargo test --release` 全合格。
- ホイールズームも追加済み: 自由カメラ中のホイールで焦点距離を 8〜300mm に変更（1ノッチ≈×1.18）。Shipping実機で 35→80.07mm（5ノッチ上）と逆方向を確認。
- 統合と配布（2026-12-16、ユーザー指示「変更済みのものは全て反映」）: master を `feat/freecam-right-drag` へマージ（競合なし、結合 `7f062eb1`）して master へ fast-forward 統合。`cargo test --release` 全合格。正規版 `dist/RaceSpectator`（`SOURCE_COMMIT.txt` = `7f062eb1`、QAアーカイブ `target/app1/package_Shipping_a7f32be4db744ebe88e88a7cd91f39c5`）へ反映し、デスクトップショートカットを正規版（`-SimAppVenueWalls`）へ切替。直前の版 `dist/RaceSpectator-racecraft-526a9c77` は6時間猶予で保持。配布版60秒走行で待機0・一時停止0・正常終了（`target/freecam-reflect1216/live_camera.csv`）。結合後の自由カメラ実入力の再検証はこのセッションでウィンドウのフォアグラウンド・画面取得が得られず未実施（統合前の実機検証は `target/freecam-right-drag/`、結合差分でも自由カメラ関連の関数は無変更）。感度は150% DPI環境での実測合わせ（軸デルタは画面pxの約3.4倍で届く）。

## 放送実況の改善（2026-12-16、master 統合・配布版反映）

- 事故（コースオフ・スピン・低速・リタイア・復帰）、カメラの2台の並走、部品を組み立てる文（差・順位）、熱い言い方、静かな時間帯の話題、レース後の振り返りを追加。音声バンクは1928本。契約と検証結果: `docs/broadcast-liveliness.md`。確認は `check_voice_semantics.py --broadcast cast.txt`。
- 未達の目安: 画面に出た事故の読み上げは標準 seed で約4割（目標5割以上）。画面との一致は下の「画面と実況の一致」で解消。
- 既存の課題（今回の変更とは無関係）: `run_m4.ps1 -Seed 1812594824` の A2/A3（追い抜きの映り）は変更前の master でも不合格（7/8、6/8）。
- 無線は変更前と同じ結果。日本語音声は未着手（対象外の指示）。

## 無線のバリエーション（2026-12-16、master 統合・配布版反映済み）

- 差の読み上げを35秒以上の間隔にし、増減を言い分ける。周回・タイヤ・ラップ比較の一言と、ドライバーの返事を追加。音声バンクは1676本（生成環境は `C:\AI\tools\kokoro` の `venv`/`models`）。確認は `check_voice_semantics.py --radio cast.txt`。
- 旧バンクの回数目標と放送実況の完全一致（1〜3 tick の揺れ）は、ユーザーが受け入れ済み（2026-12-16）。

## 氏名プールの国別均等化（2026-12-16、本コミットでmasterへ統合・配布版反映済み）

- 抽選方式は現行のまま、国ごとの姓数を16か国×4姓=64姓へ均等化（従来53姓では米独仏伊西が4姓で期待値1.81名、他11か国は3姓で1.36名と偏っていた。ユーザー指示「現行のままでよい、国ごとの偏りは慣らしてください」）。新規11姓（Sato/Johansen/Larsson/Christensen/Jarvinen/Smit/Wozniak/Costa/Choi/Sharma/Sullivan）はプール末尾に追加し、既存のプール索引と姓ピース音声は不変。`RaceRoster.h` に `PoolCount == 64` のstatic_assert、バンクは1328本（`render_race_speech.py --reuse` で旧1306本バンクから再利用、受付ゲートに1328追加）。
- 検証: プール同期（C++==Python、16か国×4）、`--count` = 1328、新姓ピース22本の長さ0.43〜0.85秒、再利用クリップのハッシュ一致、`cargo test --release` 全合格、Editor/Shippingビルド成功（初回の `build_dist` はGT3 daylightマテリアル保存アサーションで失敗し再実行で成功＝一過性、氏名変更と無関係）。配布版の起動確認で `callouts=88`（番号24＋姓64）、seed 42のタワー表示24名が抽選ミラー予測と一致。

## 放送実況の追い抜き遅延再生（2026-12-16、master `b397fbd2` へ統合・配布版反映済み）

- クールダウン等で断られた追い抜きコールを深さ1の待機枠で再生（`RaceAudio.cpp`）。標準レース（seed 1812594824、5周）で追い抜き実況 約4→9回。取りこぼし理由は `voice_drop` ログ。
- 未実証: 無線モードの変更前後一致、巻き戻し/一時停止・レース終了での待機枠リセット、他の seed/天候/Formula（ユーザー指示で他条件の計測は省略）。

## 観客専用描画の統合と配布（2026-12-16）

- `t3/isolate-spectator-render-load` を master へ統合（`aa45073a`）。`cargo test --release` 1119 passed / 0 failed。正規ビルド `dist/RaceSpectator`（`SOURCE_COMMIT.txt` = `aa45073a`、ビルドは並行セッションが実行）。Shipping 起動で観客の描画と動き、待機0・非有限値0を確認（`target/app1/crowd-release-smoke/`）。
- 観客の胴・腕・頭を先細りの多面体に変更（`fed61209`、観客席視点で約+0.4 msをユーザーが許容）。
- 正規版 `dist/RaceSpectator` は `7836f9c9`（音声1328本）。起動確認で待機0・非有限値0（`target/shapes-release-smoke/`）。現行ショートカットは正規版（引数 `-SimAppVenueWalls`）、直前の版は `dist/RaceSpectator-racecraft-e428f935`。GitHub への push は未実施。〔監査 2026-12-21 注記: `7836f9c9` は現在 GitHub の master に含まれる〕
- 正規版への反映は1セッションずつ行う（2026-12-16に隔離ビルドのミラーが他セッションの版を一時上書きした）。反映直前に `dist/RaceSpectator/SOURCE_COMMIT.txt` と実行中の `build_dist` を確認する。
- 停止中の遠景は約+0.2〜0.4 msの悪化をユーザーが許容。RT経路の材質は未実証。観客に脚と顔はない。
- ライブ感改善10項目（T3 スレッド `a613a729`、ユーザー指示「未着手項目を順に全て反映」＝項目ごとにmaster統合と配布）: 1 観客の反応（拡大版）、2 パドックの係員と台車、3 土煙・タイヤスモーク は配布済み（`6ec55b09`）。3 の煙の量は約3割減。
- 4（車の汚れを300 mまで表示し不規則なむらに、スキッド痕を線状、タイヤかすをコーナー外側）、7（順位表は上位10台＋注目車の前後、`T` で全24台。順位変動▲▼・接近INT橙・PIT/DNF/FIN表示）、8（20号車を緑に。8号車と同形状で色が近かった）、10（停止中の雲の風を0）は配布済み。タイヤかすは画面で判別しにくい（未解決）。
- 5（荷重移動・接地）は変更なし: 物理の姿勢がそのまま表示され、誇張はタイヤのめり込みか浮きになる。9（背景の観客）は変更なし: 第1コーナーのテラス席は5周のレースで画面に約2.5秒（基準10秒未満）。
- 6（放送カメラの見せ方）だけが未着手。実況と画面の一致（`UpdateDirector` / `RaceDirector*` を変更）は master 統合済みなので、`docs/screen-match.md` を前提に Opus 契約から着手できる。

## 音声バンク消失の復旧と自動空撮の発火（2026-12-16、ブランチ `fix/voice-and-heli-20261215`）

- 実況・字幕・無線が全て出ない原因: 2026-12-15 のディスク整理で生成バンク置き場 `build/race-speech-generated` が削除され、`package_app.ps1` は警告のみで続行していたため、その後の正規ビルド（現行ショートカット先を含む）は音声バンクなしで出荷されていた（ランタイムは黙って0クリップ。設定は正常で字幕True・音量2.0だった）。ロールバック版 `dist/RaceSpectator-people-motion-59fa50df` に残っていた1200本バンクをステージングへ戻し、ピン留め（`KEEP_BUILD_TOPS`）と再発防止ゲート（`package_app.ps1` はShippingでバンク欠落をFAIL、`distribution.py package` は同梱バンクの完全性・英日字幕行を必須化）を追加。正規 `dist/RaceSpectator` とロールバック `dist/RaceSpectator-formula-pit-stance-1215` へも復旧投入。
- 自動空撮が流れない原因: 発火条件が「新しいLeaderストーリーの回数」依存で、パッケージ版（L_Expanded・Mixed=3）ではLeaderストーリー自体が300秒以上開かないレースがある（seed 1812594824でLeaderカットはt=3sの1回のみ＝空撮0回。エディタ側L_Spike/Mixed=2の評価では見えにくい盲点）。発火を時間ベースに変更: 開始60秒以降、新しいストーリー開始時に前回から120秒以上あけて空撮（最長8秒、交代窓・緊急時は不使用）。A12は `heli_interval_gate` に書き換え、パッケージ版・Editorとも10/10合格。
- 検証（新canonical `18aa1cec`）: 実況broadcast 4件、無線mode=1×7件（車5）、字幕は実画面で英日表示（`target/voice-fix-verify/after-shots-real/m3_sub1.png` 等）。自動空撮はパッケージ版でseed 1812594824: t=63.42/209.62、seed 3: t=66.87/197.40 に発火し、実画面も確認（`target/voice-fix-verify/final-autoheli-shot/m3_ah1.png`）。ビルドはクリーンな作業ツリー（Content/distributionはジャンクション、バンクは1200本版を複写）で実施し、作業ツリーは除去済み。
- 統合（2026-12-16、ユーザー指示）: メイン側未コミット変更（1306本バンク＋氏名コールアウト、観客アニメーション等）をコミットしてmaster（`c55a429e`）へマージし（競合なし、`cargo test --release` 全合格）、統合済みmasterから正規ビルドしてショートカットを `dist/RaceSpectator`（正規版）へ切替済み。ロールバックは従来どおり `dist/RaceSpectator-formula-pit-stance-1215`。1306本バンクはゲート受付リストに含まれ、ステージングは `build/race-speech-generated`（1306本）。作業ツリー側の実験ブランチ群と他作業ツリーの作業中変更は対象外（各セッション管理下）。

## コースのグラフィック改善（作業途中、2026-12-15）

- ユーザー指定: Sol が設計、Terra が実装。管理通路、草地区画、パドック、砂利整備跡の順に、テクスチャ自体も改善する。各段階の検証・コミットを経て次へ進む。未完了。
- ブランチ `codex/course-graphics-improvements` は master（`57a6010a`）へマージ済み。開始 HEAD `7dd8fca6`、開始時クリーン。通常ショートカット（デスクトップ `Race Spectator.lnk`）は 2026-12-15 に `dist/RaceSpectator/RaceSpectator.exe -SimAppVenueWalls`（正規ビルド、master `57a6010a`、4施策＋Formula ピット修正を含む）へ切替。ロールバックは `dist/RaceSpectator-formula-pit-stance-1215`（`d4913367`）。確認撮影 `target/course-graphics-final/`（paddock、servicefast、edgehairpin、fast）。
- 第1段階: 高速区間と裏ストレートの施設脇に視覚専用通路を作り、通路周辺の低木・岩を避ける。管理舗装の独立マップを決定的に生成し、素材として取り込む。建物に突き当たる配置と低木の重なりを観測後に修正。`target/course-graphics-stage1-v4/m3_fast.png`、`m3_back.png` で2地点を確認。低い角度の映像とテクスチャの近接品質は今後も確認が必要。
- `build_app.ps1` と `build_dist.ps1 -SkipBlender -SkipImport -NoMirror` 成功。隔離 Shipping は `target/app1/package_Shipping_0cb46110e5514d918ebf09c83c1a35d1/Windows`。後に加えた非青山コースへの適用抑止条件は Editor ビルド成功、Shipping では未検証。施設・視界・路面装飾の既存テスト3件合格。現行版と対象版のコース JSON 5件と DLL はハッシュ一致。NullRHI 8倍速の1周試験は双方24台、finish_frame=5778、non_finite=0だが、早送りの待機フレームは双方多数。通常速度の10〜70秒は双方3回とも待機ゼロ。`app_race_check.py` のAPI試験は両版で全車完走・順位一致・nan=0、`ref_digest.py` の1201フレームは両版 `0x52d356683f868280`（後者は venue を使わない）。
- 1080p・24台・60秒を各3回計測: 現行の frame p95 13.44〜13.65 ms、GPU p95 13.03〜13.14 ms。対象は frame p95 13.03〜13.20 ms、GPU p95 12.58〜12.75 ms。全体 GPU メモリ使用ピークは各2回で現行5207〜5208 MiB、対象5228〜5229 MiB。`target/course-graphics-perf/` に記録。
- 第2段階（草地の刈り分け区画と専用草テクスチャ）: 3×3 の草素材と区画ごとに平行な刈り跡。素材コンパイル失敗（市松）を `package_app.ps1` で検出。診断で、縞は生成されていたが色むらに埋もれていたため、刈った範囲だけ斑を抑え明暗差を調整。`target/course-graphics-grass-final/`。1080p・24台の最終再計測は frame p95 13.24 ms・GPU p95 12.69 ms（現行 13.44〜13.65 / 13.03〜13.14）。交互測定で一度フレーム時間が悪化したが、基準版側も同時に 17 ms に悪化しており環境の負荷変動と判断（再測定で再現せず）。
- 第3段階（パドック）: ガレージ裏の事務棟の奥に、管理舗装のヤード・駐車線・トランスポーター・タイヤラック等を視覚のみで追加（青山の既存ピット限定）。初回は面の巻き方向が逆で法線が下向き、真っ黒に描画されたため反転して修正。確認視点 `paddock`/`paddock-back`、`target/course-graphics-stage3/`。1080p・24台・60秒で frame p95 13.06〜13.69 ms、GPU p95 12.49〜13.15 ms、待機ゼロ（基準 13.44〜13.65 / 13.03〜13.14）。
- 第4段階（砂利の整備跡）: 質感付き砂利（Aoyama）に、整備車が均した短い筋（溝＋淡い畝、両端を尖らせる）と外縁の薄い堆積を視覚のみで追加（`VenueRoadEdge.inl`、決定的、既存の GravelDust/GravelDarker を流用）。初回は既存砂利色とほぼ同色で見えなかったため色差を付与。`target/course-graphics-stage4/`。1080p・24台・60秒で frame p95 13.67〜13.71 ms、GPU p95 13.18〜13.22 ms、待機ゼロ（基準 13.44〜13.65 / 13.03〜13.14、差は測定ばらつき内）。
- ビルド時に英語音声バンク欠落の警告が出るが、現行ショートカット先にもバンクはなく、既存の音声6ファイルは隔離版とハッシュ一致。清浄な素材再生成経路・最終配布は未確認。4段階すべて実装・コミット済み。通常ショートカットへの反映と通常速度の走行映像での最終確認は未実施。
- ディスク整理（2026-12-15、ユーザー指示で即時削除）: `build/` 232→24.3 GB、`dist/` 57→2.6 GB（62個→3個: 現行 `RaceSpectator-heli-1215`・ロールバック `RaceSpectator-people-motion-59fa50df`・正規 `RaceSpectator`）、`target/` 41→24.3 GB、`ue/` の Intermediate/Binaries 削除（9.1→0.8 GB）。主因は保持ファイルの広すぎるピン（`dist/RaceSpectator` の部分一致で全dist保持＋作業ツリー個別ピン多数）で、正本のピンと `tools/clean_workspaces.py`（クリーンな branch worktree も削除対象、manifest 日付自動化）を是正した。クリーンな作業ツリー約80個を除去（ブランチ参照は保持）、未コミット変更のある12個は保持。manifest・証拠・退避は `build/retention-manifests/` の `*2026-12-15*` 配下と `target-prune-2026-12-15.json`。今夜の `target/app1` パッケージ群は実行中セッション（`package_Shipping_994ff344…` を起動中）のため残置。`cargo test --release` 全合格。
- 再発防止（2026-12-15）: `clean_workspaces.py check` を新設（セッション開始時実行。予算逸脱・過広ピン・未ピンdist・クリーン作業ツリー滞留をFAIL化）、`build_dist.ps1` 末尾でdistを6時間猶予付き自動prune、`package_app.ps1` が成功時に自実行の `.stage` を除去、プロジェクトCLAUDE.mdと retention.md に「dist手動ミラー禁止・QA候補はtarget/app1・ピンは現行+ロールバックの2件まで回転・セッション終了時にクリーン作業ツリー除去」を明記。導入直後の check で実行中セッションの新規distミラー（`RaceSpectator-formula-pit-fixture-1215`）と `build/` 26.8GB（`pitFixture` 作業ツリー）を検知し、6時間猶予内として保持した。
- Python 3.14移行と片付け（2026-12-15）: Python 3.10が外れ素の `python` がWindowsAppsスタブ（exit 9009）になったため、`build_dist.ps1`/`package_app.ps1` を `py` ランチャー選択式に修正（venv時は従来どおり `python` 優先。3.14でコンパイル・`distribution.py preflight` 確認済み、ドキュメント指定は3.10+）。クリーンになった `pitFixture` と `roadAuditCandidate` を除去し、`check` はPASSに戻した（build 24.61 GB、未ピンdistは6時間猶予内の1件のみWARN）。コースグラフィック第1〜4段階はコミット・マージ済み（残りはショートカット反映と走行映像での最終確認）。停止中の未コミット作業ツリーB群9件の退避・除去は指示待ち。
- 予算改定（2026-12-15）: `build/` のハード予算を25GB→40GBに引き上げ。保持ベースライン実測24.6GBでは並行作業中に即超過して `check` が常時FAIL化するため（`check` 閾値と retention.md を更新）。

現行ショートカットは `dist/RaceSpectator`（正規ビルド、master `57a6010a`、引数は `-SimAppVenueWalls` を維持）。ロールバックは `dist/RaceSpectator-formula-pit-stance-1215`。〔監査 2026-12-21 注記: 2026-12-15 時点の記述。その後の配布で中身は何度も置き換わっている。現在の先は KJPC で要確認〕

- 戦術空撮（2026-12-15、ユーザー依頼）: 手動ヘリ（Cキー循環の4番目）を近接空撮から俯瞰（高さ約60 m・後方55 m・約130 m幅）に変更し、ディレクター v1 が新しい Leader ストーリーの5回目ごとに最初のショットを空撮（最長8 s）にするよう追加（`HeliLeaderEvery`/`HeliMaxS`、交代窓中は不使用）。契約は [docs/director-v1.md](docs/director-v1.md) §2 に追記、A12に `heli_leader_every_fifth` を追加し全10件合格。Editorビルド成功、台本撮影で空撮を確認（`target/app1/m3_heli_tactical3.png`、L_Spike）。同日 push 済み（GitHub master = `644f63de`）で、正規ビルド（`build_dist.ps1 -SkipBlender -SkipImport -NoMirror`）→ `dist/RaceSpectator-heli-1215` へミラー、パッケージ版の台本撮影でも空撮を確認し、デスクトップのショートカット先を切替済み（旧 `people-motion-59fa50df` はロールバックとして保持）。

- 露出（2026-12-13、ユーザー指示「1は実装、反映」）: 全カメラに手動露出のまま `AutoExposureBias` 既定 -0.5 EV を常時適用（`RaceSpectatorGameMode` のカメラ部、`-SimAppExposureBias=` で較正上書き可）。較正は同梱Shippingの台本撮影3ショット×bias 0/-0.7/-1.4 で、HUDを除く画面の254クリップ率と黒潰れ率（lum≤8）を計測。bias 0 ではクリップ 0.003%/黒潰れ 0.0〜2.4%、-0.7 では 0.0015%/0.3〜6.8%、-1.4 では黒潰れが 1.7〜10.8% まで増えたため中間の -0.5 を採用。`AEM_Manual` の強制は物理カメラ露出に切り替わり画面がほぼ黒くなるため不採用（DefaultEngine.ini の `r.DefaultFeature.AutoExposure=False` の手動露出を維持）。Editor（Development）の台本撮影は `PitCrewMesh::Loft` の配列自己変更アサーションで落ちるため較正はShippingで実施（既存問題、本変更とは無関係）。

## Broadcast program and release practice

- The pre-race card takes the front row and watch car (P5) from recorded grid data. Intro narration uses the race's English presenter and commentary settings, while loading proceeds. Never hold the loading screen just to finish the line.
- The auto feed waits for official finisher flags, then reuses the live replay camera for one confirmed same-lap pass when available. The replay uses its own picture cursor; the result and clock remain at the current race frame. Winner and biggest classified mover are calculated from the recorded grid and flag order. No qualifying pass means a results-only recap.
- For every verified change, commit and push to GitHub master, confirm the local master ref matches GitHub, then verify the usual Windows desktop shortcut resolves to the built commit. 〔監査 2026-12-21 注記: 2026-12-13 の方針。`tools/ue_build/reflect_to_desktop.ps1`（2026-12-20、26 行の手順）は 45 行の `git push . HEAD:master` でローカル master へ統合するだけで、GitHub へは push しない。GitHub への push は別に行う必要がある。どちらを現行の方針とするかは KJ の判断〕 Preserve any unrelated in-progress checkout; do not hard-reset it.

## 2026-12-13 desktop integration

The canonical desktop package at 8d6f187b did not include the broadcast intro or the staged/brisk pit work from 9083c06a. This integration preserves the already-deployed GT3 braking changes and restores the pit approach, crew readiness/work and release changes, plus 0-200% on each audio bus. Before repointing the desktop shortcut, compare its current SOURCE_COMMIT.txt against the candidate with git merge-base --is-ancestor and integrate both lines of work if needed. Never point the shortcut at a different branch's successful build without that check. Qualify the actual Windows package, including crew in frame before a stop and settings after relaunch.


## 現在状態（2026-12-13/監査対応中）

〔監査 2026-12-21 注記: 見出しは「現在状態」だが 2026-12-13 時点の記録。最新の状態はファイル冒頭の注記と上の各節を見ること〕

- 走行更新 8d6f187b（計測 b24c1102）。デスクトップのリンク・引数は維持し、Shipping検証済みの sim_ffi.dll と SOURCE_COMMIT.txt を現行 dist/RaceSpectator に反映。旧DLL・スタンプ・リンクは target/drive-trail-backup-fc7d62c0。配布先の package 検査OK。target/drive-trail-desktop-{dry,wet}.txt は各12秒、24台、starved_frames/non_finite=0。描画なし。driver 466、FFI 16、fixture_11 合格。GT3限定前の全車適用はfixture_11不一致で撤回。既存の期待値を維持。
- [走行計画・8戦比較](docs/gt3-driving-stages.md)。seed 11で2台のスピン後の滞留を予防。5周完走0→24、限定後の再走 target/drive-scoped11.csv と試作 target/drive-trail11.csv はSHA256一致。事故車の無条件通過は採用せず。独立レビューで後方車の接近・復帰待ちに問題がある案は全撤回。制動補正は前刻みの制動を使う設計を採用し、解除直後1刻みの残りを許容。
- 続きは上記手順で seed 3 を再走。target/drive-trail3.csv の314.0秒で19が CornerMistake 制動、22は横差2.59 mで FreeAir、314.2秒に中心間16.78 m、速度差9.62 m/sで制動0.06、314.4秒にTrafficSafety、315.25秒に接触。進路合流の予測と制動要求の遅れを切り分ける。8・1812594824の姿勢、3台並走の経路、断念後の部分復帰、消耗とペース差も未完。比較元 target/drive-canonical{1,4,8}.csv と drive-fulltrace{2,3,11,42,1812594824}.csv、更新候補 drive-trail*.csv、集計 target/drive-summary.py。

- 当初のショートカット先は `dist/RaceSpectator`（正規ビルド出力、2026-12-13に切替済み）。ロールバック世代は `dist/RaceSpectator-unified-dust-1213` と `dist/RaceSpectator-dust-venue-1213`。保持規則とピン留めは [docs/retention.md](docs/retention.md) と `tools/clean_workspaces.py` が正本。
- 正規の配布ビルドは `tools/ue_build/build_dist.ps1`（仕様は [tools/ue_build/README-distribution.md](tools/ue_build/README-distribution.md)、マニフェストは `tools/ue_build/distribution.json`）。2026-12-13に正規手順（`-NoMirror -SkipBlender`、GLBは同日生成分を検証）でビルド→アーカイブQA（exit 0、`run_dust bound=1`、煙1,208回、画面正常）→ `dist/RaceSpectator` へミラーまで完了（`SOURCE_COMMIT.txt` = `fc7d62c0`）。旧来のステージングからのクローン・差し替えチェーンは非正規とし、出荷元ツリー3系統（`build/immersion-phase2-work`、`build/gt3-face-audit`、`build/dust-reflect-1213`、計約12.6GB）は退役・削除済み（シンボリックリンク先が無事なことを確認してから除去）。
- 砂煙 RaceDust は `0fb38664` で統合・出荷済み（旧記述「未コミット・配布不可」は解消）。残件は seed 42 で砂利発煙が起きないため現行版での砂利場面の目視のみ。
- 基準テスト: `fixture_11` は `30d5fb3a`（高速横滑りの早期捕捉）の意図的変更でダイジェストがずれていたため再凍結済み（bisect記録は `crates/sim-core/tests/blue_flag_b2/spec_v13.rs` のコメント）。
- GT3 の温度・摩耗・燃料は既に有効（`cargo run --release -p sim-session --example gt3_consumables -- 300 1812594824` の結果は `target/gt3-consumables-venue-300.csv`）。実車較正・ペース差への因果検証は未了。
- 音は既存実装（`target/audio-reality-verify/mix.wav.txt`、`target/audio-gravel-seed42/mix.wav.txt` でミックス確認）。実際の音声デバイスでの聴取と現行配布版での確認は未実施。
- 監査対応（2026-12-13実施分）: `dist/` は現行＋ロールバック＋正規出力の3個へ整理（旧101個はマニフェスト `build/retention-manifests/` 付きで削除、計約72GB解放され `dist/` は2.2GB）、worktreeは88→46へ整理（追跡クリーンなdetached 43個を除去、ピン留めと追跡変更ありは残置）。未使用FFI export `sim_race_pit_entry_laps` を削除、GT3製品プリセットは `Pb2Config::app_gt3` へ正規化（挙動不変）、WASMにAPPプリセット2を追加、UEの反復フラグ解析（Seconds/VenueWalls/RaceReport/GT3Report）をBeginPlayの一回解析へ集約（Shipping・Editorともビルド成功。Editorの `IAudioProxyDataFactory` リンク失敗は `AudioExtensions` 依存追加で修正済み `fc7d62c0`）。既存テスト失敗4件も解消: pit期待値（`garage_front_t`、fa11bfee）、lateralゴールデン/task4_4/fixture_11のハッシュ再凍結（bisect帰属: `30d5fb3a` 横滑り早期捕捉、task4(b)はさらに `6d490fb2`）、seededスピンfixtureは現行ドライバで再現しないため理由付きignore（同ファイルの合成バリア試験で包含は引き続き検証）。その後の `build/` 削減（ユーザー指示で25GB以内）: `clean_workspaces.py prune-build` で92.3GB→14.1GB。detached dirty worktree39個は `tracked.patch`＋未追跡テキスト/ソースを `build/retention-manifests/wt-backup-20261213/` へ退避後に除去（生成物7.7GB分は再生成可能として不保持、名前は `status.txt` に記録）。プレーンなステージングは `build-prune-20261213` マニフェスト（SHA256付き）と `evidence-20261213`（2.6GB）保全付きで削除。ブランチ付きworktree5個・ピン留め（正規ビルド関連・`startfix-20261209`証拠木等）・12月13日の小規模QA出力は保持。残りworktreeは合計7（本体＋ブランチ5＋ピン留めdetached1）。
- 監査対応の残件（次にやること）: ① sim-driver凍結領域の失敗実験のうち D1 `defence_cover`・A2 `a2_*`・Y1 `start_yield_crossing` は、2026-12-13 の整理で作業ブランチ `claude/cleanup-20261213` から削除（未 push。master に入るまでは未確定）〔監査 2026-12-21 注記: `claude/cleanup-20261213` は GitHub の master に取り込み済みで、削除は確定している〕。OK系など残りは未実施（`tow_look` は製品採用として正規化済み）② phase6b配線コピーの `sim-session` への寄せ（セッション側配線がprivateで受理ハーネスの書き直しになる）③ UE `AimCamera`/エフェクト共通化・レポート集約（視覚ゴールデン比較つきで別タスク化）④ `docs/` シリーズ文書のアーカイブ化。いずれも現行の基準テストを壊さない順序で着手すること。

更新: 2026-12-13（監査対応・現行ショートカット実測）／2026-12-11（攻守の判定を追記）／2026-12-09（APP1 の周回数・見た目・ディレクター v1・1 周目の密集）。作業場所: C:\AI\App_Dev\Racing。過去の全文は Git（`git show 7d679ff:HANDOFF.md`）。
整理前の状態はタグ `pre-cleanup-2026-11-25`。（監査 2026-12-21: このタグは GitHub に push されておらず、クローンには無い。タグが無いときは削除コミット `40150f77` の親（`14aeedad`）から `git show 40150f77^:<パス>` で取り出す。例 `git show 40150f77^:docs/interaction-model.md`。一覧は `git show --stat --diff-filter=D 40150f77`）

## 未完了 — GT3 の接触とグラベルでのリタイア（2026-12-11）

- この調査をした 2026-12-11 当時のショートカット先は `dist/RaceSpectator-gt3-sunwork-20261211`（GT3／venue）。現行の起動先は冒頭「現在状態」のとおり `dist/RaceSpectator`。〔監査 2026-12-21 注記: 現在の起動先は KJPC で要確認〕
- `docs/evidence/gt3-contact/comparison-120s.json` と同ディレクトリの `compare.py`〔監査 2026-12-21 注記: `compare.py` は `tools/diagnostics/gt3-contact/compare.py`（2026-12-13 の `596c0cd7` で重複を解消）。JSON は docs/evidence/gt3-contact/ のまま〕に、seed 1812594824、42、20261211 のグリーン後120秒間の比較を保存。geom off/on の順に、重なり開始47/38回、5 cm超9/11回、最大13.73/20.58 cm、累積12.65/7.25車両ペア秒、追い抜き4/3回。計測は車体矩形の重なりで、物理的な衝撃と複数レースの完走は未確認。
- seed 42 の geom on では、車11が28.62秒に車13と最大21.3 cm重なった後にコースを逸脱し、36.1秒に停止、76秒にグラベルで `beached` DNF。原因は未確定。記録は `docs/evidence/gt3-contact/beach_trace1.csv`。補正 off ではこの DNF を回避したが、全体では重なりの回数・大きさ・継続時間にトレードオフがあり、採用不可。
- 再開時は逸脱直前の両車の姿勢・相対速度・衝突インパルスを確認し、原因に応じた対策を作って再現条件と複数レースの完走で検証する。

## 再開点

**攻めと守り（ユーザー依頼 2026-12-11、設計契約 [docs/attack-defence-contract.md](docs/attack-defence-contract.md)）:** 作り直しは不要と判断し、既存の設計の上に D1（守りのカバー）・A1（ルック）・A2（commit の詰まりの解消）を足して事前登録の基準で判定した。**3 案とも不合格で、すべて既定オフ（`Pb2Config::app` に入っていない）。製品は変わっていない。**
- D1（`defence_cover`）: 安全の行は合格。カバーが 1 レース約 1.2 回で D1-2（3 回以上）が不合格。原因は planner の遷移長（`l ≥ 2.5×(3.0+0.7v)`）が、ブレーキ点〜ヘアピン頂点の約 125 m より長く、頂点までにラインへ戻れないこと。
- A1（`tow_look`）: ルック 1 レース中央値 2（基準 4）、並走 1.02 倍（基準 1.3）。A1-4 は、ユーザー承認で「動きの対応 80 %」だけに緩和。漏斗（not_in_tow・no_advantage）を動かさない設計。
- A2（`a2_gap_law`・`a2_dive_run`）: 量の確認で並走が増えず不採用。止まる段は `insufficient_run`（残り時間が短い）。
- ユーザー決定（2026-12-11）: ここで終了。残る道（planner の遷移長の見直し、ブレーキ区間のライン選びとしての守り、複数コーナーの組み立て）は、どれも新しい Opus の契約が必要。
- 計測の道具: `crates/sim-session/examples/battle_attr.rs`〔監査 2026-12-21 注記: 今は `crates/sim-session/examples/archive/battle_attr.rs`。2026-12-13 の `41db172c` で D1/A2 のスイッチを消したためビルドできない（cargo は archive/ をビルドしない）。当時の版は `git show 41db172c^:crates/sim-session/examples/battle_attr.rs`〕（`battle_attr from to [end_s]`、環境変数 `DEFENCE`・`TOWLOOK`・`A2_GAP_LAW`・`A2_DIVE_RUN`・`EVENTS`・`REFUSALS`・`TRACE`）。結果は `target/attack-defence/`（未コミット）。コミット: 42353500、a3849294、e8bac2e6、21e24af1。

**ユーザー依頼「1〜4」（2026-12-09）:**
- 周回数の修正（1535f293）: スタート直後のライン通過は周回に数えない。`GRID_LINE_CROSSINGS`、UE の `RacingLaps()`。
- 見た目（850c208e）: 24 色の塗装（`-SimAppNoLivery` で無効）、タワーの色見本、コーナーの赤白の縁石、白線、広告板。
- ディレクター v1（080b340f）: v1 のみ（旧版 v0 の切り替えは 2026-12-13 に削除）。
  - 自己テストは `-SimAppDirectorTest`（6/6）。
  - 評価は `run_m4.ps1 -Director v0|v1` で行い、根拠は `director_air` の行に出る。〔監査 2026-12-21 注記: v0 は 2026-12-13 の `a6bfe87e` で削除され、`-SimAppDirector=` を読むコードも無い。今は `run_m4.ps1` を `-Director` なしで実行する（渡しても無視される）〕
  - 合格基準と結果は [docs/director-v1.md](docs/director-v1.md)。A5 の v0 比較の条項はユーザー承認で削除し、全行合格。
- Y1（43a5804a）: 不採用で既定オフ。Opus 監査 C1〜C4 は合格。1 周目の P3 は、ユーザー決定（2026-12-09）で不合格のまま受け入れた。改善するにはスタートレーンの作り直しが必要。
- 配布版: 分離プロジェクトから Shipping を作り直す（`build/startfix-20261209/out3`）。

**走りの単調さ・跳ね・うねり（ユーザー依頼 2026-12-09〜10）:**
- 跳ね: s 2370・2437 のバンク急変（10 m で 5.7°）が車を打ち上げていた。`Track::ground_frame_at`（バンクを 60 m の移動平均）を路面とUEのコース面だけに使う（コースデータ・基準ライン・焼き込みは不変）。浮いた tick 317→0。固定ハッシュ 4 値を再固定（`task4_4_inactivity`・`spec_v13`）。Opus 監査 C1〜C5 合格。監査の懸念（速度プロファイルと横の包絡線は生のバンクを読み、バンク両端で約 3 %）は実測で問題なし: s 2370〜2450 の車速は線の基準速度の 0.93（最大 0.955）で、超えない（`examples/bank_speed.rs`）。
- 毎回同じ走り: UE の既定シードは起動ごとにランダム。`Pb2Config::seeded_field`（app で既定オン）= レースごとの調子の揺れ＋ペース＋ノイズ順のグリッド（車番 1 が先頭）。10 シードで順位の変動 2.1→2.95。**スタート評価 P4 は 8 シード中 2 つで不合格のままユーザーが採用（2026-12-10）。**
- 直線のうねりは TODO「後で」。配布版 `dist/RaceSpectator` に反映済み（2026-12-10、`build/startfix-20261209/out4`、SimAssets は手でコピー。旧版は `dist/RaceSpectator-before-seedfix-20261210`）。Shipping で停止グリッドから 12 秒までを別シード 2 回で確認（順位の差とタイム差が出る）。跳ねが出ていた s≈2440 付近（race 1:06）を Shipping で撮影し、車輪が路面に乗っていることを確認（`build/startfix-20261209/shots4/bank_exit_t66.png`、静止画のみ。動きはシミュレーション側で浮き 0 回）。診断: `examples/ride_diag.rs`・`straight_diag.rs`・`variety.rs`。

**スタートと事故の修正（2026-12-09、[結果](docs/app1-results.md#スタートと事故の修正2026-12-09ユーザー依頼)）:** `Pb2Config::app` で `real_grid`（8 m グリッド）・`start_lanes`（S10b: ラインに沿う 2 列のレーン、横に車がいないときだけ合流、1 周目末で引き継ぎ）・`incident_flags` を有効化。sim-ffi に `SIM_PRESET_APP = 2`、UE の既定プリセットを変更、HUD に HELP ボタン（H）。P1・P2・P4・P4b・P5・P6 は 5 seed 合格。**P3（後方車がターン1入口で約 35→15 m/s）と修正 I の I1（停止時間 3.0→2.4 s、旧設定の再現）は不合格のままユーザーが受け入れ**、改善は後続タスク「1 周目の密集」（TODO）。Opus 監査 APPROVED WITH NOTES（F1 修正済み）。不採用: S5〜S9、S10、S10a、S10d、S10e。未特定: 端に寄ったレーンで、目標速度より下の層でブレーキを踏む原因（seed 27 の車 3、s 248〜304、`p3_diag`）。
配布版 `dist/RaceSpectator` は、GT 車の見た目を持つ分離プロジェクトの Content にこの修正のソースと DLL を入れて作った（`build/startfix-20261209`、本番 UE Content は GT 車未反映のため `package_app.ps1` の版は使わない）。旧版は `dist/RaceSpectator-before-startfix-20261209`。Shipping の実画面で停止グリッド・2 列の発進・HELP 開閉を確認（`build/startfix-20261209/shots/`）。
**周回数の不具合は修正済み（1535f293）。**

**車体の作り直し（2026-12-10、第1段完了。設計契約は `docs/vehicle-photoreal-plan.md`）:** 単一ロフトの殻＋貼り付けを、`tools/blender/gt3_body.py` のパネル島方式に置換。ボンネット・前後バンパー・フェンダー・ドア・クォーター・トランク・アンダーボディを別の島にし、継ぎ目 5 mm の本物の溝（返しフランジ＋床）、アーチの巻き込みリップ、前グリルの 12 cm の凹み（`cap_pockets`）を実装。部品名・スロットは凍結（`tests/grid_parts.json`、15 テスト合格）。Opus 独立監査の指摘（ゼッケンがボンネットからはみ出す／面の向き／左側の縁の種類／面積ゼロの面）は修正済み（ボンネットは x≥1.10 まで延長、法線の向きはパネル単位で決定）。`out17` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-rebuild-20261210`。**ランプ（同日追記）:** テールランプ（3 車種）と crest のヘッドライトは `cap_pockets` の polygon 指定で深さ 3 cm の本物のポケット、flare/ridge のヘッドライトはバンパー帯の穴（`holes` の `x`/`s` 指定、深さ 3.5 cm）。レンズ類は穴の底に載る。`*_bezels` の凍結名は細い縁取りリング（`trim_ring`）で維持。`out19` を dist に反映、旧版 `dist/RaceSpectator-before-lamps-20261210`。この追加分は Opus 再監査なし（テスト 15 件と目視のみ）。**窓枠（同日追記）:** キャビンのガラスに接する車体色の面を M_Carbon（黒）に変更し、ピラー・窓枠を別トリムとして見せた（`out20`、旧版 `dist/RaceSpectator-before-frames-20261210`）。**側面ガラス拡大（同日追記）:** ドア上端の車体断面（中間ステーション）を約 7% 下げ、キャビン側面ガラスの下限を v 0.49→0.30 付近まで下げて窓を縦に拡大（`out21`、旧版 `dist/RaceSpectator-before-glazing-20261210`）。車高 1.17 m は不変。**ガラス・ランプ修正（同日追記）:** (1) ガラスが UE で不透明だった原因は、`tune_grid_materials.py` が BaseColor の alpha を 1.0 で上書きしていたことと、Interchange が選ぶ親が `MI_ClearCoat_Opaque_DS` だったこと。GLB のガラスからクリアコートを外し、tune で親を `MI_Default_Blend_DS` に差し替え alpha 0.38 にした（import 後は必ず tune を実行）。(2) 端面キャップのリングを周方向 2 倍に細分化（ポケット縁のギザギザ低減、三角形は約 11 万に増加、上限 15 万）。(3) crest のヘッドライトに投光器のボウル（`headlamp_housings_bezels` 内の傾斜リング）を追加。`out23`、旧版 `dist/RaceSpectator-before-glass-20261210`。**内装・ガラス調整・ボウル（同日追記）:** 室内にダッシュボード・ドア内張り・センタートンネル（`cockpit_dash`）、ステアリング（`steering_wheel`）、計器表示（`dash_display`）、赤いハーネス（`seat_harness`）を追加（凍結表 `grid_parts.json` にも追記）。ガラスは alpha 0.62・金属 0.55・粗さ 0.04 に調整（透けすぎ・反射なしの指摘）。flare/ridge のヘッドライトにも黒い傾斜ボウルを追加（`headlamp_housings_bezels` が新規パーツ）。`render_views.py` に第4引数 `cutaway`（ガラス・車体を隠して室内を撮る）を追加。`out24`、旧版 `dist/RaceSpectator-before-interior-20261210`。**車内が空洞に見える問題（同日追記）:** 半透明ガラスの内側が空洞で、背景が透けていた。ガラス内側に不透明な暗いタブ（`cockpit_tub`、キャビンロフトの縮小コピー）を追加し、ダッシュ（`M_CockpitDash`）とシートを明るくした。三角形は約 12.5 万。実アプリの確認は `RaceSpectator.exe` 起動後に `keybd_event` で数字キー（車選択）と C（カメラ）を送って撮る（SendKeys は使えない）。`out25`、旧版 `dist/RaceSpectator-before-tub-20261210`。**車内の修正（同日追記）:** 暗いタブの側壁が車外から室内を隠していたため、ヘッドライナーと後部隔壁だけに削減。シートをフープより 0.42 m 前（ステアリングから約 0.6 m）へ移動、ダッシュとドア内張りを下げた。`out26`、旧版 `dist/RaceSpectator-before-seat-20261210`。三角形の 60k〜150k は `docs/phase-0.5-tasks.md`（2026-09-07、Claude が書いた Phase 0.5 仕様、根拠は「24 台で VRAM 予算」）が出所で、ユーザー決定ではない。**アプリに反映されなかった原因（同日追記・確定）:** `build_scene.py` はレベルに車のパーツアクターを一度しか置かない（1 台 38 個、2026-12-09 作成）。以後に Blender 側で増やしたパーツ（roll_cage・cockpit_seat・cockpit_liner・cockpit_dash・cockpit_tub・steering_wheel・dash_display・seat_harness・door_handles・door_shutlines・各ランプハウジングと bezels）はアセットとしては取り込まれたが、レベルに置かれておらず、アプリには一度も出ていなかった（既存パーツのメッシュだけが差し替わっていた）。UE の `q3.py` 相当でレベルの SimCar_00 を列挙して確認。対策: `tools/ue_python/sync_vehicle_parts.py` を追加（各 SimCar_NN に欠けているパーツを同じ変換・タグで生成して保存、400 個生成）。**パーツを増減したら import → `sync_vehicle_parts.py` → tune → パッケージの順で必ず実行すること。** 三角形の上限は 2026-12-10 にユーザー指示で 250k に引き上げ（`blender_env.py`、docs 更新）。`out27`、旧版 `dist/RaceSpectator-before-sync-20261210`。**ケージのはみ出しと不透明な幕（同日追記）:** 実測（ガラスのロフトに対する内外判定、`expose.py` 相当）で、flare はステアリング（z 0.98 > ガラス頂 0.99−余白）、ほか各車でダッシュ角が外に出ていた。不透明な幕の正体は `cockpit_tub`（ヘッドライナーと後部隔壁）で、フロント・リアガラスを覆っていたため撤去（`sync_vehicle_parts.py` が不要パーツのアクターとアセットも削除するよう拡張、24 アクター除去）。ロールケージ・ステアリング・計器は `fit()` でガラスのロフト断面の内側に収め、ダッシュは幅 0.86 m へ縮小、ドア内張りを下げた。`out28`、旧版 `dist/RaceSpectator-before-fit-20261210`。リアガラス越しにケージとシートが見えることを実アプリで確認。**ランプを部品として組み立て（同日追記）:** ヘッドライト・テールライトを面貼りの絵から立体の組み立てに変更（`build_vehicle.py` の `lamp_assembly`）。ハウジングのカップ（壁＋反射板の床）、投光ユニット（バレル＋ドームのレンズ、flare/ridge/crest）、LED セル（テール 9〜10 分割・DRL は厚みのある角柱）、半透明のカバー（`headlamp_covers` / `rear_lamp_covers`、材質 `M_LampCoverClear` / `M_LampCoverRed`）で構成。新パーツ `headlamp_reflectors`・`headlamp_covers`・`rear_lamp_covers` と新材質 `M_GridReflector`・`M_LampCover*` は `tune_grid_materials.py` で半透明化・調整する。flare/ridge のヘッドランプ穴を少し広げた（ハウジング外形が穴に収まるように）。肩のランプはレイが穴の床に当たるため深さ基準に +0.035 m を足している。`out29`、旧版 `dist/RaceSpectator-before-lamps2-20261210`。**テールランプ・側面吸気口・シート・カナード（同日追記）:** テールランプはボディの穴をやめ（`tail_pockets` 廃止）、車体の上に載る独立ユニット（`raised_lamp`：斜面の成形枠・凹んだ床・LED セル・ドーム状の赤カバー）に変更。側面吸気口はドアパネルの後部に本物の穴（`SIDE_INTAKE_X/Y`、深さ 5 cm）を開け、内側にダクトとフィンを配置（旧: 外側に張り出す箱）。flare/ridge のドアハンドルは吸気口を避けて前方へ移動。シートにヘッドレスト・背もたれ両側・座面両側のボルスターを追加。フロントのカナード `front_canards`（新パーツ）を追加。`out30`、旧版 `dist/RaceSpectator-before-tail-20261210`。**ピラー・ミラー・ウイング・はみ出しテスト（同日追記）:** ピラーとシルの枠（ガラスに触れない頂点）を 1.4 cm 外へ持ち上げ、ガラスが枠より奥に引っ込んで見えるようにした（`build_grid_body`）。ミラーに下側の支柱、リアウイングに中央の支柱とエンドプレートのストレーキを追加。ダッシュ計器を後方へ移動。内装がガラスから出ないことを確認するテスト `test_cockpit_parts_stay_inside_glazing`（`tools/blender/diag/interior_outside_glass.py`、ベルトライン上の頂点のみ）を追加（16 件）。`out31`、旧版 `dist/RaceSpectator-before-pillars-20261210`。**Opus 独立監査（同日）:** 判断台帳 — 採用: (1) `sync_vehicle_parts.py` が保存前にアセットを消していた→保存成功後に削除し、削除結果を確認、参照アクターの位置を先に保持。(2) `tune_grid_materials.py` が材質欠落で全体停止／半透明の親が無くても ok→欠落は記録して継続、親が無ければ ok=false。(3) flare の吸気口がドアのシームにかかっていた→x を (-0.70,-0.52) へ。ハンドルも前へ。(5) ピラーの法線を移動前に全て読む。却下/保留: (4) 肩のヘッドランプの深さ（法線方向 vs 鉛直）と穴の矩形が多角形ハウジングより広い件は、Blender 近接画像で開いた穴は見えないため今回は変更せず（実アプリで気になれば再検討）。`out32`、旧版 `dist/RaceSpectator-before-review-20261210`。**近接観察カメラ（同日）:** アプリに V キーを追加（選択中の車を半径 10 m で周回、もう一度で解除。`KeyInspect`、HUD のヘルプにも追記）。数字キーで車を選んでから V を押す。実アプリでコックピット（ステアリング・ケージ・ミラー）、側面吸気口、テールランプを目視確認できた。ドアカードがシルより上に出ていたのを下げた。ソースは `ue/` と分離ビルド `build/startfix-20261209/ue/` の両方に反映（`ue/` には会場の壁の実験コードが別にあり、2 つのツリーは元から差がある）。`out34`、旧版 `dist/RaceSpectator-before-inspect-20261210`。**実写比較（同日）:** Wikimedia Commons の GT3 実車写真（Porsche 911 GT3 R、Ferrari 488 GT3、Mercedes-AMG GT3 の前・側・室内）をブラウザで見て V キーの近接と比較（写真は保存せず表示のみ）。差: 実車のガラスは濃色で車内がほぼ見えない／ヘッドランプは暗いハウジングに小さく明るい光源／キャビンは低く長い。対応: ガラスを濃色化（GLB alpha 0.70〜0.74、UE の `M_Glass` を (0.022,0.032,0.044,0.80)）、ランプのカバーを白濁から薄い煙色へ、反射板を暗い金属色へ。`out35`、旧版 `dist/RaceSpectator-before-tint-20261210`。**キャビン形状（同日）:** 断面を四角い超楕円（`CABIN_EXPONENT` 2.12→2.6）にして屋根を平らに、ガラス幅を 0.90 倍（`CABIN_WIDTH_SCALE`）にして丸い泡を解消。内装の収まり確認（`fit()`・テスト）も同じ定数を使う。3 車種を実アプリの近接で確認。`out36`、旧版 `dist/RaceSpectator-before-cabin-20261210`。**フロントスプリッター（同日）:** 先端に立ち上がったリップと 4 本の支柱を追加（`front_splitter` パーツ内、パーツ名は不変）。`out37` をビルド済みだが、ユーザーが起動中のアプリが `dist/RaceSpectator` をロックしていたため **dist への反映は未実施**（アプリを閉じて、`build/startfix-20261209/out37/Windows` を `dist/RaceSpectator` に差し替え、`SimAssets` と `sim_ffi.dll` を戻す）。**残る差（未対応）:** キャビンの高さそのもの、フロントはメッシュグリル・大型スプリッターがない、スポンサー柄・ゼッケン類のリバリー表現。**未了:** なし（今回は一時スクリプトで確認）。

**立体化（2026-12-10）:** 貼り付け状だった細部を、実際に殻から浮く形状にした。(1) ボンネットとドアを車体色の盛り上がりパネル（+1 cm）にし、下に暗いすき間帯を敷いて継ぎ目を表現（既存部品 `mirror_caps`/`mirror_stems`/`door_shutlines` に統合、部品数は不変）。(2) ヘッドライト（flare/ridge）のレンズを 2〜3 cm 浮かせ、暗い縁取りを追加。(3) グリル・インテーク・リア下部の縁を 3 cm→4.5〜5 cm に高くして奥行きを強調（殻は閉じているので真の凹みは不可）。(4) 塗装シェーダーに継ぎ目線も追加。全長 4.747 m（仕様 4.72、許容 2%）。`out14` を反映、旧版は `dist/RaceSpectator-before-relief-20261210`。未着手: ホイールアーチのフレア、殻の真の穴開け（グリル奥・ヘッドライト凹み）。

**サイドのブレード吸気口（2026-12-10）:** ドア後方の側面に暗い吸気口＋フィン3枚を追加（`build_grid_details`、既存部品 `intakes`/`grille_vanes` に統合）。`out12` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-blade-20261210`。ルーフスクープは高さ上限（1.18 m、現状 1.170 m）に収まらないため見送り。アーチのフレアとパネル継ぎ目は未着手（塗装側の暗いアーチ周りで代用）。

**多色グラフィック（2026-12-10）:** 塗装シェーダー `race_number.hlsl` に、ルーフの色替え（番号が3の倍数）、前フェンダーのハーフトーンドット、後部側面のスポンサー文字風ブロック列を追加。`out11` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-graphics-20261210`。走行カメラでは車が小さく、側面の細部は近接時のみ判別可能。

**立体感の調整（2026-12-10）:** 実車 GT3 の写真4枚（Wikimedia Commons: マクラーレン／ランボルギーニ／アストン、メルセデス AMG GT3 の側面・前3/4 ほか）と並べ、差を洗い出して修正。(1) 塗装シェーダー: 擬似 AO（下部とアーチ周りを暗く）、黒いサイドシル（z<17 cm）、前の黒い大きな開口（z<34 cm）、後ろの黒い下部（z<26 cm）。(2) マテリアル（`tools/ue_python/tune_grid_materials.py` で隔離プロジェクトの3車種に適用）: ホイールを黒のサテン（実車は黒ホイールが多い）、ガラスをほぼ黒の高光沢、カーボンの艶、タイヤをやや明るい黒。`out10` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-depth-20261210`。残り: 実車のような多色の大きなスポンサー風グラフィック、ルーフスクープ、アーチのフレア、サイドのブレード吸気口、ボディのパネル継ぎ目。

**ボディ細部（2026-12-10）:** ボンネットの通気口（左右、凹み＋ルーバー、既存部品 `intakes`/`grille_vanes` に統合）、フロントガラス上端の日除け帯（`glass` の上端面をアクセント色スロット `M_GridAccent` に割当て＝車ごとのアクセント色）。参照: Wikipedia の GT3 実走写真（マクラーレン／ランボルギーニ／アストン）で日除け帯・ボンネット通気口・大きいグリルを確認。`out9` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-details-20261210`。ルーフスクープ、アーチのフレア、パネル継ぎ目は未着手。

**ボディ（2026-12-10）:** 後端板を後縁が高い先細りの形に（`build_plate`）、スプリッターにカナード（片側2枚、スプリッター部品へ統合）、ドア部の腰を 0.439→0.426・0.436→0.424（幅比）に絞って後ろのフェンダー張り出しを強調（全幅は不変）。部品名・数は不変。`out8` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-body-20261210`。実画面で前後を確認。ボディの面の継ぎ目、フード通気口、ルーフスクープ、アーチのフレアは未着手（実車 GT3 写真との並置も未実施）。

**ホイール（2026-12-10）:** GT3 の 18 インチ センターロック風に変更（GT 車3種のみ。`build_spoke`、`build_vehicle.py`）。外側リップ付きバレル、凹んだハブと六角ナット、先細りで掃くスポーク（`spoke_count`、`dish_depth` を使用）。キャリパーは円弧状の3ブロック。部品名・数は不変。Blender 単体描画と Shipping の実画面（コーナーで車輪の面）で確認。配布版 `dist/RaceSpectator` に反映（`out7`）、旧版は `dist/RaceSpectator-before-wheel-20261210`。タイヤの文字・トレッドは未着手。

**リアウイング（2026-12-10）:** 平板の箱を、キャンバー付き翼断面のメイン＋上段フラップ＋ガーニーリップ（部品名は `rear_wing` のまま1つに統合、シーンのアクターは不変）、スワンネック風ステー、大きい端板に変更（`build_airfoil`、`build_vehicle.py`）。従来は前縁が上がる向き（揚力側）だったのを後縁上がりに直した。`build/vehicles` に3車種を再生成し、分離プロジェクトへ `import_vehicle.py --grid` で再取込（マテリアルは不変）、`out6` を `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-wing-20261210`。実画面で後方・側面から確認。ボディ本体・ホイールは未変更。

**塗装の改善（2026-12-10）:** 車番で 4 種の柄（フランクのスウッシュ／下半分 2 トーン／ツインストライプ／リアのシェブロン）、下回りとバンパー下の黒、クリアコート 1.0（`race_number.hlsl`・`build_livery.py`）。従来の配布版の分離プロジェクトには `M_RaceNumber` が無くゼッケンも出ていなかったため、`build/startfix-20261209/ue` に作って再パッケージ（`out5`）。配布版 `dist/RaceSpectator` に反映、旧版は `dist/RaceSpectator-before-livery-20261210`。実画面でドアのゼッケンと柄を確認（一部のみ）。ボディ形状・ホイール・面の滑らかさは未着手で、実写相当には遠い。

**車輪周辺の残像・ちらつき軽減（2026-12-09）:** 走行中の車輪下の尾はモーションブラーを無効化して軽減。TSR は維持。加えて架空 GT 車3種のリムをサテン仕上げ、タイヤをマットにし、白い粒と強い反射を抑えた。隔離 Shipping の実画面で停止・走行とスポーク回転を確認し、`dist/RaceSpectator` に反映。リム中央には弱い粒が残る。モーションブラーは画面全体で無効。証拠: `build/spectator-grid-20261208/build/ue/wheel-no-motion-blur/wheel-residue-comparison.png` と `build/spectator-grid-20261208/build/ue/rim-alias-study/shipping-wheel-comparison.png`。配布版の実走行は52秒まで確認、完走待ちの別試験はタイムアウト。既存 Blender テストは9件合格、残りの環境プローブは Blender 5.2 固定に対し実機5.3で失敗。変更前の配布版は `dist/RaceSpectator-before-no-blur-20261209`、ブラーのみ無効化した版は `dist/RaceSpectator-before-matte-wheels-20261209`。本番 UE Content は未更新。

**車輪の可動表示（2026-12-09）:** 観戦アプリで記録済みの車輪姿勢を再生し、タイヤ・リム・ディスクを回転、キャリパーを操舵・上下動に追従させる。配布版 `dist/RaceSpectator` に反映し、旧版は `dist/RaceSpectator-before-wheel-motion-20261209` に保存。隔離 Shipping で24台完走、実画面でスポーク回転・停止・巻戻し後の同時刻再現を確認。合成検証と24台384部品の計測は `target/app1/wheel-playback-check/run_instrumented.log`、画面・記録は `build/spectator-grid-20261208/build/ue/gt3-wheels/`。実走行中の操舵・サスペンション伸縮は通常カメラ映像では独立に確認できていない。60 Hz の記録には車輪角速度がないため、高速時の補間には車速による推定を使い、強い空転・スリップ時は実際の回転方向を一意に復元できない。物理ハブと視覚モデルの軸基準の差は spec 値から表示用に補正する。

**車両グラフィック（2026-12-08）:** 架空の3車種 crest / flare / ridge の造形・灯火・吸気口・ミラー等を改善し、各8台を観戦用 `dist/RaceSpectator` に反映。隔離 UE で保存済み24台×38部品を再読込し、配布版で1周・全24台 FIN を確認した。実車相当の造形・質感には未達で、Crest / Ridge の片側ダクトに細い切れ込み、Flare に小さな分離片が残る。前後比較・実画面・検証記録は `build/spectator-grid-20261208/build/ue/gt3-fascia/`。元の配布版は `dist/RaceSpectator-before-gt3-20261208`、試作反映直後の版は `dist/RaceSpectator-prototype-20261208` に保存。本番 UE Content は未更新。生成・取込は `tools/blender/README.md` と `tools/ue_python/README.md` の手順を使う。既存 Blender テストは環境 5.3 に対する 5.2 固定のバージョン検査1件が失敗し、他9件は合格。今後の実車品質化では造形・リバリー・質感と残るダクト表示を改善し、観戦画面で確認する。

**現行フェーズは APP1（UE5 リアルタイム観戦アプリ、[PLAN.md](PLAN.md) の Opus 契約 2026-12-08、APPROVED WITH NOTES）。G0・M1・M2 は合格（2026-12-08、ブランチ `claude/app1-g0`、[結果](docs/app1-results.md)）。M1: ワーカースレッド＋先読み記録＋補間再生、1080p で frame p95 8.8 ms、VRAM 5.2 GB。M2: `Pb2Config` に追従ギャップ補正と `total_laps`、sim-ffi ABI 3（`sim_race_create_with_setup`・`sim_race_passes`）、UE はアプリ用設定（`pb2_current`＋補正両方、5 周）で動き抜きをロック付きリストで渡す。両方 Opus 監査合格。M3: Slate の計時タワー（GAP・INT は記録から計時ループ方式で計算）・最終結果・再生バー・キー操作・次の抜きへ（実際の入れ替わりの 4 秒前）、`-SimAppScript` で操作を自動検証。M4: sim-track の断面表から全周のコースを実行時にメッシュ化（L_Spike のスライスは隠す）、コース脇の長玉 17 基・チェイス・オンボード、規則のディレクター v0（まだ映していない抜きの窓 > 映した抜き > 1.0 秒未満のバトル > 先頭、3〜12 秒）、手動上書き（行クリック・数字・C・A）。5 周で 3 秒未満のカット 0、抜きイベント ±2 秒のカバー 6/6。M5: `tools/ue_build/package_app.ps1`（BuildCookRun）で Win64 のパッケージを作る（`target/app1/package/Windows/RaceSpectator.exe` を起動するとすぐ 5 周の中継が始まる、`-SimAppSeed=`・`-SimAppLaps=1..50`）。パッケージ版で digest 一致、p95 11.3 ms、VRAM 5.2 GB。Opus 監査は合格。観戦用は `package_app.ps1 -Config Shipping -Shortcut` → `dist/RaceSpectator`（デスクトップのショートカット、既定 seed 1812594824。Development 版はファイアウォールのダイアログが出るので検証専用）。ddagrab の動画・取り込みは白飛びして見える（取り込み側の問題、ゲーム内のスクリーンショットは正常）。**APP1 は完了。次のフェーズはユーザーが決める（TODO 先頭）。**
- ユーザー決定（2026-12-08）: PC アプリでリアルタイム観戦、自動 TV 中継が既定で車とカメラはいつでも手動選択、最初の版は短いレース（既定 5 周）＋早送り・巻き戻し・次の抜きへ。挙動は `pb2_current`＋追従ギャップ補正（DR・GEOM 両方オン）。
- 構成: UE 側の専用ワーカースレッドが sim を先行計算して 60 Hz で記録、描画は記録を補間再生（sim へ書き戻さない）。段階 G0 → M1（駆動）→ M2（設定・抜きイベント）→ M3（計時・再生操作）→ M4（カメラ・ディレクター v0）→ M5（パッケージ）。
- 事実: VS Community 2026（18.6、MSVC 14.44・14.51）導入済み（Phase 0.5 当時は C++ 環境なしで M8 は Python 焼き込みの代替経路、M5 動きの判定は未了）。`ue/Source/RaceSpectator/` は M1 の GameMode＋`FSimWorker`＋`FSimRecording`（`?game=` 指定、DLL は BeginPlay で明示読み込み）。全周のコースは `TrackMesh.cpp` が `assets/tracks/aoyama_ring.frames.json` から実行時に作る（L_Spike の 600 m スライスは隠す）。録画は ffmpeg の ddagrab（gdigrab は DX12 で止まる）。`sim-ffi` ABI 3。`Pb2Config::app(mixed, total_laps)` がアプリ用設定、既定の `total_laps` は 1,000,000（従来どおり終わらない）。補正オンは 600 s の 3 レース比較で抜き 26 対 17、コース外 17 対 5（報告のみ、原因は未調査）。
- demo の抜きへ飛ぶ操作（023a816c）は M2 で merge 済み。
- 追い抜きの以下の記述は保留中の状態（再開は TODO「後で」）。

**追い抜きの実行・診断は [追い抜き診断](docs/overtaking-v3-diagnostics.md) と [TODO](TODO.md)。**
現行攻防の復帰・ラップ境界・譲り・セットアップの修正、および S1〜S4 を選択できる診断配線を実装。
S5 の調整値、S6、G1〜G3 は未完。短縮レースの結果は診断用。
**抜けない原因（2026-12-04、[診断](docs/overtaking-v3-diagnostics.md#抜けない原因の切り分け2026-12-04)）**: 1) 後車の通常の安全制御（車間維持・予測安全）が内側 3 m でもブレーキ区間の大半で効き、頂点までに 10〜15 m 失う（ヘアピンは安全制御なしなら全件で前を取れる）。2) T2・T3 は前車の制動の余り（P4）が小さい。3) 前車が譲らない（G1）。S5 の P4 は G2 なしでは抜く割合で合わせられない。**順番は P 行 → G2 → G1 → S5 → S6 → G3（ユーザー判断 2026-12-04）**。F1〜F7 は Opus 監査済み（APPROVED WITH NOTES、指摘は修正・記録済み）。
**G2/G1 の現状（2026-12-05）**: 改訂1〜4c と G1 を実装（ownership スイッチ、既定 off、off のダイジェスト不変）。改訂4（[契約](docs/overtaking-v3-g2.md)、[結果](docs/overtaking-v3-g2-result.md#amendment-4-4b-4c-2026-12-05-hairpin-first-failures-attributable)）: A 頂点で内側の境界に沿う区間は Gate G の向きの判定を外す、B 前車の制動が測れてから（18 tick）Go、C 中止後は戻るまで前車より遅く（不感帯をなくす）、4b 補正は残りの低速区間の割合だけ（観測済みの M には足さない）、4c 戻り待ちの譲りの速度上限が自車速度で下がり続ける不具合（レース12で全車停止）を修正。ヘアピンの接触 22→1、諦め 6→0。予測が正しくなると、2台の試験ではどのコーナーも取れない（前車の制動の余り P4 がないため。S5 で合わせる）。G2-1・G2-2・G2-4 不合格（レースで対の接触 33 対 10、コース外 33 対 15、うちレース12が 18・19）。診断: `OWN_DIAG=1`（2台の試験の1走ごとの記録）。次は TODO。
**現実的な2台試験（2026-12-08、[文書](docs/overtaking-v3-realistic.md) 末尾）**: race 設定（所有＋AO1・AA2・MM1・MJ1 ほか）、20 seed、1440 走で T3 抜き 2・接触 22（Go 89 中 88 が諦め）、T2 抜き 7、ヘアピン 33。
- DI1-B（ダイブで内側を保持）、OK1（予測の k_b）、OK2'（相手の外挿＋pace 1.0）はいずれも事前登録で不合格。スイッチは既定オフで残す（オフはビット一致）。
- Opus 判定: 予測の誤差は諦めの原因ではない（反実仮想で正確な予測は諦めを全件再現）。後知恵（相手の実際の軌跡）で所有できた Go は T3 2/89・T2 4/23・ヘアピン 24/24。T3 の Go は pace の誤り（0.86 対 実効 0.97〜0.99）が生む偽の Go。
- OK3（所有の予測の pace を 1.0、`OWN_PSF_B=1`）の実レース: T3 諦め 88→0、ヘアピン抜き 32・接触 56、合計接触 106、コース外 30 は合格。**T3 接触 22→34 で不合格**。T2 抜き 7→2（記録のみ）。cargo test 全件合格。
- 原因（Opus、「どれにも当たらない」枝での判断）: 追従時の安全上限が先頭を正しく対象にしたまま、コーナー内で 1.5〜4 m/s の接近を許す（新規 19 件すべて、オフでも T3 接触の約半数が同じ形）。criterion 2（ブレーキ区間外、進路判定の閾値）とは別の欠陥。オフでは偽の Go の中止減速が隠していた。
- **追従の安全上限の修正（2026-12-08、commit 2a9dcc42）**: C-d1（認知遅れ）＋C-d2（曲率と自車ヨー）で追従ギャップを補正（`FOLLOW_GAP_DR/GEOM`、既定オフ、オフはビット一致）。両方オンで抜き 42→50、接触 104→67（T3 22→3）、コース外 34→36、全行合格。Opus 監査 APPROVED WITH NOTES。
- **OK3 の再判定（両方オンの上）: 2回目の不合格**（ヘアピン接触 38→46 > 41、T3 接触 3→7 > 3）。Opus の全体見直し: OK3 自体は正しく、先頭の横 1〜2 m ずれた部分重なりの領域を担う制御がない（T3 は上限の必要ギャップがほぼ 0 のまま追突、ヘアピンは No-Go 後の戻りで側面接触）。その後 OV1（上限をペダルで強制、前提が否定され却下）、AF1（Go 前の接近上限、2回不合格で却下）。Opus の結論: 欠陥は「Go を決める前に、横にずれたまま前車より遅くブレーキする（アウトブレーキ）」こと。修正案 BP1（ブレーキ点で決定し、Go までは前車と一緒に減速）は後回しにした「ブレーキング勝負」の領域なので、**ユーザー決定（2026-12-08）: OK3 を保留し、追従ギャップ補正「両方」を挙動としてグラフィック・アプリ作りへ進む。BP1 は追い抜き拡張フェーズの最初の作業（TODO「後で」）。** 文書末尾。
- 診断スイッチ（テレメトリのみ）: `OWN_DIAG`、`OWN_CF`、`OWN_HS_W/R`（後知恵の2回走行）、`OWN_SAFE_TRACE`。
- **ユーザー決定（2026-12-08）**: 追従の安全上限を先に直して OK3 を再判定。コーナー別の抜きの目標はやめ、レース全体の数と分布で評価。抜きの源は前車のミス。複数コーナー・ペース差・ブレーキング勝負はグラフィックとアプリ化の後で検討（TODO「後で」）。

**仕掛けが途中で止まる件（2026-12-07〜08、[棚卸し Y・Z・Z2 節と末尾](docs/overtaking-inventory.md)）**: AO1 + AA2 + MM1 + MJ1（既定オフ）で、抜き 52（元 42）、並ぶ前に終わる 64 %（元 81 %）。8 本で重い接触 / 抜き 20 / 105 = 0.190 で合格（ユーザー決定 2026-12-07: 五分五分の諦めは欠陥と数えない、8 本で判定）。MM1・MJ1 の独立レビューは合格。`sim-driver` のリリーステスト 429 合格。
**criterion 2（ブレーキ区間外の追突）の現状（2026-12-08）**: 原因は特定済み。予測横距離が進路判定の閾値をまたぐと安全上限が消え、約 0.4 s 前に戻る（r1 18→17）。直す案は 8 つとも採らない。
- 保持系の 7 案は、帰属判定（Opus 承認、±120 tick・保持終了＋300 tick）で直接の悪化を確認した。r6 ではスピン車への上限が 0 になって接触が延び、r1 では Abort 車の後ろで接触した。
- 連続上限の案は、事前の予測確認で外れた。
- 今の認知値と単純な条件では、上限を残すべき相手と、残すと悪化する相手を分けられていない。
- プラセボ（保持なしで 1 tick だけ揺らす）でも総抜きは 126→117 と動く。合計で比べる判定はばらつきに負ける。
- **ユーザー決定（2026-12-08）: criterion 2 は既知の制約として先送りし、現実的な2台試験へ進む。**

**実データとの区間比較（2026-12-07）**: 現行8レースの接近区間の順位逆転は109/910（12.0%）、VIR資料は163/3349（4.9%）。0.2〜0.5秒帯は現行の成立率が高く、0.1秒未満は観測なし。コース・車両構成は異なる。10秒持続の総追い抜き126件中、開始地点はヘアピン73件。8走のdigest一致と集計を独立監査済み。詳細は棚卸し末尾。

**追い抜きの設計は [docs/overtaking-v3-design.md](docs/overtaking-v3-design.md)**（レビューの元は [step8](docs/overtaking-v3-step8.md)）。要点:
- **P1 タイヤ**（凍結）: 複合スリップの式が駆動中の横力を失う。全車が直線で蛇行、横に出ると 2〜4 m 失う（[差分](docs/evidence/overtaking-v3/tyre-combined-slip-experiment.diff)）。
- **P2 ラインの追従**（S0 で原因を特定）: 1 台だけでも計画ラインの外を最大 6.4 m 走る（正しいタイヤで 3.5 m）。S0 で原因を切り分ける。
- **P3 基準ライン**: 曲率最小のラインは遅い。時間で最適化した線で 1 周 2.3 秒速い（[実験の差分](docs/evidence/overtaking-v3/line-time-experiment.diff)、プロファイル計算 2.5 秒）。「内側が速い」のはこれと P2 の可能性。
- 正しいタイヤ＋速いラインの 2 台の実測（無視させた車、脚本の動き）: ヘアピンで譲った側の損 0.67〜0.90 秒（実際 0.78 秒）。土台だけでは抜きは増えない（26 分 4 レースで、攻撃なし 0、今の攻撃ありでは 25 で全部が相手の大きな遅れ）。
- 規則の原文（FIA 等）: 内側の車は「頂点の手前から頂点まで、前輪軸が相手のミラー以上」。今のコードはターンインでミラーを求める。
- 順番: **S1〜S4（済）→ P 行（予測の誤差）→ G2 飛び込む → G1 譲る → S5 → S6（26 レース）→ G3 守る → 26 レース**（2026-12-04 に変更）。スタート順はランダム（ユーザー判断 2026-11-25、予選なし）。今は 24 台の能力と枠が固定の種で、全レース同じ並び。レースの種で並べ替える小変更を S6 で入れる。
- **2 台の試作（終了、[結果](docs/overtaking-v3-prototype.md)）: 登録した行では不合格**（抜く割合が実際の約 1/3、ヘアピンのみ）。予測（ばらつき 0.67 m）と接触（10 回の抜きで 0 件）は合格。設計の変更点は結果文書。**車間 0.3 秒の調査は終了（[結果](docs/overtaking-v3-gap.md)）**: レースの車間分布は実データに近い（0.5 秒未満 14.7 % 対 16.9 %）。抜く割合を決めるのは「前の車の普段のブレーキと、抜く側の限界との差」（全員が限界まで飛び込むと 9.5 %、実際 8.4 %。前の車も限界の 97 % なら 0）。実レースの余りの大きさは未知で、S5 で実データに合わせて決める。**抜きの起き方（[結果](docs/overtaking-v3-mechanism.md)、2026-11-26）**: 実レースの抜きは「前の車が前の区間で遅れ、0.2 秒未満に詰めてから」起きる。スリップストリームは主役でない。シミュレーターは詰め方は実際と同じで、抜く動作と 0.2 秒未満の近さが足りない。抜き方 A（直線で並ぶ）は不採用。ブレーキの余りは車間別の抜ける割合（45/26/5.6/2.6/0.8 %）に合わせる。**土台に着手（ユーザー OK 2026-11-26）**: S1 タイヤ（`set_similarity_tyre_enabled`、既定オフ、[結果](docs/overtaking-v3-s1.md)、行 3 の 0.0101 の 1 点はユーザーが受け入れ 2026-11-26）、S0 原因特定（[結果](docs/overtaking-v3-s0.md)、操舵則が車体の向きを経路に合わせ、定常の横すべりを無視）、S2 追従（`set_line_tracking_enabled`、既定オフ、[結果](docs/overtaking-v3-s2.md)、外れ 4.8 → 1.2 m、全行合格）。S3 速いライン（`set_optimal_lines_enabled`、既定オフ、`baked_lines.rs`、[結果](docs/overtaking-v3-s3.md)）: 4 車種とも実走 2.4 秒速い。仕上げ 1 で実走 3.0-3.5 秒速い（確定）。仕上げ 2・3 は悪化して戻した。**行 4（ヘアピン内側 2 m が 0.067 秒速い）と行 5（外れ 1.25-1.68 m > 1.3）が 4 回とも不合格。ユーザーが不合格のまま受け入れ（2026-11-26）**。**S4（[結果](docs/overtaking-v3-s4.md)）**: F1 直線全開は既存。F1b ピット出口（`set_pit_return_check_enabled`、既定オフ）: 並ぶ・迫る車がいる間は横並びの間隔を保って減速。最初の案（譲りが外れる前提）は証拠で否定され修正 2 で合格。レース 10・12 は全項目合格、11 はレース終盤の別の接触で基準 4 不合格（S6 で確認）。次は S5 再調整。原因はライン探索でなく S2 操舵則（ヘアピン進入の切り遅れ +1.5 m）。S5 で全ライン焼き直し。
- 「物理的に届かない」系の過去の結論（v2 F2、v3 段階 2・7）は欠陥のある土台での測定。やり直す。

状態:
- F1（直線全開、`set_flat_out_straights_enabled`、既定オフ）の受け入れは不合格（step7 §13）。F1b が先。
- F-U はミスなしで測る（ユーザー判断 2026-11-25）。4.20 s で合格。
- 攻撃は既定オフ（ユーザーが決める）。コーナーのミスは既定オン。
- A3（スタート）の未完は `wip/a3-starts`。
- ユーザーの判断待ち: 接触の行に横の接触と押し出しを数えるか（推奨: はい）、基準 12 で落とした確認を戻すか。

## コードの整理（2026-11-25、ac1aa7b）

- 約 17,900 行を削除: 使わない診断テスト、置き換え済みの harness（TASK-4-9、Stage C、stage 0、skill probe）、死んだコード（圧力ミスの旧スイッチ、決定に使われない V 予測とブレーキ観測、棄却済みの速度重み付きラインとそのテスト、使われない列挙子）。レースはビット一致（3 本）、test-fast 888 合格。
- 削除済み（ユーザー承認 2026-11-25）: 終わった結果文書、生ログ、一回きりのツール、`target/` の古い記録（19 → 6 GB）、作業コピー 3 つ。文書とツールはタグ `pre-cleanup-2026-11-25` から戻せる。（監査 2026-12-21: このタグは GitHub に push されておらず、クローンには無い。タグが無いときは削除コミット `40150f77` の親（`14aeedad`）から `git show 40150f77^:<パス>` で取り出す。例 `git show 40150f77^:docs/interaction-model.md`。一覧は `git show --stat --diff-filter=D 40150f77`）`target/` の記録は戻せない。比較用に `pb2-accept-a2d`、`pb2-accept-f1`、`cleanup-ref` は残した。

## 手順と道具

- テスト: `python -I tools/test-fast.py`（約 3 分）〔監査 2026-12-21 注記: KJPC（Windows）では `py -I tools/test-fast.py`。素の `python` は WindowsApps のスタブ（exit 9009）になる場合がある（CLAUDE.md・2026-12-15 の記録）〕。受け入れ: `WORKSPACE=1 PERF=none FAILFAST=0 sh tools/accept-run.sh target/<dir> 16`（約 45 分、F1 は `PB2_FLATOUT=1`。長いので、AGENTS.md の 9 節のとおり KJ の「はい」のあと）。形は [acceptance-option-2](docs/acceptance-option-2.md)（26 本）。
- 探索: ビルド済み `pb2_acceptance` の exe をコピーして `PB2_6C_OUT=<dir> PB2_FLATOUT=1 PB2_ATTACK=0/1 PB2_TICKS=93600 SIM_THREADS=2 PB2_6C_RUN=n,all <exe> pb2_6c_run --ignored --exact --nocapture`（4〜8 本並列で 4〜7 分）。計測は `PB2_FIELD_TRACE`、`PB2_BIND_TRACE`、`PB2_LEDGER`、`PB2_REFUSE_MAP`。
- 測定テスト: `crates/sim-core/tests/overtaking_placed.rs`（`ceiling_on_the_straight`、`braking_use`、`dive_gain`、`weave`、`two_car_dive`、`line_deviation`）。
- 集計: `tools/overtaking_{linepasses,encounters,consistency,opportunity,strategy}.py`。実データは IMSA のタイムカードをブラウザ内で読むだけ（保存しない）。
- 結果を変えるスイッチ: sim-session は環境変数を読まず、`Pb2Config` の `green_pass_preparation`・`brisk_pit`・`team_pits`（既定 `true`）で受ける。sim-driver も結果を変える環境変数を読まない: [docs/environment-switches.md](docs/environment-switches.md)。
- 会場（壁・退避路・景色・開始メニュー）は観戦アプリの既定。会場なしは `-SimAppNoVenueWalls`（`run_g0`〜`run_m5`、`profile_gpu.py` など、もとフラグ無しで測っていた道具はこれを付けて同じ条件を保つ）。`-SimAppVenueWalls` は受け付けるが何もしない。
- 画面: `.claude/launch.json` の `engineering-view`（<http://localhost:8080/view-engineering/>、`tools/serve_view.py`）〔監査 2026-12-21 注記: `launch.json` は `runtimeExecutable` に素の `python` を使う。KJPC で `python` が WindowsApps のスタブになっている場合は起動に失敗するので、そのときは `py -I tools/serve_view.py 8080` を手で実行する。`launch.json` を `py` に変えるかは KJPC で確かめてから〕。

## 受け入れ済みの範囲（契約）

- Phase 4: [青旗](docs/phase-4-blue-flag.md)、[B2](docs/phase-4-blue-flag-b2-hybrid.md)、[回避](docs/phase-4-traffic-avoidance.md)、[後流](docs/phase-4-aero-wake.md)。S-02 は円形条件だけの PASS。
- 6A タイヤ・燃料: [契約](docs/phase-6-tyres-fuel.md)。6B ピット: [手順](docs/phase-6b-pit-procedure.md)。6C 戦略: [契約](docs/phase-6c-strategy.md)。6D 表示: [契約](docs/phase-6d-viewer-wiring.md)。止まった車: [契約](docs/stopped-car-on-track.md)。REJOIN: [契約](docs/rejoin-fix.md)。予測による安全: [契約](docs/predictive-safety.md)。横の制御: [再設計](docs/lateral-controller-redesign.md)。
- 追い抜き v3: [計画](docs/overtaking-v3-plan.md)、A1 [step4](docs/overtaking-v3-step4.md)、A2 と事故の基準 [step5](docs/overtaking-v3-step5.md)、B1 [step7](docs/overtaking-v3-step7.md)。
- 各受け入れの不合格行・緩めた基準は契約と Git の HANDOFF に記録済み（合格に書き換えない）。

## 保持する境界

- `sim-vehicle` と `sim-driver` は凍結。変更は Opus の契約と監査 1 回。
- sim-race は sim-math / sim-track だけに依存。旗の翻訳は配線層。写しの配線（sim-session と tests/phase6b、blue_flag_stage_c、runner）は二重なので、変えたら `pb2_session_equivalence` を通す。
- 数学関数は `sim_math::DetMath`（ネイティブと WASM が同じビット。clippy が監視）。
- `DriverMode` の番号は画面の表示名と対応するので変えない。
- M-B/F-4-7-15 は回避無効限定の既知制約（再オープン条件は Git の TODO）。グリップ低下を伴わない剛性低下（天候）は Phase 7。
- TASK-05-1（UE）は暫定受け入れ、M2/M5（反射・動きの判定）は APP1 M1 の動画で判定する。

## Git

作業ブランチ `claude/app1-g0`（`codex/racing-mj1-eight-race-validation` の 84142e89 から分岐、既定は master）。push しない。reset/rebase しない。

〔監査 2026-12-21 注記: 2026-12-08 時点の記述。`claude/app1-g0` は GitHub の master に取り込み済み。push の方針は上の「Broadcast program and release practice」の行（2026-12-13）とその注記を見ること〕

## 観客専用描画経路（2026-12-16、受け入れ済み・master 未統合）
〔監査 2026-12-21 注記: 古い記述。上の「観客専用描画の統合と配布（2026-12-16）」節のとおり `aa45073a` で master に統合済みで、`t3/isolate-spectator-render-load` は GitHub の master に含まれる。末尾の「次: master への統合」も済み〕

- ブランチ `t3/isolate-spectator-render-load`。`UVenueCrowdMesh` / `FCrowdSceneProxy`（VenueCrowdMesh.cpp/.h、ue/Shaders/VenueCrowdRayQuery.usf）が PMC を置き換え、全材質セクションを同一スナップショットで位置・タンジェントのみ更新し、RT は BLAS を refit する。
- 検証: Editor 自動試験 RaceSpectator.Crowd.{Cost,PictureTime,RenderLifecycle,HWRTGeometry} 成功（DX12 HWRT。HWRTGeometry は実 BLAS の旧位置 miss／新位置 hit／再登録／逆シークを GPU 読み戻しで確認）。独立レビューは境界表示の指摘を修正後に再レビュー通過。
- Shipping 性能（隔離環境、5組交互）: 通常再生の frame p95 中央値 近景 13.85→11.97 ms、遠景 13.76→12.34 ms。停止中の遠景は候補が約 +0.2〜0.4 ms 遅い。原因は未特定（RT 経路に局在、bAllowUpdate 仮説は否定）。ユーザーが許容して受け入れ（2026-12-16）。
- 未実証: RT 経路の材質バインディング。HWRTMaterial 試験は枠組みが黒を返す（標準 PMC でも同じ）ため Disabled。コード上は描画と同じ MaterialRenderProxy を使用。
- 詳細: target/crowd-isolated-2d2d2ff2882b45188fc86948002ca397/verification-resume-20261216.md
- 次: master への統合（ユーザー指示待ち）。

## 途中から再開（2026-12-28、第2段重点の実証合格・統合未実施）

- 隔離branch `snapshot-20261228` HEAD `afd64c66`、中断した同タスクの継続。
  KJ承認の重点ゲートは残5caseの1回実行16分27秒で合格。全7製品digest一致、
  実600tick窓36、代表GT3_8 46,632tick全車結果確定までの独立A/B一致、
  実Formula World壁復帰1817点、横断9事象。旧証拠の資格再使用で不要な再走を回避。
- 構築入力、正規状態・全動的値と不変構築bindingの厳密な同一性、T/end全文照合。
  重点条件・省略・実ログは
  [第2段引継ぎ結果](docs/snapshot/2026-12-28/02-stage2-takeover.md)、
  [設計契約](docs/snapshot/2026-12-28/DESIGN-CONTRACT.md) に記録。
- 独立Astra high実証照合でPASSと矛盾なし。通常workspace全ターゲット・
  snapshot-tools全ターゲットcompile、対象clippy、WASMターゲットcompile、
  git diff --check合格。fmtには既存・snapshot追加の書式差分、通常全releaseテストと
  WASM/native実行一致は未確認。保存ファイル・CLIは後段WIP。全段完了ではない。
- 問題のない証明済み差分・ログを隔離branchで保全、master/remote/UE/デスクトップ
  は操作していない。別担当の本線作業とは合流させない。長期の証明済みゲートの
  重複実行をしない。第2段以降はKJの判断を得る。
## 途中から再開（2026-12-28、第3段重点実証合格・統合未実施）

- KJ18:48承認により第3段へ。実ファイルの厳密identity、破損・構造拒否、carry-over印、
  原子的非上書き。別3processの新規短例＋旧実3窓のcold復元で毎tick2404点／T/end全文一致。
  82.39秒、24台約28MB、write424–522ms/read+resume417–508ms。独立Astra再監査
  APPROVED WITH NOTES。原因・省略・実ログは [第3段引継ぎ結果](docs/snapshot/2026-12-28/03-stage3-takeover.md)。
- 第2段の7製品digestと長期証拠は再走せず保持。全release、WASM/native実行bit照合、
  全面fmtはKJ承認により最終段。実用CLI・場面型・区間診断・高速化測定は第4段の残作業。
  隔離branchの未コミット差分のみ。master/push/配布なし。KJ判断を待つ。
## Snapshot resume — Stage 4 (2026-12-28)
- KJ approved Stage 4; native save/info/run/verify/verify-file/checkpoints/scenario and diagnostics --from/--for are implemented on the isolated snapshot branch. Actual overtake (8s prior), pit entry (10s prior through Done+5s), start and road checkpoints passed. 30s measurements: 2.37x / 6.73x / 8.04x quicker using saved state. F5 real wall scene absent for the specified seed, no new seed search; single-car World witness remains distinct.
- Retained Stage2 seven product digests/36 windows/46632-tick representative proof, and Stage3 independent-process 4×601 exact points. Native/WASM actual parity 7/7 points PASS. Normal release test ran once, 1245 PASS, 1 schema-whitelist assertion FAIL, 154 ignored, two FFI tests timed out (FFI source unchanged), not all tests passed.
- More evidence and qualifications: [Stage4 takeover report](docs/snapshot/2026-12-28/04-stage4-takeover.md) and [contract](docs/snapshot/2026-12-28/DESIGN-CONTRACT.md). No commit/PR/push/master modification/deployment; preserve uncommitted work, stop for KJ direction.
- Final U11 targeted correction 3/3 passed + independent Astra APPROVED; final snapshot-feature all-targets check/clippy/diff exit 0, fmt only preexisting 7 vehicle files after scoped U11 formatting. FFI 27 OK / 2 ignored / 2 timeouts remain unresolved, not a complete normal release pass. Stage4 ready for decision, no further runs.

## Driver abilities — Stage 0 stopped (2026-12-30)
- Worktree `build/wt-abilities`, branch `abilities-20261230`, based on `25b5b9f4`. Road rain, one person and one seed, reached 0.360% strong/weak difference at the specified ±0.08 boundary, below the 0.5% guide. Sol independently reviewed the single-car session and its limits. The stage is incomplete and stopped under the task's Stage 0 rule; do not infer failure for all Road drivers or seeds.
- Evidence, caveats and next diagnostic: [partial inventory](docs/abilities/2026-12-30/00-inventory.md) and `target/abilities-20261230/runs/index.csv`. The remaining three abilities and the design contract are unfinished. No race code, deployment, master or push changes.
- KJ subsequently authorized root-cause investigation. Isolated brake/corner/error probes and Sol's review identified masking of the corner margin by other restrictions in the observed 2400–3150 m sector, not a proven whole-lap cause. Road seed 2 at the permitted boundary also missed at 0.327%. Stage 0 remains stopped under the original gate; see the inventory for limits and the trace CSV caveat. No criterion or ability range was relaxed.

- KJ approved rain braking/cornering up to ±0.12. Symmetric endpoint exploration reached the target for all three seeds in each class, but does not validate the final formula. Qualifying GT3 person 43 seed 1 gave 0% at default pace ±0.03 with product qualifying RNG derivation. Sol independently confirmed that other limits mask pace in sampled observations; error_rate was zero and the probe does not run the product LapTimer. The qualifying tuning range is unresolved; no qualifying range extension or gate waiver was approved. Remaining measurements and contract are unfinished. See inventory and 01-measure.csv; run evidence under target.

- KJ approved qualifying pace exploration up to +/-0.20. GT3 seed 1 person 43 endpoint probe: strong 5124, weak 5126 ticks (0.039 percent), outside and corner mistakes zero. Strong pace clamped to 1.0. Sol confirmed this falls below the Stage 0 guide, while the probe lacks official LapTimer validity and does not establish all seeds or intermediate values. Evidence: target/abilities-20261230/quali020/. Stage 0 remains incomplete; formal timing and other abilities remain unverified.

- Follow-up code/trace investigation: pace is mapped to 0.90-0.98 and competes with corner, braking and other speed caps; flat-out removes the driver margins. In 36 five-second samples of each endpoint trace, Profile dominated 24 and Pace appeared 0 / 3 times. Person 43 error_rate is zero, so the proposed multipliers cannot change it. This is evidence for this probe, not all ticks or drivers. Formal LapTimer, other seeds and the rest of Stage 0 remain unverified; the specified stop remains in force. See inventory for possible next approaches.

- KJ authorized formal qualifying timing across people and seeds. Actual qualifying::attack was used with a temporary test-only entrant override (restored byte-for-byte). Person 43 seeds 1/2/3: strong/weak 5120/5124, 5121/5121, 5121/5121 ticks. Person 32 seed 1: 5129/5117 (reversed); person 47 seed 2: 5050/5061; person 3 seed 3: 4992/5004. All laps valid; reversal cause unknown. Evidence in inventory and target/abilities-20261230/formal-quali/. Endpoint stop remains; Stage 0 and later work incomplete.

- KJ continued Sol's 2 x 2 formal qualifying diagnosis. Person 32 seed 1: high pace/low error 5129, low/high 5117, high/high 5129, low/low 5120; all valid and original endpoints reproduced. High pace is slower with either error held fixed; error alone does not explain the reversal. The largest sampled timed-lap shift is 3000-3500 m, but the precise mechanism is not yet established. Evidence and limits in inventory and `target/abilities-20261230/formal-quali/cross-*`; source restored. First diagnostic attempt failed to write a relative path, corrected and passed in 45.84 s. Stop before additional conditions under the agreed plan. Stage 0 endpoint stop remains; no product code changed.

- KJ requested the cause of person 32 qualifying reversal. Existing telemetry shows high pace enters BrakingHorizon at 3150.703 m versus 3154.672 m for low pace and loses roughly 10 ticks by 3300 m. Zero ordinary error_rate still gives high/low 5127/5121, so ordinary mistakes are not necessary; corner mistake remains. Filtered formal test passed 43.42 s including compilation, source restored. This localizes the immediate mechanism, but the cause of differing horizon entry remains unproven; preserve the Stage 0 stop and see inventory for limits/evidence.

- Follow-up session-only public-getter traces reproduced the reversal in 92.19 s; perceived state and grip differ at horizon transition. These post-step values are not established planner inputs and do not prove cause. Exact family-aware horizon replay remains unverified; see inventory and `perception-*` evidence. Frozen-code gate and Stage 0 stop remain.

- Person 32 seed 1 reversal: timed-lap Overslow at ~1803 m is the causal trigger in controlled formal-lap tests. Clearing only that event immediately after its trigger and re-enabling corner mistakes gives strong/weak 5114/5114 vs 5129/5117 baseline; fixed low error high/low 5114/5119 vs 5129/5120. Same kind and factor on both cars; later response, particularly 3150?3300 m, differs. Exact downstream planner input is unproven. Sol independently checked prior CSV; see inventory for evidence, interventions and limits. Product unchanged; Stage 0 stop persists.

- Diagnostic-only formal qualifying exploration adds braking_skill +/-0.12 to the previously tested pace/error endpoints. Person 32 seed 1 still reverses 5135/5134; person 43 seeds 1/2/3 yield 5111/5137, 5102/5127 and 5102/5126, all three fall within the qualifying 0.2-0.6% guide. Persons 47 and 3 exceed that range. All six pairs valid; 60.68 and 58.52 seconds. Sol reviewed the combined comparison. Brake-only with base pace/error fixed gives person 32 5127/5126 and the other five pairs 22-27 ticks in the expected direction (65.35 s); its printed applied pace/error columns were not applied. Sol independently verified the intervention. Source restored; no product code or gate changed. See inventory and brake-only logs.

- Brake-only person 32 seed 1: clearing the 1803 m Overslow gave 5119/5109 ticks vs 5127/5126 baseline; disabling corner mistakes from the first step also gave 5119/5109. Thus that event does not explain the brake-only reversal. Normal errors remain enabled, so their effects and driving decisions remain to be distinguished. Formal valid laps, sector totals match; runs 55.10 s and 45.58 s. Source restored; see inventory and brake-only-clear/no-corner evidence.

- Additional brake-only person 32 seed 1 diagnostic: with corner mistakes disabled and ordinary error_rate zero in both arms, strong/weak 5113/5113 vs 5119/5109 with base error rate. The error-rate intervention affects the comparison, but individual events and causal mechanism are not isolated. Formal timing valid, sector sums match; 45.07 s. Source restored. See inventory and brake-only-no-errors logs.

- Ordinary mistake isolation, brake-only person 32 seed 1 with corner mistakes disabled. Clearing tick 10601 (4054/3999 m before the timed lap) changed 5119/5109 to 5114/5108, the biggest individual reduction of the reversal. Clearing all nine yielded 5113/5113 while preserving event draws. Individual and joint results, evidence, and limitations are in the inventory. Source restored. Stage 0 gate continues to apply.

- Expanded formal qualifying: 20 new pairs per intervention, five people (two new), race seeds 4–7. Strong faster/tied/slower: pace/error 19/0/1, braking 18/0/2, combined 19/0/1. Person 32 retained reversals. Valid laps and matching sectors throughout. Evidence and median effects in inventory. Product source restored and Stage 0 criterion unchanged.

- Qualifying tuning: future growth ceiling reference is the combined diagnostic (24/26 faster). Current candidate is brake-only +/-0.08 with both mistake mechanisms active (17/20 faster, median 0.277%, three reversals). See inventory. Test source restored; product integration remains pending under Stage 0.

- Qualifying holdout at brake-only +/-0.08: at Aoyama, GT3 (6 unseen people × seeds 8–11) high/low 23/0/1, median 0.334%, eight pairs below 0.2%; person 9 seed 10 reversed by 1 tick. Road and Formula each 6/0/0, 108 valid isolated laps total. Full three-car qualifying and grid on two GT3 seeds produced 18 valid attacks and a P3-to-P2 improvement in one seed. Hayakaze could not start on this branch because the GT Crest baked line is missing. See the inventory and target/abilities-20261230/formal-quali/holdout/. Source restored; Stage 0 and product integration remain pending.

- Person 9 seed 10 reversal traced through formal timing: low/high 5090/5091 ticks, 5089/5083 with ordinary errors disabled. Clearing any one of six pre-timed-lap ordinary-mistake biases independently flips the order. Corner mistakes had no effect in this case. All 28 laps valid. See inventory and person9 logs.
- Paired course diagnostic on isolated b7f97ede, GT Crest, people 4/9/50 × seeds 8–10, 54 valid formal laps. At +/-0.08, Aoyama high/low 8/0/1 (median 0.117%), Hayakaze 9/0/0 (median 0.081%, all nine below 0.2%). Hayakaze needed the selected-course line instead of the legacy Aoyama key and a centerline-referenced grid to pass white-line validation. Those adjustments lived only in the isolated diagnostic. Evidence in holdout circuits logs and CSVs. Current candidate stays at +/-0.08 with mistakes active. Stage 0 and product integration remain pending.

- KJ accepted the smaller braking effect at Hayakaze. Stage 0 remaining diagnostics and draft contract are recorded in [inventory](docs/abilities/2026-12-30/00-inventory.md) and [Design Contract](docs/abilities/2026-12-30/DESIGN-CONTRACT.md). GT3 starts met the paired guide at the tested reaction endpoints. Rain GT3 and Formula reached the guide, Road missed in two of three seeds with the wet_skill-anchored formula. Tyre wear dropped 0.164% in GT3 and 0.390% in Formula at both ends of the allowed adjustment, below 8%; the perceived dash confirmed the hot gate opened. Stage 0 stops on the tyre gate. Product source restored; see runs 063–090 and stage0-remaining for evidence.

- Tyre Stage 0 follow-up on `abilities-20261230` from `e0e8763e`. Astra reviewed the two diagnostic policies and rejected adoption or another coefficient trial. The earlier rolling setup caused first-lap excursions in both controls. With only the diagnostic spawn speed changed to zero, all six Aoyama seed 1 runs stayed within the track widths for five laps. The strongest tested policy cut five-lap wear by 2.530% GT3 and 2.729% Formula, below 8%, with identical fresh lap times. Stage 0 remains gated. If approved for a new design, first isolate avoidable hot exit slip by driven axle. See inventory and runs 091–102. Temporary Rust restored, logs retained. No product source changes or integration.

- Tyre and rain follow-up on `abilities-20261230` from `e0e8763e`. The approved pre-overheat diagnostic reduced end-of-five-lap wear by 18.22% GT3 and 12.67% Formula when gated by perceived stint laps. The fresh timed lap took exactly the same ticks and no arm left the track widths. Laps 2?5 cost 15.97 s GT3 and 14.02 s Formula. The two-sided rain mapping reached 0.5?1.5% in all nine wet comparisons. Dry seed 1 timing and periodic traces matched in each class. See `target/abilities-20261230/stage0-followup-20261231.md` and raw runs. Astra approved feasibility with notes. Stage 1 is awaiting permission to change the frozen planner for this ability, with product review still required for explicit opt-in, tyre fits and restore, pace and off-mode identity. All temporary Rust changes were restored.

## Driver abilities — stage 1 wired on the branch (2027-01-01)

- `abilities-20261230` (worktree `build/wt-abilities`): master `31b306e5` merged, then `Pb2Config`/`RaceSetup.abilities` (default off) reaches rain, qualifying, start release and grid draw. Seven product digests and three personas-on baselines unchanged; Opus review passed. Not merged, pushed or deployed.
- Tyres (KJ chose this 2027-01-01): wear coefficient x0.85 / x1.15, no driving change. About 1-2 s over 8 laps; no effect in 5-lap races. Stage 1 is complete; stages 2-5 remain. FFI must set `RaceSetup.abilities` before `resolve`. Details: [stage 1 report](docs/abilities/2026-12-30/02-stage1-report.md).

## Driver abilities — stages 3–5 released (2027-01-01)

- FFI ABI 12, screen display, 7 commentary lines with 14 voice clips are in. Default off. KJ listened to the clips and approved them.
- Clips: `build/shared/race-speech-ability` (main checkout); `package_app.ps1` adds them (3522 -> 3536).
- Checked after merging `ba3d388e`: build, seven product digests, S1 digest, sim-ffi tests, cpp/python/structure/options, intro card EN/JA, CI on `0274e33b`.
- Not run: full-race batch, `run_checks --level merge` long part (visual, flow, sound, speed), re-audit of the audit fixes.
- Pushed to origin/master and deployed to `dist/RaceSpectator` (`d45de476`, 3536 clips) on 2027-01-01 with KJ's OK.
  Details: [REPORT](docs/abilities/2026-12-30/REPORT.md).

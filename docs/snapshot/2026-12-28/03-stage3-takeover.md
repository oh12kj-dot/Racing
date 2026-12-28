# 第3段：ファイル保存と独立プロセス復元 — 重点検証報告

2026-12-28 18:48 JST、KJが「推奨：第3段へ進み、全体試験は最後にまとめる」を承認。
隔離snapshotブランチ afd64c66、前段の実証合格したdirty sourceから続行。
製品7ダイジェスト/36短窓/代表46,632tick/Formula壁1817比較点は第2段の合格証拠を保持。
通常計算、UE/UI、車両モデル、素材、FFI、WASM公開面を変更しない。全release・
WASM/native実走のbit照合・包括fmtは最終段へ繰越し。第4段CLI全体は未完了。

## 実装・原因と修正

- v2封筒: magic、封筒version、固定長ヘッダ/本文長、明示body schema、JSON情報部、正規
  バイナリ本文、body SHA256、情報部+本文SHA256。ヘッダのみのinfo APIは本文証明ではない。
  読込前の実ファイル長/上限・チェックサム、decode後canonical再encode、T、carry属性を照合。
  上限はinfo256KiB、本文128MiB、読み書き共通。破損・異版・不明必須フィールドを拒否。
- 以前のWIPはcallerが申告する設定、実行時git状態がidentityの根拠だった。現在は
  snapshot-file-tools限定のbuild.rsが埋め込むGit revision/対象source・asset dirty、
  正規順・パス長/値長・SHA256のsource/asset manifest、rustc/target/profile/flags/
  Cargo設定fingerprint、実exe SHAを使用。symbolic ref・HEAD・index・packed-refs・
  source/asset dirs・対象build env/configも追跡。実構築ResumeInputs（希望/有効設定、
  実track/spec/pit/venueハッシュ、seed/arm/退役/混走/step pool等）と構築済み
  静的5payloadの実SHAを保存時・期待する独立構築・本文で一致確認。
- 未承認の型・意味・asset・code・設定変更の持込みは断る。明示carry-overは
  既知の来歴だけ（revision/dirty/executable）の差に限定、持込印は再保存に継承し
  strictでの再読込により消せない。schema migrationを追加していない。
- 同ディレクトリtemporaryへcreate_new、完全書込・sync_all後のhard linkで
  既存の名前を上書きせず公開。失敗時temporaryを除去。既存保存のbyte非変化を試験。
- 独立監査指摘の構造検査追加: Worldの車別配列、line/family参照、旗参照、Driver
  遅延ringの容量/時刻/車集合、RaceControlの配列とgreen/release、PitControlの
  car/box参照と状態/時刻、Strategy、BlueFlagAuthority、Timing/LapTimer、PassWatch、
  TeamPit、sessionのクラス範囲・車/時刻参照。ロード公開前と保存前を検査する。
  全内部関係の数学的な不変条件証明ではなく、敵対的再作成の認証でもない。
- 構造検査初回でT130の正常GT3を誤拒否。BlueFlagAuthority.completedは車別でなく
  n*nペア履歴（コンストラクタ/既存2車テストで確認）でありn*nへ訂正。
  旧失敗ログ stage3-structure-negatives.log を保存。再試験は1回で合格した。
- TeamPit::Decisionのcfg(test)だけnow_cost/wait_cost表示値がwireに混入していた。
  実計算の評価に使う状態でなくtest専用出力値でありunit test復号は0として
  通常wireと一致させた。通常codecのfield1/2を変更しない。GT3_8整備中の旧実
  canonical本文とのT/end完全一致、毎tick旧proof一致が実証。
- Stage2旧source manifestの14箇所変更前後SHAをstage3-source-qualification.txtに固定。
  変更はowner検証関数、file機能・test-only wireで、251旧pinはbyte同一。
  元のStage2ソース・実行ログ・旧gate eligibilityを新ソースに偽装しない。
  Stage4例のidentity API接続のみ機械的に修正。未完成wall-scenarioは実装しない。
  今回の対象はlibrary/proof harnessであり、snapshot-file-tools全exampleの合格
  または実用CLI公開を意味しない。

## 実証結果

独立Astra high：当初構造・Git来歴に必須指摘、修正後 APPROVED WITH NOTES。
制限：構造検査は全内部関係の数理的証明ではなく、外部祖先Cargo設定の厳密来歴も未確認。

- 初期ファイル負対照1/1 11.60秒。在来正常T130の構造誤拒否1回は上記のとおり。
  最終負対照1/1 13.99秒（stage3-structure-negatives-pair-fix.log）:
  strict identity、異version、過大長、切断、checksum、T/body hash、code/assets/
  settings、独立構築不一致、変更した本文をrehashしても実seed/配列長/車参照を拒否、
  carry-overの永続印、既存file非破壊、temporary残なし。
- feature付きlib/tests check 8.48秒、構造修正版check4.04秒、git diff --check PASS
  （包括fmt/全releaseは繰越し、既存警告とStage3 missing_docs等の警告あり）。
- 実重点 gate tag stage3-focused-20261228-190352、
  19:03:52開始〜19:05:15終了、82.39秒、exit0、1/1 PASS。
  20分上限、最大同時1子process（一律共有期限1200秒）、競合測定なし。
  exe SHA 75e8c281c520d03667886cee76415dcc5fe318086a1de669d1fa93c3cf65cf33。
  実子9本（新規3、既存証拠変換/復元3×2）。全4窓で毎tick FNV+proof SHA256
  同一（各601点、合計2404点）、TとendのA/B正規全文同一。T/end構造検査PASS。

| 実場面 | T〜T+600 | ファイルbyte | 書込ms | 読込＋RaceSession復元ms | 結果 |
|---|---:|---:|---:|---:|---|
| GT3_5新規3process | 240–840 | 28,077,613 | 424.491 | 454.250 | PASS |
| GT3_8ピット作業 | 16,034–16,634 | 27,902,797 | 433.291 | 508.353 | PASS |
| GT3_5雨中盤 | 12,081–12,681 | 27,971,169 | 429.500 | 417.116 | PASS |
| GT3_8最終周 | 39,138–39,738 | 27,901,443 | 522.411 | 418.013 | PASS |

書込/読込時間は検査・正規化・hash、実I/O、読込側の復元を含む（純ディスク時間ではない）。
freshのproducer、uninterrupted A、readerは全て異なるOS process。readerは構築入力を取得
する新規raceを作るが、復元前にsteppingしない。coldプロセスglobal Eの差がないことを
対象窓で確認。旧3窓は実際に第2段で取得したAのT本文/毎tick/終点、独立B同一性、
旧exeとsource receiptを資格確認し新封筒に変換したもの。旧Aを今回のfile producer
だったと主張しない。各旧窓でcold file読込/実継続Bを行い、旧Aとの差0。
元の全7プリセットを別プロセスで終点まで再実行した証明ではない。
旧7製品digestは第2段で全桁一致した実結果を再利用（今回新規full 7本測定0）。
元の広い長期組は実在重点証拠で置換し、全周別process等の未確認範囲は残る。
実保存の24台サイズは約27.90–28.08MB、既存代表8周の実ピット・雨・終盤の値。

## 状態と片付け

実測ログ、保存T/end、子processログ、ヘッダ、試験・監査証拠は
target/snapshot-20261228/runs/stage3-focused-20261228-190352 に保全。
不成功のnegative scratch 1空ディレクトリと試験成功時の自作一時negative fileだけ削除。
空ディレクトリ0byte、negative fixtureは試験内で都度削除しており合計解放量の実測値なし。
HEAD afd64c66、main/origin f3a92896（他担当更新を読み取っただけ）。未コミット、
push/PR/merge/配布なし。第4段の実用CLI・scenario/drive_review/collision_eval連携、
速度改善測定と最終段まとめ試験は未実施。KJ判断を待つ。

Astra独立実ログ最終監査: APPROVED WITH NOTES。子PID9件すべて別、各A/B CSV全文、
各601連続tick、fresh producer-T=A-T=B-T全文、旧qualified-T=B-T全文、容量/時間と
最終negativeの結果を独立再確認。第3段の承認済み重点の結果と矛盾なし。
# 第2段・引き継ぎ時点の確認（2026-12-28）

状態: **第2段の部分完了。段末ゲートは未完了**。作業ツリーは
`snapshot-20261228`、着手時 HEAD `afd64c66`。引き継いだ未コミットの
状態スキーマ、ファイル保存、CLI は捨てていない。本体 `master` と
`origin/master` は前後とも `59f75f82`。push、配布、他の作業ツリーの
変更なし。

## 直した点

- `ResumeInputs` を構築済みセッションから取得し、異なる入力なら復元前に
  項目名を返す。コース・車両諸元・ピットの実入力ハッシュ、seed、要求した
  設定と正規化後の設定、混走等の解決された構成、会場、接触設定、開始前の
  リタイア予定、tick 0 のクラス規則、走行フラグ、ネイティブプールを照合する。レース中の人間操作
  およびカスタム spawner は既存どおり拒否。
- Live owner（Session、World、Driver、Vehicle、VehicleEntry、RaceControl、PitControl、StrategyAi）から汎用
  `State` 復号を外し、所有モジュールの明示 adapter に限定。全フィールドを
  列挙し、車の並びは 24 台以下を割当前に検査。ドライバーのソースから車の
  復元入口を呼ばせない検査を追加。
- 復元直後と終点の保存をバイトで照合し、毎 tick の全正規本文比較には
  バッファを再利用する。本文比較にネイティブプールも含める。外部観測は
  `RaceView::state_digest` と同順の車体・車輪姿勢、テレメトリ、車の表示
  状態で FNV-1a を計算し、既存の順位・入力等の比較も維持。
- 旧短期検証の「Formula」は `gt_proto_a` を渡し、車種を Formula 固有にする
  構築条件を満たしていなかった。`formula_x` を渡し、AX-26 が実際に構築
  されたことも判定する。
- 所有者のテストでは復号後に RNG、遅延フレーム、最後の wake、ピット
  呼出時刻、レース時計を一つずつ戻し、それぞれ正規本文に差が出ることを確認。

## 証拠

`target/snapshot-20261228/` に既存ログを残し、引き継ぎ後のログを別名で保存。

| 試験 | 結果 | ログ |
|---|---|---|
| snapshot-tools ＋ tests の compile | 合格 | `takeover-proof-check.log` |
| 単一クラスの既定 feature-off compile | 合格 | `takeover-normal-feature-off-check.log` |
| 実 AX-26 の 210→810 tick と Road の入力一致／不一致 | 2 件合格、テスト 28.19 秒 | `takeover-proof-formula-identity.log` |
| RNG・遅延フレーム、レース時計、ピット呼出 | 3 件合格 | `takeover-sensitivity-owner.log` |
| 実際に発生した後流を復元し、その wake を戻す | 1 件合格 | `takeover-sensitivity-wake-observer.log` |
| 引き継ぎ後の短期一括 | 8 件合格、テスト 98.34 秒（独立点検の指摘対応前） | `takeover-short-final.log` |
| 別に構築した混走の tick 0 ClassRules、一致／不一致 | 1 件合格、テスト 7.45 秒 | `takeover-class-rules.log` |
| 第2段 snapshot-tools の全ターゲット compile | 合格。第3・第4段 WIP を snapshot-file-tools に隔離 | `takeover-stage2-all-targets-check.log` |
| RaceControl と PitControl の独立クレート感度（指摘対応後） | 2 件合格。単体featureに不足した sim-track を接続 | `takeover-race-owner-sensitivity-recheck.log` |
| 会場ありFormulaの実壁・復帰観測と短期ハーネス | 2 件合格、テスト 2.01 秒。壁適用1、rejoin 1、走行復帰1816 tick。長期2件は未実施 | `takeover-wall-and-harness-smoke-final.log` |
| 車ごとの履歴共有・差分負対照 | 1 件合格、テスト 2.08 秒 | `takeover-car-framed-history-smoke.log` |

フルレース 0 本、打ち切り 0 本。保存し直したバイトの確認に加え、独立した
入力の不一致で seed、要求設定、接触設定、開始前のリタイア予定を分けて
報告した。上記は実行バイナリとファイル保存の同一性確認ではない。

## 独立点検

GPT-6.2 Astra high（KJ が代替モデルを承認）の最終ソース点検:
**APPROVED WITH NOTES**。混走規則の入力照合、所有型の復元境界、
第2段と後段のfeature分離、オンラインの厳密比較、legacy対象外条件を確認。
外部指紋だけ異なる場合も不合格だが、観測列と車を特定できなかった点を注記。
その注記への対応として、外部観測列をリングに保持し、該当車・項目・A/Bの
ビット値を表示する差分を追加した。容量約9MiBを512MiBの範囲内から予約。
差分追加後の再確認・長期全体ゲート・WASM照合は未完了。

## 長い検証の負荷

- 短期の実本文は8,055,546B。Worldのtrack、pit_lines、families、racing_line
  だけで7,659,543B（95.08%）を占め、実際のT=9と14で全バイトが一致した。
  動的なVehicle／Driverやその遅延・ピット状態を同様に省略する根拠はない。
- hash以外も混じる短期2.08秒、約29回の全SHAからの保守概算では、
  製品の指定207,000基準tickのみで約4.1時間相当。Bや完走を待つ追加tickは別。
  これは実走行の完了見込みではなく、既存scalarを使い続けない判断材料。
- 正規本文は一切変えず、検証バイナリに限って、対応機のみCPUの
  SHA/SSSE3命令を使うSHA-256を追加した。非対応機は既存scalarを使用する。
  WASM、プロダクト、`sim-snapshot` の `forbid(unsafe_code)` は変更しない。
  既知標準値・ブロック境界・既存scalar・実本文と1bit差の検証と速度計測は、
  KJPCの別性能計測が終わるまで実行しない。
- サイズ8.06MB・43場面を仮定すると、T／終点のA/B本文は約1.29GiB、
  CSV等を含む作業用の空き目安は2.5GiB。実測時は動的に増える。
  512MiBは共有履歴ページと外部観測列の保持枠で、プロセス全体のRSS上限ではない。
  疎な型付き保存、A/Bの実行中セッション、比較バッファは別に消費する。
  この履歴枠を超えた場合には必要な証拠を黙って落とさず失敗する。
- 独立点検で、追い抜き記録がstep前tickで発見より1tick古いことを確認。
  発見1200、記録1199、T=719、疎アンカー600の境界で600を誤って削除しないよう、
  実履歴を600tick前まで保持する。合成テストは別計測終了後に実行する。

## 残る作業

- 第2段の長期比較ハーネスを追加。Aは各設定で一度だけ連続走行する。
  過去の必要範囲について、実際のAの正規本文はフィールド単位の共有ページで
  保持し、疎な型付き保存からTまでの全 tick を照合してからTの実バイトと
  突き合わせる。Tで新規復元したBも最初の操作前に内外の指紋と本文を照合。
  捕捉後のBはAとオンラインで進むので、不一致の最初の tick で双方の
  正規本文を出し、フィールドID・車の配列ID・相対位置・A/Bのバイト値を記録できる。各tickのBは実バイト一致を確認した場合のみAのSHAを再利用し、内外の指紋比較を省略しない。
  ピットなしの初接触は実際に検出した1 tick前。長期ゲート自体は未実施。
- 既存の製品ダイジェストは `tools/check/digests.json`。Stage 0 証拠
  `runs/015_legacy_9000_stage0/run.log` の指定 seed、9,000 tick では passes=0。
  14:56:58 JST の KJ 決定により、その不在を今回のAでも実測した場合のみ
  legacyの追い抜きは対象外。他6組は実際の追い抜きが必須。9,000 tick や
  他の場面、ビット・ダイジェストの同一性は変更しない。
- 会場壁を有効にした独立Formula組は、既存の実壁復帰fixtureを再利用する。
  実際に壁の解決を車体が採用したtickと、その後のrejoinと復帰を観測する。
  観測フラグは検証feature専用で判断に戻さず、失敗して物理が巻き戻った
  stepも数えない。7プリセットの全RaceSession比較と混同しない。
- 全体テスト、clippy/整形、WASMとの一致（WASMビルドと資材は未確認）、
  段末の製品 7 ダイジェストと独立点検は未完了。検証用 ABI の公開変更なし。
- 第3・第4段の継承作業は未完了。別プロセスでの互換性、構造不正チェック、
  実行時とビルド時の由来照合、持ち込み区分、スナップショットの保存と CLI
  検証はこの報告に含めない。既存の CLI は会場壁観測
  `snapshot_wall_resolved` 未実装のため例を有効にした全ターゲットのビルドは不可。

## 別の実機性能計測が終わった後の再開手順

最後の確認では、別作業が `-SimAppTimingReport` 付きで road8.json を実行中
（PID 18736、15:12:17 JST開始）。前のシーンが終わっても次が起動するので、
一時的にプロセスが見えないだけでは着手しない。計測系列の終了を確認してから、
この作業ツリーで次の短期コマンドを **1回だけ** 実行する。長期は起動しない。

```powershell
$before = $env:RACING_SNAPSHOT_SHORT_TIMING
try {
    $env:RACING_SNAPSHOT_SHORT_TIMING = '1'
    cargo test --locked --offline --release -p sim-session --features snapshot-tools --test snapshot_long_resume -- --nocapture --test-threads=1 2>&1 |
        Tee-Object -FilePath 'target/snapshot-20261228/takeover-final-short-and-timing.log'
    if ($LASTEXITCODE -ne 0) { throw "Stage2 short gate failed (exit $LASTEXITCODE)" }
} finally {
    $env:RACING_SNAPSHOT_SHORT_TIMING = $before
}
```

合格条件は4テスト合格・長期1件ignored。SHAの標準値/境界/実本文/1bit差、
外部観測だけの差の負対照、履歴境界、実Formula壁観測を確認する。
`short_proof_timing` 行のscalar／高速SHA／encode／全バイト照合の各ms値を
基に所要時間を更新する。失敗・性能計測再開・環境異常の場合は、観測箇所と
ログを報告して中止し、同一コマンドを繰り返さない。短期が通っても、
段末の一度きりの長期ゲートは独立確認と実行可否の判断まで保留する。

## 最新短期実測と重点化（15:39〜15:43）

別のUE性能計測終了後、既存の短期試験を1回だけ実施し4件合格・長期1件ignored。
テスト2.72秒、releaseビルド70秒。証拠:
`target/snapshot-20261228/takeover-final-short-and-timing.log`。
8,055,546Bを対象にscalar SHA 40.533ms、x86 SHA 5.284ms（7.67倍）、
全文encode 2.288ms、全バイト一致0.320ms。外部観測だけの差の負対照、
履歴境界、標準／scalar／実本文のSHA比較、Formula実壁と復帰を含む。

KJが15:43:49に重点検証への変更を明示承認。具体的な変更・省略範囲は
DESIGN-CONTRACT末尾の追記が優先する。7製品ダイジェストの全数・指定tick、
実際の場面の600 tick完全比較、代表gt3_8の全車結果確定を残す。
現在のソースはSHAを必要なA tickだけ算出し、事後場面の捕捉後はraw履歴の
保持も不要になる。A/Bの比較は全文バイト/同じSHA-256/外部FNVのまま。
ケースの固定最大2並列、全体20分上限と即時停止制御を追加した。
重点版の実行前に短期テストと独立監査を再確認する。

概算（確定実行時間ではない）: 指定A 207,000tick、代表の完走約48,000tick
＋他の場面約25,200tick、B約73,200tick。Aの実raw履歴100,000tickの場合
encode約3.8分、比較AのSHA約6.4分、Bのencode/全バイト一致約3.2分。
比較処理だけの直列合計約13.4分、実走行と履歴管理等は別。
全Aをraw保持した場合+4.1分。2ケース並列で12〜20分を目標とするが、
場面・完走の到達時刻とPC負荷に依存し、20分で明示的に中止する。

さらなる安全な時間削減案（今回は所有型の変更を追加しない）:
構築4値は8MB本文の95.08%と実測した。将来、これらのworldフィールドID
2/9/65/67を所有者側でFrozen<T>として包み、変更可能参照を渡す際に
OnceLock<Arc<[u8]>>を常に失効させる。実際の全書込み箇所（enable_pit_lane、
attach_racing_line、ensure_family/生成）をコンパイル境界で捕捉し、
初期構築、復号、別ケースでキャッシュを再作成する。既存のOwnerRecord
単一フィールド台帳からraw本文と比較用射影を生成し、4値は実値の
Stateエンコード結果をケース内で毎変更時に全バイトで照合してから
同一の不変bindingを適用する。単なるハッシュ値/アドレス/同じ設定名では
同一視しない。同じ不変bindingと全B/Dフィールドのバイトが一致すれば、
元の順序・長さ・ヘッダでの全文も一致する。T/終点は独立の従来
エンコーダで完全な保存・SHAを照合。負対照は全4値の変更、clone独立、
復号と再構築、別ケース、同一ハッシュ代用禁止、全文再構成一致。
本文全体SHAを毎比較tickで算出する意味では別方式となるので、独立監査と
別途承認なしに採用しない。現在の重点版はこの射影を使っていない。

## 重点ゲート1回目と容量根因（15:55:24 JST開始）

実行タグ `focused-20261228-155524`、188.99秒でFAIL、exit 101。
再実行なし。Formula World実壁はT=0→1816、実壁1/rejoin1/実復帰1816、
1817tickの内外指紋とT/end双方の全バイト一致で合格。
GT3_5はT0青前、339tickまで一致、340tickで527,668,216Bの履歴予算超過。
GT3_8は別ケース失敗の停止で319tickまで一致。7製品ダイジェストは未到達0件。
比較の不一致でなく履歴容量の停止であり、完了とみなさない。
証拠は上記タグ配下、`takeover-focused-20261228-155524.log` に保持。

GT3の実T0全文25,903,751B。従前の8.06MB計測はlegacyであり、
GT3の比較時間の見積もりは過小だった。再走行せず、実失敗ゲートのT0本文
全バイトと同一のGT3_5 Aを単独で340tickまで進め、元の4KiB共有方式の
割当量を計算して照合。7.87秒、`takeover-capacity-diagnostic-9932.csv`、
元の停止tick340を再現（530,000,887B、上限527,668,216B）。
tick120は43,248,700B、green後の次frame新規pageは約2,454,000B/tick。
Driver全体453,704,628B（85.6%）、遅延SnapshotBufferだけ、
内側field単位の候補計測でも286,950,232B。実ドライバー24人の容量は
11〜22sample（平均17.58）。push_front/pop_backで古い値の配置が毎回
動き、同じサンプルでも固定offsetページ共有が失われた。
field単純分割の試算526,462,364Bでは全体0.7%しか減らず不足。
共有位置を実サンプルtickで区切る必要がある。容量の増加だけで対処しない。

GT3の実World構築5値は25,466,086B（T0の98.3%）、各値は341tickすべて
同じpageが再利用されていた。tick340で全文28,074,755B、動的部分約2.61MB。
全文を毎tick処理する従前の代表48,000tickは、legacy実測比例だけでも比較
約26分となり20分上限を超える。KJは16:07:13に厳密binding方式を承認。
設計はDESIGN-CONTRACT追記に従い、通常保存を変えない。

実壁の再資格化は `formula-wall-reuse-manifest.txt` に監査対象sourceと
実関連assetsの263ファイルのSHAを固定した。旧gateのexe SHA
b2a3e44fe79d32e9ea990090267e441bbc3ab66363947e5eb82af692a6420e1b、
実T/endと1817行の証拠、実World T0を再照合する。
旧dirty全sourceのSHAは記録されていないため、今回限定で通常物理計算非変更
のAstra監査を根拠にした再利用であり、将来の一般的な再利用の承認ではない。

最新compile: snapshot-tools重点テストcheck合格（6.88秒）、
feature-off check合格（1.03秒）。実測の再確認と短期負対照は実行中。
最終の20分上限重点ゲートは、短期成功と独立点検の後に限る。

## 効率化の短期実測・負対照（最新）

`takeover-projection-short-and-timing.log` 6件合格・長期1件ignored。
テスト17.62秒。`takeover-frozen-binding-negative.log` 1件合格、0.03秒。
GT3同seed A単独で旧容量停止tick340まで実際に進め、最大新履歴を保持する
条件で235,530,694B（観測枠込み）、旧530,000,887Bから55.6%削減。
静的binding実payload総計25,466,086B。512MiBの履歴枠を増やしていない。
旧ゲート実T0全文とも完全一致。実GT3のT0、120、180、327〜340の
projection展開全文を独立通常保存全文と照合。実サンプルの並び替えと
同一sample tickの別バイト、疎anchor境界、別case binding、異binding値、
同一外部以外の正規状態差の負対照、FrozenValueの可変参照・clone・復号、
SHA標準値・境界、旧壁証明の限定再資格化も確認した。

GT3 warm実測: 全文28,074,763B、動的projection 2,608,682B。
全文SHA 18.575ms・全文encode 8.130ms、proof SHA 2.264ms・
proof encode＋実binding 1.457ms・全projectionバイト比較0.084ms。
比較処理モデル: Aの保持100,000tick、比較A/B約73,000tickなら、
A encode約146秒、比較A SHA約165秒、B encode/全バイト約112秒、
直列で約7分の比較処理（実走行・履歴等は別）。代表全周だけでも
旧方式の全文比較は20分を超える計測モデルだったが、新方式は代表
48,000tickの比処理約4.2分＋走行。2ケース並列で12〜20分目標の根拠。
実行時間の確約ではないため自分の試験20分ハード上限は維持する。
先回の完了Formula証拠を今回限定の資格で再利用し、未完の7ケース
だけを次の一括実行の対象にする。監査結果を確認後に開始する。

## 改良後の一括実行結果（16:23:41 JST開始、625.52秒で停止）

タグ `focused-projected-20261228-162341`。最新短期合格の同じexe
SHA `c99024b4a77a2f32472cbb2085f8e4b6a8cbd6741e1692a24b3865983a8cec94` を
再ビルドせず、競合なし確認後に通常優先度・2ケース・20分上限で1回実行。
625.52秒（10分25.52秒）exit101。証拠・元ログ全て保持。
旧履歴容量超過は再発せず、実際の正規本文・binding・外部観測不一致も0件。
停止理由は雨5周の実rejoin不在。現行契約で必須だったため、一次失敗を
報告し、別ケースを停止する設計が期待どおり動いた。未到達は合格としない。

| ケース | 製品digest | 実際の復元比較 |
|---|---|---|
| GT3_5晴れ | 30,000 tick、4a4eba39f26b7bcc 全桁一致 | 6窓全部PASS、全ケース合格。全車結果確定27,904、履歴peak42,326,671B、310.887秒 |
| GT3_5雨 | 30,000 tick、2d7ef968ea1da21b 全桁一致 | 実6窓全部PASS、全車結果確定30,964までrejoin不在のため契約上NG。313.871秒 |
| GT3_8代表 | 48,000 tick未到達 | 初接触、rejoin、追抜き、ピット5秒前、実作業の5窓全部PASS。青前T0から独立枝の26,177tickまで完全一致し、別ケースNGで中断。624.826秒 |
| app5、legacy、road、road_rain | 未実行 | 未実行 |

実600tick窓の合格は17本。製品ダイジェスト2/7、全ケース合格1/7。
Formula実壁独立証明は旧合格の今回限定再資格化PASS（現World初期全文、
現在source manifest、旧exeと1817行及びT/end証拠を照合）。
正規本文や外部指紋の差分ファイル0件。現行の必須条件を変更するまで
GT3雨を全合格とはしない。完了済みケースの再走行は起動していない。

各実窓のT/終点と全指紋・全文SHAは各caseのreport.csv及び各continuation.csv、
全文A/B.state、実静的値のfield/length/SHAはconstruction-bindings.csvに保存。
Astraの最終ソース点検はAPPROVED WITH NOTES（今回限定の壁qualification、
実PassEvent前の600tick窓、実測が別途必要）、短期実測6/6とFrozen1/1は
先述の通り。Stage2完了、push、配布はしていない。

## 実在場面の横断証明・残5ケースへの移行（16:35:03 JST承認）

KJが「推奨：実在場面を横断検証」を選択。実完走と指定digest一致の上で、
未発生の偶発事象をN/Aと記録し、全7ケースで実際に発生した各偶発場面を証明する。
規定イベントは緩和しない。前段の旧証拠を捨てない。

旧manifestを `formula-wall-reuse-manifest-focused-162341.txt` に固定保存。
旧263件中、実行コーディネータを除く262ファイルの現行SHAと旧manifestを照合済み。
今回変更はコーディネータ・独立証拠資格モジュールのみ、通常物理・AI・復元codec・
proof projection/history/SHAと壁fixtureは同一。旧実行のexe SHAは上記のc99024b4...。
読み取り資格テスト `takeover-prior-case-qualification.log` 1/1、2.31秒。
旧GT3晴雨の製品digest/完走、6窓ずつ、GT3_8旧5窓の全traceとT/終点の
実A/B生本文・full SHA・末端proof SHA、代表prefix 0〜26,177tickを確認。
`takeover-cross-case-policy.log` 1/1、偶発だけ対象外と規定事象の非緩和を検証。
snapshot-tools長期ターゲットcargo check 1.48秒、release testリンク21.40秒。
Astra最新独立監査 APPROVED WITH NOTES（旧2ケース/5窓の限定再利用、
全7digest、偶発事象の横断集約、20分上限; 長期実証は未完了）。

代表GT3_8の旧最大tickは26,177。中断tick時点の型付き全A/Bは保存されておらず、
最後の独立A/B全文の短窓終点は16,634。両者を旧状態から復号する方法で無中断Aを
置き換えない。代表の独立T0から1本だけ継続し、以前の5窓は新しいAで同じ
実事象時刻とTを観測した場合だけ再使用する（旧5窓を再走しない）。
代表旧prefixの内部proof SHAと外部FNVを新Aの0〜26,177tickで照合する。
残りのケースはgt3_8、legacy、app5、road、road_rain、最大2並列。
旧実測のGT3_8 26,177まで10.4分（旧5窓計3,000tick・履歴保持・他ケース競合あり）、
GT3晴雨各約5.2分を基準に12〜20分を目標とする。20分は明示ハード上限、保証値ではない。
Formula／GT3晴雨の再走は0。16:44:37に別担当のdrive_review R5が実行中だったため、
こちらの重点ゲートはまだ開始していない。別担当には停止・優先度変更等をしない。
## 承認済み残5ケース重点ゲート合格（17:02:00 JST）

16:45:26に競合実走行プロセス終了と約18GiB空きRAMを確認。
`focused-remaining-20261228-164533`、16:45:33開始・17:02:00終了、
**987.19秒（16分27秒）、exit0、テスト1/1 PASS**。
通常優先度・2並列・1200秒上限を維持。exe SHA
`32d884384d2e87cc59f43d7eb7d0032f6626320b8e1ee5075c416a4116ad8421`。
証拠は同タグのruns配下、`takeover-focused-remaining-20261228-164533.log`。
gate.txt completed全7、実際の横断coverage 9種を確認。
canonical body/binding/外部指紋の第一相違・失敗ファイル0件。

| 製品プリセット | 指定tick | 実測＝期待digest | 全車結果確定tick（legacyは指定終了） | 実証 |
|---|---:|---|---:|---|
| gt3_5 | 30000 | 4a4eba39f26b7bcc | 27904 | 旧実6窓、資格再使用 |
| gt3_5_rain | 30000 | 2d7ef968ea1da21b | 30964 | 旧実6窓、資格再使用、rejoin未発生 |
| gt3_8 | 48000 | 130f260a9f708cb8 | 46632 | 旧実5窓時刻再確認、新規2短窓、代表A/B全周 |
| legacy | 9000 | de2849f867ef4b10 | 9000 | 新規1短窓、初周接触/追抜き/rejoin未発生 |
| app5 | 30000 | 5f5cc0c2b0dd4b36 | 27715 | 新規5短窓、rejoin未発生 |
| road | 30000 | 83f69e2f3cd1e5c3 | 36719 | 新規5短窓、rejoin未発生 |
| road_rain | 30000 | 38708450a70f5cc7 | 43870 | 新規6短窓、rejoin未発生 |

旧17短窓と新19短窓、計36の600tick実場面連続比較が合格。
代表全周はT0から46,632tick、46,633比較点で独立A/B完全一致、811.907秒、
full endpoint SHA `bda7b8bae4ca147ad99dd49baecfffe58623252e7ce629ea0bf6162adfaf184e`。
旧5窓の事象時刻すべて一致（初接触2565、rejoin2737、追抜き4242、
pit entry15527、pit service16034）。旧prefix 26,177まで全tick照合済み。
代表の最後の周39138から39738、最初のチェッカー44407から45007の各窓も一致。
横断事象は初周接触、追抜き、rejoin、グリーン前、最終周、チェッカー後、
ピット前入庫と作業、雨中盤の9種すべてが実在して比較合格。
Formula World実壁復帰の旧独立1817比較点も資格再使用で合格。GT3晴雨・旧5短窓・
壁の重複再走は0。全7指定digestは同じ製品条件で全桁一致した。
履歴peakは今回最大42,701,346B（road）、代表23,253,784B。
容量による中断は再発しなかった。全7ケースの重点合格は全7の終点まで独立Bを
継続したことを意味しない。他6ケースの全周継続と旧3600tick比較はKJ承認で省略。
従来の全面的WASM/ネイティブ照合、全ワークスペースreleaseテスト/clippy/fmtは
この重点実行の対象外であり、まだ段末完了ではない。Git未コミット、push/配布なし。
## 段末の短い静的確認（長時間試験の再走なし）

| 検査 | 結果/実時間 |
|---|---|
| cargo check --locked --offline --workspace --all-targets (通常) | PASS 20.98秒 |
| cargo check --locked --offline -p sim-session --features snapshot-tools --all-targets | PASS 1.94秒 |
| cargo clippy --locked --offline -p sim-snapshot -p sim-session --features sim-session/snapshot-tools --all-targets | PASS 10.47秒、警告のみ |
| cargo check --locked --offline -p sim-wasm --target wasm32-unknown-unknown | PASS 19.58秒、実行同値試験ではない |
| cargo fmt --all -- --check | 未合格 exit1 2.36秒、14ファイル書式差分 |
| git diff --check | PASS |

各ログは `takeover-final-*.log`。全workspaceのreleaseテスト、
fresh WASM/native実行bit一致は未確認。今回のコンパイルでは追加のレース走行なし。
fmt差分の7ファイルはStage2のschema/codec、7は既存vehicle HEAD側の通常行。
後段のWIPはこのデフォルトfmt検査対象外。
現行ソース（検証済manifestに含まれる）が変わる整形はこの段末の結果を書き換えず
別の変更として扱う。Stage3/4ファイル本体は未コミットで隔離featureに残している。
第2段だけのコミットで未追跡ファイル本体を除外する際はCargoの明示exampleと
libの後段モジュール登録の分離が必要で、この変更もmanifestとの差が出るため
現行実証版を保存し資格照合の扱いを明示してから行う。
## 現在の引継ぎ・次段（KJ判断待ち）

17:02以降の短い確認完了。branch snapshot-20261228 HEAD afd64c66、190 status
entries（tracked変更99 / untracked91、報告含む）。本体masterとorigin/masterは
他担当により `f3a92896` へ進んでいるが、本作業でgit masterの更新・push・
マージ・配布は一切していない。証明の対象は現隔離のdirty sourceにつき、
現行masterの同一性・統合済みを主張しない。まだコミットしていない。
前段・今回の証明やログは全て保持、別担当のfiles/processには手を触れていない。

第3段へ進む場合は、別段file-tools WIPを現実装の正規codecへつなぐ。
厳密metadataと素材/入力/実バイナリidentity、破損/切断/異版/誤設定拒否、
原子的な保存、load直後の同一本文を短い負対照で確認する。
Stage4のCLI（未実装のsnapshot_wall_resolved呼出含む）はここで完成としない。
実際の新しい短いレースを1件だけ3プロセスで、独立無中断A対
producer保存→cold新規process load/継続Bの完全復元・毎tick一致を確認する。
長い別プロセス試験を最小化する候補は、Stage2の資格済み実A保存T・実trace・
実A終点を明示的な出所付き試験入力として使い、後半/ピット/雨などを新プロセスで
実ファイル読み込み後600tick続けて保存Tとend全文・毎tick照合すること。
旧rawを現行exe由来の過去のfile保存として偽装しない。旧Aが現行通常の挙動に
適用できる根拠と厳密identityを監査し、元第3段の長い組から異なる範囲は
KJの承認が必要。前段の重点レースを0からもう一度走らせない。
保存・復元で効果が得られない場合、最初の相違tick/fieldを特定して停止する。
# 第6段: incident ON 保存・再開（snapshot 専用作業）

基準: master `8e0d8e90e838e1389d76ddbf03ecf90a226c6a6a`（Stage5 音声反映済み、個性schema2/ABI9）。作業枝 `incident-snapshot-20261228`。KJ 23:12:18承認の重点確認。別担当の公式ON7は7/7合格（429.86秒）、並行実測をしない。ここでは保存・復元のみ。通常走行、UE、音声、ABI/WASM公開APIは変更しない。

## 根因と対応

- 旧コードはRaceSessionのsave/resume_inputs/full/proofでincident captureを拒否し、World owner codecとcopyも拒否/None。Pb2Configのincident_log/stewardsを正規化からskipし、tick0のenable操作で構築同一性を更新していなかった。したがって拒否を単に解除すると履歴/結果が失われる。
- schema3で構築requested/effective config両flagとtick0最終ON/裁定有無を記録。OFF/観測のみ/裁定ONは互いに互換ではない。旧schema2ファイルを新実行ファイルで厳密に再開できるとはしない。
- Worldはscratch・全substep samples・armed・substep・mismatch。Sessionはcontacts/vehicles/ranks/first_corner/failure、IncidentLog全active/ready/published・raw sample・車tick evidence・prepared tick・Publication全trackers/waiting/ready/records/views/next ID/length、Book全threshold/cursor/investigations/warnings/seconds/rulings/penaltiesを所有層で全項目codec/clone。通常のchecker結果は既存codecに含まれる。復旧不能な失敗/途中境界は拒否し正常ONに昇格しない。
- 数値float bits、Option/未知/Yes/Noを保存し、頻出車tick行をpresence mask・2bit状態・型付き値でcompact化。新フィールド欠落をexhaustive destructure/buildで防ぐ。境界/不正タグ/bit負対照で検証。
- decoderは全車連続tick行と派生evidence、raw pair/order、phase/ID/時刻、trackerとactive・waiting・recordsの照合、直近World/Session batch、World最終scratch vs substep3同値、ON tick>0のcomplete 4substeps、Bookを保持済みviewsだけから再計算して全warning/seconds/ruling/penalty/cursor一致を検査。将来時刻や途中捕捉を許さない。チェックサムは破損検出であり認証ではない。
- CLIの既存ケースはOFFのまま。suffix `-observed` または `-stewards` を明示して保存・ロード・verify。失敗で進まないtickは停止しエラーを返す。
- 通常のOFF product digestは物理・AI入力不変、変更はsnapshot feature内。公式ON7/旧OFF7を再度走らせない。snapshot正規body bytesのschema変更と通常製品外部digestを混同しない。

## 容量

実測 T2390 39,216,250B、T2459 39,345,523B、T2990 40,290,715B（bodyのみ）。2390→2459は約1,873.5B/tick（24台、raw含む）。この増加率で既存GT3_8 T46632を外挿すると約122MB（116.5MiB）、60,000tickなら147MB（140MiB）程度。追加接触/車状態で変動する。KJの時間/容量方針のもとONのみに256MiBのhard file-body cap、OFFは128MiB維持。header/expected identity照合前に大bodyを確保しない。実byte長のみを確保し、不正settingsでONを偽装して拡張しない。数値境界testのみ、大容量書込はしない。上限超は履歴を省かず拒否。全長レース/30周等を保証しない。上限はファイルbodyであってプロセスRSS上限ではない（復号/clone/証明は追加メモリ）。既知tickでのsaveを優先し、長いON scenario探索の履歴全cloneは避ける。

## 実際の重点証拠

G5C seed42、同じ実接触ID25、単一A baselineで3場面の正規ファイル保存と厳密再開を証明。各T..T+4全canonical bytes、外部digest、views/incident records/rulings/penalties/official分類、未来view不在を照合。3回の全レース走行ではない。

| 場面 | sim_tick | file bytes | 審議 | 裁定 | penalty | official |
|---|---:|---:|---:|---:|---:|---|
| threshold発生 | 2390 | 39,219,097 | 1 | 0 | 0 | Pending |
| closedで結果窓待ち | 2459 | 39,348,370 | 1 | 0 | 0 | Pending |
| 実裁定済み | 2990 | 40,293,562 | 0 | 1 | 0 | Pending |

実scene test実行29.29秒、初回build/単体/実scene一括148.55秒。裁定1件の有罪/penalty発生までは主張しない（この接触はpenalty0）。独立既存warning fixtureの3警告→追加5秒・codec経由の再開は合格。公式順位前後は短いchecker fixtureでPending→Final・再開分類同一（実レース全周の結果確定再現ではない）。unit初回4/4、Book1/1合格。

Astra独立静的指摘のsubstep4・最終scratch整合、ON容量上限後、最終unit5/5（7.61秒）、旧3実bodyは新validation・checksum・全文raw再encode一致3/3（1.38秒）。旧ファイルを別buildでstrict loadしたとは扱わず、元実行ファイルの証拠を保全。追加全レースなし。

ログ/実ファイル: このworktree内の `target/incident-snapshot-20261228`。本体・CSV・実行ファイルはgitへ入れない。元snapshot branchの証拠を変更しない。

## 最終実測と引継ぎ

追加validator/容量条件を含む最終重点gateは220.254秒、全step exit0。unit5/5、旧body資格1test（3body）、strict file negatives1/1、World実4substep/scratch負対照1/1、normalおよびsnapshot-file-tools all-targets compile、CLI build/save/strict verify-file全PASS。CLI独立実行: G5C-stewards seed42 T2390..2396一致、比較時の頭から17.773秒・保存再開4.866秒。旧sceneのT2390 body SHAと新独立CLIのT2390 body SHAが同一（51d500245fde18b0b04ded88d1d4b4e3d65982e8cb0509b229c9b6c4cf6b850a）。元3実場面の追加再走は無し。Astra最終 APPROVED WITH NOTES（CLI成功条件を満たした）。全周の容量、実レース終点の正式順位、UE配布におけるsnapshotは未証明。

検証は基準HEAD8e0d8e90のdirty buildであり、新commit/統合後のstrict同一性を主張しない。実3scene executable SHA256 e816a507cd2b2647c263ac29be5e6d601fbcc3aaf58b7132c24476920a0d74e7、新CLI SHA256 7da73c58379dec989c76fe013de21ecbaad7450732e98d1e9996853028aaf1dd。両方の実exeをtarget内にハッシュ付き保全。実sceneのbody hashとファイルheaderは保持。検証後のrustfmtは既存World/StewardBookの今回のtest-onlyブロックのみ（空白/同モジュールimport順）、ハッシュ対応は final-format-mapping.txt。差分検査0、TIMED checker 11 targets一致。実験用targetは本課題のログ/証拠と再利用buildを保全し、不要と確定した削除0B。1GB超の無断削除なし。

local commitのみ。master、origin/master、他の作業ツリーおよびデスクトップ版を更新しない。別担当が必要な承認後に専用validation branchへ統合する。

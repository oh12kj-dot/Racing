# 第0段 棚卸し（作業途中、2026-12-28）

基準 HEAD `89225d28`。3車種 seed 42、緑旗後120秒の観測。全車を60 Hzで記録し、接触力が正の車から縦8 m・横3.5 m以内の走行車のうち |ds|+|dt| 最小を相手と推測、同一組で60 tick以内をまとめた。数は順に全件、最大力1/10/30/100 kN以上の件数。

|車種|推測接触|1 kN|10 kN|30 kN|100 kN|
|---|---:|---:|---:|---:|---:|
|Formula|1|1|1|1|0|
|GT3|9|9|9|5|0|
|Road|14|14|13|7|2|

各1本の120秒であり、5周レースあたりの平均ではない。`lap` は sim の生値で、初期グリッド通過を含む。各々の値は Formula: 2 が1件、GT3: 1 が9件、Road: 0 が1件、1 が13件。実際の相手を記録していないため組の正しさは未検証。実況が使う起点は力でなく汚れ情報の変化であるため、この表は実況の検出件数そのものではない。詳細サンプルと実行条件は `target/penalty-20261228/runs/`、計画は `target/penalty-20261228/measurement-plan.txt`。生成方法は同階層の observer と分析スクリプト。

## 現行の経路

`sim-core/src/contact.rs` は候補組を順序付きで作り SAT と接近速度から力を算出、各車に力と接触点を入れるが相手IDは渡さない。`world.rs` は各車の最大力を `last_vehicle_contact` に残す。`RaceIncidentLog.cpp` は汚れの変化と近接車から相手を推測し10秒の組ごとの抑制を行う。`RaceReplayDesk.cpp` はその記録をリプレイ候補に用いる。力が最大でない相手は後から復元できない。

`RaceSession::checker_crossing` と `CheckerResults::compare` は完走周回、tick、tick内の通過時刻、車IDで順序を決め、`classification` はこれを反映する。`FieldFinish` はチェッカー後の各車の通過とリプレイ末尾を追う。`RaceSeriesDesk::ReadSeriesOrder` は表示フレームまでの完走順と分類を組み合わせて点数に使う。加算後の結果は別APIで提供し、走行中の分類を保持しつつ結果表示とシリーズ得点に接続する必要がある。

`docs/commentary/design-contract-2.md` 冒頭、`docs/commentary-common-gaps.md` 項目3、`tools/ue_build/render_race_speech.py` の禁止語と許可例外が責任・ペナルティを禁じる。記録された決定のみを許す限定変更と、それ以外の禁止の維持が必要。

第1段の論点: 30 kN / 接近3 m/s の値、接触箱前後1/3、相手へ寄った量、通常より強い減速、1周目の最初のコーナーの境界、複数同時接触と1秒統合の扱い。接近速度・接触点の車体上の位置・前歴は現行の観測CSVにない。

## 未完了

5周全体の車種別接触件数・1周目以後の分布、UEと同一の汚れ変化起点の組一覧、棚卸しの残り、ダイジェスト7種および全 release test は未完了。測定の推測は診断目的で、採否を判断する資料としては不十分。

補足: `RaceImpactFx.cpp` は同じ傷・接触点の変化を衝撃エフェクトに使う。UE の `RaceIncidentLog.cpp` は映像から off/spin/slow を観察し、`RaceYellowFlags.cpp` は 2.5 m/s 未満が 0.75 秒続く状態とリタイア車を黄旗判定に使う。シミュレータ側の `track_incidents()` は復帰中かつ車体中心がコース内の走行車の読み出しであり、スピン等の出来事履歴ではない。`update_track_hazards()` はリタイア車の停止と撤去を扱う。

準備時の読み取り: 本体 `C:/AI/App_Dev/Racing` の master は `89225d28` で未コミット変更なし、fetch後の `origin/master` も同一。デスクトップ `Race Spectator.lnk` は `C:\AI\App_Dev\Racing\dist\RaceSpectator\RaceSpectator.exe`、引数 `-SimAppVenueWalls`。配布元の SOURCE_COMMIT は `db9d8ced8282482a63f174c24d75f89bb8a80760-dirty`。調査した未統合960ブランチの対象ファイルは `target/penalty-20261228/branch-overlaps.txt` に保存。作業ツリーの未コミット変更は別作業 `release-trunk` の `ue/Config/DefaultEngine.ini` のみで手を触れていない。snapshot-20261228 は未統合だが共有 incidents.rs は存在しない。

## 5周一括観測（seed 42、各1本）

全車の記録末尾は生の laps=6、走行状態で、24台とも5周を終えた。推測の方法は上記と同じ。

|車種|接触|1 kN以上|10 kN以上|30 kN以上|100 kN以上|1周目|2周目以降|緑旗後秒|実時間秒|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|Formula|1|1|1|1|0|0|1|385.92|114.99|
|GT3|17|17|16|10|0|9|8|465.82|140.50|
|Road|16|16|15|8|3|14|2|611.25|202.19|

各1レースなので seed によるばらつきやクラスの平均は評価できない。接触CSVは `contacts-full.csv` と各 run の `contacts.csv`。周回はグリッド線通過を含む生 laps 0または1を1周目、2以上を以後として集計。推測の起点に物理の最大接触力を用いており、UEの汚れ差分起点とは一致しない。レース中の他の組を見落とす可能性もある。

検証経過: 7種類の基準ダイジェストを `target/penalty-20261228/digest.txt` に記録。最初の release test の起動は、並行中のダイジェストEXEをWindowsがロックし再リンクできず、テスト実行前のビルドで失敗した（`cargo-test-release.log`）。原因の一時 example を外し、ダイジェスト終了後に release test を単独で再実行中（`cargo-test-release-serial.log`）。

UE の傷は `SimWorker.cpp` で `contact_n > 2400 N` かつその車の過去最大を超えた時に更新され、強さと車体座標の接触位置を量子化する。`RaceIncidentLog` の起点はこの量子化された傷の変化であり、物理側の毎tick最大力を使った表とは別の検出器である。今回のサンプルに接触点・車体姿勢・量子化状態はないため、後から完全に同じ起点を再現できない。

release テスト（テスト群全体の集計）: 1,245 合格、1 失敗、156 ignored。`t_drv_05_performance` は全体実行中 45.943 µs/回で 25 µs の線を超えた。単独再測定では 7.265 µs/回で合格したが、全体試験自体は不合格のまま。負荷の影響は候補であり、原因の確定ではない。全体 `cargo-test-release-serial.log`、単独 `performance-isolated.log`。

結果表示と差: `RaceHudDesk.cpp` は `RaceFacts::FinishOrderAt` の旗順を使用し、フィニッシュ後の差は旗フレーム差から表示。`RaceSession::gap_s` は記録されたチェッカー通過 tick と tick内時刻、または直近周回線の通過差を使う。記録済み正式順位を後から表示する際は、現行の旗順・差の表示とシリーズ得点の双方を合わせる必要がある。

実況側では `check_voice_semantics.py` に責任・ペナルティを許す判定記録の照合は現状見当たらず、許可する種類と決定時刻の照合を新設する必要がある。文の表 `render_race_speech.py` の接触文は責任を述べない形であり、禁止語の例外追加だけでは決定との整合を保証できない。

実際に別作業ツリーが使用中の主な重複: `personality-20261227` は `sim-session/src/lib.rs` と `personas.rs`、`race-setup-20261227` は `sim-core/src/world.rs`、`sim-ffi` のヘッダーと実装、`sim-session/src/lib.rs`・`race_setup.rs`・`team_pit.rs` 等を基準から変更している。`snapshot-20261228` はこの確認時点で設計資料中心で、`incidents.rs` はない。第2段以降は統合状況を再確認し、これらの作業を上書きしない。

既知の失敗として `TODO.md` に登録された `paired_handover_keeps_a_real_shoulder_open` は今回合格。過去に負荷時の失敗が報告された `t_perf_racing_line_generate_practical_at_24_car_scale` も合格。今回の `t_drv_05_performance` は `TODO.md` の既知の失敗欄に登録されていない。

## ??????

???????7??????????????????????? `target/penalty-20261228/digest.txt` ? `digest-final.txt`???????????? 1,058.2 ??1,091.1 ??

?????????????3???????????360??????126.71???5?3???????????1,462.984??????457.68???????0??????????????????????????????????????????????????????7?????7???????release test ????????????????

????: ????????????????1??????????????????????????????????????????????????????????????????

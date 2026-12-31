# 第0段 01 — 測定計画（証拠再利用・追加実走は承認待ち）

## 優先する既存記録

差分は文書のみ。`HANDOFF.md` に明示された `build/retention-manifests/race-setup-20261227-records.zip`（79,777,971 bytes、3123 entries、687 lap CSV/summary、50 log CSV、runs/index.csv、probe-index.csv）のソースを直接読み、展開しない。主な記録は構成第2段の `98a037aa+`（プローブ index、作業ツリー試験変更込み）と後続。測定条件は `setup.txt` のarg/Resolved、`laps.csv`、`summary.txt` で照合。計算関係の現コミット差を確認：race_setup/team_pit/strategy/consumables および vehicle consumable は構成統合以降snapshotのschema追加だけ。World/driver等は後日の機能追加があるので、同一製品・既定機能OFFの近い証拠として扱い、最新HEAD同一走行・UI現在両ONとは主張しない。

- 1台 A1（12周、59回）/A2（4周24台）/A3（燃料3水準）/B2/C4/E1 を再利用。寿命、燃料、ラップ、温度・摩耗・グリップ、停車損を集計。1台15周をあらためて走らせない。30周C4 15周目は30周用倍率であって15周設定の直接測定ではない。Formulaのkgあたり傾き未測定（給油なし）。4輪の個別列は保存されておらず、前後平均/最大・最小のみ。
- C1 8周3クラス×3 seed×scaled/unscaled計18の生CSVを再利用。全走行ではなく全走行中車の6周まで。on/offは構成の倍率あり/なし、どちらも TeamPit。固定周偽比較ではない。lap0（grid通過）以降 `lap_s` 累積の同一周回通過順を求め、lap2→6で両方記録される車だけのKendallペア逆転・順位変動を計算。paired比較は両モードの共通車集合。全期間のpass総数のみが残るため、逆転−全期間passesを非pass説明の保守的 proxy と呼ぶが、入替の原因（接触、ピット、リタイア、通常の未記録追越等）も同期時点も不明、作戦因果とは扱わない。KJ定義の全車停止完了+2周・per-pass指定ペア・固定周との比較は未達。pit集中・最新のlast decision reasonを (car, decision_lap, reason) 重複除去し集計。now/waitと全履歴無し。
- 1回→2回の試算は 02 に式と前提を残す。既存タイヤでの線形変化の参考見積であって実車の新compound・温度非線形・交通の実証ではない。

## 厳密に不足する項目と最小の追加実測（未実行）

| 確認 | 既存状況 / 最小案 | 見込み・打切 |
|---|---|---|
| 8周・実作戦順位vs偽比較 | 後者は同一dry seed `1812594769`、固定周4 (`Resolved.stop_lap=Some(4)`, 現在の全medium/road summer)、同一正規構成。1シード×3クラス×実/固定=6本のみ。現在の `setup_probe` に既存の `stop=4` 入力あり。既存 snapshot は不同源・固定周に変更するとidentity違いなので、流用・改変不可。 | 過去C1現負荷中央値GT3 237.5s/Formula152.7s/Road265.6s（全車6周まで）。7周又は全車service後2周完了まで約20%延びる想定、6本直列約26分（ビルド別、長いため事前KJ承認）。過去36本: 4099.9秒/18の同様窓データを換算して ≥136.7分直列、全8周は増える。並列は処理負荷を確認し最大4、見込み10分を超え得るため先に承認。1個別 run ≤10分、途中異常/失敗/条件逸脱で停止。KJが不要と判断なら追加0回。 |
| 厳密な記録 | `RaceSession::passes()` が tick/car/opponent、`car_status()` が同一frame順位、World車の4輪 stateや `pit_entry_laps`/`pit_phase` が観測可能。既存 FFI `sim_race_passes` は読取できるが固定stop=4の入口はFFIにない。既存 `setup_probe` はその入口があるがpass個票を書かない。承認が得られた場合に専用一時example（productに入れず、終了後自作のみ削除）で既存public getterだけを読取。固定stop=4設定を変える以外の挙動は変えない。 | 既存private TeamPit now/waitは `pit_timing_tests.rs` の内部出力のみ。新規public getterを本段で足すことは禁止。必要なら今の公開APIだけでは欠ける欄と記録し、設計時の観測口を提案。既存stage0のnot-modify遵守のため新診断ソース作成/実行もKJの明示判断後。 |
| 指標 | pre: 窓が開く前の最終周の同一sim時点、post: 全車（棄権除外条件を先に固定）入庫作業完了後2周の同一sim時点。順位の反転ペアを車IDで比較、当該窓の `PassEvent(car,opponent,tick)` で説明できるものは除外、ピット中・コース上の位置、接触/リタイア/復帰も区別。未記録pass/欠測は非作戦と断定しない。 | 実行前にID/境界/採否規則を固定、同一seed固定周側も同様。記録不足またはKJの「すでに2倍以上」停止条件が成立した時点で停止。 |

ユーザーの確認上限・稼働中アプリ/別UE作業のため、実走0、ビルド0、公式ダイジェスト新規0。既存の実行コマンドと測定commitはzip index（原本）から読み取りのみ、当作業 `target/strategy-20261229/archive-*.csv` に集計。新run作成前に `runs/index.csv` に基準commit/args、実行終了時に時間・退出を書く。現状 run は無いので空のディレクトリだけ。フルレースを長い検証で無理に置換しない。第0段の既存証拠報告で止まる。

## KJ 00:51 承認後の実施範囲

追加は3クラス各1対・同じseed1812594769（6走行）のみ承認を受けて実施。事前計画は `target/strategy-20261229/approved-run-plan.md`。全6本終了、5分59秒（buildは25秒）、追加再走なし。詳細結果と固定対照の例外原因を02第6節に記録。第1段へは進まない。

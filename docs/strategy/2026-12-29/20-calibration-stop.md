# 第2段途中：コンパウンド較正の停止報告（2026-12-29）

KJ 07:30第2段OK、07:30:36段ごとの通常承認を省き最後まで、07:31:37成功時push/desktop反映まで承認。元契約の不合格時停止条件は維持。第2段1–2の途中で3回の修正限度に到達し、Formula交差周だけ未達のため停止。ServiceRequest、チーム作戦、多回stop、UI/音声には未着手。凍結sim-vehicle/sim-driver、既存3タイヤ、車諸元/物理式は無変更。

## 計測
単独GT3 model0/Formula、Aoyama dry seed1812594769・15周 pit none、scale on (4bのnone倍率)、同一クラス内grid/fuel/driver同じ。新レシピの物理装着とcar別ID・compound briefをON-onlyで既存per-car spawn経路に接続し、OFFは旧経路そのまま。GT mediumは旧ファイルのまま、Formula medium新ファイル。同一recipe・基準のログは繰り返さず再利用。資産のexact bytesをResolvedのrecipeに保持してresume identityに含める（configuration/file schema差の試験は未実施）。1周差はgrid crossing 0を除いた第1race lap、交差はsoftのラップタイムが最初にmedium以上になった周、15周合計はracing laps1–15。四輪・燃料・物理grip/driver perceived gripの個票、checker時刻、DNFを保存。段0の全車対照は再走なし。

| round | GT3 S差 / H差 (秒) | GT S交差 / 15周spread | Formula S差 / H差 (秒) | F S交差 / spread | 判定 |
|---|---|---|---|---|---|
| v0 initial | -1.000 / +.850 | 4周 / 26.483s | -1.067 / +1.083 | 5周 / S14周DNF | NG |
| v1 修正1 | -.434 / +.333 | 5周 / 12.900s | -.333 / +.467 | 4周 / 13.983s | NG |
| v2 修正2 | -.400 / +.316 | 15周 / 4.966s | -.367 / +.233 | 15周まで逆転なし / 9.099s | NG |
| v3 修正3 | -.417 / +.316 | **8周 / .868s** | -.433 / +.317 | **9周 / 1.334s** | GT合格、Formula交差1周遅い |

v0 S wear GT1.0、Formula .92691でDNF（崖/負荷、全て因果を特定したとは主張しない）。Hardは摩耗が低く最終周の損が小さいが初期μ差過大。修正1では実測の初周差/摩耗傾きからμ差縮小・wear倍率を1に寄せ、Formula Mのwearを.905e-8→.85e-8で15末cliff余裕確保。v1全完走だがHardの温度幅/最適温度差による熱時grip利益と摩耗利益が過剰：GT15周min grip H.837/M.814、Formula H.840/M.812。修正2では温度窓をmediumと共通にしk差縮小、softが15周にわたり先行側へ移った（物理・perceived gripの個票あり）。修正3ではv1/v2の観測を挟むμ/摩耗/温度窓の内挿、Formula初周μ差を補正。実装の式、v_max/出力/driver/safetyは変更せず、データ欄だけ変更した。

最終 v3 数値 (mu,k_wear,t_opt,cold,hot): GT S `1.0142,9.71427e-9,89.58,39.58,24.58` / H `.990,8.643655e-9,90.44,40.66,25.66`; Formula S `1.020,9.1715e-9,87.1,39.1,24.1` / M `1.000,8.5e-9,88,40,25` / H `.9895,8.13025e-9,88.81,40.81,25.81`。既存 GT Mは不変。他のパラメータは旧Mそのまま。float JSONの正確値/hashは各round/provenanceと各ファイル証拠。

| 最終 v3 (Mは同一入力の既存測定を流用) | 1周 | 15周累計 | 最大4輪wear | 完走 |
|---|---:|---:|---:|---|
| GT M v0 | 90.217 |1319.201 |.71332 | yes |
| GT S |89.800|1320.068|.79137|yes|
| GT H |90.533|1319.200|.67285|yes|
| Formula M v1 |74.350|1084.650|.71067|yes|
| Formula S |73.917|1083.316|.77417|yes|
| Formula H |74.667|1083.983|.67505|yes|

Formula softは8周のlap差−.084秒、9周+.066秒、10周+.067秒、15周+.233秒。基準6–8周の定義は第1段で固定し、9周は未達とする。GTは8周+.017秒、9周+.100秒。両classのhard15末cliff(.80)前、累計差≤3秒、新品目標±.15秒、両class完走は合格。**Formulaの交差周だけ目標外**、4回目の修正/合格基準の無断緩和はしない。8/30周で同じ性質は未確認、15周ゲート失敗のため実行しない。次段のチーム作戦/安全/負荷/7product digest、snapshot、OFF parity、混走、ServiceRequestはいずれも未確認/未実装。現WIPは製品配布不可。KJが9周を許容して再開するか、元基準を維持して停止するかを判断。現タイヤ/燃料の測定結果から2stop利益の成立はまだ確認できない。

## 実行時間と証拠
- release診断build v0/1/2/3 =29.700/15.674/15.241/15.591s、計76.21秒。走行19本（6+5+4+4）、最大2並列のv0/1/2/3 batch 18.999/18.507/12.085/12.410秒、計62.0秒、全run exit0、期間内のv0 soft DNF1は物理上の不合格で例外除外していない。余分なフル検証なし。
- `target/strategy-20261229/stage2/plan.md`, `index.csv`, `v0`〜`v3` の各 `provenance.json`（commitは未コミットWIP基準e3a81457、バイナリ/全assetのSHA明記）、各 `arguments.json/setup.txt/laps.csv/wheel_laps.csv/rank_snapshots.csv/pit_events.csv/passes.csv/summary.txt/console.log`、各round JSON原本、`final-analysis.txt`、`build-v*.log`。診断例コピーをtargetに保管しtrackedではない。既存Stage0ログ保持。
- 基準master/remote87b72403、旧計算e1916219とcrates/assets差無し、他作業に触れず。新5 tyre asset及びsim-session/coreのON初期レシピ試作（snapshot schemaの下準備含む）。凍結範囲変更なし。`ServiceRequest` 次の境界には進まない。WIP専用枝だけ保存、master/push/desktop反映なし。段0/1の既存記録の保持と今回の未達を明示。

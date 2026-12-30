# 能力の棚卸し（未完了、2026-12-30）

基点は origin/master `25b5b9f438c72257704360770672c3cda84b2b62`、依頼文のコミットは `ca350bb6`。

- `personas.rs:135` の人物モデルに wet_skill があるが、走行判断では直接参照されない。`sim-driver/src/planner.rs:568` の cornering_skill と同 `:840` の braking_skill は走行判断に効く。
- `sim-driver/src/driver.rs:2673` の tyre_save はスイッチ、コンパウンド、ダッシュの値と温度条件が成立したときだけ効く。
- `sim-race/src/state.rs:93` の release_tick はスタートの解放時刻を計算する。
- `sim-driver/src/model.rs:88` の validate は error_rate を 0〜1 で検査する。依頼文では能力適用後を 0〜0.2 に収める。
- `driver-20261229` と `driver-redesign-20261229` は未統合の sim-ffi、RaceStartup、SimWorker を変更している。第3段で調整が必要。

## 雨の探索（未判定）

記録は `target/abilities-20261230/runs/` に保存。GT3・seed 1・人物0の既定値の比較は得意 5900 tick、苦手 5918 tick、差 0.304%。最大幅の探索は得意 5900 tick、苦手 5921 tick、差 0.355%。いずれも目安 0.5〜1.5% を下回る。最大幅の探索では計測中の車体中心の路外逸脱は毎 tick の確認で0だった。

独立診断（Sol）は、路面とタイヤ等は製品の設定に合わせている一方、モデル、初期状態と開始方法が製品レースと異なり、これだけで製品の能力差や目安への到達不能を結論できないと指摘した。通常ミスも corner_mistakes だけでは数え切れない。Road の雨用ラインも探索道具と製品で異なる。製品経路を使った検証が必要。

前回の「係数の許容範囲を先に確認する必要がある」という報告は訂正する。依頼文の最大 ±0.08 の範囲内で、弱い側を −0.08 にした探索ができる。走行の差はゼロではなく、単独の探索で停止条件の成立を断定しない。

ほかの3能力、残る seed と車種、Design Contract は未実施。

## セッション経由の追加探索

Sol の指摘を受け、製品のセッション構築と人物着席を使う単独走行で、幅の端（ブレーキ・旋回を強 +0.08、弱 −0.08）を探索した。GT3 3 seed の差は 0.63〜0.67%、Formula 3 seed は 0.60〜0.62%。Road seed 1 は人物 62、強 8303 tick、弱 8333 tick、差 30 tick（0.500 秒、0.360%）で、目安 0.5〜1.5% を下回った。いずれも計測周の車体中心の舗装幅外は 0 tick。

Sol に Road の条件を独立確認してもらい、雨 Road のラインとタイヤ、同じ人物と車、燃料、静止発進を使う単独対照として妥当との評価を得た。比較は1人・1 seedで、全 Road の到達不能や範囲内の非線形な最適値までは証明していない。コーナーミス2回は助走込みの累計で、計測周内の発生時刻や種類の一致は未確認。その他のミスも記録できていない。

差はゼロではないが、許容端のこの対照は目安に届かず、依頼文の第0段の停止条件に従い中断。先に残したログから区間差を調べ、次の測定を行う場合はミスの種別・時刻、制限値、区間を記録して原因を切り分ける。レース本体や凍結クレートは変更していない。測定コードと run ごとのログは `target/abilities-20261230/`、一覧は同 `runs/index.csv`。

## 追加原因診断

KJ の原因調査の指示後、同じ Road の人物 62・seed 1 の 2400〜3150m を、制動、旋回、ミス率をそれぞれ単独で得意・苦手にした6本で観測した（run 022〜027）。車体中心の舗装外は0。Sol がコードと記録を独立照合した。2500〜3100m の区間所要差は、制動のみ 5 tick、旋回のみ 1 tick、ミス率のみ 0 tick。2747m と3131mでは全6本で同種の速度を落とすコーナーミスが発生している。調べた区間で旋回の速度余裕は変わるが、先読みやミスの速度制限が先に効き、最終制限にはならなかった。これは当該区間での機構であり、周全体や別車種の原因を証明しない。

既定の残り seed の確認として、Road seed 2 の許容端の2本（028〜029）を実施。強 8241 tick、弱 8268 tick、差 27 tick（0.450秒、0.327%）、車体中心の舗装外0。seed 1 に続いて目安を下回った。Sol は、この証拠では当該ゲートは未達であり、全 seed や範囲内のあらゆる非線形な組合せで不可能とまでは言えないと評価した。許容幅や合格基準を拡張せず、第1段に進まない。

診断 trace の `mistake_kind` は値にカンマを含み、厳密な CSV としては列が分割される。元の行は保持している。ほかの3能力と Design Contract、seed 3 は未実施。

## 追加測定: 雨と予選

雨 ±0.12 は KJ 承認済み。対称端点の1台探索で強弱差は Road 3 seed が 0.563 / 0.532 / 0.544%、GT3 が 0.962 / 1.009 / 0.980%、Formula が 0.970 / 1.011 / 0.991%。車体中心の自力の外は 0 tick。対称端点は最終 wet_skill 式そのものではなく式の合格を示さない。Road の一部はミス時刻を周ごとに分離できない。

予選 GT3 人物43 seed1 は既定 pace ±0.03 で強弱とも 5124 tick。製品の予選と同じ乱数導出を使った run 061/062 でも同じ。独立 Sol は観測時点で他の制限が pace を隠すことを確認。5秒間隔の観測で全 tick は未確認。基礎 error_rate が 0 なのでミス率倍率の一般的な効果は不明。直接 seed の run 059/060 で pace 1 / 0 は 5124 / 5199 tick、診断用で実装値の承認ではない。プローブは正式な予選 LapTimer の計時判定を通さない。

Qualifying pace exploration up to +/-0.20 was subsequently approved. 予選の残り seed、スタート、タイヤ、Design Contract と後続段階は未完了。01-measure.csv と target/abilities-20261230/runs/index.csv に証拠を保存。合格基準は変更していない。

## Qualifying: restriction-path investigation

GT3 person 43, seed 1: approved pace endpoints +/-0.20 produced applied pace 1.0 (clamped) / 0.6498189811; base error_rate was zero, so both multipliers left it zero. Exploratory crossing times were 5124 / 5126 ticks (0.039%), below the 0.2-0.6% guide. No corner mistakes or centerline off-track ticks were observed. This probe did not use the official LapTimer.

In planner.rs:577-581 and 1496-1509, pace maps into 0.90-0.98, then competes with corner margin, braking horizon and other caps; flat-out removes both driver margins. Of 36 five-second samples over each entire run, Profile was selected 24 times in each, BrakingHorizon 7 / 6 times and Pace 0 / 3 times. The sparse observations do not establish the restriction at every tick or for other drivers.

The actual qualifying::attack gets its driver from race_drivers and returns only valid LapTimer laps (qualifying.rs:49-54,121-139). Candidate approaches, still unimplemented: investigate the qualifying-specific planner limits or a qualifying DriverModel transform that can affect a zero error rate. Changing sim-driver is frozen under the brief and would require explicit authorization and the required design review.

## Formal qualifying diagnostic, 2026-12-30

KJ authorized formal timing across people and seeds. A temporary test-only override in qualifying::entrant applied pace +/-0.20 and error_rate x0.5 / x1.5. The actual qualifying::attack, LapTimer, retirement check, timed-lap validity and sectors were used; the source was restored byte-for-byte. GT3, Aoyama, persona roster seed 31, one-car attacks, no venue walls/contact damage. Each strong/weak pair shares the same driver and seed; product qualifying RNG is used.

| Seed | Car | Person | Strong ticks | Weak ticks | (weak - strong) / strong |
|---:|---:|---:|---:|---:|---:|
| 1 | 0 | 43 | 5120 | 5124 | +0.078% |
| 2 | 0 | 43 | 5121 | 5121 | 0.000% |
| 3 | 0 | 43 | 5121 | 5121 | 0.000% |
| 1 | 1 | 32 | 5129 | 5117 | -0.234% |
| 2 | 2 | 47 | 5050 | 5061 | +0.218% |
| 3 | 3 | 3 | 4992 | 5004 | +0.240% |

All laps were valid and sector sums equalled lap ticks. The reversal for person 32 is not explained; mistake events were not captured. These six cases are not population averages or stage-2 acceptance. Person 43 seed 1 differs from the earlier crossing probe; its entrant was similar but not identical, and the exact cause of the discrepancy was not isolated. Keep both records distinct.

Evidence: target/abilities-20261230/formal-quali/{run.log,multiple.log,formal-results.csv,qualifying-diagnostic.rs,qualifying-diagnostic-multiple.rs}. Runs took 52.0 and 34.9 seconds including compilation; the filtered diagnostic passed once in each. Product code was restored, so full tests and product digests were not run. Person 43 remains below the guide at the endpoint; the stop condition remains. Start, tyre, design contract and subsequent stages remain incomplete.

## Formal qualifying 2 x 2 diagnostic: person 32, seed 1

After Sol recommended separating pace and error, KJ authorized continuing. The same formal attack, car, roster, seed and endpoints were used; per-tick telemetry was added temporarily and source restored byte-for-byte. All four timed laps were valid and sector sums matched. Results (high pace 1.0, low pace 0.619822320; low error 0.060390955, high error 0.181172864):

| Pace | Error | Lap ticks | Sectors |
|---|---|---:|---|
| high | low | 5129 | 1460 / 1817 / 1852 |
| low | high | 5117 | 1460 / 1815 / 1842 |
| high | high | 5129 | 1461 / 1817 / 1851 |
| low | low | 5120 | 1463 / 1816 / 1841 |

Both previous endpoints reproduced. With error held low, high pace was 9 ticks slower; with error held high, it was 12 ticks slower. Therefore error-rate differences alone do not explain the reversal; this is a result for this driver and seed, not a general monotonicity proof. Low versus high error changed the result by 0 ticks at high pace and 3 ticks at low pace, in this one stochastic realization.

In timed lap, the fixed-low-error comparison was 2 ticks ahead at 3000 m and 8 ticks behind at 3500 m (first sampled crossing at each distance, relative to the respective timed-lap start). At 3500 m both were BrakingHorizon limited; speed was 42.519 versus 42.612 m/s and brake 0.282 versus 0.220. This localizes the accumulated shift but does not establish the cause; out-lap state, earlier path, controls and mistakes may interact. The timed lap had the same corner-mistake kind 0 in all conditions around 1803 m, with different normal mistake events for different error rates. Profile dominated roughly 3860 of about 5120 timed ticks; Pace was active about 324-326 high-pace ticks and 421-422 low-pace ticks. These are recorded limiter labels, not proof of which upstream limit caused lost time. Mistake random streams can diverge and distance samples are discrete, so matching seed alone does not imply identical events.

Evidence: `target/abilities-20261230/formal-quali/cross_run.py`, `qualifying-cross-diagnostic.rs`, `cross-run.log`, `cross-*.csv`. Raw CSV has unquoted commas inside corner-kind debug tuples; `cross-*-corrected.csv` replaces that embedded comma with a semicolon for parsing without changing values. First attempt failed after 46.2 s because the test working directory made the relative log path invalid; no result was used. Absolute output path fixed; second attempt passed in 45.84 s (test execution 8.06 s). No product logic was retained. This 2 x 2 identifies pace-dependent reversal but not the precise mechanism; stop before adding conditions under the diagnostic plan. The Stage 0 endpoint stop and all remaining work continue to apply; no new formula is approved.

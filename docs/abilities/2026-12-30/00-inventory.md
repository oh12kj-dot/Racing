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


## Reversal follow-up: braking and mistake ablation

KJ requested the specific cause. The existing low-error person 32 seed 1 traces show ordinary mistake events at global tick 14371 in both runs, at s=3230.99 m high pace and s=3207.79 m low pace. Identical global tick and event biases do not mean identical positions or effects. The high-pace car had already started losing speed before that event: at the first samples past 3150 m its restriction was BrakingHorizon while the low-pace car still reported Profile; at 3200 m speeds were 55.66 versus 57.00 m/s. The elapsed-time difference moved from high 3 ticks ahead at 3125 m to 8 ticks behind at 3300 m.

To distinguish ordinary mistakes from the reversal, the temporary qualifying entrant override set error_rate to zero throughout each attack, with all other setup and high/low pace endpoints unchanged. This removes all ordinary mistakes, not just the event at tick 14371, and can affect other error-dependent behavior. Formal valid laps were 5127 high versus 5121 low. In this test the high run went from 4 ticks ahead at 3125 m to 6 ticks behind at 3300 m; at the first samples past 3150 m BrakingHorizon versus Profile and at 3200 m 55.65 versus 57.00 m/s. The same corner-mistake kind 0 remained in both zero-error attacks, so zero ordinary mistakes is not equivalent to no corner mistakes. Earlier entry into a braking-horizon limit and lower speed through 3150-3300 m are the observed immediate mechanism of this reversal, and ordinary mistakes are not necessary for it.

The reason the horizon limit differs has not been causally isolated. Planner horizon depends on perceived speed and a discrete forward scan of curvature, reachable speed and braking ability; the two runs also enter with different preceding histories and states. Distance-bin samples are not matched-state interventions, so neither the scan nor the pace formula can be asserted as the root cause from this evidence. Do not change a frozen crate or claim the entire qualifying effect explained. Stage 0 endpoint stop remains.

Evidence: `target/abilities-20261230/formal-quali/zero_error_run.py`, `qualifying-zero-error-diagnostic.rs`, `zero-error-run.log`, `zero-error-*.csv` and the earlier cross CSV. The filtered formal test passed in 43.42 s including compilation (4.08 s test). Source restored; no product behavior was changed. Full suite and product digests not run because there is no product code change.

Independent Sol read-only diagnosis identified the zero-error first transition at s=3150.702706 m (high, timed-lap tick 3573) and 3154.671682 m (low, tick 3580). The nearest samples to 3150 m are both Profile; distance sampling matters. At approximately matching entry positions, low speed 69.226 m/s exceeded high 69.156 m/s, so higher entry speed is not established as the cause. At 3200 m the horizon cap was 52.40 m/s high versus 40.65 low, despite high actual speed being lower; a single sample does not explain the whole interval. In the transition area free0, free1 and free3 coincide, consistent with the flat-out branch removing the immediate pace multiplier; this does not exclude earlier pace effects. Corner mistake kind 0 occurred around 1803?1904 m and was inactive at 3150 m.

Next discriminating experiment, subject to the frozen-code gate: obtain synchronized perceived s/speed, planner grip/mass and actual line/profile family and lateral state through existing accessible diagnostics for both runs around 3135?3170 m. Reproduce the exact horizon cap from the 5 m forward scan and verify against free2 before exchanging one input at a time. The family-aware planner entry is crate-private and internal lateral/planner state may not be observable from the allowed session-level diagnostic, so a faithful replay is not yet established. Do not instrument frozen sim-driver, sim-vehicle or world.rs or infer causality from an unmatched replay. If the required state cannot be recovered without crossing that boundary, stop and ask for a scoped diagnostic exception.

Follow-up observation using only session-side diagnostics and public getters reproduced 5127/5121 ticks and the same switching points (92.19 s including compilation; 5.00 s test). At the first BrakingHorizon sample, high/low perceived s was 3126.552/3130.478 m, perceived speed 68.947/68.959 m/s, reported perceived grip 0.951839/0.955580 and mass 1438.5/1438.5 kg. These are post-step getter values, not independently verified exact planner inputs; differences are observations, not causal attribution. Logs: `perception_run.py`, `qualifying-perception-diagnostic.rs`, `perception-run.log`, `perception-high-low.csv`, `perception-low-low.csv` in the formal-quali evidence folder. The planner lateral state and family-aware update remain internal; exact free2 reproduction or one-variable intervention has not been done. Source was restored.


## Reversal cause: one Overslow event and later response

Person 32 seed 1, formal valid laps: with ordinary error fixed at 0.060390955, high/low pace was 5129/5120 ticks. Temporarily disabling corner mistakes from 1700 m of the timed lap gave 5114/5119. With ordinary error zero the corresponding results were 5127/5121 versus 5113/5120. In each pair the existing logged fields agree until an Overslow (kind 0, multiplier 0.8043212613396488) is triggered at approximately 1803 m. With the event enabled it remains active until approximately 1904 m. Each baseline timed lap records exactly one corner event. Both cars experience the same event and strength; the change in their comparative times is not simply that the stronger driver made a larger or earlier mistake.

A more targeted intervention detects that one event after its trigger step and calls the existing corner-mistake off/on switch consecutively, without advancing a step, preserving the draw and restoring the feature immediately. With ordinary error 0.060390955 the high/low times were 5114/5119. For the original strong/weak endpoints (error 0.060390955/0.181172864), they were 5114/5114 versus the unmodified 5129/5117. The intervention therefore removes the reversal in these comparisons; this does not establish that the ability tuning meets its guide. The original lap gap is not attributable solely to unequal event strength. The event-induced change in trajectory and subsequent response is necessary in this counterfactual; its exact downstream planner input remains unproven. Later corner events were checked in the individual traces; stochastic behavior can still differ through other mechanisms.

Independent Sol examined code and CSV and found, for error zero, that the high-minus-low elapsed-time difference moved about 9.5 ticks in 3150-3300 m with the event, but only about 1.0 tick when corner mistakes were disabled, using linear interpolation by distance. The event is inactive in that later interval. One-point horizon caps do not identify the underlying state transition; do not assert that a specific planner scan or input has been proven causal.

Evidence in `target/abilities-20261230/formal-quali/`: `no_corner_run.py`, `timed_no_corner_run.py`, `lowerr_timed_no_corner_run.py`, `endpoints_timed_no_corner_run.py`, `single_corner_clear_run.py`, their matching diagnostic sources, logs and CSV files. Formal filtered tests including compilation took respectively 55.65, 55.85, 53.58, 52.80 and 51.89 s; all passed. Temporary qualifying source restored. Product code and acceptance gates unchanged; no product digest or full suite was run. Stage 0 still stops because permitted endpoint comparisons do not meet the guide, and later implementation remains incomplete.

## Qualifying brake skill exploratory counterfactual (2026-12-30)

With KJ requesting uninterrupted investigation, a diagnostic-only formal attack additionally varied `braking_skill` by +/-0.12, clamped to [0,1], alongside the previously explored pace +/-0.20 and error-rate 0.5/1.5 multipliers. This is an exploratory intervention beyond the original qualifying formula, not an approved final coefficient or product change. Six valid paired attacks were observed: person 32 seed 1 strong/weak 5135/5134 ticks; person 47 seed 2 5039/5072; person 3 seed 3 4977/5019; person 43 seeds 1/2/3 5111/5137, 5102/5127, 5102/5126. Relative to weak, differences are -0.019%, 0.651%, 0.837%, 0.506%, 0.488%, 0.468%. Person 32 still reverses; persons 47 and 3 exceed the qualifying guide of 0.2-0.6%, while all three person 43 seeds fall within it. Combined interventions do not isolate the braking contribution or establish generality. All timed laps were valid and sector sums matched. Diagnostic runs took 60.68 s and 58.52 s including compilation. Sources were restored; evidence is `target/abilities-20261230/formal-quali/brake_probe*.py`, `qualifying-brake-probe*.rs` and `brake-probe*.log`. No product logic, gate, or accepted range changed. Sol independently verified the paired sources, valid laps and sector totals. Braking skill affects trail braking and corner-mistake amplitude too, so the effect cannot be attributed to the planner alone.

Sol independently checked the single-clear traces against the baseline: all 19 shared fields match before intervention, and on the intervention tick only the active corner-kind differs; the count remains 1 and car state and controls match. In all three clear runs the corner count remains 1 and kind remains None through the finish; no later corner event occurs. With fixed low error, the high-minus-low elapsed gap worsens by approximately 9.76 ticks from 3150 to 3300 m in the baseline, versus 1.78 ticks after the single clear (distance interpolation). These comparisons support the causal role of that event for these runs, not a general claim about other drivers or seeds. Sol made no changes.

## Brake-only qualifying counterfactual

Holding original pace and error_rate fixed, varying braking_skill alone by +/-0.12 produced strong/weak ticks: person 32 seed 1 5127/5126; person 47 seed 2 5039/5061; person 3 seed 3 4980/5007; person 43 seeds 1/2/3 5111/5135, 5102/5127, 5102/5126. All 12 timed laps valid, sector sums matched. Person 32 still reverses by 1 tick; the other differences are 22-27 ticks. This is a bounded diagnostic, not an approved qualifying formula. The BRAKE log retains misleading applied_pace and applied_error columns computed for the earlier combined test: these were NOT applied; actual pace/error were the unchanged base columns. Applied braking is base_braking +/-0.12 clamped. Evidence: target/abilities-20261230/formal-quali/brake_only.py, qualifying-brake-only.rs and brake-only.log. Test passed in 65.35 s including compilation (23.79 s execution), source restored. Sol independently confirmed the actual intervention, logs and valid timing.

Brake-only single-event intervention: person 32 seed 1, with pace/error at base values, clearing the first Overslow at approximately 1803 m gave strong/weak 5119/5109 ticks versus 5127/5126 without clearing. Thus this intervention does not remove the brake-only reversal; the previous finding for pace/error endpoints cannot be generalized to this comparison. Both laps were valid and sector sums matched. `brake_only_clear.py`, `qualifying-brake-only-clear.rs`, `brake-only-clear.log` in formal-quali preserve the experiment. Filtered test passed in 55.10 s (5.27 s execution); source restored. The log retains unused hypothetical applied pace/error columns, as described above.

Brake-only no-corner counterfactual: disabled corner mistakes immediately after the first session step, before the observed 1803 m event, and kept them disabled; person 32 seed 1 strong/weak 5119/5109 ticks. Both laps valid, sectors sum, filtered test passed in 45.58 s (4.12 s execution); source restored. This matches the single-clear times in this case and shows the brake-only reversal persists without corner mistakes. Ordinary error remained at base and other paths were not isolated. Evidence: brake_only_no_corner.py, qualifying-brake-only-no-corner.rs and brake-only-no-corner.log in formal-quali.

Brake-only no-errors counterfactual: with corner mistakes disabled immediately after the first session step and error_rate set to zero in both arms, person 32 seed 1 strong/weak were 5113/5113 ticks, versus 5119/5109 with base error_rate and corner mistakes disabled. Both laps valid and sector sums matched. This implicates an effect of setting ordinary error_rate to zero in this specific counterfactual, but does not isolate individual events or prove the precise mechanism. Test passed in 45.07 s (4.05 s execution), source restored. Evidence: brake_only_no_errors.py, qualifying-brake-only-no-errors.rs, brake-only-no-errors.log. BRAKE columns showing hypothetical applied pace/error are not actual values; actual pace was base in both arms and error was zero.

## Ordinary mistake isolation in the brake-only reversal

GT3, person 32, seed 1, base pace/error, braking skill varied by +/-0.12, corner mistakes disabled after the first step. The official timer reproduced 5119/5109 ticks (strong/weak). Each pair generated the same nine ordinary mistake biases at the same simulation ticks but at different track positions. The diagnostic cleared both biases at age 1, after the triggering step, using an in-memory driver snapshot while preserving the RNG and other serialized state. All 26 official timed laps were valid and sector sums matched.

| Cleared tick (zero-based) | Completed laps at trigger | Strong/weak lap ticks | Strong minus weak |
|---:|---:|---:|---:|
| None | — | 5119/5109 | +10 |
| 2788 | 0 | 5119/5108 | +11 |
| 4851 | 0 | 5119/5110 | +9 |
| 7945 | 1 | 5124/5108 | +16 |
| 8032 | 1 | 5119/5109 | +10 |
| 8692 | 1 | 5124/5109 | +15 |
| 10601 | 1 | 5114/5108 | +6 |
| 12456 | 2 | 5119/5109 | +10 |
| 13528 | 2 | 5119/5109 | +10 |
| 14355 | 2 | 5120/5110 | +10 |
| 7945, 8692, 10601 | — | 5116/5107 | +9 |
| All nine | — | 5113/5113 | 0 |

Tick 10601 was the largest individual contributor to the reversal. It occurred before the timed lap at 4054.09/3998.56 m (strong/weak), with steer bias +0.009879077 and brake bias -0.024521146. Clearing it shortened the strong car's official first two sectors by 3 and 2 ticks and shortened the weak car's third sector by 1 tick. Clearing 7945 or 8692 individually increased the reversal. Joint effects are not additive. Clearing all nine reproduced the error-rate-zero lap totals with the base error rate and event draws preserved. This isolates the combined post-trigger biases in the corner-mistakes-disabled case. Steering versus braking contributions, effects on the triggering step, and interactions with corner mistakes enabled are unmeasured. The inherited BRAKE output still prints unused hypothetical pace/error values.

Evidence under target/abilities-20261230/formal-quali: ordinary_event_trace.py (41.97 s), ordinary_event_isolation.py (94.60 s including 39.09 s execution), ordinary_event_combined.py (74.45 s including 17.58 s execution), corresponding diagnostic sources and ordinary-event-trace.log, ordinary-event-isolation-lib.log, ordinary-event-combined-lib.log. An earlier isolation invocation had a tick type mismatch, and another finished with zero matching tests. Neither contributed results. Diagnostic source restored. Stage 0 gate remains in effect.

## Qualifying advantage across existing paired runs

Six matched GT3 Aoyama comparisons per intervention, covering four people and three seeds. Positive values are ticks gained by the stronger arm (weak lap ticks minus strong lap ticks). Equal times count as ties. Only normal formal qualifying runs are included.

| Intervention | Strong faster / tied / slower | Sorted tick gains | Median gain |
|---|---:|---|---:|
| Pace and ordinary error | 3 / 2 / 1 | -12, 0, 0, 4, 11, 12 | 2 |
| Braking only | 5 / 0 / 1 | -1, 22, 24, 24, 25, 27 | 24 |
| Pace, ordinary error and braking | 5 / 0 / 1 | -1, 24, 25, 26, 33, 42 | 25.5 |

Reused formal-results.csv, brake-only.log, brake-probe.log and brake-probe-person43.log. Counts describe the measured pairs. Person 43 accounts for half of the sample. A favorable distribution with occasional reversals is the design intent. This summary does not set a new numerical acceptance threshold or supersede the current Stage 0 gate.

## Expanded formal qualifying comparisons

GT3 Aoyama, same roster seed 31 and scoring path as the prior comparison. Crossed five people (32, 47, 3, 22, 46) with four new race seeds (4–7), 20 matched pairs per intervention. People 22 and 46 were new, giving six distinct people and seven race seeds across both batches. All 120 new attacks returned valid lap times with matching sector totals.

| Intervention | Strong faster / tied / slower (new) | Tick gain min / median / max | Median gain relative to weak | Strong faster / tied / slower (both batches) |
|---|---:|---:|---:|---:|
| Pace and ordinary error | 19 / 0 / 1 | -4 / 20 / 34 | 0.398% | 22 / 2 / 2 |
| Braking only | 18 / 0 / 2 | -5 / 25 / 33 | 0.491% | 23 / 0 / 3 |
| Combined | 19 / 0 / 1 | -4 / 45 / 62 | 0.892% | 24 / 0 / 2 |

Four of five new-batch people showed a strong advantage in all four seeds for every intervention. Person 32 retained seed-dependent reversals. Brake-only gains were -5, +4, +7, -3 ticks across seeds 4–7. The earlier pace/error batch had a 2-tick median gain, so its effect varies across the tested combinations. The combined median is above the existing 0.2–0.6% guide. Counts describe this paired sample, with repeated people and one vehicle/course, and do not estimate the production win rate.

Evidence in target/abilities-20261230/formal-quali: expanded_pairs.py, qualifying-expanded-pairs.rs, expanded-pairs.log, summarize_expanded.py and expanded-results.csv. Filtered test passed in 247.82 s including compilation (223.55 s test). Initial script generation failed before writing source and was corrected. Diagnostic source restored. No product code or Stage 0 criterion changes.

## 将来の成長上限と現段階の予選調整

将来の成長上限の暫定参照点は、正式予選でペース ±0.20、通常ミス率 ×0.5／×1.5、ブレーキ能力 ±0.12 を組み合わせた比較とする。高い側は通算24勝2敗（92.3%）、追加20組の短縮率中央値は0.892%。同条件で格下が勝った例もある。この値はGT3・青山リングの同一人物対照の参照値で、成長システムの実装値や対戦全体の勝率には使わない。

現段階は上限候補の3項目を重ねず、通常ミスとコーナーミスを有効にして、ペースとミス率を基礎値に固定したブレーキ能力幅を比較する。現在の目安0.2〜0.6%に収まる中央値、高い側の優位、低い側の勝利が残ることを評価する。逆転例のミスを個別に除去しない。

現段階の予選調整候補はブレーキ能力 ±0.08 とする。同じ5人×seed 4〜7の正式予選で、高い側17勝・同タイム0・3敗、短縮率中央値0.277%、差の中央値14 tick。低い側の3勝は人物32のseed 5〜7で、6・7・13 tick差。対照の ±0.12 は18勝2敗、中央値0.491%。±0.08 の40走はすべて有効でセクター合計が一致した。ビルド込み107.95秒。証拠は target/abilities-20261230/formal-quali の tuned_pairs.py、qualifying-tuned-pairs.rs、tuned-pairs.log、summarize_tuned.py、tuned-results.csv。Stage 0の残件があるため、確認済みの調整値として記録し製品コードへの組み込みは保留。

## 予選ブレーキ ±0.08 の未使用条件とグリッド確認（2026-12-31）

予選の入口で、同一人物・車両・seed に対して braking_skill を基準から −0.08、0、+0.08 とした。ペースとミス率は本人の値のまま、通常ミスとコーナーミスは有効。0 は能力の一時上書きを通さず、正式な attack、LapTimer とセクターを使用した。単走比較は青山リング、人物 roster seed 31、会場壁・接触ダメージなし。0.2〜0.6% の目安は強弱ペアごとに集計し、中央値は分布の要約に使った。各差は低の tick 数を分母とした短縮率。

| クラス | 人物・seed | 高対低の速い／同じ／遅い | 短縮率中央値 | 0.2%未満／範囲内／0.6%超 | 有効周 |
|---|---|---:|---:|---:|---:|
| GT3 | 未使用の 4・9・28・50・61・63 × 8–11 | 23／0／1 | 0.334% | 8／16／0 | 72/72 |
| Road | 4・28・62 × 12–13 | 6／0／0 | 0.404% | 1／5／0 | 18/18 |
| Formula | 9・50・63 × 12–13 | 6／0／0 | 0.578% | 0／6／0 | 18/18 |

GT3 は低→基準で 19 組短縮・5 組悪化、基準→高で 23 組短縮・1 組同タイム。両区間で短縮したのは 19/24 組。人物 9・seed 10 は低／基準／高が 5090／5091／5091 tick。高は低に対し第1・第2セクターで 4・3 tick を失い、第3で 6 tick を取り戻した。通常ミスの個別検証は後段「人物9・seed 10 の逆転原因」に記録した。8 組の目安未達は人物 9 と 50 の全 seed。Road の目安未達は人物 62・seed 13（0.073%）で、低は基準より 1 tick 速かった。Formula は両区間とも全6組で短縮。このサンプルでは Road／Formula の高対低の逆転は出ていない。前回と今回の青山 GT3 単走を合わせて11人・44組、40／0／4。低が速かった人物は 9 と 32。決勝の勝率は未計測。

GT3 の3台では会場壁・接触ダメージありで正式な qualifying::run と grid を使用した。枠1の人物30だけに同じ3段階を適用し、他2台のタイムと人物番号が各 arm で一致することを確認。18走すべて有効で、順位は公式タイム順・同タイム時は車番号順だった。seed 14 は低／基準／高が 5112／5101／5098 tick、3／3／2位。基準は2位と同タイムで車番号により3位、高はその車を3 tick 上回った。seed 15 は 5106／5104／5096 tick、全て2位。3台の予選は製品仕様どおり独立した単走の集計。

別コースは Hayakaze の変更 726f6ba6 のコース・ピット素材を測定フォルダに読み出して試した。能力の作業ブランチは GT Crest のラインを持たず、最初のアタックが OvertakingLine("no baked line for track 0x17229e61b613b195 spec 0x101aee4c5427d200 (GT Crest)") で開始前に終了した。コース側の b7f97ede に選択コースの対応があり、隔離環境での追試を後段「同じ人物・車両・seed での2コース比較」に記録した。

ビルド込みの実時間は GT3 未使用条件 159.13秒、Road／Formula 72.09秒、Hayakaze の開始前エラー 24.72秒、3台グリッド 58.98秒。成功した3バッチの正式計時・セクター照合は全126走。診断コード、ログと CSV は target/abilities-20261230/formal-quali/holdout/ に保存し、本体ソースをバイト単位で復元した。

現行候補は ±0.08 のまま。0.2〜0.6% 未達の組が残るため、Stage 0 合格や製品実装の根拠にはしない。既存の成長上限の参照値（複合調整、予選24勝2敗）は維持。雨天の最終式、スタート、タイヤ、Design Contract は引き続き残る。

## 人物9・seed 10 の逆転原因

青山リングのGT3正式予選で、ブレーキ能力 ±0.08 の低い側が5090 tick、高い側が5091 tick。通常ミス率だけを0にすると低5089・高5083 tickとなり、高い側が6 tick速かった。コーナーミスだけを無効にしたときの計時とティック別の記録は元の走行と一致した。コーナーミスは発生していない。

通常ミスは両方で同じ7 tickに発生し、操舵・ブレーキのバイアスも一致した。発生後に指定したミスの入力バイアスだけを0にする診断を行い、乱数状態とミスの経過時刻は保持した。発生tickはアタック全体の時刻。

| 無効にした通常ミスのバイアス（発生tick） | 低の計時 | 高の計時 | 高の短縮tick |
|---|---:|---:|---:|
| なし | 5090 | 5091 | −1 |
| 2919 | 5091 | 5083 | +8 |
| 3508 | 5089 | 5085 | +4 |
| 3604 | 5090 | 5083 | +7 |
| 7042 | 5090 | 5083 | +7 |
| 9455 | 5090 | 5083 | +7 |
| 9514 | 5089 | 5084 | +5 |
| 14418 | 5090 | 5092 | −2 |
| 9455・9514 | 5090 | 5083 | +7 |
| 7件すべて | 5089 | 5083 | +6 |

単独で取り除くと逆転が解消するミスが、計測周に入る前に6件あった。tick 2919は高い側が約2024 m、36.5 m/sで加速中に起きた。次のtickのブレーキ入力は0から約0.010に増えた。tick 9455はアウトラップの約3310 m、17.0 m/sで減速中。操舵・ブレーキのバイアスを同時に除くと低い側のセクタータイムは同じで、高い側は第1・第2・第3セクターで2・2・4 tick短縮した。計測周内のtick 14418の影響は、高い側を1 tick速くする方向だった。複数のミスを取り除いた効果は、個別に取り除いた効果の合計と一致しない。同じミスへの走行状態ごとの反応と、計測開始時の状態や計測周への持ち越しがこの逆転を生んだ。操舵とブレーキの個別の寄与は未分離。

有効な正式計時は計28走で、すべてセクター合計と一致。種別の切り分けは69.25秒、個別の切り分けは74.73秒（ビルド込み）。証拠は `target/abilities-20261230/formal-quali/holdout/` の `person9.py`、`person9_events.py`、対応する診断ソース、ログとCSV。本体ソースは復元した。

## 同じ人物・車両・seed での2コース比較

変更 b7f97ede の隔離コピーに同じ診断を適用し、GT Crest、roster seed 31、人物4・9・50 × seed 8〜10、ブレーキ能力 −0.08／基準／+0.08 で比較した。両ミス種別は有効。会場壁と接触ダメージのない単走で、正式な attack と LapTimer を使用した。各コース27走、計54走の有効周すべてでセクターの合計が一致した。この青山の9組は前回のGT3未使用条件の部分集合。

| コース | 高が速い／同じ／遅い | 短縮率中央値 | 短縮率の範囲 | 0.2%未満／範囲内／0.6%超 |
|---|---:|---:|---:|---:|
| 青山リング | 8／0／1 | 0.117% | −0.020〜0.313% | 6／3／0 |
| Hayakaze | 9／0／0 | 0.081% | 0.060〜0.121% | 9／0／0 |

同じ人物・seedでも効果の大きさはコースで変わる。Hayakaze の9組では3〜6 tick短縮し、低い側が先着した例は観測されなかった。全9組が目安の下限0.2%未満。現行調整候補は両ミス種別を有効にした ±0.08 とし、試した範囲から全コース共通の増幅率は決めない。

隔離コピーで最初の計測は、既存の予選セッションが青山用のGT Crest仕様キー 0x101aee4c5427d200 で Hayakaze のラインを探して停止した。Hayakaze 用のキー 0x1d1a008433d840e8 を既存の選択コース用経路から使うと、次は予選の初期グリッドで停止した。幅が12.65 mあっても、旧経路が走行ラインを基準に追加した枠の横位置が白線マージンを越えた。比較を完了した診断では Hayakaze だけ選択コース用ラインとコース中心基準のグリッド配置を使い、白線の検査と計時は既存のままとした。Hayakaze の製品起動経路とコース固有ルールは未検証。

ビルド込みで開始前エラーは40.95秒と25.67秒、54走の比較は128.56秒（テスト104.12秒）。証拠は同じ holdout フォルダの `circuits-*.log`、`circuits-laps.csv`、`circuits-comparisons.csv` と診断スクリプト。本体ソースは復元済み。次にコース側と合わせる際の再現条件は Hayakaze 用のライン選択とグリッド横位置の2点。Stage 0 の実装ゲートは継続する。

## 第0段の最終測定と判定（2026-12-31）

KJ は Hayakaze のブレーキ能力差が小さく出ることを了承した。現段階の予選候補は±0.08で、通常ミスとコーナーミスは有効。青山GT3の正式計時では11人44組で高い側が40勝4敗。逆転は人物9と32に見られた。成長上限の暫定参照（別の能力幅による24勝2敗）と区別する。

### 雨

青山リングで製品のセッション構築から単走。ロスター31を使い、GT3／Formulaは人物43、Roadは人物62、各 seed 1〜3。アウトラップ後の計測1周で、車体中心の舗装外は18走とも0 tick。wet_skill を強0.90・弱0.20に設定し、制動と旋回に `0.30 * (wet_skill - 0.5)`（+0.12／−0.09）、ミス率には0.6倍／1.3倍を適用した。短縮率は弱い側の周回時間を分母とする。

| クラス | seed 1 | seed 2 | seed 3 | 目安0.5〜1.5% |
|---|---:|---:|---:|---|
| GT3 | 0.841% | 0.871% | 0.841% | 3/3 |
| Formula | 0.827% | 0.868% | 0.827% | 3/3 |
| Road | 0.504% | 0.472% | 0.471% | 1/3 |

以前の対称±0.12ではRoadの同じ3 seedが0.532〜0.563%（run 030–035）。今回の式は、wet_skillの中立を0.50に置いて係数を1個にしたため弱側が−0.09になる。現行のままで届く比較はある。雨の式を確定する際は、対称幅を再現する写し方と、晴れで差ゼロになることを確認する。

### スタート

青山リングGT3 24台、seed 1〜3。各 seed で偶数と奇数グリッドに0.15秒と0.35秒を割り当て、次の走行で逆にした。公式の合図から実際の最初のスロットル入力まで強10 tick・弱22 tick、全144台で差は12 tick（0.20秒）。全車でラインアップ用モデルと走行モデルの reaction_time がビット一致。T1終点240 mの先、250 mの通過順に同 tick の車はいなかった。

| seed | 偶数グリッドが強 | 奇数グリッドが強 | 入れ替え平均 |
|---:|---:|---:|---:|
| 1 | +2.17 | −0.50 | +0.83 |
| 2 | +2.17 | −1.00 | +0.58 |
| 3 | +2.50 | −0.50 | +1.00 |

値は弱い側の平均順位から強い側の平均順位を引いた値。入れ替え対照では全3 seedが平均0.5順位以上。列ごとの違いがあるため、片方の並びだけからは能力差を評価できない。第2段の固定割当、60秒の接触、名札シャッフルは未検証。

### タイヤ

青山リングのGT CrestとFormula、各1台・seed 1・両端±0.15。最初の計時線から5周後までの4輪平均摩耗の差を5で割った。新品の最初の計測周はGT3が7410 tick、Formulaが6420 tickで、各クラス内の強弱差は0 tick。

| クラス | 強の稼働5周平均 / 周 | 弱の稼働5周平均 / 周 | 摩耗低下 | 目安 |
|---|---:|---:|---:|---|
| GT3 | 0.006133636782 | 0.006143719374 | 0.164% | 8%以上 |
| Formula | 0.005227437845 | 0.005247903548 | 0.390% | 8%以上 |

最初の3周は両クラスとも強弱で計時と摩耗が一致。4周目から、ドライバーが参照する前後軸の温度の高い方が `t_opt + 3°C` を超えた。4〜5周目の超過はGT3で強6289／弱6336 tick、Formulaで強7536／弱7511 tick。この2周に限った摩耗低下もGT3で0.388%、Formulaで0.977%だった。最初の計測は前輪2本の生温度を数えていたため、Formulaの高温作動を見落とした。再計測では `Driver::perceived_dash` を使い、周回時刻と摩耗は初回と一致した。

`sim-driver/src/driver.rs:2675` では管理値に高温超過の割合とセーブ係数を掛ける。セーブは `planner.rs:840` のブレーキ計画と `controller.rs:981` の駆動トラクションに効く。摩耗は操作の結果から `sim-vehicle/src/consumable.rs` で進む。したがって冷えた周は効果ゼロで、高温が続く区間でも管理値の差は操作設定を経由する。記録した条件では許容端でも摩耗目安に届かず、第0段の停止条件に該当する。8%を維持して改善する場合は、まず高温時の牽引・制動入力とスリップ損失を区間ごとに照合して、走行判断側のセーブ配分を検討する。冷間と新品1周の基準も維持する。

### 証拠と後続条件

- [測定台帳](01-measure.csv)の063〜090。ログ・行単位CSV・入力は `target/abilities-20261230/runs/`、診断のソースと元ログは同 `stage0-remaining/`。雨・タイヤの共通ビルド19.87秒、雨18走29.02秒、タイヤ4走7.43秒。スタートの対象試験はビルド込み59.69秒（試験36.20秒）。初回の出力書式のコンパイルエラーを修正して再実行した。タイヤのダッシュ計測はビルド15.07秒・走行7.44秒。
- [設計契約案](DESIGN-CONTRACT.md)に固定64人、作用範囲、受け入れ条件を記した。割当の制約は既存の人物・国データと機械照合した。今回の実行時の検証は第0段の診断に限る。試験用Rustは復元・撤去済みで、製品ダイジェスト・全crate試験・UEは今回の文書差分の対象外。
- 第1段に進む前にタイヤの扱いを決め、雨の最終式と予選の対照条件を確定する。第1〜2段は各確認を数分に分け、ダイジェスト7種は既往約5.4分。第3段以降は #99 の sim-ffi／SimWorker／RaceStartup と合流順を再確認。UEの所要時間は現行入力と既存キャッシュの一致を確認してから見積もる。

### タイヤの走行判断を変えた追試

青山リングの単走、seed 1、管理値±0.15。高温時の自由走行で、コーナー目標速度の抑制と、さらに手前でアクセルを戻す案を順に試した。下表は初期配置を修正した後の最終計測で、計時線通過から5周の4輪平均摩耗を比較した。

| クラス | コーナー速度抑制 | 速度抑制と早めのアクセル戻し | 新品の計時1周 | 最終周の弱側 → 最終候補 |
|---|---:|---:|---:|---:|
| GT3 | 2.472%低下 | 2.530%低下 | 5459 tick、差0 | 5206 → 5345 tick（+2.32秒） |
| Formula | 2.553%低下 | 2.729%低下 | 4537 tick、差0 | 4211 → 4386 tick（+2.92秒） |

- **初周の路外。** 初回の単走設定は計時線5 m手前でライン速度の90%を与え、最初のtickがGT3 54.87 m/s・Formula 74.67 m/sだった。両クラスとも第1コーナー進入で車体中心が路外に出て、弱・強の両側でそれぞれ2304・2098 tick続いた。この条件の2案はGT3で2.164%／2.260%、Formulaで2.742%／3.063%低下したが、新品1周の合格証拠から除外した。独立レビューの指摘を採用して初期位置・コース・ドライバー・計時線は維持し、発進時の速度を0にした。再比較の全6走は全5周で車体中心の舗装外0 tick。計測区間の変更はない。
- **速度抑制で変わった損失。** 初回の弱側、後半2周の滑りエネルギーは横方向がGT3で68%、Formulaで58%。コーナーの目標を下げると、横滑りは0.248／0.279 MJ減った一方、縦滑りは0.053／0.059 MJ増え、ブレーキ入力の積算も増えた。初期配置の修正後も速度抑制だけでは8%に届かなかった。
- **アクセル戻しの不発。** 単走でも交通判定は `Some(0.0)` を返し、初回の `is_none()` では全件除外された。独立レビューの条件どおり、前走車・安全上限・早期制動要求がない場合の `Some(0.0)` を受け入れた。初期配置修正後はGT3で1190中141 tick、Formulaで1634中120 tickで実際のアクセル要求が減った。同じフレームで同じ制動目標を使ったブレーキ要求は全件一致した。アクセルを戻す処理の追加分は、5周摩耗低下でGT3 0.057、Formula 0.175ポイント。
- **高温時に残る摩耗。** 両クラスの最初の3周では認識温度が `t_opt + 3°C` を超えず、3案の摩耗は一致。初期配置修正後の弱側で、高温時に発生した摩耗はGT3で全5周の20.9%、Formulaで33.3%。他の区間への影響を置かない単純換算で、5周8%達成には高温時の摩耗を38.2%／24.0%減らす規模が要る。高温かつアクセル入力中の摩耗だけに限る換算では71.1%／39.9%。ここには横滑りの摩耗も入るため、出口の駆動スリップ抑制でこの量を減らせることを示した値ではない。
- **判定。** 独立再評価は2案を不採用とし、同系列の追加調整を見送った。初期配置を修正しても8%未達だったため、この判定を採用する。次の候補は高温の駆動軸で、コーナー出口の過大な縦滑りだけを識別してトルク要求の立ち上がりを抑える案。今回のログはペダル状態別の摩耗までで、対象区間・対象輪の摩耗と回避可能な割合は未確認。第0段の実装ゲートは継続。新品1周の一致は青山・seed 1の診断条件に限る。
- **証拠。** 測定台帳091〜102、`target/abilities-20261230/stage0-remaining/` のCSV・ペダルログ・ビルドログ、親フォルダの `stage0_tyre_*.py`。ビルド／走行はエネルギー15.95／7.60秒、速度抑制18.93／7.54秒、アクセル初回17.85／11.25秒、発動監査19.46／5.11秒、アクセル判定修正17.90／4.12秒と弱側対照3.74秒、初期配置比較17.56／10.87秒、初期配置修正後の6走17.44／11.11秒。試験コードは復元・撤去済み。このコミットは文書と測定台帳のみなので、製品ダイジェスト・全crate試験・UEは対象外。

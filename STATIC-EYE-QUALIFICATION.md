# Review checks

The broad V2 (f259c07b) is suitable for neither automatic rollout nor a claim
of parity. Exact clean 8x181 matches 24 finishes and 24 valid stops, improves
last finish 978.35 -> 836.70s with equal p90 (~800.5s). The early matched
650--740s has increased creep 23.3 -> 76.0 car-s and early edge exposure
15.65 -> 63.45 car-s (chiefly cars 8/14). Entire observed racing tail improves
average pace and deep/creep cumulative, but local timing is not neutral. This
justifies retaining the independent V1 and testing a narrower visual change.

V3 4a9d90cb keeps the original merged incident hazard for all routine
decisions while separately carrying marshal's explicitly communicated raw
hazard bit to EyePass. No peer hidden telemetry enters the trajectory.
Only low stationary delayed measurements sustained 8 driver ticks and
consistent yaw are eligible at latch; active-only flags preserve the prior
unrotated behavior. A highly confident owned aim may not revert to an
uncertified raw width while its hazard is still present. Temporary loss
slows on the owned path; if the authority disappears, existing handback
still applies. The held body shape is a negative clearance check—not new
ability to squeeze through a moving side or race under a caution.

Clean candidate 97F1E1684E2C05898004BACB656AF303D2358FAE04EEEBD26FB2BE44A0E1F1BE.
Actual 5x1 midrace native and comparative solver pending; no live shortcut.

V3 unit/log issue disproved original narrower trial: V3 versus installed
has 78,149 identical sampled opening/incident rows (first normal V1 queue
expiry at t162.85); V2 diverges initially around t102.30. However V3 still
hits #4. Exact EyePass debug shows it selected the unconfirmed aim while
#4 was only an active rejoin hazard (yaw 1.717, no marshal flag). Much
later raw marshal flag is true and stable observation count saturates 255,
but already-latched aim t+4.146 and its stored fixed_body=false never get
reconsidered. Not a noisy estimator failure. Candidate V4, isolated probe,
revalidates the existing side from rest when that authority is first
acquired; while not safely revalidated it keeps aim and is only permitted
to stop. No unconditional side rewrites at race pace.

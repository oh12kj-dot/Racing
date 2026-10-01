# TASK-4-8 B2 engineering judgment (2026-10-01)

**DESIGN CHANGE REQUIRED; B2 NOT FROZEN, NOT IMPLEMENTED.** The census supports
continuing bounded design work. It establishes neither safe maneuver windows nor
an impossible maneuver on all Aoyama geometry. B1 transport acceptance is unchanged;
B2 and Stage C acceptance remain unexecuted.

Requested specialist configuration: `gpt-6.1-sol`, Medium. Actual runtime
model/effort metadata was unavailable; this document does not claim independently
verified specialist identity. Reviewed the B2 contract, feasibility preregistration,
test-only diagnostic, summary/handover outputs, and relevant Planner/Corridor/
Trajectory implementations at working base HEAD `7a57e10`.

## What the observation establishes

The 2,897 starts and 18 configurations reuse production transition-length and
offset-path math, actual assets and trajectory stations. Each move requires
69.397–154.317m; outward plus immediate return requires 138.794–308.633m.
The signed-distance half-lap assertion is appropriate for these particular spans.
Zero hold, yaw zero, fixed sampled speed and no traffic are explicitly optimistic
conditions. The 407–1,972 sampled survivors per configuration are screening results,
not opportunities. Negative body-plus-1m headroom reaches approximately -2.602m;
envelope failures also occur. Failure categories overlap and must not be summed.
There is no basis here to choose production approach, retention, release,
speed fraction, hold duration or compliance thresholds.

The Hermite coefficients correctly match the six stated endpoint conditions;
reported residuals are near floating-point roundoff. The same-offset terminal hold
adds 0.368–1.130m excursion and reverses slope. This is expected: a nonzero initial
slope with zero net displacement requires an opposing slope later. It is not a
safe lateral-stop construction. Nonzero initial slope also rules out instantaneous
lateral stopping while preserving C1, and therefore C2, at positive forward speed.
These algebra results do not prove that all forward settling paths are impossible.

## Diagnostic adequacy and limits

1. The final diagnostic correctly counts start-window gaps only when both adjacent
   starts pass, and uses Controller's composed trajectory/offset heading addition.
   The first-observation files retain the earlier metrics. Label the final window
   a sampled-start span: it is not certified between starts or a travel-distance
   reservation for one maneuver. These corrections leave survivor counts unchanged.
2. The census uses actual banking and curvature sign; Planner's offset speed cap
   uses `max_lat_accel(..., 0.0, 1.0, 1.0)`. Preserve the original observation and
   separately report the Planner-compatible envelope. Neither silently substitute
   the census envelope in production nor interpret its survivors as Planner proof.
3. Handover reports an offset second derivative, not full path curvature or road
   containment. Its 1,001 samples do not bound polynomial extrema. The census
   likewise has no interval certificate; quintic derivative extrema alone cannot
   certify extrema of composed road/path/envelope functions. Yaw-projected bodies,
   speed evolution, finite hold and traffic uncertainty remain outside this run.

These issues do not invalidate the negative interruption finding or the decision
to withhold freeze. They prevent promoting the diagnostic to the completed safety
package required for a B2 contract.

## Single next design question

Before the wider B2 contract, resolve **whether a reserved forward settling path
can transfer complete ownership to Avoidance while preserving C2**. Correct the
priority wording: transfer decision authority immediately, cancel BlueFlag's
intentional speed reduction, and let Avoidance select a checked continuation;
ownership transfer cannot promise zero lateral motion immediately. Safety braking
retains precedence. This is a proposed clarification, not a production freeze.

Run one test-only handover observation on the existing asset/configuration set and
the preregistered phases .25/.50/.75. Replace the same-offset destination with a
terminal hold farther in the current lateral-motion direction. Keep the initial
offset/first/second derivative, test a bounded endpoint/span search declared before
execution, and report no solution when exhausted. Require no slope reversal,
endpoint C2 agreement, body containment, unfloored denominator >=.5, heading and
full production path-curvature/envelope limits throughout the continuation. Bound
polynomial extrema exactly and conservatively bound composed geometry intervals
or reject them; preserve failures and both envelope interpretations. A terminal
hold must be a checked refuge on the road, not merely zero offset derivatives.

Reserve that continuation's swept space before starting BlueFlag movement; later
traffic safety needs complete delayed snapshots, declared reachable uncertainty
and revalidation. If stale coverage forbids *all* continuing lateral motion, the
requirement itself is inconsistent with nonzero lateral derivative: distinguish
new optional initiation from already committed physical continuation. If no checked
continuation is available, defer initiation rather than promise a safe interruption.
Blocked return requires a viable hold/continuation policy, never an unchecked merge
or blind timeout. Geometry-only success can close this bounded question; it cannot
freeze B2 without the subsequent traffic/finite-hold/authority contract and its
preregistered acceptance evidence.

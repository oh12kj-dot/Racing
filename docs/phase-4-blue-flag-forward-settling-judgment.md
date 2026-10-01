# TASK-4-8 forward-settling engineering judgment

2026-10-02. **BOUNDED OBSERVATION COMPLETE / RESERVED-C2-OWNERSHIP NOT PROVEN / B2 NOT FROZEN.**
Requested assignment: `gpt-6.1-sol / Medium`. Runtime model/effort metadata is
unavailable; this document does not claim runtime-confirmed Sol acceptance.

The [preregistered search](phase-4-blue-flag-forward-settling.md) is complete:
2,503,008 candidates in 156,438 exhaustive 16-pair searches. The completed-run
verifier reports `PASS_EXHAUSTIVE_OBSERVATION_ACCOUNTING_ONLY`; unchanged replay
reports `PASS_UNCHANGED_REPLAY_SHA256`, with all six regenerated output hashes
matching. These establish reproducible finite accounting, not maneuver safety.
The earlier aborted evidence remains separate and unaccepted. Full counts and
recorded source/output identities accompany the results document.

## What the negative result establishes

- **Ideal mathematics:** 1,280,460 candidates satisfy the exact ideal
  nonreversal test and algebraic endpoint C2 identities. Therefore the evidence
  does not establish mathematical impossibility of forward settling. Conversely,
  ideal success alone proves no road geometry, implementable floating-point C2
  handover, reservation or ownership transfer.
- **Representation and enclosure:** 1,738,760 candidates have an exactly
  negative signed terminal derivative of the stored binary64-coefficient
  polynomial. These are actual algebraic failures of that representation, not
  merely sampling uncertainty. Another 710,420 have unresolved rounded
  nonreversal enclosures. The remaining 53,828 pass rounded sign enclosure, but
  none passes the combined ideal/sign/endpoint-range polynomial certificate.
  Range disagreement or an inconclusive extremum enclosure is not automatically
  proof of physical overshoot. All endpoint residuals below 1e-10 establish
  numerical consistency only; they cannot replace exact endpoint identities.
- **Evaluation enclosure:** strict `ALGEBRA_PASS` is zero, including binary64
  evaluation error. The uniform positive error bound is added to both ends of
  the offset range and subtracted from the signed slope lower bound. At an
  endpoint touching the permitted range, or a structural zero slope, this can
  defeat certification even when exact algebra is valid. Thus this zero count
  does not show that every actual floating-point evaluation reverses; it also
  reflects an enclosure unable to resolve endpoint boundary contact.
- **Full geometry:** all candidates are `SCALAR_UNCERTIFIED` and
  `BODY_UNCERTIFIED` because conservative composed-scalar/envelope and whole
  production-footprint projection extensions are unsupported. Full geometry
  certificates are consequently zero independently of the algebra result.
  No sampled center, corner or curvilinear-box result removes this blocker.

The 472,976 ideal-nonreversal plus sampled-screen survivors are diagnostic only.
Actual-bank and Planner-bank0/sign1 sampled failures remain separate (669,183
and 669,442); overlapping categories cannot be summed. The 73,688
`ALL_PROVEN_FAIL` searches mean all registered pairs fail an exact ideal or
rounded-terminal algebra test; the 82,750 `NO_CERTIFICATE` searches retain
uncertainty. Neither label excludes other forward-settling constructions.

## Decision and the next prerequisite

The experiment is closed as a completed bounded observation. The affirmative
reserved-C2-ownership question remains open: it supplies **no certified
continuation**, and it does not authorize production ownership transfer. Offset
C2 also cannot upgrade the C1 reference or Planner curvature composition into
global world-path C2.

The next bounded design question is: **Can a specified endpoint-preserving
offset representation and its actual floating-point evaluator certify initial
(y,d,e), terminal (Y,0,0), signed nonreversal and endpoint range, including
boundary contact, without a negative-slope tolerance or relaxed acceptance?**
This is the immediate prerequisite because no current candidate obtains algebra
certification, and a geometry interval provider needs a defined,
certifiable offset/evaluation interface. Resolve that contract first; do not
retune the completed search's constants, thresholds, margins or budgets.
It does not remove the independent subsequent requirement for a sound composed
scalar/envelope and whole-footprint production-projection enclosure. Traffic,
reservation/revalidation, finite hold/return and closed-loop B2 behavior remain
outside this judgment; production behavior and existing gates remain unchanged.

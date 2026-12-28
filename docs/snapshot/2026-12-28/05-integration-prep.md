# Local commit and integration preparation (2026-12-28 20:12 JST)

KJ authorized **local commit and integration preparation only**. The verified snapshot work was committed as `c13b9381d662a8bd1cccb1858f46d044bedf77f8` (209 paths, 11,992 additions, 218 deletions). This is one cohesive revision for owner codecs + validation + file/CLI/diagnostics + focused proof documentation. The former HEAD was `afd64c66b49236ac3a31d48d79094267e6949639`. All 104 modified paths and 105 expanded new files belonged to that scope. No artifact/binary/log/CSV/temp or other task file staged. Staged diff check passed. Local `master` and `origin/master` remain `f3a92896b9670e97f51e5ec01f180ce24f95603f`; no actual merge, push, PR or desktop deployment performed.

## Proof provenance and retention

The Stage2–4 tests ran on specific precommit dirty source/executable states, not on this new Git revision. See 02/03/04 takeover reports, source qualification, and exact manifests. The final U11 change was test-only, and its scoped formatter made whitespace-only changes; old independent process and full proof are not relabeled as new-build verification. The Stage4 strict save/test executable hashes and retained copies are:

- `target/snapshot-20261228/runs/stage4-current/snapshot-qualified-38da6c58.exe` SHA256 38da6c5839cd599c59385e5a1697e7b29e597d3febb0c5fcc8fb4dba69488a82 — actual scenario / three 30-second proofs.
- `target/snapshot-20261228/runs/stage4-current/snapshot-qualified-29641d62.exe` SHA256 29641d62f911a422f3e4287ca771360412a08f6686b9c5ef4210caa706e4afae — latest interval-diagnostic correction's actual short snapshots. Preserved before future builds; no new rerun.

All local actual evidence stays ignored in the same worktree (not a Git artifact):
`target/snapshot-20261228/runs/focused-projected-20261228-162341`, `focused-remaining-20261228-164533`, `stage3-focused-20261228-190352`, `stage4-current` plus prior baseline, qualifying and audit logs under `target/snapshot-20261228`; scene catalog and generated save files under `target/snapshots`. Keep the preserved executables with their captures. Strict decode compares actual revision/dirty/executable/code/assets/build and input identity: a new clean build or merge may reject these files, correctly. Carry-over is opt-in and diagnostic only; permits revision/dirty/executable mismatch alone, rejects any code/assets/build or input mismatch, and can never count as a product proof. No migration promised.

## Read-only integration analysis

Merge base `59f75f820b2ac5865f05ad305d12f4e972c8b238`. Current master adds 70 changed paths, snapshot branch 223; five overlaps. A read-only 3-argument `git merge-tree <base> master <snapshot-head>` reported two conflict paths (AGENTS.md, CLAUDE.md), three other overlaps without conflict markers. This is not a merged build or approval.

| Exact overlapping path | Integration decision |
|---|---|
| AGENTS.md | Keep master latest short-verification policy and 10-minute cap; replace only obsolete claim "snapshot not in master" in item 4 with actual README link, same-build product gate and saved-point recording. Do not restore the old full-suite-every-stage policy. |
| CLAUDE.md | Same as AGENTS.md; make corresponding item 4 identical and retain master's rules 1–13. |
| HANDOFF.md | Retain master race-setup deployment/status entries and append snapshot handoff without implying snapshot has been released. |
| crates/sim-session/src/mixed.rs | Retain master new mixed-class class_positions ordering/unfinished no-result rules and changed app availability test; retain snapshot tick-zero effective ClassRules identity recording, mixed structures owner schema import. |
| crates/sim-session/src/race_setup.rs | Retain master removal of Reason::MixedNotAvailable and resolve_for_app, mixed races enabled; retain snapshot checkpoint schema module for RaceClass/Slot/Resolved/StrategyWear. There are no snapshot-added uses of withdrawn symbols. |

Master changes in the native build manifest inputs are exactly four files: `crates/sim-ffi/include/sim_ffi.h`, `crates/sim-ffi/src/lib.rs`, `crates/sim-session/src/mixed.rs`, `crates/sim-session/src/race_setup.rs`. The FFI changes are master's ABI7 and must not be reverted. No master changes to assets, Cargo.toml/lock, or .cargo between the compared refs.

After separate authorization: use isolated integration branch/worktree from then-current master, merge snapshot revision (no destructive reset/force), resolve the two policy conflicts as above, verify the other overlaps, current Git status and schema completeness (especially Mixed/Resolved). Perform changed-source checks only; short feature off/on compile and mixed-class strict resume/negative identity plus CLI file save/verify short smoke on fresh build. CI should perform broader normal suite per master new policy after authorized push; unresolved two FFI tests remain explicit. Re-use qualified evidence for unchanged inputs only; current master changes classification/build identity, so do not blindly claim old proof results on merged build. Recalculate what gates are impacted and ask KJ before anything >10 minutes. No UE/asset/desktop work for this native-only feature. Preserve previous old captures with exact proof executables. Stop if merge conflict scope or source identity differs materially.

No new measurement or build was run for local commit or integration preparation; other penalty performance session was left untouched.

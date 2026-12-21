# Archived examples

Cargo does not compile files in this folder (`examples/archive/*.rs` is not an
example target). They are kept only as a record of how earlier experiments were
measured. Nothing here is guaranteed to build if copied back to `examples/`.

Two groups, moved on 2026-12-13:

- `battle_attr.rs`, `diag_lap1_p3.rs`, `start_eval.rs` (commit `41db172c`):
  these drove the D1 defence cover, A2 gap law and Y1 start yield crossing
  experiments. All three were rejected and their switches were removed in the
  same commit, so these files **no longer build**. To run one, use the tree
  before the removal, e.g.
  `git show 41db172c^:crates/sim-session/examples/start_eval.rs`.
  `diag_lap1_p3grid.rs`, a near copy of `start_eval.rs` (its "control" and
  "grid" arms), was removed in the audit of 2026-12-21; it is in the git history.
- `queue_probe.rs`, `queue_scan.rs`, `queue_trace.rs`, `scan_dnf.rs`,
  `seed_var.rs`, `start_d1.rs`, `start_diag.rs`, `start_phase.rs`,
  `start_probe.rs`, `start_rel.rs`, `stopped_car.rs`, `wobble_diag.rs`
  (commit `7f08c354`): one-off diagnostics with no references in
  HANDOFF/TODO/docs at the time. They were not checked to build after later
  API changes; if one is needed, copy it back to `examples/` and fix it, or use
  `git show 7f08c354^:crates/sim-session/examples/<name>.rs`.

Tools named by the current HANDOFF/TODO measurement recipes stay in `examples/`.
(This file merges the former `README.md` and `README.txt`, audit 2026-12-21.)

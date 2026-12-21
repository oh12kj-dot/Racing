# Archived examples

Cargo does not compile the files in this folder (examples in a subfolder are not
discovered); they are kept only as a record of how earlier experiments and
one-off diagnostics were measured.

- Most files are one-off diagnostic examples that had no reference in
  HANDOFF/TODO/docs when they were archived (2026-12-13, 7f08c354).
- `battle_attr.rs`, `diag_lap1_p3.rs` and `start_eval.rs` drove the D1 defence
  cover, A2 gap law and Y1 start yield crossing experiments. All three were
  rejected and their switches were removed on 2026-12-13 (41db172c), so these
  files no longer build. Use the git history before that commit to run them.
- `diag_lap1_p3grid.rs`, a near copy of `start_eval.rs` (its "control" and
  "grid" arms), was removed; it is in the git history.

To reuse an archived example, copy it back to `examples/` and check that it
still builds against the current `sim-session` API.

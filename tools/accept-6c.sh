#!/bin/sh
# Phase 6C acceptance races with strategy arms first and an opt-in fail-fast stop
# (docs/sim-speedup-proposals.md (a); docs/sim-speedup.md section 8). The race set, seeds, lengths
# and criteria are the acceptance's own; only the launch order and, with FAILFAST=1, the stop
# after a zero-tolerance row has failed differ. FAILFAST=1 may be used only when the acceptance's
# frozen contract section preregisters it.
#
# Usage (worktree or checkout root): FAILFAST=0|1 tools/accept-6c.sh <out-dir> [jobs]
# Writes <out-dir>/race-<n,arm>.txt like target/run6c*.sh, <out-dir>/order.txt, and with a hit
# <out-dir>/FAILFAST (race, row, detail). Queued races then exit at once; running ones finish.
out=$1
jobs=${2:-8}
mkdir -p "$out"
cargo test --release -p sim-core --test pb2_acceptance --no-run > "$out/build.txt" 2>&1 || { echo BUILD FAILED; exit 1; }
# Strategy arms first (all fail-fast rows are theirs), the control races last.
{ echo 1,again; for n in 1 2 3 4 5 6 7 8 9 10 11 12; do for a in all odd even; do echo $n,$a; done; done
  for n in 1 2 3 4 5 6 7 8 9 10 11 12; do echo $n,none; done; } > "$out/order.txt"
FAILFAST=${FAILFAST:-0} OUT="$out" xargs -P "$jobs" -I{} sh -c '
  if [ "$FAILFAST" = 1 ] && [ -f "$OUT/FAILFAST" ]; then echo "{} skipped (fail-fast)"; exit 0; fi
  PB2_6C_RUN={} cargo test --release -p sim-core --test pb2_acceptance pb2_6c_run -- --ignored --exact --nocapture > "$OUT/race-{}.txt" 2>&1
  code=$?
  if [ "$FAILFAST" = 1 ]; then
    r=$(PB2_6C_RUN={} cargo test --release -p sim-core --test pb2_acceptance pb2_6c_failfast -- --ignored --exact --nocapture 2>/dev/null | grep "^FAILFAST")
    case "$r" in "FAILFAST yes"*) [ -f "$OUT/FAILFAST" ] || echo "{} $r" > "$OUT/FAILFAST" ;; esac
  fi
  echo "{} exit $code"' < "$out/order.txt"
if [ -f "$out/FAILFAST" ]; then echo "STOPPED BY FAIL-FAST: $(cat "$out/FAILFAST")"; fi
echo DONE

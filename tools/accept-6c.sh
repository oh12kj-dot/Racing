#!/bin/sh
# Phase 6C acceptance races with strategy arms first and an opt-in interim stop
# (docs/sim-speedup.md sections 9 and 10). The race set, seeds, lengths and criteria are the
# acceptance's own; only the launch order, the thread use and, with FAILFAST=1, the stop once the
# finished races already decide a pool row as FAIL differ. FAILFAST=1 may be used only when the
# acceptance's frozen contract preregisters it (docs/sim-speedup-proposals.md, text to copy).
#
# Usage (worktree or checkout root): FAILFAST=0|1 AUTO=<cores> tools/accept-6c.sh <out-dir> [jobs]
# PERF=together: the perf row's two halves run beside the races, gated on CPU time (section 11).
# REPLAY_FROM=<recorded run dir> (launcher test only): each race copies its recorded files instead
#   of running.
# AUTO (optional, speed only, results bit-identical): each race resizes its step pool every 600
#   ticks to cores / running races (more threads for the last races). Recommended on this
#   machine: jobs 16, AUTO=16.
# Writes <out-dir>/race-<n,arm>.txt like target/run6c*.sh, <out-dir>/order.txt, and with a stop
# <out-dir>/FAILFAST (race, rows, detail). Queued races then exit at once; running ones finish.
out=$1
jobs=${2:-8}
# The 6C race directory the test binary writes (C6_DIR in pb2_acceptance.rs), for REPLAY_FROM.
C6D=$(sed -n 's/^const C6_DIR: &str = "\(.*\)";/\1/p' crates/sim-core/tests/pb2_acceptance.rs)
export C6D
mkdir -p "$out"
rm -rf "$out/running"
mkdir -p "$out/running"
# Start stamp: the interim check counts only races finished after it (older files of an earlier
# acceptance in the C6_DIR of pb2_acceptance.rs are never read as finished).
: > "$out/started"
export PB2_6C_SINCE="$(cd "$out" && pwd -W 2>/dev/null || pwd)/started"
if [ -n "$AUTO" ]; then
  export SIM_THREADS_AUTO="$AUTO,$(cd "$out/running" && pwd -W 2>/dev/null || pwd)"
fi
cargo test --release -p sim-core --test pb2_acceptance --no-run > "$out/build.txt" 2>&1 || { echo BUILD FAILED; exit 1; }
# PERF=together (docs/sim-speedup.md section 11; only when the contract preregisters it): the two
# perf halves start now, beside the races, and the row is gated on the CPU-time ratio.
perf_pid=
if [ "$PERF" = together ]; then
  exe=$(sed -n 's/.*Executable .*(\(.*pb2_acceptance-[0-9a-f]*\.exe\)).*/\1/p' "$out/build.txt" | tail -1)
  [ -n "$exe" ] || { echo "PERF: test executable not found in build.txt"; exit 1; }
  python -I tools/speedup/perf-cpu.py "$exe" together 0 > "$out/perf.txt" 2>&1 &
  perf_pid=$!
fi
# Strategy arms first (the rows that can stop a run early are mostly theirs), controls last.
{ echo 1,again; for n in 1 2 3 4 5 6 7 8 9 10 11 12; do for a in all odd even; do echo $n,$a; done; done
  for n in 1 2 3 4 5 6 7 8 9 10 11 12; do echo $n,none; done; } > "$out/order.txt"
FAILFAST=${FAILFAST:-0} OUT="$out" xargs -P "$jobs" -I{} sh -c '
  if [ "$FAILFAST" = 1 ] && [ -f "$OUT/FAILFAST" ]; then echo "{} skipped (fail-fast)"; exit 0; fi
  : > "$OUT/running/{}"
  if [ -n "$REPLAY_FROM" ]; then
    # Launcher test only: the race "runs" by copying its recorded files, the .digest last.
    job={}; lab=$(printf "6c_%02d_%s" "${job%,*}" "${job#*,}")
    d=${PB2_6C_DIR:-target/$C6D}
    mkdir -p "$d"
    for e in pitrow strat summary.txt; do cp "$REPLAY_FROM/$lab.$e" "$d/"; done
    sleep 1
    cp "$REPLAY_FROM/$lab.digest" "$d/"
    echo "replayed $lab" > "$OUT/race-{}.txt"
    code=0
  else
  PB2_6C_RUN={} cargo test --release -p sim-core --test pb2_acceptance pb2_6c_run -- --ignored --exact --nocapture > "$OUT/race-{}.txt" 2>&1
  code=$?
  fi
  rm -f "$OUT/running/{}"
  if [ "$FAILFAST" = 1 ]; then
    # Interim check over every race finished so far (pb2_6c_failfast, docs/sim-speedup.md 10).
    r=$(cargo test --release -p sim-core --test pb2_acceptance pb2_6c_failfast -- --ignored --exact --nocapture 2>/dev/null | grep "^FAILFAST")
    case "$r" in "FAILFAST yes"*) [ -f "$OUT/FAILFAST" ] || echo "after {} $r" > "$OUT/FAILFAST" ;; esac
  fi
  echo "{} exit $code"' < "$out/order.txt"
if [ -f "$out/FAILFAST" ]; then echo "STOPPED BY INTERIM CHECK: $(cat "$out/FAILFAST")"; fi
if [ -n "$perf_pid" ]; then
  wait "$perf_pid"
  grep "^PERF" "$out/perf.txt"
fi
echo DONE

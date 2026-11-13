#!/bin/sh
# One run for one commit: the 6B check set and the Phase 6C acceptance races in a single queue,
# every race run by the prebuilt test executable (no cargo per race), the workspace and fixtures
# beside the races (docs/sim-speedup.md section 13). Opt-in: an acceptance uses it only when its
# frozen contract preregisters it (docs/sim-speedup-proposals.md (c), (d)). The races, seeds,
# lengths, criteria and thresholds are the ones the tests define; only the scheduling differs.
#
# Usage (worktree or checkout root):
#   SET=accept FAILFAST=0|1 PERF=seq|together AUTO=<cores> CHECK6B=0|1 WORKSPACE=0|1 \
#     tools/accept-run.sh <out-dir> [jobs]
#   SET=pay AUTO=<cores> tools/accept-run.sh <out-dir> [jobs]
#   DESIGN=2 (default; docs/acceptance-option-2.md, the user's choice of 2026-11-13): `1,again`,
#     12 x all, 12 x none, REG on the hard rows (`pb2_6b_reg_hard`) and C8 from two short R2
#     runs to tick 93 000 (`pb2_c8_run`, `pb2_c8_check`); pool `pb2_6c_pool_o2` (design A plus
#     the controls' hard rows, pit pool and incident count), interim `pb2_6c_failfast_o2`.
#   DESIGN=43 (or A): the 25 races of design A plus the whole 6B set (the eighth acceptance's way).
#   DESIGN=49: the 49 races (12 x all, odd, even, none) plus the 6B set (the seventh's way).
# SET=accept (default): the races of DESIGN. Then the pool, (DESIGN=43/49) the 6B pool, C8, perf.
# SET=pay: the one-off "does it pay" check, the 24 half-field races (odd, even, seeds 1-12) and
#   `pb2_6c_pay` (section 13).
# FAILFAST=1: as tools/accept-6c.sh (section 10) after every 6C race; with CHECK6B=1 a failing
#   6B race also stops the run (its criteria cannot pass later). Queued races then exit at once.
# PERF=together (section 11): the two perf halves start with the races, gated on CPU time.
#   PERF=seq runs `pb2_6c_perf` after the races as before; PERF=none skips the row.
# WORKSPACE=1 (default): tools/test-fast.py, then 6B's fixtures, procedure tests and F-P, F-U,
#   F-H run in the background beside the races (the same commands as target/run6c7.sh).
# TEST_EXE=<stub> (launcher test only): used in place of the built test executable.
# REPLAY_FROM=<recorded 6C race dir> (launcher test only): 6C races copy their recorded files;
#   6B races and the workspace are then skipped.
# Writes <out>/race-<n,arm>.txt, <out>/6b/<name>.txt, order.txt, runs.txt, pool.txt, verdict.txt.
out=$1
jobs=${2:-16}
SET=${SET:-accept}
DESIGN=${DESIGN:-2}
case $DESIGN in
  2) ARMS=all; POOL_T=pb2_6c_pool_o2; FF_T=pb2_6c_failfast_o2; SIXB="6b_reg_hard"; C8RUNS=1 ;;
  43|A) ARMS=all; POOL_T=pb2_6c_pool_a; FF_T=pb2_6c_failfast_a
    SIXB="6b_r2 6b_r1 6b_mixed 6a_r2 6b_t1 6b_t2 6b_t3 6b_t4 6b_t5 6b_t6 6b_t7 6b_t8 6b_t9 6b_t10 6b_t11 6b_t12 6b_t1_again 6b_reg"; C8RUNS=0 ;;
  49) ARMS="all odd even"; POOL_T=pb2_6c_pool; FF_T=pb2_6c_failfast
    SIXB="6b_r2 6b_r1 6b_mixed 6a_r2 6b_t1 6b_t2 6b_t3 6b_t4 6b_t5 6b_t6 6b_t7 6b_t8 6b_t9 6b_t10 6b_t11 6b_t12 6b_t1_again 6b_reg"; C8RUNS=0 ;;
  *) echo "DESIGN $DESIGN"; exit 1 ;;
esac
mkdir -p "$out"
rm -rf "$out/running" "$out/FAILFAST"
mkdir -p "$out/running" "$out/6b"
start=$(date +%s)
: > "$out/started"
# The 6C race directory the test binary writes (C6_DIR in pb2_acceptance.rs), for REPLAY_FROM.
C6D=$(sed -n 's/^const C6_DIR: &str = "\(.*\)";/\1/p' crates/sim-core/tests/pb2_acceptance.rs)
export C6D
abs() { (cd "$1" && pwd -W 2>/dev/null || pwd); }
export PB2_6C_SINCE="$(abs "$out")/started"
if [ -n "$AUTO" ]; then
  export SIM_THREADS_AUTO="$AUTO,$(abs "$out/running")"
fi
git log --oneline -1 > "$out/commit.txt" 2>/dev/null
git status --short >> "$out/commit.txt" 2>/dev/null
if [ -n "$TEST_EXE" ]; then
  # Launcher test only: a stub in place of the test executable.
  exe=$TEST_EXE
else
cargo test --release -p sim-core --test pb2_acceptance --no-run > "$out/build.txt" 2>&1 || { echo BUILD FAILED; exit 1; }
exe=$(sed -n 's/.*Executable .*(\(.*pb2_acceptance-[0-9a-f]*\.exe\)).*/\1/p' "$out/build.txt" | tail -1 | tr '\\' '/')
fi
[ -n "$exe" ] && [ -f "$exe" ] || { echo "test executable not found in build.txt"; exit 1; }
echo "exe $exe" >> "$out/commit.txt"

ws_pid=
perf_pid=
if [ "$SET" = accept ]; then
  if [ "${WORKSPACE:-1}" = 1 ] && [ -z "$REPLAY_FROM" ]; then
    # Clean environment: no race cap, thread or start-stamp variables reach the workspace tests.
    ( unset PB2_TICKS SIM_THREADS SIM_THREADS_AUTO PB2_6C_SINCE PB2_6C_DIR
      export PYTHONIOENCODING=utf-8
      # The wall-clock budget binaries (test-fast's TIMED) run after the races, alone
      # (workspace-timed.txt); everything else here, beside the races.
      python -I tools/test-fast.py --skip-timed > "$out/workspace.txt" 2>&1
      cargo test --release -p sim-core --test phase6b_fixtures -- --ignored --nocapture p1_ p2_ p3_ p4_ p5_ p6_ p8_ > "$out/fix6b.txt" 2>&1
      cargo test --release -p sim-core --test phase6b_procedure -- --ignored --nocapture > "$out/proc6b.txt" 2>&1
      cargo test --release -p sim-core --test phase6c_fixtures -- --ignored --nocapture f_p_ f_u_ f_h_ > "$out/fixtures.txt" 2>&1
    ) &
    ws_pid=$!
  fi
  if [ "${PERF:-together}" = together ] && [ -z "$REPLAY_FROM" ]; then
    python -I tools/speedup/perf-cpu.py "$exe" together 0 > "$out/perf.txt" 2>&1 &
    perf_pid=$!
  fi
  {
    echo 6c:1,again
    for n in 1 2 3 4 5 6 7 8 9 10 11 12; do for a in $ARMS; do echo 6c:$n,$a; done; done
    for n in 1 2 3 4 5 6 7 8 9 10 11 12; do echo 6c:$n,none; done
    if [ "${CHECK6B:-1}" = 1 ] && [ -z "$REPLAY_FROM" ]; then
      for t in $SIXB; do echo 6b:$t; done
      if [ $C8RUNS = 1 ]; then echo c8:on; echo c8:off; fi
    fi
  } > "$out/order.txt"
elif [ "$SET" = pay ]; then
  for n in 1 2 3 4 5 6 7 8 9 10 11 12; do for a in odd even; do echo 6c:$n,$a; done; done > "$out/order.txt"
else
  echo "SET $SET"; exit 1
fi

FF_T=$FF_T EXE="$exe" OUT="$out" OUTABS="$(abs "$out")" SET="$SET" FAILFAST=${FAILFAST:-0} xargs -P "$jobs" -I{} sh -c '
  job={}; kind=${job%%:*}; name=${job#*:}
  if [ "$FAILFAST" = 1 ] && [ -f "$OUT/FAILFAST" ]; then echo "$name skipped (fail-fast)"; exit 0; fi
  : > "$OUT/running/$name"
  if [ "$kind" = c8 ]; then
    PB2_C8=$name PB2_ISO_FILE="$OUTABS/6b/iso-c8-$name.txt" "$EXE" pb2_c8_run --ignored --exact --nocapture > "$OUT/6b/c8_$name.txt" 2>&1
    code=$?
    rm -f "$OUT/running/$name"
    if [ "$FAILFAST" = 1 ] && [ $code != 0 ]; then
      [ -f "$OUT/FAILFAST" ] || echo "after c8 $name run failed (exit $code)" > "$OUT/FAILFAST"
    fi
    echo "c8_$name exit $code"
    exit 0
  fi
  if [ "$kind" = 6b ]; then
    case $name in
      6b_r2) export PB2_ISO_FILE="$OUTABS/6b/iso-6b-r2.txt" ;;
      6a_r2) export PB2_ISO_FILE="$OUTABS/6b/iso-6a-r2.txt" PB2_6A_DIR=pb2-iso-run ;;
    esac
    "$EXE" pb2_$name --ignored --exact --nocapture > "$OUT/6b/$name.txt" 2>&1
    code=$?
    rm -f "$OUT/running/$name"
    if [ "$FAILFAST" = 1 ] && [ $code != 0 ]; then
      [ -f "$OUT/FAILFAST" ] || echo "after $name 6B race failed (exit $code)" > "$OUT/FAILFAST"
    fi
    echo "$name exit $code $(grep -m1 "^digest" "$OUT/6b/$name.txt") $(grep -m1 "^wall_seconds" "$OUT/6b/$name.txt")"
    exit 0
  fi
  if [ -n "$REPLAY_FROM" ]; then
    # Launcher test only: the race "runs" by copying its recorded files, the .digest last.
    lab=$(printf "6c_%02d_%s" "${name%,*}" "${name#*,}")
    d=${PB2_6C_DIR:-target/$C6D}
    mkdir -p "$d"
    for e in pitrow strat summary.txt; do cp "$REPLAY_FROM/$lab.$e" "$d/"; done
    sleep 1
    cp "$REPLAY_FROM/$lab.digest" "$d/"
    echo "replayed $lab" > "$OUT/race-$name.txt"
    code=0
  else
    PB2_6C_RUN=$name "$EXE" pb2_6c_run --ignored --exact --nocapture > "$OUT/race-$name.txt" 2>&1
    code=$?
  fi
  rm -f "$OUT/running/$name"
  if [ "$FAILFAST" = 1 ] && [ "$SET" = accept ]; then
    r=$("$EXE" "$FF_T" --ignored --exact --nocapture 2>/dev/null | grep "^FAILFAST")
    case "$r" in "FAILFAST yes"*) [ -f "$OUT/FAILFAST" ] || echo "after $name $r" > "$OUT/FAILFAST" ;; esac
  fi
  echo "$name exit $code"' < "$out/order.txt" | tee "$out/runs.txt"
echo "races wall $(( $(date +%s) - start )) s (jobs $jobs, AUTO ${AUTO:-off})" | tee -a "$out/runs.txt"

{
  for f in "$out"/race-*.txt; do echo "=== $(basename "$f" .txt | sed s/race-//)"; grep -E "^CRITERION|^test result" "$f"; done
} > "$out/races.txt"

if [ "$SET" = pay ]; then
  "$exe" pb2_6c_pay --ignored --exact --nocapture > "$out/pool.txt" 2>&1
  pay=$?
  grep -E "^POOL|^INFO" "$out/pool.txt" | tee "$out/verdict.txt"
  if [ $pay = 0 ]; then echo "PAY PASS" | tee -a "$out/verdict.txt"; else echo "PAY FAIL" | tee -a "$out/verdict.txt"; fi
  echo "total wall $(( $(date +%s) - start )) s"
  echo DONE
  exit 0
fi

: > "$out/verdict.txt"
ok=1
if [ -f "$out/FAILFAST" ]; then
  echo "STOPPED BY INTERIM CHECK: $(cat "$out/FAILFAST")" | tee -a "$out/verdict.txt"
  ok=0
else
  "$exe" "$POOL_T" --ignored --exact --nocapture > "$out/pool.txt" 2>&1 || ok=0
  grep -E "^POOL .*FAIL" "$out/pool.txt" | tee -a "$out/verdict.txt"
  if [ "${CHECK6B:-1}" = 1 ] && [ -z "$REPLAY_FROM" ] && [ $C8RUNS = 0 ]; then
    "$exe" pb2_6b_pool --ignored --exact --nocapture > "$out/6b/pool.txt" 2>&1 || { ok=0; echo "6B pool FAIL" | tee -a "$out/verdict.txt"; }
  fi
  grep -E " exit [1-9]" "$out/runs.txt" | sed 's/^/race FAIL: /' | tee -a "$out/verdict.txt"
  grep -qE " exit [1-9]" "$out/runs.txt" && ok=0
  if [ "${CHECK6B:-1}" = 1 ] && [ -z "$REPLAY_FROM" ]; then
    # C8 as the 6B contract defines it: samples before the first call (pb2_c8_check). With the
    # full 6B set the first call tick is read from 6b_r2's criterion 6.
    if [ $C8RUNS = 1 ]; then on="$out/6b/iso-c8-on.txt"; off="$out/6b/iso-c8-off.txt"
    else on="$out/6b/iso-6b-r2.txt"; off="$out/6b/iso-6a-r2.txt"
      sed -n 's/.*first call tick Some(\([0-9]*\)).*/\1/p' "$out/6b/6b_r2.txt" | head -1 > "$on.call"
    fi
    if PB2_C8_ON="$on" PB2_C8_OFF="$off" "$exe" pb2_c8_check --ignored --exact --nocapture > "$out/6b/c8.txt" 2>&1; then
      grep -m1 "^C8" "$out/6b/c8.txt" | tee -a "$out/verdict.txt"
    else ok=0; echo "C8 FAIL: $(grep -m1 -E '^C8|panicked' "$out/6b/c8.txt")" | tee -a "$out/verdict.txt"; fi
  fi
  if [ "${PERF:-together}" = seq ] && [ -z "$REPLAY_FROM" ]; then
    "$exe" pb2_6c_perf --ignored --exact --nocapture > "$out/perf.txt" 2>&1 || ok=0
  fi
fi
if [ -n "$perf_pid" ]; then
  wait "$perf_pid" || [ -f "$out/FAILFAST" ] || ok=0
fi
[ -f "$out/perf.txt" ] && grep "^PERF" "$out/perf.txt" | tee -a "$out/verdict.txt"
if [ -n "$ws_pid" ]; then
  wait "$ws_pid"
  grep -E "^binaries|^FAILED" "$out/workspace.txt" | tee -a "$out/verdict.txt"
  grep -qE "^FAILED" "$out/workspace.txt" && ok=0
  grep -qE "^binaries" "$out/workspace.txt" || { ok=0; echo "workspace: no summary line (test-fast did not finish)" | tee -a "$out/verdict.txt"; }
  # Nothing else runs now (races, C8, perf and the parallel workspace have finished).
  ( unset PB2_TICKS SIM_THREADS SIM_THREADS_AUTO PB2_6C_SINCE PB2_6C_DIR
    export PYTHONIOENCODING=utf-8
    python -I tools/test-fast.py --only-timed > "$out/workspace-timed.txt" 2>&1 )
  grep -E "^binaries|^FAILED" "$out/workspace-timed.txt" | sed 's/^/timed alone: /' | tee -a "$out/verdict.txt"
  grep -qE "^FAILED" "$out/workspace-timed.txt" && ok=0
  grep -qE "^binaries" "$out/workspace-timed.txt" || { ok=0; echo "workspace timed: no summary line" | tee -a "$out/verdict.txt"; }
  for f in fix6b proc6b fixtures; do
    grep -H "^test result" "$out/$f.txt" | tee -a "$out/verdict.txt"
    grep -q "^test result: ok" "$out/$f.txt" || ok=0
  done
fi
if [ $ok = 1 ]; then echo "RUN PASS (every gate above; the contract's verdict applies)"; else echo "RUN NOT PASSED"; fi | tee -a "$out/verdict.txt"
echo "total wall $(( $(date +%s) - start )) s" | tee -a "$out/verdict.txt"
echo DONE

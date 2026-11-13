#!/bin/sh
# docs/sim-speedup.md section 4: runs the 6B check set (17 races + 6A R2) with one prebuilt
# pb2_acceptance binary and copies every digest into OUT. Compare two OUT dirs with
# digest-compare.sh. Run from the worktree root. Usage: digest-check.sh <exe> <out-dir> [jobs]
# AUTO=<cores> (section 9): every race resizes its step pool to cores / running races (speed
# only; the digests are the same bits).
exe=$1
out=$2
jobs=${3:-3}
mkdir -p "$out"
marks="$out/running"
rm -rf "$marks"
mkdir -p "$marks"
if [ -n "$AUTO" ]; then
  export SIM_THREADS_AUTO="$AUTO,$marks"
fi
start=$(date +%s)
printf '%s\n' 6b_r2 6b_r1 6b_mixed 6a_r2 6b_t1 6b_t2 6b_t3 6b_t4 6b_t5 6b_t6 6b_t7 6b_t8 6b_t9 6b_t10 6b_t11 6b_t12 6b_t1_again 6b_reg |
  xargs -P "$jobs" -I{} sh -c '
    : > "$1/running/{}"
    "$0" pb2_{} --ignored --exact --nocapture > "$1/{}.txt" 2>&1
    code=$?
    rm -f "$1/running/{}"
    echo "{} exit $code $(grep -m1 "^digest" "$1/{}.txt") $(grep -m1 "^wall_seconds" "$1/{}.txt")"' "$exe" "$out" |
  tee "$out/runs.txt"
for t in "$out"/*.txt; do
  n=$(basename "$t" .txt)
  [ "$n" = runs ] && continue
  d=$(grep -m1 '^digest' "$t" | cut -d' ' -f2)
  echo "$n $d"
done | sort > "$out/digests.txt"
cat "$out/digests.txt"
echo "set wall $(( $(date +%s) - start )) s (jobs $jobs, AUTO ${AUTO:-off})" | tee -a "$out/runs.txt"
echo DONE

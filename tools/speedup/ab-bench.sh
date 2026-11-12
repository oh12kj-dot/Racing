#!/bin/sh
# docs/sim-speedup.md section 5: alternates two pb2_acceptance binaries on pb2_6b_bench, one
# process at a time, ROUNDS rounds. Usage: ab-bench.sh <exe-a> <exe-b> <ticks> <rounds>
a=$1; b=$2; ticks=$3; rounds=${4:-2}
for r in $(seq 1 "$rounds"); do
  for x in "$a" "$b"; do
    n=$(basename "$x" .exe)
    PB2_TICKS=$ticks PB2_BENCH_LABEL="$n" "$x" pb2_6b_bench --ignored --exact --nocapture 2>&1 | grep '^BENCH'
  done
done

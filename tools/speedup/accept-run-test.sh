#!/bin/sh
# Launcher test of tools/accept-run.sh with tools/speedup/stub-exe.sh (no simulation).
# Usage (worktree root): sh tools/speedup/accept-run-test.sh <scratch dir>
s=$1
mkdir -p "$s"
chmod +x tools/speedup/stub-exe.sh
fails=0
case_() {
  label=$1; want=$2; shift 2
  o="$s/$label"
  rm -rf "$o" "$s/stub-$label"
  env STUB_DIR="$s/stub-$label" TEST_EXE=tools/speedup/stub-exe.sh WORKSPACE=0 PERF=none "$@" \
    sh tools/accept-run.sh "$o" 8 > "$o.log" 2>&1
  if grep -q -- "$want" "$o.log"; then r=ok; else r=WRONG; fails=$((fails + 1)); fi
  echo "$label: $r (want '$want') | $(grep -E '^STOPPED|^C8|^RUN|race FAIL' "$o.log" | tr '\n' '|') skipped $(grep -c skipped "$o/runs.txt")"
}
case_ pass "RUN PASS"
case_ 6b-fail-ff "after 6b_t3 6B race failed" FAILFAST=1 STUB_FAIL=pb2_6b_t3
case_ 6b-fail-noff "race FAIL: 6b_t3 exit 101" FAILFAST=0 STUB_FAIL=pb2_6b_t3
case_ c8 "C8 FAIL" STUB_ISO_DIFF=1
case_ interim "FAILFAST yes -- stub row" FAILFAST=1 STUB_FAILFAST=3,odd
case_ pool "RUN NOT PASSED" STUB_FAIL=pb2_6c_pool
case_ 6bpool "6B pool FAIL" STUB_FAIL=pb2_6b_pool
case_ armsA "RUN PASS" ARMS=all
case_ designA "RUN PASS" DESIGN=A
case_ designA-ff "FAILFAST yes -- stub row" DESIGN=A FAILFAST=1 STUB_FAILFAST=5,all
case_ designA-pool "RUN NOT PASSED" DESIGN=A STUB_FAIL=pb2_6c_pool_a
case_ pay "PAY PASS" SET=pay
case_ payfail "PAY FAIL" SET=pay STUB_FAIL=pb2_6c_pay
echo "jobs in order: accept $(wc -l < "$s/pass/order.txt"), arms=all $(wc -l < "$s/armsA/order.txt"), design A $(wc -l < "$s/designA/order.txt") (6C $(grep -c ^6c: "$s/designA/order.txt")), pay $(wc -l < "$s/pay/order.txt")"
echo "FAILS $fails"

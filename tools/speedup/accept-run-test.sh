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
case_ o2-c8 "C8 FAIL" STUB_ISO_DIFF=1
case_ o2-reg "race FAIL: 6b_reg_hard exit 101" STUB_FAIL=pb2_6b_reg_hard
case_ o2-reg-ff "after 6b_reg_hard 6B race failed" FAILFAST=1 STUB_FAIL=pb2_6b_reg_hard
case_ o2-c8run-ff "run failed (exit 101)" FAILFAST=1 STUB_FAIL=pb2_c8_run
case_ o2-interim "FAILFAST yes -- stub row" FAILFAST=1 STUB_FAILFAST=5,all
case_ o2-pool "RUN NOT PASSED" STUB_FAIL=pb2_6c_pool_o2
case_ d43 "RUN PASS" DESIGN=43
case_ d43-6b-ff "after 6b_t3 6B race failed" DESIGN=43 FAILFAST=1 STUB_FAIL=pb2_6b_t3
case_ d43-c8 "C8 FAIL" DESIGN=43 STUB_ISO_DIFF=1
case_ d43-6bpool "6B pool FAIL" DESIGN=43 STUB_FAIL=pb2_6b_pool
case_ d49 "RUN PASS" DESIGN=49
case_ d49-interim "FAILFAST yes -- stub row" DESIGN=49 FAILFAST=1 STUB_FAILFAST=3,odd
case_ d49-pool "RUN NOT PASSED" DESIGN=49 STUB_FAIL=pb2_6c_pool
case_ pay "PAY PASS" SET=pay
case_ payfail "PAY FAIL" SET=pay STUB_FAIL=pb2_6c_pay
echo "jobs in order: option 2 $(wc -l < "$s/pass/order.txt") ($(tr '
' ' ' < "$s/pass/order.txt" | sed 's/6c:[0-9,a-z]* //g')), 43 $(wc -l < "$s/d43/order.txt"), 49 $(wc -l < "$s/d49/order.txt"), pay $(wc -l < "$s/pay/order.txt")"
echo "FAILS $fails"

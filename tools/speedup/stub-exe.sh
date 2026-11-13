#!/bin/sh
# Launcher test stub for tools/accept-run.sh (TEST_EXE): stands in for the pb2_acceptance test
# executable. Test name in $1. STUB_FAIL=<test name> makes that test fail; STUB_FAILFAST=<race>
# makes the interim check report a stop once that 6C race has run; STUB_ISO_DIFF=1 writes
# different R2 isolation files. Writes race marks into STUB_DIR.
name=$1
d=${STUB_DIR:?}
mkdir -p "$d"
case $name in
  pb2_6c_run) : > "$d/$PB2_6C_RUN"; echo "CRITERION 1 x: PASS -- stub" ;;
  pb2_6c_failfast|pb2_6c_failfast_a|pb2_6c_failfast_o2)
    if [ -n "$STUB_FAILFAST" ] && [ -f "$d/$STUB_FAILFAST" ]; then echo "FAILFAST yes -- stub row"; else echo "FAILFAST no"; fi ;;
  pb2_6b_r2|pb2_6a_r2)
    v=same; [ "$STUB_ISO_DIFF" = 1 ] && [ $name = pb2_6a_r2 ] && v=other
    [ -n "$PB2_ISO_FILE" ] && echo "$v" > "$PB2_ISO_FILE"
    echo "CRITERION 6 pit: PASS -- first call tick Some(100); stub" ;;
  pb2_c8_run)
    [ "$PB2_C8" = on ] && echo 100 > "$PB2_ISO_FILE.call"
    v=same; [ "$STUB_ISO_DIFF" = 1 ] && [ "$PB2_C8" = off ] && v=other
    echo "$v" > "$PB2_ISO_FILE" ;;
  pb2_c8_check)
    [ -f "$PB2_C8_ON.call" ] || { echo "C8 no call file"; exit 101; }
    if cmp -s "$PB2_C8_ON" "$PB2_C8_OFF"; then echo "C8 PASS: stub"; else echo "C8 FAIL: stub"; exit 101; fi ;;
esac
echo "digest 0x0000000000000001"
echo "wall_seconds 0.1"
if [ "$STUB_FAIL" = "$name" ]; then echo "test result: FAILED"; exit 101; fi
echo "POOL stub: PASS -- $name"
echo "test result: ok"
exit 0

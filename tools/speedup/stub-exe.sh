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
  pb2_6c_failfast|pb2_6c_failfast_a)
    if [ -n "$STUB_FAILFAST" ] && [ -f "$d/$STUB_FAILFAST" ]; then echo "FAILFAST yes -- stub row"; else echo "FAILFAST no"; fi ;;
  pb2_6b_r2|pb2_6a_r2)
    v=same; [ "$STUB_ISO_DIFF" = 1 ] && [ $name = pb2_6a_r2 ] && v=other
    [ -n "$PB2_ISO_FILE" ] && echo "$v" > "$PB2_ISO_FILE" ;;
esac
echo "digest 0x0000000000000001"
echo "wall_seconds 0.1"
if [ "$STUB_FAIL" = "$name" ]; then echo "test result: FAILED"; exit 101; fi
echo "POOL stub: PASS -- $name"
echo "test result: ok"
exit 0

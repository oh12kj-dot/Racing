#!/bin/sh
# Compares the digests.txt of two digest-check.sh outputs; exit 0 only if all 18 are present
# and equal.
a=$1/digests.txt
b=$2/digests.txt
n=$(wc -l < "$a")
if [ "$n" -ne 18 ] || [ "$(wc -l < "$b")" -ne 18 ]; then
  echo "expected 18 digests: $n in $a, $(wc -l < "$b") in $b"
  exit 2
fi
# A race without a digest (MISSING, or an empty field from an older
# digest-check.sh) would compare equal on both sides; refuse it.
bad=$(awk 'NF != 2 || $2 == "MISSING" { print FILENAME ": " $0 }' "$a" "$b")
if [ -n "$bad" ]; then
  echo "races without a digest:"
  echo "$bad"
  exit 2
fi
if diff "$a" "$b"; then
  echo "ALL 18 EQUAL"
else
  echo "DIGESTS MOVED"
  exit 1
fi

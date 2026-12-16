#!/usr/bin/env bash
# Interleaved before/after raw-TCP run against one real speedtest.net server.
set -u
S=${S:-.}
OLD=${OLD:?path to the pre-change binary}
NEW=${NEW:?path to the post-change binary}
SERVER=${SERVER:-46810}
REPS=${REPS:-4}
DUR=${DUR:-10s}
OUT=$S/raw
mkdir -p "$OUT"
LOG=$OUT/run.log
: > "$LOG"
run_one() { # label bin mode rep
  local label=$1 bin=$2 mode=$3 rep=$4 extra=()
  [ "$mode" = single ] && extra=(--single)
  local f="$OUT/${mode}-${label}-${rep}.json"
  local cmd=("$bin" --server "$SERVER" --protocol raw --duration "$DUR" --no-history --quiet --format json --timeout 15 ${extra[@]+"${extra[@]}"})
  local t0 t1
  t0=$(date -u +%FT%TZ)
  "${cmd[@]}" > "$f" 2> "${f%.json}.err"
  local rc=$?
  t1=$(date -u +%FT%TZ)
  echo "$t0 $t1 rc=$rc ${cmd[*]}" >> "$LOG"
}
for mode in default single; do
  for rep in $(seq 1 "$REPS"); do
    if [ $((rep % 2)) -eq 1 ]; then
      run_one before "$OLD" $mode "$rep"; run_one after "$NEW" $mode "$rep"
    else
      run_one after "$NEW" $mode "$rep"; run_one before "$OLD" $mode "$rep"
    fi
  done
done
echo DONE >> "$LOG"

#!/usr/bin/env bash
# Time named gate stages so slow ones are visible.
#   stage-timer.sh run <name> <command...>   run the command, print its duration, record it
#   stage-timer.sh report                    print every recorded stage and the sum
# Records go to $NETSPEED_TIMINGS_FILE when it is set. `run` exits with the command's status.
set -uo pipefail
mode="${1:-}"
shift || true
case "$mode" in
  run)
    name="${1:?stage name required}"
    shift
    start=$SECONDS
    rc=0
    "$@" || rc=$?
    elapsed=$((SECONDS - start))
    printf 'stage %s: %ss (exit %s)\n' "$name" "$elapsed" "$rc" >&2
    if [[ -n "${NETSPEED_TIMINGS_FILE:-}" ]]; then
      printf '%s\t%s\t%s\n' "$name" "$elapsed" "$rc" >>"$NETSPEED_TIMINGS_FILE"
    fi
    exit "$rc"
    ;;
  report)
    file="${NETSPEED_TIMINGS_FILE:-}"
    [[ -n "$file" && -s "$file" ]] || exit 0
    awk -F'\t' '
      BEGIN { printf "\nGate timings\n%-30s %8s  %s\n", "stage", "seconds", "status" }
      { printf "%-30s %8d  %s\n", $1, $2, ($3 == 0 ? "ok" : "FAILED (exit " $3 ")"); total += $2 }
      END { printf "%-30s %8d\n", "total (sum of stages)", total }
    ' "$file"
    ;;
  *)
    echo "Usage: $0 run <name> <command...> | report" >&2
    exit 2
    ;;
esac

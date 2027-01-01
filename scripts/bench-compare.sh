#!/usr/bin/env bash
# Measure an immutable local reference and candidate serially on the same host.
# Usage: bench-compare.sh [reference]
#        bench-compare.sh --print-reference   print the chosen commit and measure nothing
# The reference is the argument, else NETSPEED_BENCH_REF (which also reaches a full
# `just ci-local`), else the merge-base with origin/develop, so a PR is measured on what it
# changes. When that is the candidate itself, or cannot be found, the reference is main.
# A branch cut from main uses the merge-base with origin/main instead, by the rule in push-scope.sh.
# A commit already in origin/main keeps the merge-base with origin/develop, because it would
# otherwise be compared with itself.
# Releases must set the reference to main: only that run catches small slowdowns that add up across PRs.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
print_only=false
if [[ "${1:-}" == --print-reference ]]; then
  print_only=true
  shift
fi
if [[ -n "${1:-}" ]]; then
  reference="$1"
  reason="$1, given as an argument"
elif [[ -n "${NETSPEED_BENCH_REF:-}" ]]; then
  reference="$NETSPEED_BENCH_REF"
  reason="$NETSPEED_BENCH_REF, set by NETSPEED_BENCH_REF"
elif ! git rev-parse --verify --quiet 'refs/remotes/origin/develop^{commit}' >/dev/null; then
  reference=main
  reason='main, because origin/develop is missing'
elif ! reference="$(git merge-base HEAD refs/remotes/origin/develop)"; then
  reference=main
  reason='main, because there is no merge-base with origin/develop'
elif [[ "$reference" == "$(git rev-parse HEAD)" ]]; then
  reference=main
  reason='main, because the candidate commit is already in origin/develop'
else
  reason='merge-base with origin/develop'
  main_base="$(git merge-base HEAD refs/remotes/origin/main 2>/dev/null || true)"
  if [[ -n "$main_base" && "$main_base" != "$reference" && "$main_base" != "$(git rev-parse HEAD)" ]] &&
    git merge-base --is-ancestor "$reference" "$main_base"; then
    reference="$main_base"
    reason='merge-base with origin/main, because the branch was cut from main'
  fi
fi
reference_sha="$(git rev-parse --verify "$reference^{commit}")"
if [[ "$print_only" == true ]]; then
  echo "$reference_sha"
  exit 0
fi
echo "Benchmark reference: $reference_sha ($reason)"
# A comparison with no benchmark-relevant change measures only noise and can fail on it.
rc=0
bash scripts/bench-relevant.sh "$reference_sha" || rc=$?
if [[ "$rc" -eq 1 ]]; then
  echo "Benchmark comparison skipped: no change to src, benches or build config against $reference_sha. NETSPEED_FORCE_BENCH=1 forces it."
  exit 0
elif [[ "$rc" -ne 0 ]]; then
  echo "scripts/bench-relevant.sh failed with status $rc" >&2
  exit "$rc"
fi
reference_dir="$(mktemp -d "${TMPDIR:-/tmp}/bench-compare.XXXXXX")"
trap 'rm -rf "$reference_dir"' EXIT
git archive "$reference_sha" | tar -x -C "$reference_dir"
target_root="$PWD/target/local-ci-bench"
# Keep compiled dependencies, but never compare stale estimates from an older run.
rm -rf "$target_root/reference/criterion" "$target_root/candidate/criterion"
CARGO_TARGET_DIR="$target_root/reference" cargo bench --locked --manifest-path "$reference_dir/Cargo.toml" --bench core_benchmarks -- --noplot
CARGO_TARGET_DIR="$target_root/candidate" cargo bench --locked --bench core_benchmarks -- --noplot
python3 scripts/check-benchmarks.py "$target_root/reference/criterion" "$target_root/candidate/criterion" --ignore-prefix url_ --minimum-absolute-delta-ns 25

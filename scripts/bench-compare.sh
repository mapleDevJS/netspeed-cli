#!/usr/bin/env bash
# Measure an immutable local reference and candidate serially on the same host.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# A comparison with no benchmark-relevant change measures only noise and can fail on it.
rc=0
bash scripts/bench-relevant.sh "${1:-main}" || rc=$?
if [[ "$rc" -eq 1 ]]; then
  echo "Benchmark comparison skipped: no change to src, benches or build config against ${1:-main}. NETSPEED_FORCE_BENCH=1 forces it."
  exit 0
elif [[ "$rc" -ne 0 ]]; then
  echo "scripts/bench-relevant.sh failed with status $rc" >&2
  exit "$rc"
fi
reference_sha="$(git rev-parse --verify "${1:-main}^{commit}")"
reference_dir="$(mktemp -d "${TMPDIR:-/tmp}/bench-compare.XXXXXX")"
trap 'rm -rf "$reference_dir"' EXIT
git archive "$reference_sha" | tar -x -C "$reference_dir"
target_root="$PWD/target/local-ci-bench"
# Keep compiled dependencies, but never compare stale estimates from an older run.
rm -rf "$target_root/reference/criterion" "$target_root/candidate/criterion"
echo "Benchmark reference: $reference_sha"
CARGO_TARGET_DIR="$target_root/reference" cargo bench --locked --manifest-path "$reference_dir/Cargo.toml" --bench core_benchmarks -- --noplot
CARGO_TARGET_DIR="$target_root/candidate" cargo bench --locked --bench core_benchmarks -- --noplot
python3 scripts/check-benchmarks.py "$target_root/reference/criterion" "$target_root/candidate/criterion" --ignore-prefix url_ --minimum-absolute-delta-ns 25

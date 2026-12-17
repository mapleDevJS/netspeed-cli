#!/usr/bin/env bash
# Decide whether the benchmark comparison can tell us anything.
# Usage: bench-relevant.sh [reference]   (default reference: main)
# Exit 0: the working tree differs from <reference> in something that can move the
#         criterion benchmarks, so run the comparison.
# Exit 1: no benchmark-relevant difference, so the comparison would only measure noise.
# Any other exit status is an error. Callers must not treat it as "skip".
# NETSPEED_FORCE_BENCH=1 always exits 0.
set -euo pipefail
[[ "${NETSPEED_FORCE_BENCH:-0}" != 1 ]] || exit 0

reference="$(git rev-parse --verify "${1:-main}^{commit}")"
paths=(src benches Cargo.toml Cargo.lock build.rs .cargo rust-toolchain.toml scripts/check-benchmarks.py scripts/bench-compare.sh)

# Tracked differences, including uncommitted ones, since the benchmark builds the working tree.
git diff --quiet "$reference" -- "${paths[@]}" || exit 0
# New files that git diff does not see.
[[ -z "$(git ls-files --others --exclude-standard -- "${paths[@]}")" ]] || exit 0
exit 1

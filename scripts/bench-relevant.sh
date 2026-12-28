#!/usr/bin/env bash
# Decide whether the benchmark comparison can tell us anything.
# Usage: bench-relevant.sh <reference>   (bench-compare.sh chooses the reference)
# Exit 0: the working tree differs from <reference> in something that can move the
#         criterion benchmarks, so run the comparison.
# Exit 1: no benchmark-relevant difference, so the comparison would only measure noise.
# Any other exit status is an error. Callers must not treat it as "skip".
# NETSPEED_FORCE_BENCH=1 always exits 0.
set -euo pipefail
[[ "${NETSPEED_FORCE_BENCH:-0}" != 1 ]] || exit 0
if [[ -z "${1:-}" ]]; then
  echo "Usage: $0 <reference>" >&2
  exit 2
fi

reference="$(git rev-parse --verify "$1^{commit}")"
# The comparison scripts are deliberately absent: check-benchmarks.py has unit tests, and a
# script-only change would otherwise rebuild and benchmark identical code for about ten minutes.
paths=(src benches Cargo.lock build.rs .cargo rust-toolchain.toml)

# Tracked differences, including uncommitted ones, since the benchmark builds the working tree.
git diff --quiet "$reference" -- "${paths[@]}" || exit 0
# New files that git diff does not see.
[[ -z "$(git ls-files --others --exclude-standard -- "${paths[@]}")" ]] || exit 0

# Cargo.toml is compared by content: package.include and package.exclude only choose what is
# published. A manifest that is missing or does not parse on either side is relevant.
# Python exits 1 on any uncaught error, so "relevant" and "same" use other statuses.
rc=0
python3 - "$reference" <<'PY' || rc=$?
import json
import subprocess
import sys
import tomllib
from pathlib import Path

RELEVANT, SAME = 10, 11


def comparable(raw):
    manifest = tomllib.loads(raw.decode())
    package = manifest.get("package")
    if isinstance(package, dict):
        package.pop("include", None)
        package.pop("exclude", None)
    # Not ==: Python equates 1 and true, but `debug = 1` and `debug = true` differ in Cargo.
    return json.dumps(manifest, sort_keys=True, default=repr)


try:
    old = subprocess.run(
        ["git", "show", f"{sys.argv[1]}:./Cargo.toml"], check=True, capture_output=True
    ).stdout
    same = comparable(old) == comparable(Path("Cargo.toml").read_bytes())
except (subprocess.CalledProcessError, FileNotFoundError, UnicodeDecodeError, tomllib.TOMLDecodeError):
    same = False
sys.exit(SAME if same else RELEVANT)
PY
case "$rc" in
  10) exit 0 ;;
  11) exit 1 ;;
  *)
    echo "Could not compare Cargo.toml with $reference (python3 status $rc; Python 3.11+ is required)." >&2
    exit 2
    ;;
esac

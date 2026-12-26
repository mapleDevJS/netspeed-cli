#!/usr/bin/env bash
# Fail before expensive checks when the local CI prerequisites are unavailable.
set -euo pipefail
for tool in just cargo rustup actionlint shellcheck python3 docker act; do
  if ! command -v "$tool" >/dev/null; then
    echo "Missing $tool; see CONTRIBUTING.md for local CI setup." >&2
    exit 1
  fi
done
python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 11) else "Python 3.11+ is required for the release-script tests (tomllib).")'
cargo deny --version >/dev/null
# Older versions run, but miss most test binaries in newer Cargo build layouts and report
# far too little coverage. 0.9.4 is the oldest version known to work (#302).
llvm_cov_version="$(cargo llvm-cov --version | awk '{print $2}')"
if ! python3 -c 'import sys; sys.exit(tuple(map(int, sys.argv[1].split("-")[0].split("."))) < (0, 9, 4))' "$llvm_cov_version"; then
  echo "cargo-llvm-cov 0.9.4 or newer is required, found $llvm_cov_version: cargo install cargo-llvm-cov --locked" >&2
  exit 1
fi
rustup run 1.86 cargo --version >/dev/null
llvm_root="$(rustup run stable rustc --print sysroot)"
host="$(rustup run stable rustc -vV | sed -n 's/^host: //p')"
if [[ ! -x "$llvm_root/lib/rustlib/$host/bin/llvm-profdata" ]]; then
  echo 'Install coverage tools: rustup component add llvm-tools-preview --toolchain stable' >&2
  exit 1
fi
if ! docker info >/dev/null 2>&1; then
  echo 'Start Docker (for example, colima start) before running just ci-local.' >&2
  exit 1
fi

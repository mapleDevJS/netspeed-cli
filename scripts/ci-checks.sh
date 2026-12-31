#!/usr/bin/env bash
# Shared checks for local execution and GitHub Actions. Never publishes.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# Also support direct invocation from hooks without leaking their Git context.
while IFS= read -r git_variable; do
  unset "$git_variable"
done < <(git rev-parse --local-env-vars)
# The outermost invocation owns the timing file and prints the table when it exits.
if [[ -z "${NETSPEED_TIMINGS_FILE:-}" ]]; then
  NETSPEED_TIMINGS_FILE="$(mktemp "${TMPDIR:-/tmp}/netspeed-timings.XXXXXX")"
  export NETSPEED_TIMINGS_FILE
  trap 'bash scripts/stage-timer.sh report; rm -f "$NETSPEED_TIMINGS_FILE"' EXIT
fi
# Time one leaf command. Aggregates (qa, full, quality) are not wrapped, so nothing double counts.
t() { bash scripts/stage-timer.sh run "$@"; }
# Stop a multi-stage gate before its first stage when the disk is too full to finish it (#347).
# Only reports, never deletes. Usage: require_disk_space <GiB needed>
# CONTRIBUTING.md records the measurements and the margin behind the callers' numbers.
require_disk_space() {
  local needed="${NETSPEED_MIN_FREE_GIB:-$1}" dir free
  if [[ ! "$needed" =~ ^[0-9]{1,9}$ ]]; then
    echo "NETSPEED_MIN_FREE_GIB must be a whole number of GiB, found '$needed'." >&2
    exit 2
  fi
  needed=$((10#$needed))
  # `full` runs `qa`, which must not check again.
  [[ -z "${NETSPEED_DISK_CHECKED:-}" ]] || return 0
  export NETSPEED_DISK_CHECKED=1
  # Cargo knows a target directory set in its configuration files. It may not exist yet.
  dir="$(cargo metadata --no-deps --format-version 1 2>/dev/null |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])' 2>/dev/null)" ||
    dir="${CARGO_TARGET_DIR:-target}"
  while [[ ! -e "$dir" ]]; do dir="$(dirname -- "$dir")"; done
  # Matches "size used free percentage", because the names around them can contain spaces.
  # Some mounts report no size at all: their zero free space means nothing.
  free="$(df -Pk -- "$dir" 2>/dev/null | sed -nE '2s/.* [1-9][0-9]* +[0-9]+ +([0-9]+) +[0-9]+% .*/\1/p')" || true
  if [[ ! "$free" =~ ^[0-9]+$ ]]; then
    echo "warning: could not read the free disk space for '$dir'; continuing without the check ($needed GiB needed)." >&2
    return 0
  fi
  if ((free < needed * 1024 * 1024)); then
    local tenths=$((free * 10 / 1048576)) # Rounds down, so it never shows the space needed.
    {
      echo "Not enough disk space: $((tenths / 10)).$((tenths % 10)) GiB available, $needed GiB needed."
      echo "To free some, run 'cargo clean' (deletes the whole Cargo target directory, even if other projects share it) or delete the target directories of old worktrees."
      echo "If the estimate is wrong for you, set NETSPEED_MIN_FREE_GIB to another number of GiB (0 never stops the gate)."
    } >&2
    exit 1
  fi
}
package_args=(--locked)
# Local gates include the working tree; CI packaging retains its clean-tree check.
if [[ "${NETSPEED_ALLOW_DIRTY:-0}" == 1 ]]; then
  package_args+=(--allow-dirty)
fi
# Packaging compiles an unpacked copy of the crate. In the shared target directory, Cargo would
# then track that copy instead of src/ and stop rebuilding after edits (#315).
package_target_dir="${CARGO_TARGET_DIR:-target}/package-check"
case "${1:-qa}" in
  test)
    # NETSPEED_NO_FAIL_FAST=1 runs every test binary of both crates and then fails, so one hosted
    # run shows every failure (#367).
    fail_fast_args=()
    if [[ "${NETSPEED_NO_FAIL_FAST:-0}" == 1 ]]; then
      fail_fast_args=(--no-fail-fast)
    fi
    status=0
    t test bash scripts/with-test-home.sh cargo test --locked --verbose \
      ${fail_fast_args[@]+"${fail_fast_args[@]}"} || status=$?
    [[ "$status" == 0 || ${#fail_fast_args[@]} -gt 0 ]] || exit "$status"
    t test-probe bash scripts/with-test-home.sh cargo test --locked -p netspeed-probe --verbose \
      ${fail_fast_args[@]+"${fail_fast_args[@]}"} || status=$?
    exit "$status"
    ;;
  socket)
    t socket-lib bash scripts/with-test-home.sh cargo test --locked --lib socket_regression -- --ignored
    t socket-integration bash scripts/with-test-home.sh cargo test --locked --test mock_network_test --test integration_upload_fetch_test --test e2e_test --test probe_client_test -- --ignored --nocapture
    t socket-probe bash scripts/with-test-home.sh cargo test --locked -p netspeed-probe -- --ignored --nocapture
    ;;
  lint)
    t fmt cargo fmt --all -- --check
    t clippy cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    ;;
  quality)
    bash scripts/ci-checks.sh lint
    RUSTDOCFLAGS="-D warnings" t doc cargo doc --locked --no-deps --workspace
    CARGO_TARGET_DIR="$package_target_dir" t package cargo package "${package_args[@]}"
    CARGO_TARGET_DIR="$package_target_dir" t package-probe cargo package -p netspeed-probe "${package_args[@]}"
    t generated-docs bash scripts/check-generated-docs.sh
    t readme-check python3 scripts/check_readme.py
    t script-tests python3 -m unittest discover -s scripts -p 'test_*.py'
    t deny cargo deny check
    ;;
  workflows)
    t actionlint actionlint
    t shellcheck shellcheck scripts/*.sh benchmarks/*.sh
    ;;
  msrv)
    RUSTC="$(rustup which --toolchain 1.86 rustc)" t msrv rustup run 1.86 cargo check --locked
    ;;
  build) t build cargo build --locked --release ;;
  coverage)
    # Cargo can find Homebrew rustc on PATH even when invoked through rustup.
    # Bind the compiler and LLVM tools to the same toolchain/profile format.
    RUSTC="$(rustup which --toolchain stable rustc)"
    RUSTDOC="$(rustup which --toolchain stable rustdoc)"
    export RUSTC RUSTDOC
    t coverage-clean rustup run stable cargo llvm-cov clean --workspace
    t coverage-suite rustup run stable cargo llvm-cov --locked --all-features --no-report
    t coverage-socket-lib rustup run stable cargo llvm-cov --locked --all-features --no-report --lib -- socket_regression --ignored
    t coverage-socket-integration rustup run stable cargo llvm-cov --locked --all-features --no-report --test mock_network_test --test integration_upload_fetch_test --test e2e_test -- --ignored
    t coverage-report rustup run stable cargo llvm-cov report --lcov --output-path lcov.info --fail-under-lines=83
    ;;
  qa)
    require_disk_space 6
    for check in workflows quality test socket build msrv; do
      bash scripts/ci-checks.sh "$check"
    done
    t doctest cargo test --locked --doc
    ;;
  publish) CARGO_TARGET_DIR="$package_target_dir" t publish cargo publish --dry-run "${package_args[@]}" ;;
  full)
    require_disk_space 10
    bash scripts/ci-checks.sh qa
    bash scripts/ci-checks.sh publish
    bash scripts/ci-checks.sh coverage
    t bench-compare bash scripts/bench-compare.sh
    ;;
  *) echo "Usage: $0 {qa|full|test|socket|lint|quality|workflows|msrv|build|coverage|publish}" >&2; exit 2 ;;
esac

#!/usr/bin/env bash
# Remember that `just ci-local` passed on a commit, so the pre-push hook need not repeat it.
# Usage: gate-record.sh run <gate command...>   run the gate and record a pass
#        gate-record.sh check                   exit 0 and name the run when a pass still holds
#        gate-record.sh forget                  drop the record
# The record is in the Git directory of this worktree. It is written only when the working tree was
# clean and everything below was the same before and after the run. It holds only while that stays so:
# the commit, the versions of the tools that decide the result, the benchmark
# reference, and the variables that change how Cargo compiles. Anything that cannot be read means no record, and no skip.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
while IFS= read -r git_variable; do
  unset "$git_variable"
done < <(git rev-parse --local-env-vars)
record="$(git rev-parse --git-dir)/netspeed-ci-local-pass"

# What a pass is a statement about. Fails when the tree has changes or a value cannot be read.
state() {
  local changes
  changes="$(git status --porcelain --untracked-files=normal)" && [[ -z "$changes" ]] || return 1
  git rev-parse HEAD &&
    bash scripts/bench-compare.sh --print-reference &&
    rustc -vV &&
    cargo -V &&
    rustup run stable rustc -vV 2>/dev/null &&
    rustup run 1.86 rustc -vV 2>/dev/null &&
    cargo llvm-cov --version &&
    cargo deny --version &&
    actionlint --version &&
    shellcheck --version &&
    just --version &&
    python3 --version &&
    { env | grep -E '^(RUSTC|RUSTDOC|RUSTFLAGS|RUSTDOCFLAGS|CARGO_ENCODED_|CARGO_BUILD_|CARGO_PROFILE_|CARGO_TARGET_)[A-Z0-9_]*=' |
      LC_ALL=C sort || true; }
}

forget() { rm -f "$record" 2>/dev/null || true; }

case "${1:-}" in
  run)
    shift
    # A run that fails or is interrupted must not leave an earlier pass behind.
    forget
    before="$(state)" || before=''
    "$@"
    if [[ -n "$before" ]] && after="$(state)" && [[ "$after" == "$before" ]] &&
      printf 'passed %s\n%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$after" >"$record.$$" &&
      mv -f "$record.$$" "$record"; then
      echo "Recorded this pass: pushing this commit from this worktree skips the pre-push gate."
    else
      rm -f "$record.$$" 2>/dev/null || true
      echo "Pass not recorded (uncommitted changes, or something changed during the run): the pre-push gate will run." >&2
    fi
    ;;
  forget) forget ;;
  check)
    [[ -f "$record" && -r "$record" ]] || exit 1
    recorded="$(tail -n +2 "$record")"
    current="$(state)" && [[ "$recorded" == "$current" ]] || exit 1
    read -r word passed_at <"$record" && [[ "$word" == passed ]] || exit 1
    echo "just ci-local passed on $(git rev-parse HEAD) at $passed_at"
    ;;
  *)
    echo "Usage: $0 {run <command...>|check|forget}" >&2
    exit 2
    ;;
esac

#!/usr/bin/env bash
# Classify what a push changed so the pre-push hook can pick a gate.
# Usage: push-scope.sh [--explain] [remote_sha]
# Prints one of:
#   empty  the candidate tree equals the base tree, so there is nothing new to validate
#   docs     only allowlisted documentation files changed
#   tooling  only documentation plus release/security tooling that the full gate would merely
#            lint and unit-test (see the allowlist below) changed
#   fast     a code or config change that leaves the gate itself alone: the hook runs the native
#            `just qa` gate (about a minute and a half) and leaves coverage, the publish dry run
#            and the benchmark comparison to `just ci-local` before merge
#   full     changed files that define the gate itself (see gate_re), or anything that cannot be
#            classified: the hook runs `just ci-local`
# With --explain the output is "<scope><TAB><short reason>" instead. Without it the
# output stays one bare word, because older installed hooks parse exactly that.
# The base is the remote tip when the branch exists, else the merge-base with origin/develop. When
# that is an ancestor of the merge-base with origin/main, the branch was cut from main and the later
# one, closer to HEAD, is the base: develop lacks the release squash commit, so its merge-base is the
# previous release. Ancestry, not a commit count, keeps develop as the base when main is merged into
# it. bench-compare.sh follows the same rule, with the exceptions in its header.
# NETSPEED_FULL_GATE=1 always prints full.
# README.md is not on the docs allowlist: scripts/check_readme.py checks it against --help,
# which the fast gate (`just qa`) runs as readme-check.
set -euo pipefail
explain=false
if [[ "${1:-}" == --explain ]]; then
  explain=true
  shift
fi
remote_sha="${1:-}"

emit() {
  if [[ "$explain" == true ]]; then
    printf '%s\t%s\n' "$1" "$2"
  else
    echo "$1"
  fi
  exit 0
}

[[ "${NETSPEED_FULL_GATE:-0}" != 1 ]] || emit full 'NETSPEED_FULL_GATE=1 forces the full gate'

if [[ -n "$remote_sha" && ! "$remote_sha" =~ ^0+$ ]] && git cat-file -e "$remote_sha^{commit}" 2>/dev/null; then
  base="$remote_sha"
else
  base="$(git merge-base HEAD refs/remotes/origin/develop 2>/dev/null || true)"
  main_base="$(git merge-base HEAD refs/remotes/origin/main 2>/dev/null || true)"
  if [[ -z "$base" ]] || { [[ -n "$main_base" ]] && git merge-base --is-ancestor "$base" "$main_base"; }; then
    base="$main_base"
  fi
fi
[[ -n "$base" ]] || emit full 'no push base (no remote tip, origin/develop or origin/main), so nothing can be skipped'

if git diff --quiet "$base" HEAD; then
  emit empty 'candidate tree equals the push base'
fi
changed="$(git diff --name-only "$base" HEAD)" || emit full 'could not list the changed files'
[[ -n "$changed" ]] || emit full 'could not list the changed files'
docs_re='^(docs/[^/]+\.md|CONTRIBUTING\.md|GLOSSARY\.md|SECURITY\.md|CHANGELOG\.md)$'
# Files the full gate cannot exercise beyond actionlint, shellcheck and the script unit
# tests. ci.yml, tests.yml, ci-checks.sh, pre-push.sh, the Justfile and README.md are
# deliberately absent: they change what the gate itself does.
tooling_re='^(\.github/workflows/(security-scorecard|security-audit|codeql|release|release-readiness)\.yml'
tooling_re+='|\.github/(dependabot\.yml|PULL_REQUEST_TEMPLATE\.md|ISSUE_TEMPLATE/[^/]+)'
tooling_re+='|scripts/(act-local\.sh|install-actionlint\.sh|prepare-release\.py|validate-release\.py|verify-release-validation\.py|release\.sh'
tooling_re+='|release-checks\.sh|render-homebrew-formula\.sh|check-release-sync\.sh|check_doc_links\.py|test_[a-z_]+\.py))$'

if ! grep -qvE "$docs_re" <<<"$changed"; then
  emit docs 'only allowlisted documentation changed'
elif ! grep -qvE "$docs_re|$tooling_re" <<<"$changed"; then
  emit tooling 'only documentation and allowlisted release/security tooling changed'
fi

# Files that change what the local gate does, or which of its stages run hosted, are validated by the
# full gate itself, because the fast gate would not exercise all of them.
gate_re='^(\.github/workflows/(ci|tests)\.yml|Justfile|rust-toolchain\.toml|deny\.toml'
gate_re+='|scripts/(ci-checks|pre-push|push-scope|stage-timer|with-test-home|check-local-ci-tools|gate-record|bench-compare|bench-relevant|install-hooks)\.sh)$'
gate_files="$(grep -E "$gate_re" <<<"$changed" || true)"
if [[ -n "$gate_files" ]]; then
  shown="$(head -n 3 <<<"$gate_files" | paste -sd ',' - | sed 's/,/, /g')"
  extra=$(( $(wc -l <<<"$gate_files") - 3 ))
  [[ "$extra" -le 0 ]] || shown+=" (+$extra more)"
  emit full "changed files that define the gate itself: $shown"
fi
outside="$(grep -vE "$docs_re|$tooling_re" <<<"$changed")"
shown="$(head -n 3 <<<"$outside" | paste -sd ',' - | sed 's/,/, /g')"
extra=$(( $(wc -l <<<"$outside") - 3 ))
[[ "$extra" -le 0 ]] || shown+=" (+$extra more)"
emit fast "changed files outside the docs and tooling allowlists: $shown"

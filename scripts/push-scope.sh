#!/usr/bin/env bash
# Classify what a push changed so the pre-push hook can pick a gate.
# Usage: push-scope.sh [--explain] [remote_sha]
# Prints one of:
#   empty  the candidate tree equals the base tree, so there is nothing new to validate
#   docs     only allowlisted documentation files changed
#   tooling  only documentation plus release/security tooling that the full gate would merely
#            lint and unit-test (see the allowlist below) changed
#   full     anything else, or anything that cannot be classified
# With --explain the output is "<scope><TAB><short reason>" instead. Without it the
# output stays one bare word, because older installed hooks parse exactly that.
# The base is the remote tip when the branch exists, else the merge-base with
# origin/develop (then origin/main). NETSPEED_FULL_GATE=1 always prints full.
# README.md is not on the docs allowlist: scripts/check_readme.py checks it against --help.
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
  base="$(git merge-base HEAD origin/develop 2>/dev/null || git merge-base HEAD origin/main 2>/dev/null || true)"
fi
[[ -n "$base" ]] || emit full 'no push base (no remote tip, origin/develop or origin/main), so nothing can be skipped'

if git diff --quiet "$base" HEAD; then
  emit empty 'candidate tree equals the push base'
fi
changed="$(git diff --name-only "$base" HEAD)" || emit full 'could not list the changed files'
[[ -n "$changed" ]] || emit full 'could not list the changed files'
docs_re='^(docs/[^/]+\.md|CONTRIBUTING\.md|SECURITY\.md|CHANGELOG\.md)$'
# Files the full gate cannot exercise beyond actionlint, shellcheck and the script unit
# tests. ci.yml, ci-checks.sh, pre-push.sh, act-local.sh, the Justfile and README.md are
# deliberately absent: they change what the gate itself does.
tooling_re='^(\.github/workflows/(security-scorecard|security-audit|codeql|release|release-readiness)\.yml'
tooling_re+='|\.github/(dependabot\.yml|PULL_REQUEST_TEMPLATE\.md|ISSUE_TEMPLATE/[^/]+)'
tooling_re+='|scripts/(prepare-release\.py|validate-release\.py|verify-release-validation\.py|release\.sh'
tooling_re+='|release-checks\.sh|render-homebrew-formula\.sh|check-release-sync\.sh|check_doc_links\.py|test_[a-z_]+\.py))$'

if ! grep -qvE "$docs_re" <<<"$changed"; then
  emit docs 'only allowlisted documentation changed'
elif ! grep -qvE "$docs_re|$tooling_re" <<<"$changed"; then
  emit tooling 'only documentation and allowlisted release/security tooling changed'
fi

# Name the files that forced the full gate (first few), and why README is special.
outside="$(grep -vE "$docs_re|$tooling_re" <<<"$changed")"
shown="$(head -n 3 <<<"$outside" | paste -sd ',' - | sed 's/,/, /g')"
extra=$(( $(wc -l <<<"$outside") - 3 ))
[[ "$extra" -le 0 ]] || shown+=" (+$extra more)"
reason="changed files outside the docs and tooling allowlists: $shown"
if grep -qx 'README.md' <<<"$outside"; then
  reason+='; README.md is checked against the built CLI, so it always takes the full gate'
fi
emit full "$reason"

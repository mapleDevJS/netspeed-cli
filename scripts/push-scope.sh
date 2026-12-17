#!/usr/bin/env bash
# Classify what a push changed so the pre-push hook can pick a gate.
# Usage: push-scope.sh [remote_sha]
# Prints one of:
#   empty  the candidate tree equals the base tree, so there is nothing new to validate
#   docs     only allowlisted documentation files changed
#   tooling  only documentation plus release/security tooling that the full gate would merely
#            lint and unit-test (see the allowlist below) changed
#   full     anything else, or anything that cannot be classified
# The base is the remote tip when the branch exists, else the merge-base with
# origin/develop (then origin/main). NETSPEED_FULL_GATE=1 always prints full.
# README.md is not on the docs allowlist: scripts/check_readme.py checks it against --help.
set -euo pipefail
remote_sha="${1:-}"

full() {
  echo full
  exit 0
}

[[ "${NETSPEED_FULL_GATE:-0}" != 1 ]] || full

if [[ -n "$remote_sha" && ! "$remote_sha" =~ ^0+$ ]] && git cat-file -e "$remote_sha^{commit}" 2>/dev/null; then
  base="$remote_sha"
else
  base="$(git merge-base HEAD origin/develop 2>/dev/null || git merge-base HEAD origin/main 2>/dev/null || true)"
fi
[[ -n "$base" ]] || full

if git diff --quiet "$base" HEAD; then
  echo empty
  exit 0
fi
changed="$(git diff --name-only "$base" HEAD)" || full
[[ -n "$changed" ]] || full
docs_re='^(docs/[^/]+\.md|CONTRIBUTING\.md|SECURITY\.md|CHANGELOG\.md)$'
# Files the full gate cannot exercise beyond actionlint, shellcheck and the script unit
# tests. ci.yml, ci-checks.sh, pre-push.sh, act-local.sh, the Justfile and README.md are
# deliberately absent: they change what the gate itself does.
tooling_re='^(\.github/workflows/(security-scorecard|security-audit|codeql|release|release-readiness)\.yml'
tooling_re+='|\.github/(dependabot\.yml|PULL_REQUEST_TEMPLATE\.md|ISSUE_TEMPLATE/[^/]+)'
tooling_re+='|scripts/(prepare-release\.py|validate-release\.py|verify-release-validation\.py|release\.sh'
tooling_re+='|release-checks\.sh|render-homebrew-formula\.sh|check-release-sync\.sh|check_doc_links\.py|test_[a-z_]+\.py))$'

if ! grep -qvE "$docs_re" <<<"$changed"; then
  echo docs
elif ! grep -qvE "$docs_re|$tooling_re" <<<"$changed"; then
  echo tooling
else
  full
fi

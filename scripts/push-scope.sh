#!/usr/bin/env bash
# Classify what a push changed so the pre-push hook can pick a gate.
# Usage: push-scope.sh [remote_sha]
# Prints one of:
#   empty  the candidate tree equals the base tree, so there is nothing new to validate
#   docs   only allowlisted documentation files changed
#   full   anything else, or anything that cannot be classified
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
if grep -qvE '^(docs/[^/]+\.md|CONTRIBUTING\.md|SECURITY\.md|CHANGELOG\.md)$' <<<"$changed"; then
  full
fi
echo docs

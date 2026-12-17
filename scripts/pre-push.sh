#!/usr/bin/env bash
# Installed by `just install-hooks`. Validate the committed candidate before push.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# Git exports repository paths to hooks. Fixtures must discover their own repos.
while IFS= read -r git_variable; do
  unset "$git_variable"
done < <(git rev-parse --local-env-vars)
candidate_sha="$(git rev-parse HEAD)"
has_updates=false
remote_base_sha=''
while read -r _local_ref local_sha _remote_ref remote_sha; do
  [[ "$local_sha" =~ ^0+$ ]] && continue
  if [[ "$(git rev-parse "$local_sha^{commit}")" != "$candidate_sha" ]]; then
    echo 'Push only the checked-out commit; switch branches before pushing another candidate.' >&2
    exit 1
  fi
  has_updates=true
  remote_base_sha="$remote_sha"
done
[[ "$has_updates" == false ]] && exit 0
if [[ -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo 'Commit or stash changes before pushing: local CI must check the committed candidate.' >&2
  exit 1
fi
# Docs-only pushes cannot change the build, so they skip the 10+ minute full gate.
# The files must all be on the allowlist below; README.md is excluded on purpose
# because scripts/check_readme.py checks it against the built --help.
# Set NETSPEED_FULL_GATE=1 to force the full gate.
docs_only_push() {
  [[ "${NETSPEED_FULL_GATE:-0}" != 1 ]] || return 1
  local base changed
  if [[ ! "$remote_base_sha" =~ ^0*$ ]] && git cat-file -e "$remote_base_sha^{commit}" 2>/dev/null; then
    base="$remote_base_sha"
  else
    base="$(git merge-base HEAD origin/develop 2>/dev/null || git merge-base HEAD origin/main 2>/dev/null || true)"
  fi
  [[ -n "$base" ]] || return 1
  changed="$(git diff --name-only "$base" HEAD)"
  [[ -n "$changed" ]] || return 1
  ! grep -qvE '^(docs/[^/]+\.md|CONTRIBUTING\.md|SECURITY\.md|CHANGELOG\.md)$' <<<"$changed"
}
if docs_only_push; then
  echo 'Docs-only push: running the light docs gate. NETSPEED_FULL_GATE=1 forces just ci-local.'
  just docs-check
else
  just ci-local
fi
if [[ "$(git rev-parse HEAD)" != "$candidate_sha" || -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo 'Candidate changed during local CI; rerun the push.' >&2
  exit 1
fi

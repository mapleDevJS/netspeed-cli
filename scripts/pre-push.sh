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
# Pick the gate from what the push changed (see scripts/push-scope.sh). An empty diff
# has nothing new to validate; docs-only and tooling-only pushes cannot change the build;
# everything else, and anything unclassifiable, runs the full gate. NETSPEED_FULL_GATE=1 forces the full gate.
# The installed hook is a copy, so a candidate cut before push-scope.sh existed (or a
# classifier failure) falls back to the full gate instead of blocking the push.
scope=full
if [[ -f scripts/push-scope.sh ]]; then
  scope="$(bash scripts/push-scope.sh "$remote_base_sha")" || scope=full
fi
case "$scope" in
  empty)
    echo 'No tree change against the push base: nothing new to validate. NETSPEED_FULL_GATE=1 forces just ci-local.'
    ;;
  docs)
    echo 'Docs-only push: running the light docs gate. NETSPEED_FULL_GATE=1 forces just ci-local.'
    just docs-check
    ;;
  tooling)
    echo 'Tooling-only push: running lint, script tests and link check. NETSPEED_FULL_GATE=1 forces just ci-local.'
    just tooling-check
    ;;
  *)
    just ci-local
    ;;
esac
if [[ "$(git rev-parse HEAD)" != "$candidate_sha" || -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo 'Candidate changed during local CI; rerun the push.' >&2
  exit 1
fi

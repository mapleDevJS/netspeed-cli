#!/usr/bin/env bash
# Installed by `just install-hooks`. Validate the committed candidate before push.
set -euo pipefail
installed_hook="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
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
# other changes run the native fast gate (`just qa`); changes to the gate itself, and anything
# unclassifiable, run the full gate. NETSPEED_FULL_GATE=1 forces the full gate. The full gate
# (coverage, publish dry run, benchmark) is otherwise on demand and before merging.
# A pass that `just ci-local` recorded for this commit replaces any of these gates, see below.
# The installed hook is a copy, so a candidate cut before push-scope.sh existed (or a
# classifier failure) falls back to the full gate instead of blocking the push.
# An installed copy cannot know it is old, but the current one can notice when it differs
# from the tracked scripts/pre-push.sh. It only warns: it never runs or replaces a hook.
if [[ -f scripts/pre-push.sh ]] && ! cmp -s "$installed_hook" scripts/pre-push.sh; then
  echo 'pre-push: WARNING the installed hook differs from scripts/pre-push.sh in this checkout.' >&2
  echo "          Run 'just hooks-status' to see why, then 'just install-hooks' from a trusted checkout." >&2
fi
scope=full
if [[ "${NETSPEED_FULL_GATE:-0}" == 1 ]]; then
  reason='NETSPEED_FULL_GATE=1 forces the full gate'
elif [[ ! -f scripts/push-scope.sh ]]; then
  reason='scripts/push-scope.sh is missing from this candidate, so the push cannot be classified'
elif classified="$(bash scripts/push-scope.sh --explain "$remote_base_sha")" && [[ "$classified" == *$'\t'* ]]; then
  scope="${classified%%$'\t'*}"
  reason="${classified#*$'\t'}"
else
  scope=full
  reason='scripts/push-scope.sh failed or does not support --explain, so the push cannot be classified'
fi
echo "pre-push: scope=$scope ($reason)"
# `just ci-local` records a pass on a clean commit (scripts/gate-record.sh). Its stages cover those of
# every route except the relative-link check of the docs and tooling gates, which still runs.
action="$scope"
if [[ "${NETSPEED_FULL_GATE:-0}" != 1 && "${NETSPEED_FORCE_BENCH:-0}" != 1 && "$scope" != empty &&
  -f scripts/gate-record.sh ]] &&
  passed="$(bash scripts/gate-record.sh check)"; then
  echo "pre-push: skipping the gate: $passed. NETSPEED_FULL_GATE=1 runs it again."
  case "$scope" in
    docs | tooling) action=links ;;
    *) action=passed ;;
  esac
fi
case "$action" in
  passed) ;;
  links)
    echo 'just ci-local does not check relative documentation links: checking them now.'
    just doc-links
    ;;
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
  fast)
    echo 'Code push: running the native fast gate (just qa). Coverage, publish dry run and benchmark: just ci-local (NETSPEED_FULL_GATE=1 forces it).'
    just qa
    ;;
  *)
    just ci-local
    ;;
esac
if [[ "$(git rev-parse HEAD)" != "$candidate_sha" || -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo 'Candidate changed during local CI; rerun the push.' >&2
  exit 1
fi

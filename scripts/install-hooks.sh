#!/usr/bin/env bash
# Install, or with --check inspect, the Git hooks this repository tracks under scripts/.
# Usage: install-hooks.sh [--check]
#   (default)  install missing hooks and upgrade known older copies; refuse to touch a
#              hook it does not recognise. Re-running it changes nothing.
#   --check    read-only: report each hook as current, missing, stale or custom and exit 1
#              unless every one is current. Works with hooks old enough to predate any warning.
# A hook is "stale" when the installed file is byte-for-byte an earlier committed version
# of its tracked source; anything else that differs is "custom" and is never overwritten
# unless NETSPEED_HOOKS_FORCE=1, which first moves it aside to <hook>.custom-<timestamp>.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

mode=install
case "${1:-}" in
  '') ;;
  --check) mode=check ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

hooks_dir=.githooks
# hook name:tracked source
managed=(
  'pre-push:scripts/pre-push.sh'
  'pre-commit:scripts/check-commit-identity.sh'
  'pre-merge-commit:scripts/check-commit-identity.sh'
  'commit-msg:scripts/check-commit-message.sh'
)

# Prints missing | current | unexecutable | stale | custom for one installed hook.
hook_state() {
  local dest="$hooks_dir/$1" src="$2" installed_hash commit
  [[ -f "$dest" ]] || { echo missing; return; }
  if cmp -s "$src" "$dest"; then
    [[ -x "$dest" ]] && echo current || echo unexecutable
    return
  fi
  installed_hash="$(git hash-object "$dest")"
  while IFS= read -r commit; do
    if [[ "$(git rev-parse -q --verify "$commit:$src" 2>/dev/null || true)" == "$installed_hash" ]]; then
      echo stale
      return
    fi
  done < <(git log --format=%H -- "$src")
  echo custom
}

hooks_path="$(git config --get core.hooksPath || true)"
hooks_path_foreign=false
[[ -z "$hooks_path" || "$hooks_path" == "$hooks_dir" ]] || hooks_path_foreign=true

problems=0
blocked=0
states=()
for entry in "${managed[@]}"; do
  name="${entry%%:*}"
  src="${entry#*:}"
  [[ -f "$src" ]] || { echo "hooks: tracked source $src is missing; run this from a complete checkout." >&2; exit 1; }
  state="$(hook_state "$name" "$src")"
  states+=("$state")
  [[ "$state" == current ]] || problems=$((problems + 1))
  [[ "$state" != custom ]] || blocked=$((blocked + 1))
done
[[ "$hooks_path_foreign" == false ]] || blocked=$((blocked + 1))

describe() {
  case "$1" in
    current) echo 'current' ;;
    missing) echo 'MISSING' ;;
    unexecutable) echo 'STALE (matches the tracked file but is not executable)' ;;
    stale) echo 'STALE (an older tracked version)' ;;
    custom) echo 'CUSTOM (not a version this repository ever tracked)' ;;
  esac
}

report() {
  local i=0 entry
  for entry in "${managed[@]}"; do
    printf 'hooks: %-17s %s\n' "${entry%%:*}" "$(describe "${states[$i]}")"
    i=$((i + 1))
  done
  if [[ "$hooks_path_foreign" == true ]]; then
    echo "hooks: core.hooksPath is '$hooks_path', not '$hooks_dir': Git will not run the hooks above"
  elif [[ -z "$hooks_path" ]]; then
    echo "hooks: core.hooksPath is unset: Git will not run the hooks above"
  fi
}

custom_help() {
  cat >&2 <<HELP
hooks: refusing to overwrite a hook or hooks path this script does not recognise.
       Inspect it, then either merge its checks into the tracked scripts or re-run with
       NETSPEED_HOOKS_FORCE=1 just install-hooks
       to move each custom hook aside (<hook>.custom-<timestamp>) and install the tracked one.
HELP
}

if [[ "$mode" == check ]]; then
  report
  if [[ "$problems" -eq 0 && "$hooks_path" == "$hooks_dir" ]]; then
    echo 'hooks: all installed hooks match the tracked scripts.'
    exit 0
  fi
  if [[ "$blocked" -gt 0 ]]; then
    echo "hooks: fix: review the custom hook or hooks path, then see 'just install-hooks' for how to replace it safely."
  else
    echo "hooks: fix: run 'just install-hooks' from a trusted checkout."
  fi
  exit 1
fi

if [[ "$blocked" -gt 0 && "${NETSPEED_HOOKS_FORCE:-0}" != 1 ]]; then
  report >&2
  custom_help
  exit 1
fi

mkdir -p "$hooks_dir"
i=0
for entry in "${managed[@]}"; do
  name="${entry%%:*}"
  src="${entry#*:}"
  dest="$hooks_dir/$name"
  state="${states[$i]}"
  i=$((i + 1))
  case "$state" in
    current)
      echo "hooks: $name unchanged"
      continue
      ;;
    custom)
      backup="$dest.custom-$(date +%Y%m%d%H%M%S)"
      mv "$dest" "$backup"
      echo "hooks: $name: moved custom hook to $backup"
      ;;
  esac
  cp "$src" "$dest"
  chmod +x "$dest"
  case "$state" in
    missing) echo "hooks: $name installed" ;;
    *) echo "hooks: $name upgraded to the tracked version" ;;
  esac
done
if [[ "$hooks_path" != "$hooks_dir" ]]; then
  [[ -z "$hooks_path" ]] || echo "hooks: core.hooksPath was '$hooks_path'; set it to '$hooks_dir'"
  git config core.hooksPath "$hooks_dir"
fi
echo 'Hooks installed: pre-push needs a clean candidate and picks its gate from what changed; pre-commit and pre-merge-commit reject .invalid identities; commit-msg rejects AI co-author trailers.'

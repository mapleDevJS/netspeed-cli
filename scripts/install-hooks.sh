#!/usr/bin/env bash
# Install, or with --check inspect, the Git hooks this repository tracks under scripts/.
# Usage: install-hooks.sh [--check]
#   (default)  install missing hooks and upgrade known older copies; refuse to touch a
#              hook it does not recognise. Re-running it changes nothing.
#   --check    read-only: report each hook as current, missing, stale or custom and exit 1
#              unless every one is current or newer. Works with hooks old enough to predate any warning.
# A hook is "stale" when the installed file is byte-for-byte an earlier committed version
# of its tracked source; anything else that differs is "custom" and is never overwritten
# unless NETSPEED_HOOKS_FORCE=1, which first moves it aside to <hook>.custom-<timestamp>.
# It is "newer" when develop or main has it as a later version than this checkout, as in a
# worktree on an older branch; it is left alone. A version that only another branch has is
# reported and replaced, because nothing says that branch was reviewed.
# Hooks live in the main checkout, and core.hooksPath holds their full path: Git resolves a
# relative path in each linked worktree separately, where the untracked folder does not exist.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

mode=install
case "${1:-}" in
  '') ;;
  --check) mode=check ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac

common_dir="$(cd "$(git rev-parse --git-common-dir)" && pwd -P)"
if [[ "$(basename "$common_dir")" == .git ]]; then
  hooks_dir="$(dirname "$common_dir")/.githooks"
else
  # A bare repository or submodule: keep the hooks where no worktree removal can delete them.
  hooks_dir="$common_dir/.githooks"
fi
# hook name:tracked source
managed=(
  'pre-push:scripts/pre-push.sh'
  'pre-commit:scripts/check-commit-identity.sh'
  'pre-merge-commit:scripts/check-commit-identity.sh'
  'commit-msg:scripts/check-commit-message.sh'
)

merged_refs=()
for ref in refs/heads/develop refs/heads/main refs/remotes/origin/develop refs/remotes/origin/main; do
  if git rev-parse -q --verify "$ref^{commit}" >/dev/null; then merged_refs+=("$ref"); fi
done

# Prints each commit reachable from the given revisions that changed $2 to the blob $1.
commits_with() {
  local blob="$1" src="$2" commit
  shift 2
  while IFS= read -r commit; do
    if [[ "$(git rev-parse -q --verify "$commit:$src" 2>/dev/null || true)" == "$blob" ]]; then
      echo "$commit"
    fi
  done < <(git log --format=%H "$@" -- "$src")
}

# Prints missing | current | unexecutable | stale | newer | unmerged | custom for one installed hook.
hook_state() {
  local dest="$hooks_dir/$1" src="$2" blob commit checkout_commit state=custom
  [[ -f "$dest" ]] || { echo missing; return; }
  if cmp -s "$src" "$dest"; then
    state=current
  else
    blob="$(git hash-object "$dest")"
    if [[ -n "$(commits_with "$blob" "$src" HEAD)" ]]; then
      state=stale
    elif [[ -n "$(commits_with "$blob" "$src" --all)" ]]; then
      state=unmerged
      checkout_commit="$(git log -1 --format=%H -- "$src")"
      if [[ -n "$checkout_commit" && "${#merged_refs[@]}" -gt 0 ]]; then
        while IFS= read -r commit; do
          if git merge-base --is-ancestor "$checkout_commit" "$commit"; then state=newer; fi
        done < <(commits_with "$blob" "$src" "${merged_refs[@]}")
      fi
    fi
  fi
  # Git silently skips a hook that is not executable.
  if [[ ("$state" == current || "$state" == newer) && ! -x "$dest" ]]; then state=unexecutable; fi
  echo "$state"
}

hooks_path="$(git config --get core.hooksPath || true)"
case "$hooks_path" in
  "$hooks_dir") path_state=current ;;
  '') path_state='unset' ;;
  .githooks) path_state=relative ;;
  # Left behind by moving the checkout; Git silently runs nothing.
  */.githooks) if [[ -e "$hooks_path" ]]; then path_state=foreign; else path_state=gone; fi ;;
  *) path_state=foreign ;;
esac
# The same folder under another spelling, such as through a symlink.
if [[ "$hooks_path" == /* && "$hooks_path" -ef "$hooks_dir" ]]; then path_state=current; fi

problems=0
blocked=0
states=()
for entry in "${managed[@]}"; do
  name="${entry%%:*}"
  src="${entry#*:}"
  [[ -f "$src" ]] || { echo "hooks: tracked source $src is missing; run this from a complete checkout." >&2; exit 1; }
  state="$(hook_state "$name" "$src")"
  states+=("$state")
  [[ "$state" == current || "$state" == newer ]] || problems=$((problems + 1))
  [[ "$state" != custom ]] || blocked=$((blocked + 1))
done
[[ "$path_state" != foreign ]] || blocked=$((blocked + 1))

describe() {
  case "$1" in
    current) echo 'current' ;;
    missing) echo 'MISSING' ;;
    unexecutable) echo 'STALE (up to date but not executable, so Git skips it)' ;;
    stale) echo 'STALE (an older tracked version)' ;;
    unmerged) echo 'STALE (a version from another branch)' ;;
    newer) echo 'newer than this checkout (a later tracked version)' ;;
    custom) echo 'CUSTOM (not a version this repository ever tracked)' ;;
  esac
}

report() {
  local i=0 entry
  for entry in "${managed[@]}"; do
    printf 'hooks: %-17s %s\n' "${entry%%:*}" "$(describe "${states[$i]}")"
    i=$((i + 1))
  done
  case "$path_state" in
    foreign) echo "hooks: core.hooksPath is '$hooks_path', not '$hooks_dir': Git will not run the hooks above" ;;
    gone) echo "hooks: core.hooksPath is '$hooks_path', which does not exist: Git will not run the hooks above" ;;
    relative) echo "hooks: core.hooksPath is the relative '$hooks_path': linked worktrees run no hooks" ;;
    unset) echo "hooks: core.hooksPath is unset: Git will not run the hooks above" ;;
  esac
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
  if [[ "$problems" -eq 0 && "$path_state" == current ]]; then
    echo 'hooks: all hooks are installed and up to date, in every worktree.'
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
    current | newer)
      echo "hooks: $name unchanged"
      continue
      ;;
    unexecutable)
      chmod +x "$dest"
      echo "hooks: $name made executable"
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
if [[ "$path_state" != current ]]; then
  [[ -z "$hooks_path" ]] || echo "hooks: core.hooksPath was '$hooks_path'; set it to '$hooks_dir'"
  git config core.hooksPath "$hooks_dir"
fi
echo 'Hooks installed: pre-push needs a clean candidate and picks its gate from what changed; pre-commit and pre-merge-commit reject .invalid identities; commit-msg rejects AI co-author trailers.'

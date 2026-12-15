#!/usr/bin/env bash
# Installed as the pre-commit and pre-merge-commit hook by `just install-hooks`.
# Rejects commits whose author or committer email uses the reserved ".invalid"
# TLD (for example the test@example.invalid fixture identity). Those commits
# have no GitHub account, so CLA Assistant can never be satisfied for them.
set -euo pipefail

status=0
for kind in AUTHOR COMMITTER; do
  ident="$(git var "GIT_${kind}_IDENT" 2>/dev/null)" || continue
  email="${ident#*<}"
  email="${email%%>*}"
  case "$(printf '%s' "${email}" | tr '[:upper:]' '[:lower:]')" in
    *.invalid)
      echo "error: refusing to commit: ${kind} email <${email}>: .invalid addresses are test placeholders." >&2
      status=1
      ;;
  esac
done

if [[ "${status}" -ne 0 ]]; then
  echo "Set a real identity: git config user.name 'Your Name' && git config user.email 'you@example.com'" >&2
  echo "(also unset GIT_AUTHOR_*/GIT_COMMITTER_* in this shell if they are exported)." >&2
fi
exit "${status}"

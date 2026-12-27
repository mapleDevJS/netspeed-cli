#!/usr/bin/env bash
# Run a test command with an empty home folder, so it cannot read or change the user's files.
# Fails if the command saved test history there: without this script, that would have gone
# into the developer's real history.
# Usage: with-test-home.sh <command> [args...]
set -euo pipefail
case "$(uname -s)" in
  # Windows does not locate user folders through these variables.
  MINGW* | MSYS* | CYGWIN*) exec "$@" ;;
esac
# Cargo and rustup find their own folders through HOME unless told otherwise.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
test_home="$(mktemp -d "${TMPDIR:-/tmp}/netspeed-test-home.XXXXXX")"
trap 'rm -rf "$test_home"' EXIT
export HOME="$test_home"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME
"$@"
saved="$(find "$test_home" -name 'history.json*')"
if [[ -n "$saved" ]]; then
  echo 'error: a test saved history to the home folder. Give that test its own folder instead:' >&2
  echo "$saved" >&2
  exit 1
fi

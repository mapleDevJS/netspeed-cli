#!/usr/bin/env bash
# Installed as the commit-msg hook by `just install-hooks`.
# Rejects `Co-authored-by:` trailers that name an AI assistant or model (see "AI-assisted
# contributions" in CONTRIBUTING.md). Some tools add them by default. Human co-authors and
# `Assisted-by:` trailers pass. Matching needs a product name or a tool's own address, because
# a bare first name such as "Claude" can be a person.
set -euo pipefail
message_file="${1:?usage: check-commit-message.sh <commit-message-file>}"

names='claude[ -]?(code|ai|opus|sonnet|haiku|fable|[0-9])|codex|copilot|chatgpt|gpt-[0-9]|gemini|cursor (agent|ai)|aider'
addresses='noreply@anthropic\.com|(noreply|codex)@openai\.com|cursoragent@cursor\.com|@aider\.chat'

if found="$(grep -iE "^[[:space:]]*co-authored-by:.*($names|$addresses)" "$message_file")"; then
  echo 'error: refusing to commit: AI assistants are not credited as co-authors here.' >&2
  while IFS= read -r line; do printf '  %s\n' "$line" >&2; done <<<"$found"
  echo 'Remove the trailer, or use Assisted-by:. See "AI-assisted contributions" in CONTRIBUTING.md.' >&2
  exit 1
fi

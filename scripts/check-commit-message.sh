#!/usr/bin/env bash
# Installed as the commit-msg hook by `just install-hooks`.
# Rejects `Co-authored-by:` trailers that name an AI assistant or model (see "AI-assisted
# contributions" in CONTRIBUTING.md). Some tools add them by default. Human co-authors and
# `Assisted-by:` trailers pass. A trailer is rejected when its name holds a whole product name, or
# when its address is one a tool uses. Names and addresses are matched separately, and first names
# such as "Claude" or "Gemini" are not enough, because people have them too.
set -euo pipefail
message_file="${1:?usage: check-commit-message.sh <commit-message-file>}"

trailer='^[[:space:]]*co-authored-by:'
products='claude[ -](code|opus|sonnet|haiku|fable|[0-9][0-9.]*)|codex|copilot|chatgpt|gpt-[0-9][0-9.]*|gemini[ -](cli|code|pro|flash|[0-9][0-9.]*)|cursor agent'
name="$trailer([^<]*[^<[:alnum:]])?($products)([^[:alnum:]]|\$)"
whole_name="${trailer}[[:space:]]*(cursor|aider)[[:space:]]*(<|\$)"
mailboxes='noreply@(anthropic\.com|openai\.com|cursor\.com|cursor\.sh|aider\.chat)|codex@openai\.com|cursoragent@cursor\.com|copilot@github\.com|aider@aider\.chat'
github_logins='copilot|copilot-swe-agent\[bot\]|claude\[bot\]|gemini-code-assist\[bot\]|gemini-cli'
address="$trailer.*<($mailboxes|([0-9]+\\+)?($github_logins)@users\\.noreply\\.github\\.com)>"

# `git commit -v` adds the diff below a scissors line and drops both from the final message, so check
# only what is above it. The C locale lets sed read a diff in any encoding.
message="$(LC_ALL=C sed -E '/^[^[:space:]]+ -{24} >8 -{24}$/,$d' "$message_file")"

if found="$(grep -iE "$name|$whole_name|$address" <<<"$message")"; then
  echo 'error: refusing to commit: AI assistants are not credited as co-authors here.' >&2
  while IFS= read -r line; do printf '  %s\n' "$line" >&2; done <<<"$found"
  echo 'Remove the trailer, or use Assisted-by:. See "AI-assisted contributions" in CONTRIBUTING.md.' >&2
  exit 1
fi

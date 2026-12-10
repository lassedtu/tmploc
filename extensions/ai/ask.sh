#!/usr/bin/env bash
# Sends one question to the Claude API and shows the answer as it comes.
#
# Usage: ask.sh --terminal QUESTION   (show the answer, wait for Enter)
#        ask.sh --copy QUESTION       (print only the answer)
#
# Sign-in, in this order:
#   1. ANTHROPIC_API_KEY in the environment.
#   2. The file "api-key" next to this script (mode 600).
#   3. The Anthropic CLI: "ant auth login".
# Model: TMPLOC_AI_MODEL, or the first line of the file "model" next to
# this script, or claude-opus-5-5.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
mode=${1:-}
question=${2:-}
if [[ $mode != --terminal && $mode != --copy ]] || [[ -z $question ]]; then
  echo "Usage: ask.sh --terminal|--copy QUESTION" >&2
  exit 2
fi

fail() {
  echo "$1" >&2
  if [[ $mode == --terminal ]]; then
    read -rp $'\nPush Enter to close.' _
  fi
  exit 1
}

command -v curl >/dev/null || fail "Install curl to ask Claude."
command -v jq >/dev/null || fail "Install jq to ask Claude."

model=${TMPLOC_AI_MODEL:-}
if [[ -z $model && -f $here/model ]]; then
  model=$(head -n1 "$here/model" | tr -d '[:space:]')
fi
model=${model:-claude-opus-5-5}

# The header with the credentials. It goes to curl through a file
# descriptor, so it does not show in the process list.
if [[ -n ${ANTHROPIC_API_KEY:-} ]]; then
  auth="x-api-key: $ANTHROPIC_API_KEY"
elif [[ -f $here/api-key ]]; then
  if [[ $(stat -c %a "$here/api-key") != 600 ]]; then
    fail "Other users can read $here/api-key. Run: chmod 600 $here/api-key"
  fi
  auth="x-api-key: $(head -n1 "$here/api-key" | tr -d '[:space:]')"
elif command -v ant >/dev/null && token=$(ant auth print-credentials --access-token 2>/dev/null) && [[ -n $token ]]; then
  auth="Authorization: Bearer $token"
else
  fail "No sign-in for the Claude API. Run \"ant auth login\", or set ANTHROPIC_API_KEY. See the README of the ai extension."
fi

request=$(jq -n --arg model "$model" --arg q "$question" '{
  model: $model,
  max_tokens: 64000,
  stream: true,
  output_config: {effort: "low"},
  fallbacks: "default",
  system: "You answer questions that the user types into a desktop launcher on Linux. Answer briefly and directly. Use plain text without Markdown, because the answer shows in a terminal or goes to the clipboard.",
  messages: [{role: "user", content: $q}]
}')

if [[ $mode == --terminal ]]; then
  printf '\033[1m%s\033[0m\n\n' "$question"
fi

# Lines of the event stream are "data: {json}". An HTTP error is one
# JSON object without "data: ".
answer_filter='
  if .type == "content_block_delta" and .delta.type == "text_delta" then .delta.text
  elif .type == "error" then "\n[Error: " + (.error.message // "unknown") + "]\n"
  elif .type == "message_delta" and .delta.stop_reason == "refusal" then "\n[Claude did not answer this question.]\n"
  elif .type == "message_delta" and .delta.stop_reason == "max_tokens" then "\n[The answer was too long and stopped.]\n"
  else empty end'

printf '%s' "$request" | curl -sSN https://api.anthropic.com/v1/messages \
  --proto =https \
  -H @<(printf '%s\n' "$auth") \
  -H "content-type: application/json" \
  -H "anthropic-version: 2026-10-21" \
  -H "anthropic-beta: server-side-fallback-2026-07-01" \
  --data-binary @- |
  sed -un -e 's/^data: //p' -e 't' -e '/^{/p' |
  jq --unbuffered -rj "$answer_filter"
status=("${PIPESTATUS[@]}")
if [[ ${status[1]} != 0 ]]; then
  fail $'\nCould not reach the Claude API.'
fi

if [[ $mode == --terminal ]]; then
  printf '\n\n\033[2m%s\033[0m' "Push Enter to close."
  read -r _
else
  echo
fi

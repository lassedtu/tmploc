#!/usr/bin/env bash
# The tmploc provider for "Ask Claude". It does not use the network: it
# only makes the result. The question goes to Claude when you push Enter.
set -uo pipefail
query=$(jq -r '.query // ""')
if [[ -z ${query//[[:space:]]/} ]]; then
  jq -n '{message: "Type a question after \"ai\", then push Enter.", items: []}'
  exit 0
fi
jq -n --arg q "$query" '{items: [{
  id: "ask",
  title: ("Ask Claude: " + $q),
  subtitle: "Enter: answer in a terminal · Actions: copy the answer",
  icon: "dialog-question",
  actions: [
    {type: "run", title: "Ask in Terminal", command: ["./ask.sh", "--terminal", $q], terminal: true},
    {type: "run", title: "Copy Answer", command: ["./ask.sh", "--copy", $q], output: "copy"}
  ]
}]}'

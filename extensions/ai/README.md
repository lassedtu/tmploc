# Ask Claude extension

This extension sends a question to Claude, the AI model from Anthropic,
and shows the answer.

## Privacy

The extension sends nothing while you type. When you push Enter on the
"Ask Claude" result, it sends the question to the Claude API at
`api.anthropic.com`. It sends no other data.

## Requirements

- `curl` and `jq`.
- A Claude API sign-in. The extension uses the first one that it finds:
  1. **The Anthropic CLI:** install `ant` and run `ant auth login`. This
     signs in with your Claude Console account in the browser. You do
     not need an API key.
  2. **An API key:** create a key in the Claude Console. Set
     `ANTHROPIC_API_KEY` in the environment of the tmploc daemon, or
     write the key in the file `api-key` in the extension folder. The
     file must have mode 600 (`chmod 600 api-key`).

  If `ANTHROPIC_API_KEY` or the file `api-key` exists, the extension
  uses the key and not the `ant` sign-in.

The API costs money for each question. See the prices in the Claude
Console.

## Installation

```sh
cp -r extensions/ai ~/.config/tmploc/extensions/
tmploc reload
```

## Use

Type `ai` and a question, for example `ai how do I list open ports`.

- **Enter** opens a terminal. The answer shows there while it comes.
  Push Enter to close the terminal.
- **Copy Answer** (in the action panel) copies the answer to the
  clipboard.

## Settings

- **Model:** the default model is `claude-opus-5-5`. To use a different
  model, write its ID in the file `model` in the extension folder, or
  set `TMPLOC_AI_MODEL`.
- The extension asks for short answers in plain text, with low effort,
  so that answers come quickly.
- If Claude does not answer a question, the API can try the question
  again with a different model (server-side fallback). The extension
  turns this on.

# Extensions

An extension adds commands and search results to tmploc. It is a
folder with a manifest file, `extension.toml`, and the programs that the
manifest names. You can write the programs in any language.

This document tells you how to install an extension and how to write
one. It also gives the rules for the extension API: the manifest format
and the protocol between tmploc and an extension.

## 1. Install an extension

1. Put the folder of the extension in `~/.config/tmploc/extensions/`.
   For example, to install the GitHub extension from this repository:

   ```sh
   mkdir -p ~/.config/tmploc/extensions
   cp -r extensions/github ~/.config/tmploc/extensions/
   ```

2. Run `tmploc reload`.
3. Run `tmploc status` to make sure that tmploc loaded the extension.
   Each extension has an `extension:` line. If tmploc did not load an
   extension, the line starts with `PROBLEM:` and gives the reason. The
   diagnostics view shows the same lines.

To turn off one extension, add its name to `disabled`. To turn off all
extensions, set `enabled = false`:

```toml
[extensions]
enabled = true
disabled = ["calendar"]
```

**Warning:** An extension runs programs with your user account. It can
read and change all of your files. Install only extensions that you
trust, and read their programs first.

## 2. The extensions in this repository

| Folder                 | Keyword | Function                                                     |
| ---------------------- | ------- | ------------------------------------------------------------ |
| `extensions/github`    | `gh`    | GitHub notifications, pull requests and repositories (`gh`). |
| `extensions/calendar`  | `cal`   | Upcoming events from iCalendar (`.ics`) files.               |
| `extensions/ai`        | `ai`    | Ask Claude a question.                                       |

Each folder has a `README.md` with its requirements.

## 3. Write an extension

### 3.1. The manifest

`extension.toml` has these fields:

```toml
api = 1                        # Required. The extension API version.
name = "weather"               # Required. Only a-z, 0-9 and -.
title = "Weather"              # Required. Shown in the results.
description = "The forecast"   # Optional.
icon = "weather-few-clouds"    # Optional. An icon name, or "./file.svg".

# Zero or more commands. They have the same fields as [[commands]] in
# the settings, and three more: subtitle, keywords and icon.
[[commands]]
title = "Weather Radar"
subtitle = "Open the radar map"
command = ["xdg-open", "https://example.org/radar"]
keywords = ["rain"]
# aliases, cwd, terminal, confirm, output: see docs/configuration.md.

# A command can put text in the search field in place of a program:
# use query and no command. This opens the results of a provider.
[[commands]]
title = "Weather in Copenhagen"
query = "weather copenhagen"

# Zero or one search provider.
[provider]
keyword = "wt"                 # Required. One word.
aliases = ["weather"]          # Optional. More words that start it.
command = ["./provider.py"]    # Required.
timeout_ms = 3000              # Optional. 100 to 10000. Default: 3000.
delay_ms = 150                 # Optional. 0 to 2000. Default: 150.
```

A program path that starts with `./` is in the extension folder. Other
program names are found in `PATH`. A command runs in the extension
folder, if it has no `cwd`.

tmploc does not load a manifest with unknown fields. This prevents
errors that you do not see, for example a field name with a spelling
mistake.

For each provider, tmploc adds a result with the title of the extension.
Push Enter on it to type the keyword.

### 3.2. The provider protocol

tmploc starts the provider when the query starts with the keyword and a
space, for example `wt copenhagen`. Then tmploc shows only the results of
the provider. tmploc does not start it for other
queries, so a provider sees only the queries that are for it.

tmploc waits `delay_ms` after the last key before it starts the
provider. Each change to the query starts the provider again. tmploc
ignores the results of an old query.

1. tmploc writes one line of JSON to the standard input, then closes it:

   ```json
   {"api": 1, "query": "copenhagen"}
   ```

   The query does not contain the keyword. It can be empty. The
   environment variable `TMPLOC_API` also gives the API version.

2. The provider writes one JSON object to the standard output, then
   stops with exit code 0:

   ```json
   {
     "message": "Optional text that shows as the first result",
     "items": [
       {
         "id": "cph",
         "title": "Copenhagen: 4 °C, rain",
         "subtitle": "Wind 8 m/s",
         "icon": "weather-showers",
         "actions": [
           {"type": "open", "target": "https://example.org/cph"},
           {"type": "copy", "title": "Copy Forecast", "text": "4 °C, rain"}
         ]
       }
     ]
   }
   ```

The first action of an item runs when you push Enter. The action panel
(Ctrl + K) shows all actions.

| Field      | Required | Meaning                                                    |
| ---------- | -------- | ---------------------------------------------------------- |
| `id`       | No       | A stable text. tmploc uses the position if it is missing.  |
| `title`    | Yes      | The first line. tmploc shortens it after 200 characters.   |
| `subtitle` | No       | The second line. tmploc shortens it after 300 characters.  |
| `icon`     | No       | An icon name, `./file` in the extension folder, or an absolute path. |
| `section`  | No       | The heading of the item. The default is the extension title. |
| `actions`  | Yes      | One or more actions. tmploc skips an item with no actions. |

Actions:

| `type`  | Fields                                                   | Function                                                 |
| ------- | -------------------------------------------------------- | -------------------------------------------------------- |
| `open`  | `target`, `title`, `confirm`                             | Opens an `https://`, `http://` or `mailto:` URL, or an absolute or `~/` path. |
| `copy`  | `text`, `title`, `confirm`                               | Copies the text.                                         |
| `run`   | `command`, `terminal`, `output`, `title`, `confirm`      | Runs a program, as a custom command does. No shell is used. |
| `query` | `text`, `title`                                          | Puts the text in the search field.                       |

`title` gives the label of the action. `confirm` gives a text, and the
action then needs a second Enter. `output` is `none`, `notify` or `copy`.

These limits apply:

- tmploc stops a provider that runs longer than `timeout_ms`, and shows
  an error result.
- tmploc reads a maximum of 1 MiB of output and shows 50 items.
- If the exit code is not 0, tmploc shows the last line of the standard
  error output.
- tmploc writes the standard error output to its log.

### 3.3. Test a provider

You can run a provider without tmploc:

```sh
echo '{"api": 1, "query": "copenhagen"}' | ./provider.py | jq .
```

## 4. API versions and compatibility

The `api` field of the manifest gives the version of the extension API
that the extension uses. This tmploc supports API version 1.

- **Changes that keep version 1:** new optional manifest fields, new
  optional fields in the request and in the results, and new action
  types. A tmploc that is older than the extension skips action types
  that it does not know. Thus an extension can add a newer action after
  an older action, and it works with both versions of tmploc.
- **Changes that need version 2:** a change to the meaning of a field,
  a field that becomes necessary, or a field that tmploc removes.
- When API version 2 comes, tmploc will continue to support version 1
  for one or more releases. The release notes will tell when support
  for version 1 stops.
- tmploc does not load an extension with an API version that it does
  not support. `tmploc status` then tells you to update tmploc.

## 5. Security

- tmploc reads extensions only from `~/.config/tmploc/extensions/`.
- tmploc does not load an extension if the folder, the manifest or a
  `./` program has a different owner, or if other users can change it.
- Extensions do not run inside tmploc. They are separate processes, so
  an extension that stops or runs too long cannot stop the launcher.
- No shell is used to run programs. The query is data in the JSON
  request, not part of a command line.
- An `open` action can open only web URLs, `mailto:` and paths.

## 6. Why the API uses separate programs

tmploc does not load native plugins (shared libraries) into its
process. Rust has no stable binary interface, so a plugin must be built
with the same compiler and libraries as tmploc. A plugin that crashes
also stops the launcher. Separate programs with a JSON protocol do not
have these problems, and you can use any language.

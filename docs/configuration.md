# Configuration

The settings file is `~/.config/tmploc/config.toml`. All settings are
optional. If you do not set a value, tmploc uses the default value.

tmploc reads the file again when you save it. You can also run
`tmploc reload`.

You can change common settings in the launcher. Run the command
"tmploc Settings", then select a setting and push Enter. Enter turns a
setting on or off, or selects the next value. "Reset to Default" in the
action panel removes the value from the file. tmploc keeps the comments
and the other values in the file. If the file has an error, correct the
error first.

If the file has an error, tmploc uses the default values for all
settings. It shows the error at the bottom of the launcher and in
`tmploc status`. tmploc ignores names that it does not know.

## 1. Launcher

```toml
[launcher]
width = 680        # Width in pixels.
height = 440       # Height in pixels.
max_results = 50   # Maximum number of results.
top_offset = 0.22  # Distance from the top, as a fraction of the screen height.
```

On a small screen, tmploc makes the launcher smaller than these values.

To put the launcher in the center of the screen, remove the
`top_offset` line.

## 2. Providers

A provider gives one type of result. You can turn each provider on or
off.

```toml
[providers]
applications = true
commands = true
calculator = true
conversion = true
quicklinks = true
files = true
system = true      # Lock, suspend, log out, reboot and shut down.
windows = true     # Open windows and workspaces.
currency = true    # Currency conversion. Downloads exchange rates.
color = true       # Color conversion for queries such as #ff8800.
ssh = true         # The hosts in ~/.ssh/config.
developer = true   # uuid, base64, sha256, url and Unix time.
web = true         # A "Search the web" result at the end of the results.
```

## 3. Search

```toml
[search]
use_history = true   # Recent and frequent items move up in the results.
recent_items = 8     # Number of recent items when the search field is empty.
file_min_chars = 2   # File results show only after this number of letters.
query_history = true # Keep queries for Ctrl + Up and Ctrl + Down.
```

tmploc keeps a query in the history when you do an action from its
results. It keeps a maximum of 100 queries. It does not keep a query
that is longer than 100 characters. It does not keep a query that found
private text, for example a clipboard entry.

The history does not move an item above a better match. For example, an
exact match always comes before a partial match.

## 4. Theme

tmploc uses the colors of the current Nomarchy theme. You can replace
some colors.

```toml
[theme]
mode = "auto"   # "auto", "dark" or "light".
opacity = 0.72  # 1.0 is solid. The minimum is 0.5.

[theme.colors]
accent = "#ff8800"
```

You can replace these colors: `background`, `surface`,
`surface-elevated`, `foreground`, `foreground-muted`, `accent`,
`selection`, `border`, `success`, `warning` and `error`.

If you set `mode` to a value that is different from the theme, tmploc
uses its own colors for that mode. It keeps the accent color of the
theme.

If a color name or a color value is not correct, tmploc shows the error
and uses the default settings. Write colors as `#rrggbb` or `#rgb`. In
names, `_` and `-` are the same.

If `opacity` is less than 1.0, you can see through the launcher. tmploc
does not blur the background itself. Nomarchy tells Hyprland to blur the
area behind the launcher, so that the launcher looks like frosted glass.

## 5. Files

```toml
[files]
roots = ["~"]
exclude = ["node_modules", "target", "__pycache__", ".git", ".cache", "venv", ".venv"]
include_hidden = false
max_depth = 8
max_entries = 200000
```

- `roots`: The directories to search.
- `exclude`: Names of files and directories to ignore.
- `include_hidden`: Set to `true` to include names that start with a
  dot.
- `max_depth`: The maximum number of directory levels below a root.
- `max_entries`: The maximum number of files and directories in the
  index.

tmploc makes the index when the daemon starts. It makes the index again
after 10 minutes, when you open the launcher. To make the index
immediately, run the command "Rebuild File Index".

tmploc does not follow symbolic links to directories.

## 6. Clipboard history

The clipboard history is on by default. Push SUPER + CTRL + V to open
it. To turn it off, set `enabled` to `false`. tmploc uses `wl-paste` (package `wl-clipboard`) to read the
clipboard.

```toml
[clipboard]
enabled = true
max_items = 200          # The maximum number of entries.
retention_days = 7       # tmploc deletes entries that are older.
max_chars = 20000        # tmploc does not keep longer text.
ignore = ["-----BEGIN", "PRIVATE KEY"]
```

tmploc does not keep a text in these conditions:

- A password manager marks the text as secret.
- The text contains one of the `ignore` values. Upper case and lower
  case are the same.
- The text has more than `max_chars` characters.
- The text has only spaces or empty lines.

tmploc keeps text only. It does not keep images or files.

> **CAUTION:** The clipboard history can contain private data, for
> example a password that you copied from a program that does not mark
> it as secret. Add words to `ignore`, or turn off the history.

To remove all entries, run the command "Clear Clipboard History". To
remove one entry, select it and push Ctrl + Delete.

## 7. Snippets

A snippet is a text that you can copy from the launcher.

```toml
[[snippets]]
name = "Email signature"
text = "Best regards,\nMy Name"
aliases = ["sig"]

[[snippets]]
name = "Today"
text = "{date}"
```

- `name`: The name in the results. You must set it.
- `text`: The text to copy.
- `aliases`: More names to search for. This is optional.

tmploc replaces these values in the text when you copy it:

| Value        | Example            |
| ------------ | ------------------ |
| `{date}`     | `2026-12-10`       |
| `{time}`     | `14:30`            |
| `{datetime}` | `2026-12-10 14:30` |

## 8. Custom commands

A custom command runs a program from the launcher.

```toml
[[commands]]
title = "Search GitHub"
command = ["xdg-open", "https://github.com/search?q={query}"]
aliases = ["gh"]

[[commands]]
title = "Disk Space"
command = ["df", "-h", "/"]
output = "notify"

[[commands]]
title = "Update System"
command = ["sudo", "pacman", "-Syu"]
terminal = true
confirm = true
```

- `title`: The name in the results. You must set it.
- `command`: The program and its arguments, as a list. You must set it.
- `aliases`: More names to search for. This is optional.
- `cwd`: The working directory. The default is your home directory.
- `terminal`: Set to `true` to run the command in a terminal window.
- `confirm`: Set to `true` to push Enter two times before the command
  runs.
- `output`: What tmploc does with the output of the command:
  - `"none"` (default): tmploc ignores the output.
  - `"notify"`: tmploc shows the output in a notification.
  - `"copy"`: tmploc copies the output to the clipboard.

You cannot use `output` with `terminal = true`.

If the command fails, tmploc shows the error in a notification.

### 8.1. Values from the search field

An argument can contain `{query}`. To give the value, type an alias, a
space and the value. For example, type `gh tmploc` to search GitHub for
"tmploc". If the command has no aliases, type its title in lower case.

tmploc does not use a shell. The value goes into one argument, and
characters such as `;`, `|` and `$` have no special meaning. tmploc
does not keep these queries in the query history.

> **WARNING:** A custom command can do anything that the program can
> do. Use `confirm = true` for commands that change or delete data.

## 9. Aliases

An alias is a different name for an application. Type the alias to find
the application.

```toml
[aliases]
firefox = ["ff", "web"]
"org.gnome.Nautilus" = ["fm"]
```

The key is the name of the application or its desktop id. Upper case
and lower case are the same. If no application has the key, tmploc
writes a warning in the log.

## 10. Quicklinks

A quicklink opens a web address or a local path.

```toml
[[quicklinks]]
title = "GitHub"
target = "https://github.com"
aliases = ["gh"]

[[quicklinks]]
title = "Notes"
target = "~/Documents/notes"
```

- `title`: The name in the results. You must set it.
- `target`: The web address or the path. You must set it.
- `aliases`: More names to search for. This is optional.

If you add one or more quicklinks, they replace the default quicklinks.

## 11. Currency

```toml
[currency]
default = ""   # The target currency, for example "DKK".
```

If a query has no target currency, for example `100 usd`, tmploc
converts to `default`. If `default` is empty, tmploc uses the currency
of your locale (`LC_MONETARY` or `LANG`, for example `da_DK` gives
DKK). If the locale has no known currency, tmploc uses the euro.

The exchange rates are the reference rates of the European Central
Bank. The bank publishes them one time each working day, so they are
not live market rates.

## 12. Web search

```toml
[web_search]
engine = "duckduckgo"
```

The engine is one of `duckduckgo`, `google`, `bing`, `brave`,
`startpage`, `kagi` and `ecosia`. You can also use the URL of a
different search engine. The URL must start with `https://` and must
contain `{query}`. tmploc puts the encoded query there. Example:

```toml
[web_search]
engine = "https://search.example.org/search?q={query}"
```

## 13. Pomodoro timer

```toml
[pomodoro]
focus_minutes = 25   # 1 to 240.
break_minutes = 5    # 1 to 240.
notify = true        # Show a notification when a timer starts and ends.
```

The timer is in the daemon. If the daemon stops, the timer stops.

## 14. Updates

tmploc looks for a new release one time each day. It does this in the
background. If a new release is available, the empty launcher shows
"Update tmploc to …" at the top. tmploc does not install an update
before you tell it to.

```toml
[updates]
check = true          # Look for a new release in the background.
interval_hours = 24   # The minimum time between two checks.
url = ""              # Empty: the official release source.
public_key = ""       # Empty: the official public key.
```

To stop the background checks, set `check` to `false`. The command
"Update tmploc" and `tmploc update` still operate.

You can use a different release source, for example your own build.
Set `url` to the URL of a `latest.json` file and `public_key` to the
minisign public key that signs it. The key must be an Ed25519 key. For
the file format, refer to [development.md](development.md).

A check downloads two small files with HTTPS: `latest.json` and its
signature. tmploc sends no data about you or your computer.

## 15. Extensions

```toml
[extensions]
enabled = true    # Load the extensions in ~/.config/tmploc/extensions/.
disabled = []     # The names of extensions not to load.
```

See [extensions.md](extensions.md) for the installation of extensions
and for the extension format.

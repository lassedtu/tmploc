# tmploc

tmploc is a launcher for Omarchy Linux. You use the keyboard to find and
open applications, files, commands and links.

tmploc also operates on Nomarchy.
Nomarchy is my own desktop for Arch Linux ARM. It is a work in progress.

tmploc is not a new idea. Raycast and oma-cast gave the ideas for
tmploc. This project is my version of these launchers.

> **NOTE:** tmploc operates on Omarchy, but I do not support DHH (David
> Heinemeier Hansson) in any way, shape or form. I also do not support
> his political beliefs.

![The tmploc launcher with favorites, recent items, quicklinks and commands](docs/screenshots/main.png)

## 1. The name

The name "tmploc" is a short form of "temporal locality". Temporal
locality is a principle from computer science. It says that a person or a
program will probably use an item again soon after they used it.

tmploc uses this principle. It keeps a record of the items that you
use. It shows recent and frequent items first.

## 2. Status

tmploc is in development. The first version has the basic features. It
is ready for tests on my own system. Other systems are not tested.

## 3. Features

These features are available:

- A launcher window that opens above all other windows.
- Search for installed applications. The search finds items when the
  text is not exact.
- Search for files and directories in the locations that you set.
- A calculator in the search field.
- Unit conversion in the search field.
- An emoji picker.
- A clipboard history. It is off until you turn it on.
- Quick notes.
- A Pomodoro timer.
- Snippets. A snippet is a text that you use frequently.
- Custom commands. A custom command runs a program that you set.
- Extensions. An extension adds commands and search results. This
  repository has extensions for GitHub, calendars and Claude. See
  [docs/extensions.md](docs/extensions.md).
- System commands: lock, suspend, log out, reboot and shut down.
- A process manager.
- System information: CPU, memory, disk, network, battery and
  temperature.
- A settings view for common settings.
- Diagnostics: the status of tmploc and a report that you can copy.
- Color tools: convert HEX, RGB and HSL, and pick a color from the
  screen.
- Currency conversion with the daily rates of the European Central Bank.
- An updater that examines the signature of each release.
- SSH shortcuts for the hosts in `~/.ssh/config`.
- Web search with a search engine that you select.
- Developer utilities: UUID, Base64, SHA hashes, URL encoding, Unix
  time and JSON.
- Window management on Hyprland: find, focus, move, float and close
  windows, and go to a workspace.
- Quicklinks. A quicklink is a shortcut to a web address or to a local
  path.
- Search for built-in tmploc commands.
- Actions for each result. Each result has one primary action and can
  have more actions.
- A list of recent and frequent items.
- Favorites. A favorite stays at the top when the search field is empty.
- A query history. Ctrl + Up shows the queries that you used before.
- Aliases. An alias is a different name for an application.
- Colors from the current Omarchy or Nomarchy theme. When you change the theme,
  tmploc changes its colors immediately.
- A background process (daemon) that keeps tmploc ready to open.

| Search | Actions |
| ------ | ------- |
| ![Application search with the matched text in the accent color](docs/screenshots/search.png) | ![The action panel of a result](docs/screenshots/actions.png) |

| Calculator | Unit conversion |
| ---------- | --------------- |
| ![The calculator result for sqrt(2) * 10](docs/screenshots/calculator.png) | ![The conversion of 10 km to miles](docs/screenshots/conversion.png) |

| Emoji |
| ----- |
| ![The emoji view with results for "party"](docs/screenshots/emoji.png) |

The colors in the screenshots come from my Omarchy theme. tmploc uses
the colors of your theme.

Later versions will add more features.

## 4. Requirements

You must have:

- Omarchy Linux or Nomarchy, with Hyprland on Wayland.
- GTK 4.
- `gtk4-layer-shell`.
- SQLite.

To build tmploc from the source code, you must also have the Rust
toolchain (`cargo`), version 1.89 or later.

## 5. Installation

### 5.1. Install a release binary

Each [release](https://github.com/lassedtu/tmploc/releases) has a
binary for each architecture that I build for. At this time, only
`aarch64` is available. For other architectures, build tmploc from the
source code (refer to 5.2).

1. Install the libraries:

   ```sh
   sudo pacman -S --needed gtk4 gtk4-layer-shell sqlite
   ```

2. Download the binary to `~/.local/bin/tmploc`. Replace `VERSION`
   with the version of the release:

   ```sh
   curl -fL -o ~/.local/bin/tmploc \
     https://github.com/lassedtu/tmploc/releases/download/vVERSION/tmploc-VERSION-aarch64-linux
   chmod +x ~/.local/bin/tmploc
   ```

3. Make sure that `~/.local/bin` is in your `PATH`.

After this, tmploc updates itself (refer to 6.5).

### 5.2. Build from the source code

1. Install the requirements:

   ```sh
   sudo pacman -S --needed rust gtk4 gtk4-layer-shell sqlite pkgconf
   ```

2. Get the source code:

   ```sh
   git clone https://github.com/lassedtu/tmploc.git
   ```

3. Go to the project directory.
4. Build and install tmploc in `~/.local/bin`:

   ```sh
   cargo install --path . --root ~/.local
   ```

5. Make sure that `~/.local/bin` is in your `PATH`.

An Arch Linux package (PKGBUILD) will be available at a later time.

### 5.3. Set the keyboard shortcut

Hyprland controls the keyboard shortcut. tmploc does not change your
Hyprland configuration. You must add the shortcut yourself.

Omarchy 4 uses Lua for the Hyprland configuration.

1. Open the file `~/.config/hypr/bindings.lua`.
2. Add these lines at the end of the file:

   ```lua
   hl.unbind("ALT + SPACE")
   o.bind("ALT + SPACE", "tmploc launcher", "tmploc toggle")
   ```

   The first line removes the Omarchy default binding for Alt + Space.

3. Save the file.
4. Push Alt + Space. Make sure that the launcher opens.

On Nomarchy, Super + Space opens tmploc. You do not have to add a shortcut.

The first time that you push the shortcut, tmploc starts its daemon.
Then the launcher opens immediately each time.

## 6. Operation

### 6.1. Use the launcher

1. Push Alt + Space to open the launcher.
2. Type the name of the item that you want.
3. Use the Up and Down arrow keys to select a result.
4. Push Enter to do the primary action.
5. To see more actions for the selected result, push Ctrl + K.
6. Push Escape to close the launcher.

You can do all of these steps with the keyboard. You do not have to use
a mouse.

When the search field is empty, tmploc shows your favorites, your recent
items, your quicklinks and the tmploc commands.

### 6.2. Keys

| Key                    | Result                                        |
| ---------------------- | --------------------------------------------- |
| Up, Down               | Selects the previous or the next result.      |
| Ctrl + P, Ctrl + N     | Selects the previous or the next result.      |
| Page Up, Page Down     | Moves the selection by six results.           |
| Enter                  | Does the primary action.                      |
| Ctrl + Enter           | Goes to the open window of the application.   |
| Ctrl + K, Tab          | Opens or closes the action panel.             |
| Ctrl + C               | Copies the path or the link of the result.    |
| Ctrl + Shift + F       | Adds the result to the favorites, or removes it. |
| Ctrl + Shift + Up, Down | Moves a favorite up or down.                 |
| Ctrl + Up, Ctrl + Down | Shows a previous or a next query.             |
| Escape                 | Closes the action panel or the view, then the launcher. |
| Backspace              | In an empty view, goes back to the main search. |
| Ctrl + Delete          | Deletes the selected clipboard entry.         |
| Ctrl + O               | Opens the selected note.                      |

### 6.3. Search

- **Applications:** Type a part of the name, a keyword or the program
  name. The action panel shows the actions of the application, for
  example "New Private Window", if the application gives them.
- **Calculator:** Type a calculation, for example `2 + 3 * 4` or
  `sqrt(2)`. Push Enter to copy the result.
- **Unit conversion:** Type a value, a unit and a target unit, for
  example `10 km to mi` or `72f in c`. If you do not type a target
  unit, tmploc uses a usual one, for example `5 kg` gives pounds.
  tmploc knows units of length, mass, volume, time, data, speed, area
  and temperature.
- **Currency conversion:** Type an amount, a currency and a target
  currency, for example `100 usd to eur`, `$250` or `50 eur in dkk`.
  Use the ISO code (`DKK`), a symbol (`$`, `€`, `£`) or a name
  (`dollars`, `euros`). If you do not type a target currency, tmploc
  uses the currency of your locale. tmploc knows the 30 currencies that
  the European Central Bank publishes rates for.
- **Colors:** Type a color, for example `#ff8800`,
  `rgb(255, 136, 0)` or `hsl(32, 100%, 50%)`. tmploc shows the color in
  HEX, RGB and HSL, and its contrast with white and black. Push Enter to
  copy a format. The command "Pick Color" picks a color from the screen
  (it needs `hyprpicker`).
- **Files:** Type two or more letters of a file name. To search the
  full path, type a `/` in the query, for example `docs/report`.
- **Quicklinks:** Type the title or an alias of the quicklink.
- **Commands:** Type the name of a tmploc command, for example
  `settings`.
- **Emoji:** Run the command "Search Emoji", then type the name or the
  shortcode of an emoji. Push Enter to copy the emoji. Push Escape to go
  back to the main search.
- **Clipboard history:** Run the command "Clipboard History", then type
  a part of the text. Push Enter to copy the entry again. First, turn
  on the clipboard history in the settings (refer to
  [docs/configuration.md](docs/configuration.md)).
- **Quick notes:** Type `note` and a text, for example `note call the
  dentist`, then push Enter. The command "Search Notes" shows your
  notes, the newest first. Enter copies a note. Ctrl + O opens it. The
  action panel can delete it. Each note is a Markdown file in
  `~/.local/share/tmploc/notes/`, so you can also change it in a text
  editor.
- **Pomodoro timer:** Run "Start Focus Session" (25 minutes) or
  "Start Break" (5 minutes). The empty launcher shows the time that is
  left. Push Enter on the timer to pause it or to start it again. "Stop
  Timer" stops it. A notification shows when the time ends.
- **Snippets:** Type the name or an alias of a snippet. Push Enter to
  copy the text. The command "Search Snippets" shows all snippets.
- **Custom commands:** Type the title or an alias of the command. If
  the command needs a value, type the alias, a space and the value, for
  example `gh tmploc`.
- **SSH hosts:** Type the alias of a host in `~/.ssh/config`. Push
  Enter to open a terminal with `ssh` and the alias. Ctrl + C copies the
  command. tmploc also reads the files of `Include` lines. Host
  patterns, for example `Host *`, do not show.
- **Extensions:** An extension can have a keyword, for example `gh`
  for GitHub. Type the keyword, a space and a query. The results of the
  extension show at the top. Search for the name of an extension, for
  example "GitHub", to see its keyword. See
  [docs/extensions.md](docs/extensions.md).
- **Web search:** The last result for each query is "Search DuckDuckGo
  for ...". Push Enter on it to open the search in the browser. tmploc
  sends nothing to the search engine before you push Enter. You can
  select a different search engine in the settings.
- **Developer utilities:** Type one of these words and a text. Enter
  copies the result.

  | Query                    | Result                                 |
  | ------------------------ | -------------------------------------- |
  | `uuid`                   | A new random UUID (version 4).         |
  | `base64 TEXT`            | The text in Base64.                    |
  | `base64d TEXT`           | The Base64 text, decoded.              |
  | `sha256 TEXT`            | The SHA-256 hash of the text.          |
  | `sha512 TEXT`            | The SHA-512 hash of the text.          |
  | `url TEXT`               | The text with percent-encoding.        |
  | `urld TEXT`              | The percent-encoded text, decoded.     |
  | `now`                    | The Unix time and the local time now.  |
  | A Unix time, for example `1700000000` | The local date and time. Milliseconds (13 digits) also work. |

  The commands "Format JSON in Clipboard" and "Minify JSON in
  Clipboard" change the JSON text on the clipboard.
- **System commands:** Type `lock`, `suspend`, `log out`, `reboot` or
  `shut down`. On Omarchy, tmploc uses the Omarchy scripts. On other
  systems, it uses `systemctl` and `loginctl`.

- **Windows:** Type a part of the window title or the application
  name. Push Enter to go to the window. The action panel can move the
  window to a different workspace, make it float or fill the screen, or
  close it. If an application has an open window, Ctrl + Enter goes to
  that window. Enter starts the application again.
- **System information:** Run the command "System Information". The
  view shows CPU use, memory, swap, disk use, network speed, battery,
  temperature and uptime. On computers with an AMD GPU, it also shows
  GPU use. The values change each two seconds. Enter copies a line.
- **Processes:** Run the command "Manage Processes". The list shows
  your processes, the largest first. Type a name, a PID or a part of
  the command. Enter asks the process to stop. The process can save
  its work first. "Force Quit Process" in the action panel stops the
  process immediately. Both actions need a second Enter.
- **Workspaces:** Type `workspace` and a number, for example
  `workspace 3`. Only workspaces that have windows show.

> **CAUTION:** "Log Out", "Reboot" and "Shut Down" close all
> applications. Unsaved work can be lost. These commands need a second
> Enter.

Some commands, for example "Clear Usage History", need a second Enter.

### 6.4. Commands

The `tmploc` program controls the daemon. Use these commands in a
terminal:

| Command          | Result                                         |
| ---------------- | ---------------------------------------------- |
| `tmploc`         | Same as `tmploc toggle`.                       |
| `tmploc toggle`  | Opens the launcher, or closes it if it is open.|
| `tmploc show`    | Opens the launcher.                            |
| `tmploc hide`    | Closes the launcher.                           |
| `tmploc reload`  | Reads the settings, the theme and the applications again. |
| `tmploc status`  | Shows the status of the daemon.                |
| `tmploc quit`    | Stops the daemon.                              |
| `tmploc emoji`   | Opens the launcher in the emoji view.          |
| `tmploc clipboard` | Opens the launcher in the clipboard view.    |
| `tmploc update`  | Looks for a new release and asks to install it. |
| `tmploc update --check` | Only looks for a new release.           |
| `tmploc daemon`  | Runs the daemon in the terminal.               |

If the daemon does not operate, `tmploc toggle` and `tmploc show` start
it. Only one daemon operates at a time.

### 6.5. Updates

tmploc looks for a new release one time each day. If a new release is
available, the empty launcher shows "Update tmploc to …". Push Enter
two times to install it. tmploc then starts again with the new
version. You can also run the command "Update tmploc", or run
`tmploc update` in a terminal.

If you installed tmploc with pacman, tmploc opens a terminal with the
package manager. It does not replace files that pacman owns.

tmploc examines the signature and the checksum of each release before
it installs it. If the new version does not start, tmploc puts the old
version back.

## 7. Configuration

The settings file is `~/.config/tmploc/config.toml`. If this file is not
available, tmploc uses the default values.

To make the file, open the launcher and run the command "Open tmploc
Settings". tmploc makes the file with all settings as comments.

When you save the file, tmploc reads it again. If the file has an
error, tmploc shows the error and uses the default values.

For all settings, refer to [docs/configuration.md](docs/configuration.md).

## 8. Data and privacy

tmploc keeps your data on your computer. It does not send data to a
server. It does not need an online account.

tmploc uses the network only for these two functions:

- **Update check:** tmploc downloads the release data from GitHub with
  HTTPS. To stop it, set `check = false` in the `[updates]` section of
  the settings.
- **Currency conversion:** When you type a currency conversion, tmploc
  downloads the exchange rates from the Frankfurter service
  (`api.frankfurter.dev`) with HTTPS. It does this at most one time in
  12 hours, and keeps the rates in `~/.cache/tmploc/`. The request does
  not contain your query. To stop it, set `currency = false` in the
  `[providers]` section of the settings.

These requests send no data about you. When you push Enter on the web
search result, your browser opens the search engine with your query.
tmploc itself does not send it.

Extensions are separate programs that you install. tmploc gives an
extension only the queries that start with its keyword. An extension
can use the network: read its README. The GitHub extension uses the
GitHub CLI. The calendar extension reads only files on your computer.
The Claude extension sends your question to Anthropic only when you
push Enter.

tmploc uses these locations:

| Location                        | Content                         |
| ------------------------------- | ------------------------------- |
| `~/.config/tmploc/`             | Settings.                       |
| `~/.local/share/tmploc/`        | Usage history, favorites, query history and clipboard history (SQLite), and the notes folder. |
| `~/.local/state/tmploc/`        | Log file of the daemon and the result of the last update check. |

To remove the usage history and the query history, run the command
"Clear Usage History". This command does not remove your favorites.

The clipboard history is off by default. When you turn it on, tmploc
keeps the text that you copy for 7 days. To remove all entries, run the
command "Clear Clipboard History". tmploc does not keep text that a
password manager marks as secret.

## 9. Problems

1. Run `tmploc status`, or run the command "Show Diagnostics" in the
   launcher. Lines with a problem start with `PROBLEM:`. In the
   launcher, they show first.
2. Read the log file `~/.local/state/tmploc/tmploc.log`. The command
   "Show Diagnostics" can open it.
3. To get more log data, stop the daemon and run it in a terminal:

   ```sh
   tmploc quit
   TMPLOC_LOG=debug tmploc daemon
   ```

## 10. Removal

1. Stop the daemon:

   ```sh
   tmploc quit
   ```

2. Delete the program `~/.local/bin/tmploc`.
3. Remove the `tmploc` lines from your Hyprland configuration.

Your settings and your data stay on your computer. To remove them also,
delete these directories:

- `~/.config/tmploc/`
- `~/.local/share/tmploc/`
- `~/.local/state/tmploc/`

> **CAUTION:** When you delete these directories, you lose your
> settings, your quicklinks and your usage history. You cannot get them
> back.

## 11. License

tmploc is free and unencumbered software in the public domain. For more
information, refer to the [UNLICENSE](UNLICENSE) file.

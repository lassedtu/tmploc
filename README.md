# tmploc

tmploc is a launcher for Omarchy Linux. You use the keyboard to find and
open applications, files, commands and links.

tmploc is not a new idea. Raycast and oma-cast gave the ideas for
tmploc. This project is my version of these launchers.

## 1. The name

The name "tmploc" is a short form of "temporal locality". Temporal
locality is a principle from computer science. It says that a person or a
program will probably use an item again soon after they used it.

tmploc uses this principle. It keeps a record of the items that you
use. It shows recent and frequent items first.

## 2. Status

tmploc is in development. The features in this document are not all
available at this time.

## 3. Features

The first release has these features:

- A launcher window that opens above all other windows.
- Search for installed applications. The search finds items when the
  text is not exact.
- Search for files and directories in the locations that you set.
- A calculator in the search field.
- Quicklinks. A quicklink is a shortcut to a web address or to a local
  path.
- Search for built-in tmploc commands.
- Actions for each result. Each result has one primary action and can
  have more actions.
- A list of recent and frequent items.
- Colors from the current Omarchy theme. When you change the theme,
  tmploc changes its colors immediately.
- A background process (daemon) that keeps tmploc ready to open.

Later releases will add more features. Examples are favorites, clipboard
history, snippets, window management, system commands and an updater.

## 4. Requirements

You must have:

- Omarchy Linux with Hyprland on Wayland.
- GTK 4.
- `gtk4-layer-shell`.

To build tmploc from the source code, you must also have the Rust
toolchain (`cargo`).

## 5. Installation

### 5.1. Build from the source code

1. Get the source code.
2. Go to the project directory.
3. Build the release version:

   ```sh
   cargo build --release
   ```

4. Copy the `tmploc` program to a directory in your `PATH`.

An Arch Linux package (PKGBUILD) will be available at a later time.

### 5.2. Set the keyboard shortcut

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

## 6. Operation

### 6.1. Use the launcher

1. Push Alt + Space to open the launcher.
2. Type the name of the item that you want.
3. Use the Up and Down arrow keys to select a result.
4. Push Enter to do the primary action.
5. To see more actions for the selected result, use the action key that
   the launcher shows.
6. Push Escape to close the launcher.

You can do all of these steps with the keyboard. You do not have to use
a mouse.

### 6.2. Commands

The `tmploc` program controls the daemon. Use these commands in a
terminal:

| Command          | Result                                      |
| ---------------- | ------------------------------------------- |
| `tmploc toggle`  | Opens the launcher, or closes it if open.   |
| `tmploc show`    | Opens the launcher.                         |
| `tmploc hide`    | Closes the launcher.                        |
| `tmploc reload`  | Reads the configuration and theme again.    |
| `tmploc status`  | Shows the status of the daemon.             |

If the daemon does not operate, the `tmploc` command starts it. Only one
daemon operates at a time.

## 7. Configuration

The configuration file is:

```
~/.config/tmploc/config.toml
```

If this file is not available, tmploc uses the default values.

You can set:

- The size and the position of the launcher.
- The maximum number of results.
- The search providers that are on or off.
- The search and ranking preferences.
- Colors that replace the colors of the theme.
- The locations for file search, and the locations to ignore.

If the configuration file has an error, tmploc shows a message that
tells you where the error is. tmploc continues to operate with the
default values.

## 8. Privacy

tmploc keeps your data on your computer. It does not send data to a
server. It does not need an online account.

The updater, when available, will only get release information. You can
set it to off.

## 9. Removal

When you remove tmploc, your configuration and your data stay on your
computer. To remove them also, delete these directories:

- `~/.config/tmploc/`
- `~/.local/share/tmploc/`

> **CAUTION:** When you delete these directories, you lose your
> settings, your quicklinks and your usage history. You cannot get them
> back.

Also remove the `tmploc` line from your Hyprland configuration.

## 10. License

The license is not decided at this time.

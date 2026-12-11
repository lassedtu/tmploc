# Target environment

This document records the system that I develop and test tmploc on. I
examined it on 2026-12-10. If the system changes, examine it again and
update this document.

## 1. System

| Item        | Value                                    |
| ----------- | ---------------------------------------- |
| Hardware    | Apple MacBook Air (Asahi Linux)          |
| CPU         | `aarch64`                                |
| OS          | Arch Linux ARM                           |
| Nomarchy    | Not released (work in progress)          |
| Hyprland    | 0.57.2                                   |
| GTK         | 4.24.2 (`gtk4` package)                  |
| Layer shell | 1.3.0 (`gtk4-layer-shell` package)       |

## 2. Rust crates

| Crate              | Version | Note                                  |
| ------------------ | ------- | ------------------------------------- |
| `gtk4`             | 0.11    | Binds GTK 4.                          |
| `gtk4-layer-shell` | 0.9     | Needs `gtk4` 0.11 and the C library.  |
| `tracing`          | 0.1     | Logging.                              |

## 3. Nomarchy theme

Nomarchy writes the current theme into these files:

| File                                      | Content                        |
| ----------------------------------------- | ------------------------------ |
| `~/.config/nomarchy/current/name`         | The name of the current theme. |
| `~/.config/nomarchy/current/colors.toml`  | The palette of the theme.      |

`nomarchy-theme-set` writes `colors.toml` to a temporary file first. Then
it moves the file into position. Thus, tmploc does not read a file that is
only partially written. tmploc monitors `colors.toml` to find a theme
change.

The `colors.toml` file is flat TOML. All values are strings. It uses the
key names of the Omarchy format. It has these keys:

- `mode`: `"dark"` or `"light"`.
- `background`, `lighter_background`.
- `foreground`, `dark_foreground`.
- `accent`, `selection`.
- `red`, `yellow`, `green`.
- `color0` to `color15`: the terminal colors.

The color values use the `#rrggbb` format.

> **NOTE:** Use a fallback value for each key that is not available.

## 4. Hyprland

Nomarchy uses Lua for the Hyprland configuration. The user file is
`~/.config/hypr/hyprland.lua`. The Nomarchy defaults bind Super + Space
to `tmploc toggle`.

A binding that runs a command has this format:

```lua
hl.bind("ALT + SPACE", hl.dsp.exec_cmd("tmploc toggle"))
```

A layer rule can match the tmploc window. tmploc uses the layer-shell
namespace `tmploc`. For example, this rule adds blur:

```lua
hl.layer_rule({ match = { namespace = "^tmploc$" }, blur = true, ignore_alpha = 0.3 })
```

## 5. Layer shell

Hyprland supports the layer-shell protocol. tmploc puts its window on
the overlay layer. It requests exclusive keyboard focus.

If layer shell is not available, tmploc opens a normal window. To get a
normal window for a test, use the `--no-layer-shell` option.

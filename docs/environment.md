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
| Omarchy     | 4.6.1                                    |
| Hyprland    | 0.57.2                                   |
| GTK         | 4.24.2 (`gtk4` package)                  |
| Layer shell | 1.3.0 (`gtk4-layer-shell` package)       |

## 2. Rust crates

| Crate              | Version | Note                                  |
| ------------------ | ------- | ------------------------------------- |
| `gtk4`             | 0.11    | Binds GTK 4.                          |
| `gtk4-layer-shell` | 0.9     | Needs `gtk4` 0.11 and the C library.  |
| `tracing`          | 0.1     | Logging.                              |

## 3. Themes

### 3.1. Nomarchy theme

Nomarchy writes the current theme to
`~/.config/nomarchy/current/colors.toml`. The file has the same format as the
Omarchy `colors.toml` file. The file `~/.config/nomarchy/current/name` has the
name of the theme. tmploc reads the Nomarchy theme before the Omarchy theme.

### 3.2. Omarchy theme

The current theme is in this directory:

```
~/.local/state/omarchy/current/theme/
```

On this system, this path is a real directory. It is not a symbolic
link. Omarchy writes new files into it when you change the theme.

These files are important for tmploc:

| File                                           | Content                         |
| ---------------------------------------------- | ------------------------------- |
| `~/.local/state/omarchy/current/theme.name`    | The name of the current theme.  |
| `~/.local/state/omarchy/current/theme.generation` | A value that changes at each theme change. |
| `~/.local/state/omarchy/current/theme/colors.toml` | The palette of the theme.   |

The `colors.toml` file is flat TOML. All values are strings. It has these
keys:

- `mode`: `"dark"` or `"light"`.
- `accent`, `selection`, `selection_foreground`, `muted`.
- `background`, `dark_background`, `darker_background`,
  `lighter_background`.
- `foreground`, `dark_foreground`, `light_foreground`,
  `bright_foreground`.
- `red`, `yellow`, `orange`, `green`, `cyan`, `blue`, `magenta`, `brown`.
- `bright_red`, `bright_yellow`, `bright_green`, `bright_cyan`,
  `bright_blue`, `bright_magenta`.

The color values use the `#rrggbb` format.

> **NOTE:** Do not think that all themes have all of these keys. Use a
> fallback value for each key that is not available.

To find a theme change, monitor the `theme.generation` file. Omarchy
changes this file after it writes the theme files. Thus, tmploc does not
read a theme that is only partially written.

## 4. Hyprland

Omarchy 4 uses Lua for the Hyprland configuration. The files are in
`~/.config/hypr/`. Personal key bindings are in
`~/.config/hypr/bindings.lua`.

A binding that runs a command has this format:

```lua
o.bind("ALT + SPACE", "tmploc launcher", "tmploc toggle")
```

The Omarchy default configuration binds Alt + Space to dictation. To use
Alt + Space for tmploc, remove that binding first:

```lua
hl.unbind("ALT + SPACE")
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

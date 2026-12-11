//! Theme loading and semantic color tokens.
//!
//! The raw palette comes from the active Nomarchy or Omarchy theme. It is mapped to a
//! small set of semantic tokens that the stylesheet uses. A theme that
//! lacks a key, or no theme at all, falls back to a built-in palette.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::path::PathBuf;

use crate::config::{ThemeConfig, ThemeMode};
use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// The colors that `[theme.colors]` can replace.
pub const COLOR_NAMES: &[&str] = &[
    "background",
    "surface",
    "surface-elevated",
    "foreground",
    "foreground-muted",
    "accent",
    "selection",
    "border",
    "success",
    "warning",
    "error",
];

impl Rgb {
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        let hex = match hex.len() {
            6 => hex.to_owned(),
            // #rgb
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            // #rrggbbaa: ignore the alpha
            8 => hex[..6].to_owned(),
            _ => return None,
        };
        let value = u32::from_str_radix(&hex, 16).ok()?;
        Some(Self {
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
        })
    }

    /// Mixes `other` into `self`. `amount` 0.0 gives `self`, 1.0 `other`.
    pub fn mix(self, other: Self, amount: f64) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let channel =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * amount).round() as u8;
        Self {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
        }
    }

    /// Relative luminance, 0.0 (black) to 1.0 (white).
    pub fn luminance(self) -> f64 {
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// The raw palette of a theme: key to color, plus the mode if known.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Palette {
    pub colors: BTreeMap<String, Rgb>,
    pub dark: Option<bool>,
}

impl Palette {
    /// Parses an Omarchy `colors.toml`. Keys with values that are not
    /// colors are skipped. Returns `None` if the text is not TOML or has
    /// neither a background nor a foreground.
    pub fn parse_colors_toml(text: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(text).ok()?;
        let mut palette = Self::default();
        for (key, value) in &table {
            match (key.as_str(), value) {
                ("mode", toml::Value::String(mode)) => {
                    palette.dark = match mode.as_str() {
                        "dark" => Some(true),
                        "light" => Some(false),
                        _ => None,
                    };
                }
                (_, toml::Value::String(s)) => {
                    if let Some(rgb) = Rgb::parse(s) {
                        palette.colors.insert(key.clone(), rgb);
                    }
                }
                _ => {}
            }
        }
        (palette.colors.contains_key("background") || palette.colors.contains_key("foreground"))
            .then_some(palette)
    }

    fn get(&self, key: &str) -> Option<Rgb> {
        self.colors.get(key).copied()
    }

    fn first(&self, keys: &[&str]) -> Option<Rgb> {
        keys.iter().find_map(|k| self.get(k))
    }
}

/// The semantic colors that the stylesheet uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// Opacity of the large surfaces (0.5 to 1.0).
    pub opacity: f64,
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_elevated: Rgb,
    pub foreground: Rgb,
    pub foreground_muted: Rgb,
    pub accent: Rgb,
    pub selection: Rgb,
    pub border: Rgb,
    pub success: Rgb,
    pub warning: Rgb,
    pub error: Rgb,
}

#[cfg(test)]
pub const TOKEN_NAMES: &[&str] = &[
    "background",
    "surface",
    "surface-elevated",
    "foreground",
    "foreground-muted",
    "accent",
    "selection",
    "border",
    "success",
    "warning",
    "error",
];

const FALLBACK_DARK: (Rgb, Rgb, Rgb) = (
    Rgb {
        r: 0x1c,
        g: 0x1c,
        b: 0x22,
    },
    Rgb {
        r: 0xd8,
        g: 0xd8,
        b: 0xde,
    },
    Rgb {
        r: 0x7a,
        g: 0xa2,
        b: 0xf7,
    },
);

const FALLBACK_LIGHT: (Rgb, Rgb, Rgb) = (
    Rgb {
        r: 0xf6,
        g: 0xf6,
        b: 0xf8,
    },
    Rgb {
        r: 0x22,
        g: 0x22,
        b: 0x28,
    },
    Rgb {
        r: 0x2f,
        g: 0x6f,
        b: 0xe0,
    },
);

impl Tokens {
    pub fn from_palette(palette: Option<&Palette>, config: &ThemeConfig) -> Self {
        let empty = Palette::default();
        let p = palette.unwrap_or(&empty);

        let palette_dark = p
            .dark
            .or_else(|| p.get("background").map(|bg| bg.luminance() < 0.4));
        let dark = match config.mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::Auto => palette_dark.unwrap_or(true),
        };
        // If the user forces a mode that differs from the theme, the theme
        // colors do not fit; use the fallback palette for that mode. The
        // accent of the theme stays, so the launcher still matches it.
        let theme_accent = p.first(&["accent", "blue"]);
        let p = if palette_dark.is_some_and(|d| d != dark) {
            &empty
        } else {
            p
        };

        let (fb_bg, fb_fg, fb_accent) = if dark { FALLBACK_DARK } else { FALLBACK_LIGHT };
        let background = p.get("background").unwrap_or(fb_bg);
        let foreground = p.get("foreground").unwrap_or(fb_fg);
        let accent = theme_accent.unwrap_or(fb_accent);

        let surface = p.get("lighter_background").map_or_else(
            || background.mix(foreground, 0.06),
            |c| background.mix(c, 0.5),
        );
        let surface_elevated = background.mix(foreground, 0.10);
        let foreground_muted = p
            .get("dark_foreground")
            .unwrap_or_else(|| foreground.mix(background, 0.4));
        let selection = p
            .first(&["selection", "lighter_background"])
            .filter(|s| *s != background)
            .unwrap_or_else(|| background.mix(accent, 0.22));
        let border = background.mix(foreground, 0.14);

        let mut tokens = Self {
            dark,
            opacity: config.opacity.clamp(0.5, 1.0),
            background,
            surface,
            surface_elevated,
            foreground,
            foreground_muted,
            accent,
            selection,
            border,
            success: p.first(&["green", "bright_green"]).unwrap_or(Rgb {
                r: 0x6c,
                g: 0xc0,
                b: 0x7a,
            }),
            warning: p.first(&["yellow", "bright_yellow"]).unwrap_or(Rgb {
                r: 0xe0,
                g: 0xb0,
                b: 0x50,
            }),
            error: p.first(&["red", "bright_red"]).unwrap_or(Rgb {
                r: 0xe0,
                g: 0x60,
                b: 0x6a,
            }),
        };

        for (name, value) in &config.colors {
            match Rgb::parse(value) {
                Some(rgb) => {
                    if !tokens.set(name, rgb) {
                        tracing::warn!("theme.colors: unknown color name '{name}'");
                    }
                }
                None => tracing::warn!("theme.colors.{name}: '{value}' is not a #rrggbb color"),
            }
        }
        tokens
    }

    fn set(&mut self, name: &str, rgb: Rgb) -> bool {
        let slot = match name.replace('_', "-").as_str() {
            "background" => &mut self.background,
            "surface" => &mut self.surface,
            "surface-elevated" => &mut self.surface_elevated,
            "foreground" => &mut self.foreground,
            "foreground-muted" => &mut self.foreground_muted,
            "accent" => &mut self.accent,
            "selection" => &mut self.selection,
            "border" => &mut self.border,
            "success" => &mut self.success,
            "warning" => &mut self.warning,
            "error" => &mut self.error,
            _ => return false,
        };
        *slot = rgb;
        true
    }

    /// GTK CSS color definitions, one `@define-color` per token.
    pub fn css_definitions(&self) -> String {
        let pairs = [
            ("tl_background", self.background),
            ("tl_surface", self.surface),
            ("tl_surface_elevated", self.surface_elevated),
            ("tl_foreground", self.foreground),
            ("tl_foreground_muted", self.foreground_muted),
            ("tl_accent", self.accent),
            ("tl_selection", self.selection),
            ("tl_border", self.border),
            ("tl_success", self.success),
            ("tl_warning", self.warning),
            ("tl_error", self.error),
        ];
        let mut css = String::new();
        for (name, rgb) in pairs {
            let _ = writeln!(css, "@define-color {name} {rgb};");
        }
        // See-through versions of the large surfaces. Hyprland blurs what
        // is behind them if a layer rule asks for it.
        let glass = [
            ("tl_glass", self.background, self.opacity),
            ("tl_glass_surface", self.surface, self.opacity * 0.7),
            (
                "tl_glass_elevated",
                self.surface_elevated,
                (self.opacity + 0.08).min(1.0),
            ),
        ];
        for (name, rgb, alpha) in glass {
            let _ = writeln!(
                css,
                "@define-color {name} rgba({},{},{},{alpha:.3});",
                rgb.r, rgb.g, rgb.b
            );
        }
        css
    }
}

/// Where the active theme came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Nomarchy { name: String, path: PathBuf },
    Omarchy { name: String, path: PathBuf },
    Fallback { reason: String },
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nomarchy { name, path } | Self::Omarchy { name, path } => {
                write!(f, "{name} ({})", paths::display(path))
            }
            Self::Fallback { reason } => write!(f, "built-in fallback ({reason})"),
        }
    }
}

/// The files that the active theme can come from, best first.
pub fn candidate_palette_files() -> Vec<PathBuf> {
    vec![
        // nomarchy-theme-set writes this file in the Omarchy format.
        paths::nomarchy_current_dir().join("colors.toml"),
        paths::omarchy_state_dir().join("current/theme/colors.toml"),
        // Layout of Omarchy versions before 4.
        paths::omarchy_config_dir().join("current/theme/colors.toml"),
    ]
}

/// The files to watch for theme changes.
pub fn watch_files() -> Vec<PathBuf> {
    vec![
        paths::nomarchy_current_dir().join("colors.toml"),
        paths::omarchy_state_dir().join("current/theme.generation"),
        paths::omarchy_state_dir().join("current/theme/colors.toml"),
        paths::omarchy_config_dir().join("current/theme/colors.toml"),
    ]
}

fn theme_name(colors_file: &std::path::Path) -> String {
    if colors_file.starts_with(paths::nomarchy_current_dir()) {
        return colors_file
            .parent()
            .and_then(|dir| std::fs::read_to_string(dir.join("name")).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".into());
    }
    let current = colors_file.parent().and_then(|p| p.parent());
    current
        .and_then(|dir| std::fs::read_to_string(dir.join("theme.name")).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            // Older layouts: current/theme is a symlink to the theme directory.
            colors_file
                .parent()
                .and_then(|p| std::fs::canonicalize(p).ok())
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        })
        .unwrap_or_else(|| "unknown".into())
}

/// Loads the active palette. A Nomarchy theme comes before an Omarchy theme.
pub fn load_active() -> (Option<Palette>, Source) {
    let mut reason = "no Nomarchy or Omarchy theme found".to_owned();
    for path in candidate_palette_files() {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                if let Some(palette) = Palette::parse_colors_toml(&text) {
                    let name = theme_name(&path);
                    let source = if path.starts_with(paths::nomarchy_current_dir()) {
                        Source::Nomarchy { name, path }
                    } else {
                        Source::Omarchy { name, path }
                    };
                    return (Some(palette), source);
                }
                reason = format!("{} has no usable colors", paths::display(&path));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => reason = format!("{}: {e}", paths::display(&path)),
        }
    }
    tracing::warn!("using the fallback palette: {reason}");
    (None, Source::Fallback { reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forced_mode_keeps_the_theme_accent() {
        let palette = Palette::parse_colors_toml(
            "background = \"#101010\"\nforeground = \"#eeeeee\"\naccent = \"#ff8800\"\n",
        )
        .unwrap();
        let config = crate::config::ThemeConfig {
            mode: crate::config::ThemeMode::Light,
            ..Default::default()
        };
        let tokens = Tokens::from_palette(Some(&palette), &config);
        assert!(!tokens.dark);
        assert_eq!(tokens.accent, Rgb::parse("#ff8800").unwrap());
        assert_ne!(tokens.background, Rgb::parse("#101010").unwrap());
    }

    const SAMPLE: &str = r##"
# Generated by Aether for Omarchy v4.
mode = "dark"
accent = "#89b4fa"
selection = "#353543"
background = "#1e1e2e"
lighter_background = "#353543"
foreground = "#cdd6f4"
dark_foreground = "#9aa1b7"
red = "#f38ba8"
green = "#a6e3a1"
yellow = "#f9e2af"
not_a_color = "banana"
"##;

    #[test]
    fn parses_hex_forms() {
        assert_eq!(
            Rgb::parse("#1e1e2e"),
            Some(Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e
            })
        );
        assert_eq!(
            Rgb::parse("#fff"),
            Some(Rgb {
                r: 255,
                g: 255,
                b: 255
            })
        );
        assert_eq!(
            Rgb::parse("#11223344"),
            Some(Rgb {
                r: 0x11,
                g: 0x22,
                b: 0x33
            })
        );
        assert_eq!(Rgb::parse("1e1e2e"), None);
        assert_eq!(Rgb::parse("#zzzzzz"), None);
    }

    #[test]
    fn mix_ends_are_exact() {
        let a = Rgb { r: 0, g: 0, b: 0 };
        let b = Rgb {
            r: 200,
            g: 100,
            b: 50,
        };
        assert_eq!(a.mix(b, 0.0), a);
        assert_eq!(a.mix(b, 1.0), b);
        assert_eq!(
            a.mix(b, 0.5),
            Rgb {
                r: 100,
                g: 50,
                b: 25
            }
        );
    }

    #[test]
    fn parses_omarchy_colors() {
        let palette = Palette::parse_colors_toml(SAMPLE).unwrap();
        assert_eq!(palette.dark, Some(true));
        assert_eq!(palette.colors["accent"].to_string(), "#89b4fa");
        assert!(!palette.colors.contains_key("not_a_color"));
    }

    #[test]
    fn malformed_palettes_are_rejected() {
        assert!(Palette::parse_colors_toml("this is = = not toml").is_none());
        assert!(Palette::parse_colors_toml("accent = \"#ffffff\"").is_none());
    }

    #[test]
    fn tokens_follow_the_palette() {
        let palette = Palette::parse_colors_toml(SAMPLE).unwrap();
        let tokens = Tokens::from_palette(Some(&palette), &ThemeConfig::default());
        assert!(tokens.dark);
        assert_eq!(tokens.background.to_string(), "#1e1e2e");
        assert_eq!(tokens.accent.to_string(), "#89b4fa");
        assert_eq!(tokens.error.to_string(), "#f38ba8");
        assert_eq!(tokens.foreground_muted.to_string(), "#9aa1b7");
    }

    #[test]
    fn missing_palette_uses_fallback() {
        let tokens = Tokens::from_palette(None, &ThemeConfig::default());
        assert!(tokens.dark);
        assert_eq!(tokens.background, FALLBACK_DARK.0);
    }

    #[test]
    fn light_mode_is_detected_from_background() {
        let palette =
            Palette::parse_colors_toml("background = \"#fafafa\"\nforeground = \"#222222\"")
                .unwrap();
        let tokens = Tokens::from_palette(Some(&palette), &ThemeConfig::default());
        assert!(!tokens.dark);
    }

    #[test]
    fn overrides_win_and_bad_overrides_are_ignored() {
        let palette = Palette::parse_colors_toml(SAMPLE).unwrap();
        let mut config = ThemeConfig::default();
        config.colors.insert("accent".into(), "#ff8800".into());
        config
            .colors
            .insert("surface_elevated".into(), "#000000".into());
        config.colors.insert("sparkle".into(), "#123456".into());
        config.colors.insert("border".into(), "orange".into());
        let tokens = Tokens::from_palette(Some(&palette), &config);
        assert_eq!(tokens.accent.to_string(), "#ff8800");
        assert_eq!(tokens.surface_elevated.to_string(), "#000000");
        assert_ne!(tokens.border.to_string(), "orange");
    }

    #[test]
    fn forced_mode_against_theme_uses_fallback() {
        let palette = Palette::parse_colors_toml(SAMPLE).unwrap();
        let config = ThemeConfig {
            mode: ThemeMode::Light,
            ..ThemeConfig::default()
        };
        let tokens = Tokens::from_palette(Some(&palette), &config);
        assert!(!tokens.dark);
        assert_eq!(tokens.background, FALLBACK_LIGHT.0);
    }

    #[test]
    fn css_defines_every_token() {
        let css = Tokens::from_palette(None, &ThemeConfig::default()).css_definitions();
        assert!(css.contains("tl_glass rgba(28,28,34,1.000)"), "{css}");
        for name in TOKEN_NAMES {
            assert!(
                css.contains(&format!("tl_{} ", name.replace('-', "_"))),
                "{name}"
            );
        }
    }
}

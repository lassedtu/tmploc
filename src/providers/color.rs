//! Color tools: type a color as HEX, RGB or HSL, and copy it in a
//! different format. "Pick Color" picks a color from the screen with
//! hyprpicker.

// Color formulas use the usual one-letter names (r, g, b, h, s, l).
#![allow(clippy::many_single_char_names)]

use crate::search::{Action, ActionKind, Category, Icon, Item};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// 0.0 to 1.0.
    pub alpha: f64,
}

fn clamp_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Reads a number, or a percentage of `full`.
fn component(text: &str, full: f64) -> Option<f64> {
    let text = text.trim();
    let value = match text.strip_suffix('%') {
        Some(p) => p.trim().parse::<f64>().ok()? / 100.0 * full,
        None => text.parse::<f64>().ok()?,
    };
    value.is_finite().then_some(value)
}

fn parse_alpha(text: Option<&&str>) -> Option<f64> {
    match text {
        None => Some(1.0),
        Some(t) => Some(component(t, 1.0)?.clamp(0.0, 1.0)),
    }
}

/// The parts of `name(a, b, c)` or `name(a b c / d)`.
fn function_args<'a>(text: &'a str, names: &[&str]) -> Option<Vec<&'a str>> {
    let lower_open = text.find('(')?;
    let name = text[..lower_open].trim().to_lowercase();
    if !names.contains(&name.as_str()) {
        return None;
    }
    let inner = text[lower_open + 1..].strip_suffix(')')?;
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    (3..=4).contains(&parts.len()).then_some(parts)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let h = h.rem_euclid(360.0) / 360.0;
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f64| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0))
}

impl Color {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some(hex) = text.strip_prefix('#') {
            return Self::from_hex(hex);
        }
        if let Some(parts) = function_args(text, &["rgb", "rgba"]) {
            return Some(Self {
                r: clamp_byte(component(parts[0], 255.0)?),
                g: clamp_byte(component(parts[1], 255.0)?),
                b: clamp_byte(component(parts[2], 255.0)?),
                alpha: parse_alpha(parts.get(3))?,
            });
        }
        if let Some(parts) = function_args(text, &["hsl", "hsla"]) {
            let h = parts[0].trim_end_matches("deg").parse::<f64>().ok()?;
            // "50" without % means 50 %, as in CSS.
            let percent = |raw: &str| -> Option<f64> {
                let v = component(raw, 1.0)?;
                let v = if raw.trim().ends_with('%') {
                    v
                } else {
                    v / 100.0
                };
                Some(v.clamp(0.0, 1.0))
            };
            let (s, l) = (percent(parts[1])?, percent(parts[2])?);
            let (r, g, b) = hsl_to_rgb(h, s, l);
            return Some(Self {
                r: clamp_byte(r * 255.0),
                g: clamp_byte(g * 255.0),
                b: clamp_byte(b * 255.0),
                alpha: parse_alpha(parts.get(3))?,
            });
        }
        None
    }

    fn from_hex(hex: &str) -> Option<Self> {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let expanded: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => hex.to_owned(),
            _ => return None,
        };
        let byte = |i: usize| u8::from_str_radix(&expanded[i..i + 2], 16).ok();
        Some(Self {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            alpha: if expanded.len() == 8 {
                f64::from(byte(6)?) / 255.0
            } else {
                1.0
            },
        })
    }

    pub fn hex(&self) -> String {
        if self.alpha < 1.0 {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                self.r,
                self.g,
                self.b,
                clamp_byte(self.alpha * 255.0)
            )
        } else {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        }
    }

    fn alpha_text(&self) -> String {
        let text = format!("{:.2}", self.alpha);
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }

    pub fn rgb(&self) -> String {
        if self.alpha < 1.0 {
            format!(
                "rgba({}, {}, {}, {})",
                self.r,
                self.g,
                self.b,
                self.alpha_text()
            )
        } else {
            format!("rgb({}, {}, {})", self.r, self.g, self.b)
        }
    }

    pub fn hsl_values(&self) -> (f64, f64, f64) {
        let (r, g, b) = (
            f64::from(self.r) / 255.0,
            f64::from(self.g) / 255.0,
            f64::from(self.b) / 255.0,
        );
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = f64::midpoint(max, min);
        if (max - min).abs() < f64::EPSILON {
            return (0.0, 0.0, l);
        }
        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let h = if (max - r).abs() < f64::EPSILON {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if (max - g).abs() < f64::EPSILON {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, s, l)
    }

    pub fn hsl(&self) -> String {
        let (h, s, l) = self.hsl_values();
        let (h, s, l) = (h.round(), (s * 100.0).round(), (l * 100.0).round());
        if self.alpha < 1.0 {
            format!("hsla({h}, {s}%, {l}%, {})", self.alpha_text())
        } else {
            format!("hsl({h}, {s}%, {l}%)")
        }
    }

    /// The relative luminance (WCAG), 0.0 to 1.0.
    pub fn luminance(&self) -> f64 {
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }
}

/// The color items for a query that is a color.
pub fn items(query: &str) -> Vec<Item> {
    let Some(color) = Color::parse(query) else {
        return Vec::new();
    };
    let contrast_white = 1.05 / (color.luminance() + 0.05);
    let contrast_black = (color.luminance() + 0.05) / 0.05;
    let formats = [
        ("HEX", color.hex()),
        ("RGB", color.rgb()),
        ("HSL", color.hsl()),
    ];
    formats
        .into_iter()
        .enumerate()
        .map(|(i, (name, value))| Item {
            id: format!("color:{i}"),
            title: value.clone(),
            subtitle: if i == 0 {
                format!(
                    "{name} · contrast {contrast_white:.1}:1 with white, {contrast_black:.1}:1 with black"
                )
            } else {
                name.to_owned()
            },
            icon: Icon::Color(color.r, color.g, color.b),
            category: Category::Color,
            keywords: Vec::new(),
            actions: vec![Action::new(format!("Copy {name}"), ActionKind::Copy(value))],
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "Color",
        })
        .collect()
}

/// Runs hyprpicker and gives the color as `#rrggbb`. `None` if the user
/// cancels the pick.
pub fn pick() -> Result<Option<String>, String> {
    let output = std::process::Command::new("hyprpicker")
        .args(["--format=hex", "--lowercase-hex", "--quiet", "--no-fancy"])
        .output()
        .map_err(|e| format!("Could not run hyprpicker: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let color = text
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with('#') && Color::parse(l).is_some())
        .map(str::to_owned);
    Ok(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(text: &str) -> Color {
        Color::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn parses_formats() {
        assert_eq!(c("#ff8800").rgb(), "rgb(255, 136, 0)");
        assert_eq!(c("#F80").hex(), "#ff8800");
        assert_eq!(c("rgb(255, 136, 0)").hex(), "#ff8800");
        assert_eq!(c("rgb(100% 0% 0%)").hex(), "#ff0000");
        assert_eq!(c("hsl(32, 100%, 50%)").hex(), "#ff8800");
        assert_eq!(c("hsl(120 100 25)").hex(), "#008000");
        assert_eq!(c("rgba(0, 0, 0, 0.5)").hex(), "#00000080");
        assert_eq!(c("#00000080").rgb(), "rgba(0, 0, 0, 0.5)");
        for bad in [
            "#ff888",
            "#ggg",
            "rgb(1,2)",
            "red",
            "ff8800",
            "hsl(a, b, c)",
        ] {
            assert!(Color::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn converts_to_hsl() {
        assert_eq!(c("#ff8800").hsl(), "hsl(32, 100%, 50%)");
        assert_eq!(c("#808080").hsl(), "hsl(0, 0%, 50%)");
        assert_eq!(c("#3366cc").hsl(), "hsl(220, 60%, 50%)");
    }

    #[test]
    fn items_have_three_formats_and_contrast() {
        let items = items("#ffffff");
        assert_eq!(items.len(), 3);
        assert!(items[0].subtitle.contains("1.0:1 with white"));
        assert!(items[0].subtitle.contains("21.0:1 with black"));
        assert!(super::items("hello").is_empty());
    }
}

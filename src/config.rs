//! User configuration, loaded from `~/.config/tmploc/config.toml`.
//!
//! Every key is optional. Unknown keys are ignored so that an old or a new
//! config file never stops the launcher from working.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::paths;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub launcher: LauncherConfig,
    pub providers: ProvidersConfig,
    pub search: SearchConfig,
    pub theme: ThemeConfig,
    pub files: FilesConfig,
    pub quicklinks: Vec<Quicklink>,
    pub clipboard: ClipboardConfig,
    pub updates: UpdatesConfig,
    pub currency: CurrencyConfig,
    pub pomodoro: PomodoroConfig,
    pub web_search: WebSearchConfig,
    pub extensions: ExtensionsConfig,
    pub snippets: Vec<Snippet>,
    /// User-defined commands. In the file, each is a `[[commands]]` table.
    #[serde(rename = "commands")]
    pub scripts: Vec<Script>,
    /// More names for applications. The key is the application name or
    /// its desktop id, for example `firefox` or `org.gnome.Nautilus`.
    pub aliases: BTreeMap<String, Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launcher: LauncherConfig::default(),
            providers: ProvidersConfig::default(),
            search: SearchConfig::default(),
            theme: ThemeConfig::default(),
            files: FilesConfig::default(),
            quicklinks: default_quicklinks(),
            clipboard: ClipboardConfig::default(),
            updates: UpdatesConfig::default(),
            currency: CurrencyConfig::default(),
            pomodoro: PomodoroConfig::default(),
            web_search: WebSearchConfig::default(),
            extensions: ExtensionsConfig::default(),
            snippets: Vec::new(),
            scripts: Vec::new(),
            aliases: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct LauncherConfig {
    /// Width in logical pixels. It shrinks on small screens.
    pub width: i32,
    /// Maximum height in logical pixels. It shrinks on small screens.
    pub height: i32,
    /// Maximum number of results in the list.
    pub max_results: usize,
    /// Distance from the top of the screen, as a fraction of its height.
    /// `None` centers the launcher vertically.
    pub top_offset: Option<f64>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            width: 680,
            height: 440,
            max_results: 50,
            top_offset: Some(0.22),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct ProvidersConfig {
    pub applications: bool,
    pub commands: bool,
    pub calculator: bool,
    pub conversion: bool,
    pub quicklinks: bool,
    pub files: bool,
    /// Lock, log out, suspend, reboot and shut down.
    pub system: bool,
    /// Open windows and workspaces (Hyprland).
    pub windows: bool,
    /// Currency conversion. Downloads exchange rates when you use it.
    pub currency: bool,
    /// Color conversion for queries such as #ff8800.
    pub color: bool,
    /// The hosts in ~/.ssh/config.
    pub ssh: bool,
    /// Developer utilities: uuid, base64, sha256, url, Unix time.
    pub developer: bool,
    /// A "Search the web" result at the end of the results.
    pub web: bool,
}

impl Default for ProvidersConfig {
    fn default() -> Self {
        Self {
            applications: true,
            commands: true,
            calculator: true,
            conversion: true,
            quicklinks: true,
            files: true,
            system: true,
            windows: true,
            currency: true,
            color: true,
            ssh: true,
            developer: true,
            web: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SearchConfig {
    /// Let recent and frequent use raise results.
    pub use_history: bool,
    /// Number of recent items on the empty-query view.
    pub recent_items: usize,
    /// Minimum query length before file results show.
    pub file_min_chars: usize,
    /// Keep past queries for Ctrl+Up and Ctrl+Down.
    pub query_history: bool,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            use_history: true,
            recent_items: 8,
            file_min_chars: 2,
            query_history: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThemeConfig {
    /// `auto` (default), `dark` or `light`.
    pub mode: ThemeMode,
    /// Opacity of the launcher background, 0.5 to 1.0 (default 0.72, the
    /// same glass as the Nomarchy panels). 1.0 is solid.
    pub opacity: f64,
    /// Semantic color overrides, for example `accent = "#ff8800"`.
    pub colors: BTreeMap<String, String>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            mode: ThemeMode::default(),
            opacity: 0.72,
            colors: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct FilesConfig {
    /// Directories to index. `~` is expanded.
    pub roots: Vec<String>,
    /// Directory or file names to skip anywhere in the tree.
    pub exclude: Vec<String>,
    pub include_hidden: bool,
    pub max_depth: usize,
    pub max_entries: usize,
}

impl Default for FilesConfig {
    fn default() -> Self {
        Self {
            roots: vec!["~".into()],
            exclude: [
                "node_modules",
                "target",
                "__pycache__",
                ".git",
                ".cache",
                "venv",
                ".venv",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            include_hidden: false,
            max_depth: 8,
            max_entries: 200_000,
        }
    }
}

impl FilesConfig {
    pub fn root_paths(&self) -> Vec<PathBuf> {
        self.roots.iter().map(|r| paths::expand_tilde(r)).collect()
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ClipboardConfig {
    /// Keep a history of copied text. On by default, because Nomarchy
    /// opens it with SUPER + CTRL + V.
    pub enabled: bool,
    /// The maximum number of entries.
    pub max_items: usize,
    /// Entries older than this are deleted.
    pub retention_days: u32,
    /// Longer texts are not saved.
    pub max_chars: usize,
    /// Texts that contain one of these (case does not matter) are not saved.
    pub ignore: Vec<String>,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_items: 200,
            retention_days: 7,
            max_chars: 20_000,
            ignore: vec!["-----BEGIN".into(), "PRIVATE KEY".into()],
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CurrencyConfig {
    /// The currency for queries without a target, for example "DKK".
    /// Empty: the currency of the locale.
    pub default: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ExtensionsConfig {
    /// Load the extensions in ~/.config/tmploc/extensions/.
    pub enabled: bool,
    /// The names of extensions not to load.
    pub disabled: Vec<String>,
}

impl Default for ExtensionsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            disabled: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct WebSearchConfig {
    /// An engine name (duckduckgo, google, ...) or an https URL with
    /// {query}.
    pub engine: String,
}

impl Default for WebSearchConfig {
    fn default() -> Self {
        Self {
            engine: "duckduckgo".into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PomodoroConfig {
    pub focus_minutes: u32,
    pub break_minutes: u32,
    /// Show a notification when a session ends.
    pub notify: bool,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self {
            focus_minutes: 25,
            break_minutes: 5,
            notify: true,
        }
    }
}

/// The release source of the official builds: the `latest.json` file of
/// the newest GitHub release, and the public key that signs it.
pub const RELEASE_URL: &str =
    "https://github.com/lassedtu/tmploc/releases/latest/download/latest.json";
pub const RELEASE_PUBLIC_KEY: &str = "RWT6zdypOOd4f5R3ufMQgI5jzOV86b7xD/wy7SnXiRB42FGiwe3z9ijZ";

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdatesConfig {
    /// Look for a new release in the background.
    pub check: bool,
    /// The minimum time between two background checks.
    pub interval_hours: u64,
    /// The URL of the `latest.json` release file.
    pub url: String,
    /// The minisign public key that signs the release file.
    pub public_key: String,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            check: true,
            interval_hours: 24,
            url: RELEASE_URL.into(),
            public_key: RELEASE_PUBLIC_KEY.into(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Snippet {
    pub name: String,
    /// The text. `{date}`, `{time}` and `{datetime}` are filled in.
    pub text: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Script {
    pub title: String,
    /// The program and its arguments. No shell is used. An argument can
    /// contain `{query}`: the text typed after the alias.
    pub command: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The working directory. `~` is expanded. Default: the home directory.
    pub cwd: Option<String>,
    /// Run the command in a terminal window.
    #[serde(default)]
    pub terminal: bool,
    /// Ask for a second Enter before the command runs.
    #[serde(default)]
    pub confirm: bool,
    /// What to do with the standard output.
    #[serde(default)]
    pub output: ScriptOutput,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScriptOutput {
    /// Discard it. Errors still show as a notification.
    #[default]
    None,
    /// Show it in a notification.
    Notify,
    /// Copy it to the clipboard.
    Copy,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Quicklink {
    pub title: String,
    /// A URL (`https://...`) or a local path (`~/...`).
    pub target: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

fn default_quicklinks() -> Vec<Quicklink> {
    vec![
        Quicklink {
            title: "Hyprland configuration".into(),
            target: "~/.config/hypr".into(),
            aliases: vec!["hypr".into()],
        },
        Quicklink {
            title: "tmploc configuration".into(),
            target: "~/.config/tmploc".into(),
            aliases: vec!["config".into()],
        },
    ]
}

/// The result of a load. A broken file gives the defaults plus an error.
pub struct Loaded {
    pub config: Config,
    pub error: Option<String>,
}

pub fn load() -> Loaded {
    load_from(&paths::config_file())
}

pub fn load_from(path: &Path) -> Loaded {
    match std::fs::read_to_string(path) {
        Ok(text) => match parse(&text) {
            Ok(config) => Loaded {
                config,
                error: None,
            },
            Err(error) => {
                let error = format!("{}: {error}", paths::display(path));
                tracing::warn!("config error, using defaults: {error}");
                Loaded {
                    config: Config::default(),
                    error: Some(error),
                }
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded {
            config: Config::default(),
            error: None,
        },
        Err(e) => Loaded {
            config: Config::default(),
            error: Some(format!("{}: {e}", paths::display(path))),
        },
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let config: Config = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    validate(&config)?;
    Ok(config)
}

fn validate(config: &Config) -> Result<(), String> {
    for (name, value) in &config.theme.colors {
        if !crate::theme::COLOR_NAMES.contains(&name.replace('_', "-").as_str()) {
            return Err(format!(
                "theme.colors: '{name}' is not a color name. The names are: {}",
                crate::theme::COLOR_NAMES.join(", ")
            ));
        }
        if crate::theme::Rgb::parse(value).is_none() {
            return Err(format!(
                "theme.colors.{name}: '{value}' is not a #rrggbb color"
            ));
        }
    }
    if !(200..=4000).contains(&config.launcher.width) {
        return Err("launcher.width must be between 200 and 4000".into());
    }
    if !(150..=4000).contains(&config.launcher.height) {
        return Err("launcher.height must be between 150 and 4000".into());
    }
    if config.launcher.max_results == 0 {
        return Err("launcher.max_results must be 1 or more".into());
    }
    if let Some(offset) = config.launcher.top_offset
        && !(0.0..=0.9).contains(&offset)
    {
        return Err("launcher.top_offset must be between 0.0 and 0.9".into());
    }
    let default = config.currency.default.trim();
    if !default.is_empty() && crate::providers::currency::code(default).is_none() {
        return Err(format!(
            "currency.default: '{default}' is not a known currency"
        ));
    }
    if crate::providers::web::engine(&config.web_search.engine).is_none() {
        return Err(format!(
            "web_search.engine: '{}' is not a known engine or an https URL with {{query}}",
            config.web_search.engine
        ));
    }
    if !(1..=240).contains(&config.pomodoro.focus_minutes)
        || !(1..=240).contains(&config.pomodoro.break_minutes)
    {
        return Err("pomodoro.focus_minutes and break_minutes must be between 1 and 240".into());
    }
    if !(1..=720).contains(&config.updates.interval_hours) {
        return Err("updates.interval_hours must be between 1 and 720".into());
    }
    if config.clipboard.max_items == 0 || config.clipboard.max_items > 10_000 {
        return Err("clipboard.max_items must be between 1 and 10000".into());
    }
    if config.clipboard.retention_days == 0 {
        return Err("clipboard.retention_days must be 1 or more".into());
    }
    if !(0.5..=1.0).contains(&config.theme.opacity) {
        return Err("theme.opacity must be between 0.5 and 1.0".into());
    }
    for (i, snippet) in config.snippets.iter().enumerate() {
        if snippet.name.trim().is_empty() {
            return Err(format!("snippets entry {} needs a name", i + 1));
        }
    }
    for (i, script) in config.scripts.iter().enumerate() {
        if script.title.trim().is_empty() {
            return Err(format!("commands entry {} needs a title", i + 1));
        }
        if script.command.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!(
                "commands entry {} ({}) needs a command, for example [\"notify-send\", \"hi\"]",
                i + 1,
                script.title
            ));
        }
        if script.terminal && script.output != ScriptOutput::None {
            return Err(format!(
                "commands entry {} ({}): output does not work with terminal = true",
                i + 1,
                script.title
            ));
        }
    }
    for (i, link) in config.quicklinks.iter().enumerate() {
        if link.title.trim().is_empty() || link.target.trim().is_empty() {
            return Err(format!(
                "quicklinks entry {} needs a title and a target",
                i + 1
            ));
        }
    }
    Ok(())
}

/// The text of a new config file. All lines are comments, so the file
/// changes nothing until the user edits it.
pub const TEMPLATE: &str = r##"# tmploc configuration.
# Remove the "#" from a line to change a setting. Run "tmploc reload" or
# save the file to apply the changes.

# [launcher]
# width = 680
# height = 440
# max_results = 50
# top_offset = 0.22      # Fraction of the screen height. Remove to center.

# [providers]
# applications = true
# commands = true
# calculator = true
# conversion = true
# quicklinks = true
# files = true
# system = true             # Lock, log out, suspend, reboot, shut down.
# windows = true            # Open windows and workspaces.
# currency = true           # Currency conversion (downloads exchange rates).
# color = true              # Color conversion for queries such as #ff8800.
# ssh = true                # The hosts in ~/.ssh/config.
# developer = true          # uuid, base64, sha256, url and Unix time.
# web = true                # A "Search the web" result at the end.

# [search]
# use_history = true
# recent_items = 8
# file_min_chars = 2
# query_history = true   # Ctrl+Up and Ctrl+Down step through past queries.

# [theme]
# mode = "auto"          # "auto", "dark" or "light"
# opacity = 0.72         # 1.0 is solid. Lower values are see-through.
# [theme.colors]
# accent = "#89b4fa"     # Also: background, surface, foreground, border, ...

# [files]
# roots = ["~"]
# exclude = ["node_modules", "target", ".git", ".cache"]
# include_hidden = false
# max_depth = 8

# [clipboard]
# enabled = true         # Keep a history of copied text.
# max_items = 200
# retention_days = 7     # Entries older than this are deleted.
# max_chars = 20000      # Longer texts are not saved.
# ignore = ["-----BEGIN", "PRIVATE KEY"]   # Texts with these are not saved.

# [currency]
# default = ""             # For example "DKK". Empty: from the locale.

# [extensions]
# enabled = true           # Load ~/.config/tmploc/extensions/.
# disabled = []            # Names of extensions not to load.

# [web_search]
# engine = "duckduckgo"    # google, bing, brave, startpage, kagi, ecosia,
#                          # or "https://example.org/search?q={query}"

# [pomodoro]
# focus_minutes = 25
# break_minutes = 5
# notify = true            # Show a notification when a session ends.

# [updates]
# check = true             # Look for a new release in the background.
# interval_hours = 24      # The minimum time between two checks.
# url = ""                 # The URL of latest.json. Empty: the official source.
# public_key = ""          # The minisign public key of the source.

# [aliases]
# firefox = ["ff", "web"]   # Application name or desktop id.

# [[snippets]]
# name = "Email signature"
# text = "Best regards,\nMe"
# aliases = ["sig"]

# [[commands]]
# title = "Search GitHub"
# command = ["xdg-open", "https://github.com/search?q={query}"]
# aliases = ["gh"]          # Type "gh tmploc" to search for "tmploc".
# output = "none"           # "none", "notify" or "copy".
# terminal = false
# confirm = false

# [[quicklinks]]
# title = "GitHub"
# target = "https://github.com"
# aliases = ["gh"]
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(parse("").unwrap(), Config::default());
    }

    #[test]
    fn template_is_valid_and_changes_nothing() {
        assert_eq!(parse(TEMPLATE).unwrap(), Config::default());
    }

    #[test]
    fn partial_sections_keep_other_defaults() {
        let config = parse("[launcher]\nwidth = 800\n[providers]\nfiles = false\n").unwrap();
        assert_eq!(config.launcher.width, 800);
        assert_eq!(config.launcher.height, 440);
        assert!(!config.providers.files);
        assert!(config.providers.applications);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let config = parse("future_option = 1\n[launcher]\nsparkles = true\n").unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn quicklinks_replace_the_default_list() {
        let config = parse(
            "[[quicklinks]]\ntitle = \"GitHub\"\ntarget = \"https://github.com\"\naliases = [\"gh\"]\n",
        )
        .unwrap();
        assert_eq!(config.quicklinks.len(), 1);
        assert_eq!(config.quicklinks[0].aliases, vec!["gh"]);
    }

    #[test]
    fn aliases_are_parsed() {
        let config = parse("[aliases]\nfirefox = [\"ff\", \"web\"]\n").unwrap();
        assert_eq!(config.aliases["firefox"], vec!["ff", "web"]);
    }

    #[test]
    fn snippets_and_commands_are_parsed() {
        let config = parse(
            r#"
[[snippets]]
name = "Sig"
text = "Bye"

[[commands]]
title = "Uptime"
command = ["uptime", "-p"]
output = "notify"
"#,
        )
        .unwrap();
        assert_eq!(config.snippets[0].text, "Bye");
        assert_eq!(config.scripts[0].command, ["uptime", "-p"]);
        assert_eq!(config.scripts[0].output, ScriptOutput::Notify);
        assert!(parse("[[commands]]\ntitle = \"x\"\ncommand = []\n").is_err());
        assert!(
            parse("[[commands]]\ntitle = \"x\"\ncommand = [\"a\"]\nterminal = true\noutput = \"copy\"\n")
                .is_err()
        );
    }

    #[test]
    fn theme_colors_are_checked() {
        assert!(parse("[theme.colors]\naccent = \"#ff8800\"\n").is_ok());
        assert!(parse("[theme.colors]\nsurface_elevated = \"#112233\"\n").is_ok());
        assert!(parse("[theme.colors]\nacent = \"#ff8800\"\n").is_err());
        assert!(parse("[theme.colors]\naccent = \"orange\"\n").is_err());
    }

    #[test]
    fn invalid_values_are_errors() {
        assert!(parse("[launcher]\nwidth = 10\n").is_err());
        assert!(parse("[launcher]\nwidth = \"wide\"\n").is_err());
        assert!(parse("[[quicklinks]]\ntitle = \"\"\ntarget = \"x\"\n").is_err());
        assert!(parse("[theme]\nmode = \"purple\"\n").is_err());
        assert!(parse("[theme]\nopacity = 0.2\n").is_err());
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let loaded = load_from(Path::new("/nonexistent/tmploc/config.toml"));
        assert!(loaded.error.is_none());
        assert_eq!(loaded.config, Config::default());
    }
}

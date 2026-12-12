//! Extensions: folders in `~/.config/tmploc/extensions/` with an
//! `extension.toml` manifest.
//!
//! An extension can add commands (like `[[commands]]` in the settings)
//! and one search provider. A provider is a program. tmploc starts it
//! for each query that begins with the keyword of the provider, writes
//! a JSON request to its standard input and reads JSON results from its
//! standard output. The format is in `docs/extensions.md`.
//!
//! Extensions do not run inside tmploc. A slow or broken extension
//! cannot stop the launcher: tmploc stops a provider after its time
//! limit and ignores output that is not valid.

use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::config::{Script, ScriptOutput};
use crate::paths;
use crate::providers::scripts::{self, Run};
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// The API versions that this tmploc can use.
pub const SUPPORTED_API: &[u32] = &[1];
/// The version of the request that tmploc sends.
pub const API: u32 = 1;
const MAX_ITEMS: usize = 50;
const MAX_OUTPUT: u64 = 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u64 = 3000;
const MAX_TIMEOUT_MS: u64 = 10_000;
const DEFAULT_DELAY_MS: u64 = 150;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    api: u32,
    name: String,
    title: String,
    #[serde(default)]
    description: String,
    icon: Option<String>,
    #[serde(default)]
    commands: Vec<ManifestCommand>,
    provider: Option<ManifestProvider>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestCommand {
    title: String,
    #[serde(default)]
    subtitle: String,
    /// The program to run. A command has this or `query`.
    #[serde(default)]
    command: Vec<String>,
    /// Put this text in the search field, for example "nm theme ".
    query: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    icon: Option<String>,
    cwd: Option<String>,
    #[serde(default)]
    terminal: bool,
    #[serde(default)]
    confirm: bool,
    #[serde(default)]
    output: ScriptOutput,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestProvider {
    keyword: String,
    /// More words that start the provider, for example the full name.
    #[serde(default)]
    aliases: Vec<String>,
    command: Vec<String>,
    timeout_ms: Option<u64>,
    /// The pause in typing before the provider starts.
    delay_ms: Option<u64>,
}

/// A search provider of an extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    pub keyword: String,
    pub aliases: Vec<String>,
    pub argv: Vec<String>,
    pub timeout: Duration,
    pub delay: Duration,
}

impl Provider {
    /// The keyword and its aliases.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.keyword.as_str()).chain(self.aliases.iter().map(String::as_str))
    }
}

/// An extension that tmploc could read.
#[derive(Debug, Clone)]
pub struct Extension {
    pub name: String,
    pub title: String,
    pub description: String,
    pub dir: PathBuf,
    icon: Option<String>,
    commands: Vec<(Script, ManifestCommand)>,
    pub provider: Option<Provider>,
}

/// The result of reading the extensions folder.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub extensions: Vec<Extension>,
    /// A folder name and the reason why tmploc did not load it.
    pub errors: Vec<(String, String)>,
}

pub fn dir() -> PathBuf {
    paths::config_dir().join("extensions")
}

/// The user ID of this process.
fn my_uid() -> Option<u32> {
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

/// Other users must not be able to change the code that tmploc runs.
fn check_owner(path: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if Some(meta.uid()) != my_uid() {
        return Err(format!("{} has a different owner", paths::display(path)));
    }
    if meta.mode() & 0o022 != 0 {
        return Err(format!("other users can change {}", paths::display(path)));
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A program path that starts with `./` is in the extension folder.
fn resolve_argv(argv: &[String], dir: &Path) -> Result<Vec<String>, String> {
    let (program, args) = argv.split_first().ok_or("a command is empty")?;
    let program = match program.strip_prefix("./") {
        Some(rest) => {
            let path = dir.join(rest);
            check_owner(&path)?;
            path.to_string_lossy().into_owned()
        }
        None => program.clone(),
    };
    Ok(std::iter::once(program)
        .chain(args.iter().cloned())
        .collect())
}

fn load_one(dir: &Path) -> Result<Extension, String> {
    check_owner(dir)?;
    let path = dir.join("extension.toml");
    check_owner(&path)?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let manifest: Manifest = toml::from_str(&text).map_err(|e| e.to_string())?;
    if !SUPPORTED_API.contains(&manifest.api) {
        return Err(format!(
            "it needs extension API {}, but this tmploc has API {}. Update tmploc.",
            manifest.api, API
        ));
    }
    if !valid_name(&manifest.name) {
        return Err(format!(
            "the name '{}' must contain only a-z, 0-9 and -",
            manifest.name
        ));
    }
    let commands = manifest
        .commands
        .into_iter()
        .map(|c| {
            let command = match (&c.query, c.command.is_empty()) {
                (Some(_), true) => Vec::new(),
                (Some(_), false) => {
                    return Err(format!(
                        "the command '{}' has a command and a query",
                        c.title
                    ));
                }
                (None, _) => resolve_argv(&c.command, dir)?,
            };
            let script = Script {
                title: c.title.clone(),
                command,
                aliases: c.aliases.clone(),
                cwd: Some(
                    c.cwd
                        .clone()
                        .unwrap_or_else(|| dir.to_string_lossy().into_owned()),
                ),
                terminal: c.terminal,
                confirm: c.confirm,
                output: c.output,
            };
            Ok((script, c))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let provider = manifest
        .provider
        .map(|p| {
            let one_word = |text: &str| {
                let word = text.trim().to_lowercase();
                if word.is_empty() || word.contains(char::is_whitespace) {
                    Err("the provider keyword and its aliases must be one word".to_owned())
                } else {
                    Ok(word)
                }
            };
            Ok::<Provider, String>(Provider {
                keyword: one_word(&p.keyword)?,
                aliases: p
                    .aliases
                    .iter()
                    .map(|a| one_word(a))
                    .collect::<Result<_, String>>()?,
                argv: resolve_argv(&p.command, dir)?,
                timeout: Duration::from_millis(
                    p.timeout_ms
                        .unwrap_or(DEFAULT_TIMEOUT_MS)
                        .clamp(100, MAX_TIMEOUT_MS),
                ),
                delay: Duration::from_millis(p.delay_ms.unwrap_or(DEFAULT_DELAY_MS).clamp(0, 2000)),
            })
        })
        .transpose()?;
    Ok(Extension {
        name: manifest.name,
        title: manifest.title,
        description: manifest.description,
        dir: dir.to_owned(),
        icon: manifest.icon,
        commands,
        provider,
    })
}

/// Reads the extensions in `root`. `disabled` lists names to skip.
pub fn load(root: &Path, disabled: &[String]) -> Loaded {
    let mut loaded = Loaded::default();
    let Ok(entries) = std::fs::read_dir(root) else {
        return loaded;
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("extension.toml").exists())
        .collect();
    dirs.sort();
    for dir in dirs {
        let folder = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match load_one(&dir) {
            Ok(ext) if disabled.contains(&ext.name) => {}
            Ok(ext) => {
                if loaded.extensions.iter().any(|e| e.name == ext.name) {
                    loaded
                        .errors
                        .push((folder, format!("the name '{}' is used two times", ext.name)));
                } else if let Some(other) =
                    loaded
                        .extensions
                        .iter()
                        .find(|e| match (&e.provider, &ext.provider) {
                            (Some(a), Some(b)) => a.words().any(|w| b.words().any(|v| v == w)),
                            _ => false,
                        })
                {
                    loaded
                        .errors
                        .push((folder, format!("{} uses the same keyword", other.title)));
                } else {
                    loaded.extensions.push(ext);
                }
            }
            Err(e) => loaded.errors.push((folder, e)),
        }
    }
    for (folder, error) in &loaded.errors {
        tracing::warn!("extension {folder}: {error}");
    }
    loaded
}

/// A themed icon name, a picture in the extension folder, or a picture
/// at an absolute path (for example one that the provider made in a cache).
fn icon(name: Option<&str>, dir: &Path, fallback: &'static str) -> Icon {
    use gtk4::prelude::Cast;
    let file = |path: &Path| {
        Icon::Gio(gtk4::gio::FileIcon::new(&gtk4::gio::File::for_path(path)).upcast())
    };
    match name {
        Some(n) if n.starts_with("./") => file(&dir.join(&n[2..])),
        Some(n) if n.starts_with('/') => file(Path::new(n)),
        Some(n) if !n.is_empty() => Icon::Gio(gtk4::gio::ThemedIcon::new(n).upcast()),
        _ => Icon::Named(fallback),
    }
}

/// The commands of all extensions, for the catalog.
pub fn command_items(extensions: &[Extension]) -> Vec<Item> {
    let mut items = Vec::new();
    for ext in extensions {
        let scripts: Vec<Script> = ext.commands.iter().map(|(s, _)| s.clone()).collect();
        for ((mut item, (_, cmd)), i) in scripts::items(&scripts)
            .into_iter()
            .zip(&ext.commands)
            .zip(0..)
        {
            item.id = format!("ext:{}:{i}", ext.name);
            item.subtitle = if cmd.subtitle.is_empty() {
                ext.title.clone()
            } else {
                format!("{} · {}", ext.title, cmd.subtitle)
            };
            item.keywords.extend(cmd.keywords.iter().cloned());
            if let Some(query) = &cmd.query {
                item.actions = vec![Action::new("Open", ActionKind::SetQuery(query.clone()))];
            }
            item.icon = icon(
                cmd.icon.as_deref().or(ext.icon.as_deref()),
                &ext.dir,
                "application-x-addon",
            );
            item.category = Category::Extension;
            items.push(item);
        }
        // An item that types the keyword, so that the provider is easy
        // to find.
        if let Some(provider) = &ext.provider {
            items.push(Item {
                id: format!("ext:{}:search", ext.name),
                title: ext.title.clone(),
                subtitle: if ext.description.is_empty() {
                    format!("Type \"{} \" and a query", provider.keyword)
                } else {
                    format!("{} · keyword \"{}\"", ext.description, provider.keyword)
                },
                icon: icon(ext.icon.as_deref(), &ext.dir, "application-x-addon"),
                category: Category::Extension,
                keywords: vec![provider.keyword.clone(), ext.name.clone()],
                actions: vec![Action::new(
                    format!("Search {}", ext.title),
                    ActionKind::SetQuery(format!("{} ", provider.keyword)),
                )],
                track_usage: true,
                confirm: None,
                sensitive: false,
                section: "",
            });
        }
    }
    items
}

/// The scripts with `{query}`, so that `alias text` runs them.
pub fn query_scripts(extensions: &[Extension]) -> Vec<Script> {
    extensions
        .iter()
        .flat_map(|e| e.commands.iter().map(|(s, _)| s.clone()))
        .filter(|s| !s.command.is_empty())
        .collect()
}

/// The extension whose keyword starts the query, and the rest of it.
pub fn match_provider<'a>(
    extensions: &'a [Extension],
    query: &str,
) -> Option<(&'a Extension, String)> {
    let trimmed = query.trim_start();
    // The provider starts after the space, so that the keyword alone
    // can still find other results.
    let (word, rest) = trimmed.split_once(char::is_whitespace)?;
    let word = word.to_lowercase();
    extensions
        .iter()
        .find(|e| {
            e.provider
                .as_ref()
                .is_some_and(|p| p.words().any(|w| w == word))
        })
        .map(|e| (e, rest.trim().to_owned()))
}

// ---- protocol ---------------------------------------------------------

#[derive(Debug, Deserialize)]
struct Response {
    #[serde(default)]
    items: Vec<ResponseItem>,
    /// A message to show in place of results, for example an error.
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ResponseItem {
    id: Option<String>,
    title: String,
    #[serde(default)]
    subtitle: String,
    icon: Option<String>,
    /// The heading of the item in the list. Empty gives the title of
    /// the extension.
    #[serde(default)]
    section: String,
    #[serde(default)]
    actions: Vec<ResponseAction>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ResponseAction {
    Open {
        title: Option<String>,
        target: String,
        confirm: Option<String>,
    },
    Copy {
        title: Option<String>,
        text: String,
        confirm: Option<String>,
    },
    Run {
        title: Option<String>,
        command: Vec<String>,
        #[serde(default)]
        terminal: bool,
        #[serde(default)]
        output: ScriptOutput,
        confirm: Option<String>,
    },
    Query {
        title: Option<String>,
        text: String,
    },
    /// An action type of a newer API. tmploc skips it.
    #[serde(other)]
    Unknown,
}

fn truncate(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

fn convert_action(action: ResponseAction, ext: &Extension) -> Option<Action> {
    let (label, kind, confirm) = match action {
        ResponseAction::Open {
            title,
            target,
            confirm,
        } => {
            let lower = target.to_lowercase();
            let kind = if ["https://", "http://", "mailto:"]
                .iter()
                .any(|s| lower.starts_with(s))
            {
                ActionKind::OpenUri(target)
            } else if target.starts_with('/') || target.starts_with("~/") {
                ActionKind::OpenPath(paths::expand_tilde(&target))
            } else {
                tracing::warn!("extension {}: cannot open '{target}'", ext.name);
                return None;
            };
            (title.unwrap_or_else(|| "Open".into()), kind, confirm)
        }
        ResponseAction::Copy {
            title,
            text,
            confirm,
        } => (
            title.unwrap_or_else(|| "Copy".into()),
            ActionKind::Copy(text),
            confirm,
        ),
        ResponseAction::Run {
            title,
            command,
            terminal,
            output,
            confirm,
        } => {
            let label = title.unwrap_or_else(|| "Run".into());
            let argv = resolve_argv(&command, &ext.dir)
                .map_err(|e| tracing::warn!("extension {}: {e}", ext.name))
                .ok()?;
            let run = Run {
                title: label.clone(),
                argv,
                cwd: ext.dir.clone(),
                terminal,
                output,
            };
            (label, ActionKind::RunScript(run), confirm)
        }
        ResponseAction::Query { title, text } => (
            title.unwrap_or_else(|| "Type".into()),
            ActionKind::SetQuery(text),
            None,
        ),
        ResponseAction::Unknown => return None,
    };
    let mut action = Action::new(truncate(&label, 60), kind);
    if let Some(text) = confirm {
        action = action.with_confirm(truncate(&text, 120));
    }
    Some(action)
}

/// Converts the output of a provider to items.
pub fn parse_response(output: &[u8], ext: &Extension) -> Result<Vec<Item>, String> {
    let response: Response = serde_json::from_slice(output)
        .map_err(|e| format!("{} sent results that are not valid: {e}", ext.title))?;
    let mut items: Vec<Item> = response
        .items
        .into_iter()
        .take(MAX_ITEMS)
        .enumerate()
        .filter_map(|(i, r)| {
            let actions: Vec<Action> = r
                .actions
                .into_iter()
                .filter_map(|a| convert_action(a, ext))
                .collect();
            if actions.is_empty() {
                return None;
            }
            Some(Item {
                id: format!(
                    "ext:{}:item:{}",
                    ext.name,
                    r.id.unwrap_or_else(|| i.to_string())
                ),
                title: truncate(&r.title, 200),
                subtitle: truncate(&r.subtitle, 300),
                icon: icon(
                    r.icon.as_deref().or(ext.icon.as_deref()),
                    &ext.dir,
                    "application-x-addon",
                ),
                category: Category::Extension,
                keywords: Vec::new(),
                actions,
                track_usage: false,
                confirm: None,
                sensitive: false,
                section: if r.section.is_empty() {
                    ""
                } else {
                    crate::search::section_name(&truncate(&r.section, 60))
                },
            })
        })
        .collect();
    if let Some(message) = response.message {
        items.insert(0, message_item(ext, &message));
    }
    Ok(items)
}

pub fn message_item(ext: &Extension, message: &str) -> Item {
    let message = truncate(message, 300);
    Item {
        id: format!("ext:{}:message", ext.name),
        title: message.clone(),
        subtitle: ext.title.clone(),
        icon: icon(ext.icon.as_deref(), &ext.dir, "application-x-addon"),
        category: Category::Extension,
        keywords: Vec::new(),
        actions: vec![Action::new("Copy Message", ActionKind::Copy(message))],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "",
    }
}

/// Runs the provider of `ext` for `query` and converts the results.
#[cfg(test)]
pub fn search(ext: &Extension, query: &str) -> Result<Vec<Item>, String> {
    parse_response(&run_provider(ext, query)?, ext)
}

/// Runs the provider of `ext` for `query` and returns its output. This
/// blocks: call it on a worker thread. The items contain GTK objects, so
/// convert the output with [`parse_response`] on the main thread.
pub fn run_provider(ext: &Extension, query: &str) -> Result<Vec<u8>, String> {
    let provider = ext.provider.as_ref().ok_or("no provider")?;
    let (program, args) = provider.argv.split_first().ok_or("no command")?;
    let mut child = Command::new(program)
        .args(args)
        .current_dir(&ext.dir)
        .env("TMPLOC_API", API.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", ext.title))?;

    let request = serde_json::json!({ "api": API, "query": query }).to_string();
    if let Some(mut stdin) = child.stdin.take() {
        // A provider that does not read its input is not an error.
        let _ = stdin.write_all(format!("{request}\n").as_bytes());
    }
    let mut stdout = child.stdout.take().ok_or("no output")?;
    let mut stderr = child.stderr.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = (&mut stdout).take(MAX_OUTPUT + 1).read_to_end(&mut out);
        out
    });
    let err_reader = std::thread::spawn(move || {
        let mut err = Vec::new();
        let _ = (&mut stderr).take(16 * 1024).read_to_end(&mut err);
        err
    });

    let deadline = Instant::now() + provider.timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{} did not answer in {} ms",
                    ext.title,
                    provider.timeout.as_millis()
                ));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let out = reader.join().unwrap_or_default();
    let err = err_reader.join().unwrap_or_default();
    if !err.is_empty() {
        tracing::info!(
            "extension {}: {}",
            ext.name,
            String::from_utf8_lossy(&err).trim()
        );
    }
    if !status.success() {
        let detail = String::from_utf8_lossy(&err);
        let detail = detail.trim().lines().last().unwrap_or("");
        return Err(format!("{} stopped with an error. {detail}", ext.title));
    }
    if out.len() as u64 > MAX_OUTPUT {
        return Err(format!("{} sent more than 1 MiB", ext.title));
    }
    Ok(out)
}

/// Lines for `tmploc status` and the diagnostics view.
pub fn describe(ext: &Extension) -> String {
    let mut parts = Vec::new();
    if !ext.commands.is_empty() {
        parts.push(format!("{} commands", ext.commands.len()));
    }
    if let Some(p) = &ext.provider {
        parts.push(format!("keyword \"{}\"", p.keyword));
    }
    if !ext.description.is_empty() {
        parts.push(ext.description.clone());
    }
    format!("{} ({})", ext.title, parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("tmploc-ext-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        TempDir(dir)
    }

    fn write(path: &Path, text: &str, mode: u32) {
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn make(root: &Path, folder: &str, manifest: &str) -> PathBuf {
        let dir = root.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        write(&dir.join("extension.toml"), manifest, 0o644);
        dir
    }

    const ECHO: &str = r#"
api = 1
name = "echo"
title = "Echo"

[[commands]]
title = "Say Hello"
subtitle = "A test"
command = ["./hello.sh"]
keywords = ["greet"]

[provider]
keyword = "echo"
command = ["./provider.sh"]
timeout_ms = 2000
"#;

    #[test]
    fn query_commands_and_provider_aliases() {
        let root = temp("query");
        let dir = make(
            &root.0,
            "nm",
            r#"
api = 1
name = "nm"
title = "Nomarchy"

[[commands]]
title = "Change the Theme"
query = "nm theme "

[provider]
keyword = "nm"
aliases = ["Nomarchy"]
command = ["./provider.sh"]
"#,
        );
        write(
            &dir.join("provider.sh"),
            "#!/bin/sh
",
            0o755,
        );
        make(
            &root.0,
            "both",
            "api = 1\nname = \"both\"\ntitle = \"B\"\n[[commands]]\ntitle = \"X\"\ncommand = [\"true\"]\nquery = \"x\"\n",
        );
        make(
            &root.0,
            "zclash",
            "api = 1\nname = \"clash\"\ntitle = \"C\"\n[provider]\nkeyword = \"nomarchy\"\ncommand = [\"true\"]\n",
        );
        let loaded = load(&root.0, &[]);
        assert_eq!(loaded.extensions.len(), 1, "{:?}", loaded.errors);
        assert!(
            loaded
                .errors
                .iter()
                .any(|(f, e)| f == "both" && e.contains("a command and a query"))
        );
        assert!(
            loaded
                .errors
                .iter()
                .any(|(f, e)| f == "zclash" && e.contains("same keyword"))
        );

        let items = command_items(&loaded.extensions);
        let theme = items
            .iter()
            .find(|i| i.title == "Change the Theme")
            .unwrap();
        assert!(matches!(&theme.actions[0].kind, ActionKind::SetQuery(q) if q == "nm theme "));
        assert_eq!(query_scripts(&loaded.extensions), Vec::<Script>::new());

        let (ext, rest) = match_provider(&loaded.extensions, "nomarchy theme dark").unwrap();
        assert_eq!((ext.name.as_str(), rest.as_str()), ("nm", "theme dark"));
        assert!(match_provider(&loaded.extensions, "nm install").is_some());
    }

    #[test]
    fn loads_commands_and_providers() {
        let root = temp("load");
        let dir = make(&root.0, "echo", ECHO);
        write(&dir.join("hello.sh"), "#!/bin/sh\necho hi\n", 0o755);
        write(
            &dir.join("provider.sh"),
            "#!/bin/sh\nread -r line\ncase \"$line\" in *'\"api\":1'*'\"query\":\"hi\"'*) t=ok ;; *) t=wrong ;; esac\nprintf '{\"items\":[{\"title\":\"%s\",\"actions\":[{\"type\":\"copy\",\"text\":\"x\"},{\"type\":\"teleport\"}]}]}' \"$t\"\n",
            0o755,
        );
        // Not valid: a newer API, a bad name, a world-writable file.
        make(
            &root.0,
            "future",
            "api = 99\nname = \"future\"\ntitle = \"F\"\n",
        );
        make(
            &root.0,
            "bad",
            "api = 1\nname = \"Bad Name\"\ntitle = \"B\"\n",
        );
        let open = make(&root.0, "open", "api = 1\nname = \"open\"\ntitle = \"O\"\n");
        std::fs::set_permissions(
            open.join("extension.toml"),
            std::fs::Permissions::from_mode(0o666),
        )
        .unwrap();

        let loaded = load(&root.0, &[]);
        assert_eq!(loaded.extensions.len(), 1, "{:?}", loaded.errors);
        assert_eq!(loaded.errors.len(), 3);
        assert!(
            loaded
                .errors
                .iter()
                .any(|(f, e)| f == "future" && e.contains("Update tmploc"))
        );
        assert!(
            loaded
                .errors
                .iter()
                .any(|(f, e)| f == "open" && e.contains("other users"))
        );

        let ext = &loaded.extensions[0];
        let items = command_items(&loaded.extensions);
        assert_eq!(items.len(), 2);
        assert!(matches!(&items[1].actions[0].kind, ActionKind::SetQuery(q) if q == "echo "));
        assert_eq!(items[0].id, "ext:echo:0");
        assert_eq!(items[0].subtitle, "Echo · A test");
        let ActionKind::RunScript(run) = &items[0].actions[0].kind else {
            panic!("expected a run action");
        };
        assert_eq!(PathBuf::from(&run.argv[0]), dir.join("hello.sh"));

        let (found, rest) = match_provider(&loaded.extensions, "ECHO  hello world ").unwrap();
        assert_eq!(
            (found.name.as_str(), rest.as_str()),
            ("echo", "hello world")
        );
        assert!(match_provider(&loaded.extensions, "echo").is_none());
        assert!(match_provider(&loaded.extensions, "echoes x").is_none());

        // The provider gets the request; the unknown action is skipped.
        let results = search(ext, "hi").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "ok");
        assert_eq!(results[0].actions.len(), 1);

        assert_eq!(load(&root.0, &["echo".into()]).extensions.len(), 0);
    }

    #[test]
    fn slow_and_broken_providers() {
        let root = temp("slow");
        let dir = make(
            &root.0,
            "slow",
            "api = 1\nname = \"slow\"\ntitle = \"Slow\"\n[provider]\nkeyword = \"s\"\ncommand = [\"./p.sh\"]\ntimeout_ms = 200\n",
        );
        write(&dir.join("p.sh"), "#!/bin/sh\nexec sleep 5\n", 0o755);
        let ext = load(&root.0, &[]).extensions.remove(0);
        let start = Instant::now();
        let err = search(&ext, "x").unwrap_err();
        assert!(err.contains("did not answer"), "{err}");
        assert!(start.elapsed() < Duration::from_secs(2));

        write(
            &dir.join("p.sh"),
            "#!/bin/sh\necho 'no token' >&2\nexit 3\n",
            0o755,
        );
        let err = search(&ext, "x").unwrap_err();
        assert!(err.contains("no token"), "{err}");

        write(&dir.join("p.sh"), "#!/bin/sh\necho 'not json'\n", 0o755);
        assert!(search(&ext, "x").unwrap_err().contains("not valid"));
    }

    #[test]
    fn response_actions() {
        let ext = Extension {
            name: "t".into(),
            title: "T".into(),
            description: String::new(),
            dir: PathBuf::from("/tmp"),
            icon: None,
            commands: Vec::new(),
            provider: None,
        };
        let json = br#"{"message":"Signed out","items":[
            {"id":"a","title":"A","actions":[
                {"type":"open","target":"https://example.org"},
                {"type":"open","target":"javascript:alert(1)"},
                {"type":"run","command":["true"],"confirm":"Sure?"},
                {"type":"query","text":"t more"}]},
            {"title":"No actions","actions":[]}]}"#;
        let items = parse_response(json, &ext).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Signed out");
        assert_eq!(items[1].id, "ext:t:item:a");
        let labels: Vec<&str> = items[1].actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Open", "Run", "Type"]);
        assert!(items[1].actions[1].confirm.is_some());
    }
}

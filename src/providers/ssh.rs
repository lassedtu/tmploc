//! SSH shortcuts: the host aliases in `~/.ssh/config`.
//!
//! Enter opens a terminal with `ssh <alias>`, so the SSH settings, keys
//! and agent of the user apply. tmploc reads only the `Host`,
//! `HostName`, `User`, `Port` and `Include` lines.

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::ScriptOutput;
use crate::paths;
use crate::providers::scripts::Run;
use crate::search::{Action, ActionKind, Category, Icon, Item};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Host {
    pub alias: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<String>,
}

/// Include files: an absolute path, `~/…`, or a path relative to
/// `~/.ssh`. A `*` in the file name matches any text.
fn include_paths(pattern: &str, ssh_dir: &Path) -> Vec<PathBuf> {
    let path = if pattern.starts_with('~') {
        paths::expand_tilde(pattern)
    } else if Path::new(pattern).is_absolute() {
        PathBuf::from(pattern)
    } else {
        ssh_dir.join(pattern)
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    match (name, path.parent()) {
        (Some(name), Some(dir)) if name.contains('*') => {
            let (prefix, suffix) = name.split_once('*').unwrap_or((&name, ""));
            let mut found: Vec<PathBuf> = fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| {
                            p.file_name().is_some_and(|n| {
                                let n = n.to_string_lossy();
                                n.starts_with(prefix) && n.ends_with(suffix)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            found.sort();
            found
        }
        _ => vec![path],
    }
}

/// Reads the hosts of a config file and of its include files.
pub fn parse(text: &str, ssh_dir: &Path, depth: u32) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    // The hosts of the current Host block.
    let mut current: Vec<usize> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (k.to_lowercase(), v.trim().trim_start_matches('=').trim()),
            None => continue,
        };
        match key.as_str() {
            "host" => {
                current.clear();
                for alias in value.split_whitespace() {
                    // Patterns are not hosts that you can connect to.
                    if alias.contains(['*', '?', '!']) {
                        continue;
                    }
                    current.push(hosts.len());
                    hosts.push(Host {
                        alias: alias.to_owned(),
                        ..Host::default()
                    });
                }
            }
            "match" => current.clear(),
            "include" if depth < 4 => {
                current.clear();
                for pattern in value.split_whitespace() {
                    for path in include_paths(pattern, ssh_dir) {
                        if let Ok(text) = fs::read_to_string(&path) {
                            hosts.extend(parse(&text, ssh_dir, depth + 1));
                        }
                    }
                }
            }
            "hostname" | "user" | "port" => {
                for &i in &current {
                    let slot = match key.as_str() {
                        "hostname" => &mut hosts[i].hostname,
                        "user" => &mut hosts[i].user,
                        _ => &mut hosts[i].port,
                    };
                    // As in ssh, the first value wins.
                    slot.get_or_insert_with(|| value.to_owned());
                }
            }
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    hosts.retain(|h| seen.insert(h.alias.clone()));
    hosts
}

pub fn load() -> Vec<Host> {
    let ssh_dir = paths::expand_tilde("~/.ssh");
    fs::read_to_string(ssh_dir.join("config"))
        .map(|text| parse(&text, &ssh_dir, 0))
        .unwrap_or_default()
}

fn target(host: &Host) -> String {
    let mut text = String::new();
    if let Some(user) = &host.user {
        text.push_str(user);
        text.push('@');
    }
    text.push_str(host.hostname.as_deref().unwrap_or(&host.alias));
    if let Some(port) = &host.port {
        text.push(':');
        text.push_str(port);
    }
    text
}

pub fn items(hosts: &[Host]) -> Vec<Item> {
    hosts
        .iter()
        .map(|host| {
            let run = Run {
                title: format!("SSH {}", host.alias),
                // "--" ends the options: an alias cannot be an option.
                argv: vec!["ssh".into(), "--".into(), host.alias.clone()],
                cwd: paths::expand_tilde("~"),
                terminal: true,
                output: ScriptOutput::None,
            };
            Item {
                id: format!("ssh:{}", host.alias),
                title: host.alias.clone(),
                subtitle: format!("SSH · {}", target(host)),
                icon: Icon::Named("network-server"),
                category: Category::Ssh,
                keywords: vec![
                    "ssh".into(),
                    host.hostname.clone().unwrap_or_default(),
                    host.user.clone().unwrap_or_default(),
                ],
                actions: vec![
                    Action::new("Connect", ActionKind::RunScript(run)),
                    Action::new(
                        "Copy Command",
                        ActionKind::Copy(format!("ssh {}", host.alias)),
                    )
                    .with_shortcut("Ctrl+C"),
                ],
                track_usage: true,
                confirm: None,
                sensitive: false,
                section: "",
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hosts_and_includes() {
        let dir = std::env::temp_dir().join(format!("tmploc-ssh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("config.d")).unwrap();
        fs::write(
            dir.join("config.d/work.conf"),
            "Host build\n  HostName build.example.org\n",
        )
        .unwrap();
        let config = "\
# comment
Host *
  ServerAliveInterval 30
Host pi raspberry
  HostName 192.168.1.20
  User pi
  Port 2222
  User ignored
Host github.com
  User git
Match host foo
  User nobody
Include config.d/*.conf
Host pi
  HostName other
";
        let hosts = parse(config, &dir, 0);
        let aliases: Vec<&str> = hosts.iter().map(|h| h.alias.as_str()).collect();
        assert_eq!(aliases, ["pi", "raspberry", "github.com", "build"]);
        assert_eq!(target(&hosts[0]), "pi@192.168.1.20:2222");
        assert_eq!(target(&hosts[1]), "pi@192.168.1.20:2222");
        assert_eq!(target(&hosts[2]), "git@github.com");
        assert_eq!(target(&hosts[3]), "build.example.org");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn items_connect_in_a_terminal() {
        let items = items(&[Host {
            alias: "pi".into(),
            ..Host::default()
        }]);
        let ActionKind::RunScript(run) = &items[0].actions[0].kind else {
            panic!("expected a run action");
        };
        assert!(run.terminal);
        assert_eq!(run.argv, ["ssh", "--", "pi"]);
    }
}

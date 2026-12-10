//! The processes of the current user, read from `/proc`.

use std::fs;
use std::path::Path;

use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub command: String,
    /// Resident memory in KiB.
    pub memory_kib: u64,
}

/// Reads the `Name`, `Uid` and `VmRSS` lines of `/proc/<pid>/status`.
fn parse_status(status: &str) -> Option<(String, u32, u64)> {
    let mut name = None;
    let mut uid = None;
    let mut rss = 0;
    for line in status.lines() {
        if let Some(v) = line.strip_prefix("Name:") {
            name = Some(v.trim().to_owned());
        } else if let Some(v) = line.strip_prefix("Uid:") {
            uid = v.split_whitespace().next()?.parse().ok();
        } else if let Some(v) = line.strip_prefix("VmRSS:") {
            rss = v.split_whitespace().next()?.parse().unwrap_or(0);
        }
    }
    Some((name?, uid?, rss))
}

fn read_process(dir: &Path, pid: u32, uid: u32) -> Option<Process> {
    let (mut name, owner, memory_kib) =
        parse_status(&fs::read_to_string(dir.join("status")).ok()?)?;
    if owner != uid {
        return None;
    }
    let cmdline = fs::read(dir.join("cmdline")).ok()?;
    // Kernel threads have no command line.
    if cmdline.is_empty() {
        return None;
    }
    let args: Vec<String> = cmdline
        .split(|&b| b == 0)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    // The kernel cuts the name at 15 characters; the program name is
    // better if it starts with the same text.
    if let Some(program) = args.first().and_then(|a| Path::new(a).file_name()) {
        let program = program.to_string_lossy();
        if name.len() >= 15 && program.starts_with(&name) {
            name = program.into_owned();
        }
    }
    Some(Process {
        pid,
        name,
        command: args.join(" "),
        memory_kib,
    })
}

fn current_uid() -> Option<u32> {
    parse_status(&fs::read_to_string("/proc/self/status").ok()?).map(|(_, uid, _)| uid)
}

/// The processes of the current user, the largest first. tmploc itself
/// is not in the list.
pub fn list() -> Vec<Process> {
    let Some(uid) = current_uid() else {
        return Vec::new();
    };
    let own = std::process::id();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut processes: Vec<Process> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            (pid != own).then(|| read_process(&e.path(), pid, uid))?
        })
        .collect();
    processes.sort_by_key(|p| std::cmp::Reverse(p.memory_kib));
    processes
}

pub fn format_memory(kib: u64) -> String {
    if kib >= 1024 * 1024 {
        format!("{:.1} GiB", kib as f64 / (1024.0 * 1024.0))
    } else if kib >= 1024 {
        format!("{:.0} MiB", kib as f64 / 1024.0)
    } else {
        format!("{kib} KiB")
    }
}

fn item(p: &Process) -> Item {
    let mut command = p.command.chars().take(120).collect::<String>();
    if p.command.chars().count() > 120 {
        command.push('…');
    }
    Item {
        id: format!("process:{}", p.pid),
        title: p.name.clone(),
        subtitle: format!(
            "{} · PID {} · {command}",
            format_memory(p.memory_kib),
            p.pid
        ),
        icon: Icon::Named("utilities-system-monitor"),
        category: Category::Process,
        keywords: vec![p.pid.to_string(), p.command.clone()],
        actions: vec![
            Action::new("Quit Process", ActionKind::Signal(p.pid, Signal::Term)).with_confirm(
                format!("Push Enter again to quit {} (PID {})", p.name, p.pid),
            ),
            Action::new(
                "Force Quit Process",
                ActionKind::Signal(p.pid, Signal::Kill),
            )
            .with_confirm(format!(
                "Push Enter again to force {} (PID {}) to stop. Unsaved work is lost",
                p.name, p.pid
            )),
            Action::new("Copy PID", ActionKind::Copy(p.pid.to_string())).with_shortcut("Ctrl+C"),
        ],
        track_usage: false,
        confirm: None,
        sensitive: false,
        section: "Processes",
    }
}

/// The processes view. The query matches the name, the PID and the
/// command line.
pub fn search(query: &str, processes: &[Process], limit: usize) -> Vec<Item> {
    let mut q = Query::new(query);
    if q.is_empty() {
        return processes.iter().take(limit).map(item).collect();
    }
    let mut scored: Vec<(u32, &Process)> = processes
        .iter()
        .filter_map(|p| {
            let m = q.score(&p.name, &[p.pid.to_string()]).or_else(|| {
                p.command
                    .to_lowercase()
                    .contains(&query.trim().to_lowercase())
                    .then_some(crate::search::rank::MatchScore {
                        tier: crate::search::rank::Tier::Fuzzy,
                        score: 0,
                    })
            })?;
            Some(((m.tier as u32) << 24 | m.score.min(0xFF_FFFF), p))
        })
        .collect();
    // A stable sort keeps the larger process first when scores are equal.
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, p)| item(p))
        .collect()
}

/// The signals that tmploc can send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Asks the process to stop. It can save its work first.
    Term,
    /// Stops the process at once.
    Kill,
}

pub fn send(pid: u32, signal: Signal) -> Result<(), String> {
    let flag = match signal {
        Signal::Term => "-TERM",
        Signal::Kill => "-KILL",
    };
    let output = std::process::Command::new("kill")
        .arg(flag)
        .arg("--")
        .arg(pid.to_string())
        .output()
        .map_err(|e| format!("Could not run kill: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Could not stop PID {pid}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_status_lines() {
        let status = "Name:\tfoot\nState:\tS\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t  51200 kB\n";
        assert_eq!(parse_status(status), Some(("foot".into(), 1000, 51200)));
        // Processes without memory (zombies) have no VmRSS line.
        assert_eq!(
            parse_status("Name:\tz\nUid:\t1000 1000 1000 1000\n"),
            Some(("z".into(), 1000, 0))
        );
    }

    #[test]
    fn lists_own_processes_without_tmploc() {
        let list = list();
        assert_ne!(list.len(), 0);
        assert!(list.iter().all(|p| p.pid != std::process::id()));
        assert!(list.windows(2).all(|w| w[0].memory_kib >= w[1].memory_kib));
    }

    #[test]
    fn memory_is_readable() {
        assert_eq!(format_memory(512), "512 KiB");
        assert_eq!(format_memory(51_200), "50 MiB");
        assert_eq!(format_memory(3 * 1024 * 1024), "3.0 GiB");
    }

    #[test]
    fn search_matches_name_pid_and_command() {
        let processes = vec![
            Process {
                pid: 10,
                name: "foot".into(),
                command: "foot --server".into(),
                memory_kib: 9,
            },
            Process {
                pid: 22,
                name: "python3".into(),
                command: "python3 serve.py".into(),
                memory_kib: 5,
            },
        ];
        assert_eq!(search("", &processes, 10).len(), 2);
        assert_eq!(search("foot", &processes, 10)[0].title, "foot");
        assert_eq!(search("22", &processes, 10)[0].title, "python3");
        assert_eq!(search("serve.py", &processes, 10)[0].title, "python3");
        let actions = &search("foot", &processes, 10)[0].actions;
        assert!(actions[0].confirm.is_some() && actions[1].confirm.is_some());
    }
}

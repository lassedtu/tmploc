//! System information: CPU, memory, disk, network, battery, temperature
//! and GPU, where the system gives them.
//!
//! CPU use and network speed need two samples. The view keeps a
//! [`Sampler`] and reads a new sample each two seconds.

use std::fs;
use std::path::Path;

use crate::search::rank::Query;
use crate::search::{Action, ActionKind, Category, Icon, Item};

/// CPU time counters from the first line of `/proc/stat`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

pub fn parse_cpu(stat: &str) -> Option<CpuTimes> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    if values.len() < 4 {
        return None;
    }
    let total: u64 = values.iter().take(8).sum();
    // idle + iowait
    let idle = values[3] + values.get(4).copied().unwrap_or(0);
    Some(CpuTimes {
        busy: total - idle,
        total,
    })
}

/// Memory values in KiB from `/proc/meminfo`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_free: u64,
}

pub fn parse_meminfo(text: &str) -> Memory {
    let mut m = Memory::default();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let value: u64 = value.parse().unwrap_or(0);
        match key {
            "MemTotal:" => m.total = value,
            "MemAvailable:" => m.available = value,
            "SwapTotal:" => m.swap_total = value,
            "SwapFree:" => m.swap_free = value,
            _ => {}
        }
    }
    m
}

/// The interface of the default route, from `/proc/net/route`.
pub fn default_interface(route: &str) -> Option<String> {
    route.lines().skip(1).find_map(|line| {
        let mut parts = line.split_whitespace();
        let iface = parts.next()?;
        (parts.next()? == "00000000").then(|| iface.to_owned())
    })
}

/// Received and sent bytes of an interface, from `/proc/net/dev`.
pub fn parse_net_dev(text: &str, iface: &str) -> Option<(u64, u64)> {
    text.lines().find_map(|line| {
        let (name, rest) = line.split_once(':')?;
        if name.trim() != iface {
            return None;
        }
        let values: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|v| v.parse().ok())
            .collect();
        Some((*values.first()?, *values.get(8)?))
    })
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 * 100.0 / whole as f64
    }
}

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

/// One line of the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: &'static str,
    pub title: String,
    pub detail: String,
    pub icon: &'static str,
}

/// The state between two samples.
#[derive(Debug, Default)]
pub struct Sampler {
    cpu: Option<CpuTimes>,
    net: Option<(u64, u64, std::time::Instant)>,
}

impl Sampler {
    pub fn sample(&mut self) -> Vec<Line> {
        let mut lines = Vec::new();

        // CPU
        if let Some(now) = read("/proc/stat").as_deref().and_then(parse_cpu) {
            let usage = self.cpu.map(|before| {
                percent(
                    now.busy.saturating_sub(before.busy),
                    now.total.saturating_sub(before.total),
                )
            });
            self.cpu = Some(now);
            let cpuinfo = read("/proc/cpuinfo").unwrap_or_default();
            let model = cpuinfo
                .lines()
                .find(|l| l.starts_with("model name") || l.starts_with("Model"))
                .and_then(|l| l.split_once(':'))
                .map_or_else(|| "CPU".to_owned(), |(_, v)| v.trim().to_owned());
            let cores = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
            let load = read("/proc/loadavg")
                .map(|l| l.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            lines.push(Line {
                id: "cpu",
                title: usage.map_or_else(
                    || "CPU: measuring…".to_owned(),
                    |u| format!("CPU: {u:.0} %"),
                ),
                detail: format!("{model} · {cores} cores · load {load}"),
                icon: "cpu",
            });
        }

        // Memory and swap
        if let Some(text) = read("/proc/meminfo") {
            let m = parse_meminfo(&text);
            let used = m.total.saturating_sub(m.available);
            lines.push(Line {
                id: "memory",
                title: format!("Memory: {:.0} %", percent(used, m.total)),
                detail: format!(
                    "{} used of {}",
                    format_bytes(used * 1024),
                    format_bytes(m.total * 1024)
                ),
                icon: "memory",
            });
            if m.swap_total > 0 {
                let swap_used = m.swap_total.saturating_sub(m.swap_free);
                lines.push(Line {
                    id: "swap",
                    title: format!("Swap: {:.0} %", percent(swap_used, m.swap_total)),
                    detail: format!(
                        "{} used of {}",
                        format_bytes(swap_used * 1024),
                        format_bytes(m.swap_total * 1024)
                    ),
                    icon: "memory",
                });
            }
        }

        lines.extend(disks());

        // Network
        let iface = read("/proc/net/route")
            .as_deref()
            .and_then(default_interface);
        if let Some(iface) = iface
            && let Some((rx, tx)) = read("/proc/net/dev")
                .as_deref()
                .and_then(|t| parse_net_dev(t, &iface))
        {
            let now = std::time::Instant::now();
            let speed = self.net.map(|(rx0, tx0, then)| {
                let secs = now.duration_since(then).as_secs_f64().max(0.001);
                (
                    (rx.saturating_sub(rx0) as f64 / secs) as u64,
                    (tx.saturating_sub(tx0) as f64 / secs) as u64,
                )
            });
            self.net = Some((rx, tx, now));
            lines.push(Line {
                id: "network",
                title: speed.map_or_else(
                    || format!("Network ({iface}): measuring…"),
                    |(down, up)| {
                        format!(
                            "Network ({iface}): ↓ {}/s ↑ {}/s",
                            format_bytes(down),
                            format_bytes(up)
                        )
                    },
                ),
                detail: format!(
                    "{} received, {} sent since the start",
                    format_bytes(rx),
                    format_bytes(tx)
                ),
                icon: "network-wireless",
            });
        }

        lines.extend(battery());
        lines.extend(temperature());
        lines.extend(gpu());

        if let Some(uptime) =
            read("/proc/uptime").and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok())
        {
            let secs = uptime as u64;
            lines.push(Line {
                id: "uptime",
                title: format!(
                    "Uptime: {}d {}h {}m",
                    secs / 86_400,
                    secs / 3600 % 24,
                    secs / 60 % 60
                ),
                detail: "Time since the computer started".into(),
                icon: "preferences-system-time",
            });
        }
        lines
    }
}

/// Disk use of `/` and `/home`. Two paths on the same device show once.
fn disks() -> Vec<Line> {
    let Ok(output) = std::process::Command::new("df")
        .args(["-B1", "--output=source,target,size,used", "/", "/home"])
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut seen = Vec::new();
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let [source, target, size, used] = parts.as_slice() else {
                return None;
            };
            let (size, used): (u64, u64) = (size.parse().ok()?, used.parse().ok()?);
            if seen.contains(source) {
                return None;
            }
            seen.push(*source);
            Some(Line {
                id: if *target == "/" {
                    "disk-root"
                } else {
                    "disk-home"
                },
                title: format!("Disk {target}: {:.0} %", percent(used, size)),
                detail: format!(
                    "{} used of {}, {} free",
                    format_bytes(used),
                    format_bytes(size),
                    format_bytes(size.saturating_sub(used))
                ),
                icon: "drive-harddisk",
            })
        })
        .collect()
}

fn battery() -> Vec<Line> {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| read(e.path().join("type")).as_deref() == Some("Battery"))
        .filter_map(|e| {
            let capacity = read(e.path().join("capacity"))?;
            let status = read(e.path().join("status")).unwrap_or_default();
            Some(Line {
                id: "battery",
                title: format!("Battery: {capacity} %"),
                detail: status,
                icon: "battery",
            })
        })
        .take(1)
        .collect()
}

/// The highest CPU temperature, or else the highest temperature.
fn temperature() -> Option<Line> {
    let entries = fs::read_dir("/sys/class/thermal").ok()?;
    let zones: Vec<(String, f64)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| {
            let kind = read(e.path().join("type"))?;
            let milli: f64 = read(e.path().join("temp"))?.parse().ok()?;
            Some((kind, milli / 1000.0))
        })
        .filter(|(_, c)| (-50.0..200.0).contains(c))
        .collect();
    let cpu: Vec<&(String, f64)> = zones
        .iter()
        .filter(|(k, _)| k.to_lowercase().contains("cpu") || k.contains("x86_pkg"))
        .collect();
    let pool: Vec<&(String, f64)> = if cpu.is_empty() {
        zones.iter().collect()
    } else {
        cpu
    };
    let (kind, hottest) = pool.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(Line {
        id: "temperature",
        title: format!("Temperature: {hottest:.0} °C"),
        detail: format!("The highest sensor ({kind})"),
        icon: "temperature",
    })
}

/// GPU use, for drivers that give it (amdgpu).
fn gpu() -> Option<Line> {
    let entries = fs::read_dir("/sys/class/drm").ok()?;
    entries.filter_map(Result::ok).find_map(|e| {
        let busy = read(e.path().join("device/gpu_busy_percent"))?;
        Some(Line {
            id: "gpu",
            title: format!("GPU: {busy} %"),
            detail: e.file_name().to_string_lossy().into_owned(),
            icon: "video-display",
        })
    })
}

pub fn items(query: &str, lines: &[Line]) -> Vec<Item> {
    let mut q = Query::new(query);
    lines
        .iter()
        .filter(|l| q.is_empty() || q.score(&l.title, std::slice::from_ref(&l.detail)).is_some())
        .map(|l| Item {
            id: format!("sysinfo:{}", l.id),
            title: l.title.clone(),
            subtitle: l.detail.clone(),
            icon: Icon::Named(l.icon),
            category: Category::Command,
            keywords: Vec::new(),
            actions: vec![Action::new(
                "Copy",
                ActionKind::Copy(format!("{} ({})", l.title, l.detail)),
            )],
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "System",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpu_times() {
        let t = parse_cpu("cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        assert_eq!(
            t,
            CpuTimes {
                busy: 150,
                total: 1000
            }
        );
        assert!(parse_cpu("garbage").is_none());
    }

    #[test]
    fn parses_memory() {
        let m = parse_meminfo(
            "MemTotal: 1000 kB\nMemFree: 1 kB\nMemAvailable: 250 kB\nSwapTotal: 0 kB\n",
        );
        assert_eq!((m.total, m.available, m.swap_total), (1000, 250, 0));
    }

    #[test]
    fn finds_the_default_interface_and_its_bytes() {
        let route = "Iface\tDestination\tGateway\nlo\t0000007F\t0\nwlan0\t00000000\t0156A8C0\n";
        assert_eq!(default_interface(route).as_deref(), Some("wlan0"));
        let dev = "Inter-|Receive\n face |bytes\n  wlan0: 1000 5 0 0 0 0 0 0 2000 7 0 0 0 0 0 0\n";
        assert_eq!(parse_net_dev(dev, "wlan0"), Some((1000, 2000)));
        assert_eq!(parse_net_dev(dev, "eth0"), None);
    }

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GiB");
    }

    #[test]
    fn samples_this_computer() {
        let mut sampler = Sampler::default();
        let first = sampler.sample();
        assert!(first.iter().any(|l| l.id == "memory"));
        let second = sampler.sample();
        assert!(
            second
                .iter()
                .any(|l| l.id == "cpu" && l.title.ends_with('%'))
        );
    }
}

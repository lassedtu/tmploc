//! Downloads. tmploc uses curl, so it needs no HTTP or TLS crates.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Downloads `url` to `dest`. Only HTTPS and `file://` URLs are allowed,
/// and redirects must use HTTPS. `max_bytes` limits the size.
pub fn download(url: &str, dest: &Path, timeout: Duration, max_bytes: u64) -> Result<(), String> {
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https,file", "--proto-redir", "=https"])
        .args(["--max-time", &timeout.as_secs().max(1).to_string()])
        .args(["--max-filesize", &max_bytes.to_string()])
        .arg("--output")
        .arg(dest)
        .arg("--")
        .arg(url)
        .output()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Could not download {url}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

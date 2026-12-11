//! The updater.
//!
//! A release source is a URL of a `latest.json` file and a minisign
//! public key. The file must have a signature next to it
//! (`latest.json.minisig`). tmploc trusts nothing in the file before the
//! signature is correct. The file gives a SHA-256 checksum for each
//! binary, so the signature also covers the binaries.
//!
//! ```json
//! {
//!   "version": "0.2.0",
//!   "notes": "https://example.org/tmploc/releases/0.2.0",
//!   "assets": {
//!     "aarch64-linux": { "url": "tmploc-0.2.0-aarch64-linux", "sha256": "…" }
//!   }
//! }
//! ```
//!
//! An asset URL without a scheme is relative to the `latest.json` URL.
//!
//! Downloads use `curl` with HTTPS only (or `file://` for local tests).
//! The request has no data about the user.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::paths;

/// The longest time that one download can take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_METADATA_BYTES: u64 = 64 * 1024;
const MAX_BINARY_BYTES: u64 = 100 * 1024 * 1024;

// ---- versions -------------------------------------------------------------

/// A semantic version: `major.minor.patch` with an optional
/// pre-release part (`1.2.0-rc.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches('v');
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_owned())),
            Some(_) => return None,
            None => (text, None),
        };
        let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
        let version = Self {
            major: parts.next()??,
            minor: parts.next()??,
            patch: parts.next()??,
            pre,
        };
        parts.next().is_none().then_some(version)
    }

    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the package version is valid")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

fn compare_pre(a: &str, b: &str) -> Ordering {
    let mut a_parts = a.split('.');
    let mut b_parts = b.split('.');
    loop {
        match (a_parts.next(), b_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                // A pre-release comes before the release.
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(a), Some(b)) => compare_pre(a, b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// ---- release metadata -----------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// The URL of the release notes.
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
}

impl Release {
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.version)
    }

    pub fn asset(&self) -> Option<&Asset> {
        self.assets.get(&target())
    }
}

/// The asset name for this computer, for example `aarch64-linux`.
pub fn target() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

/// Where releases come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub public_key: String,
}

impl Source {
    /// The source from the settings. An empty value means the official
    /// value. `None` if there is no source.
    pub fn from_config(config: &crate::config::UpdatesConfig) -> Option<Self> {
        let or_official = |value: &str, official: &'static str| {
            let value = value.trim();
            if value.is_empty() { official } else { value }.to_owned()
        };
        let url = or_official(&config.url, crate::config::RELEASE_URL);
        let key = or_official(&config.public_key, crate::config::RELEASE_PUBLIC_KEY);
        (!url.is_empty() && !key.is_empty()).then_some(Self {
            url,
            public_key: key,
        })
    }
}

/// Makes an asset URL absolute. A URL without a scheme is relative to the
/// directory of the metadata URL.
pub fn resolve(base: &str, url: &str) -> String {
    if url.contains("://") {
        return url.to_owned();
    }
    match base.rfind('/') {
        Some(i) => format!("{}/{}", &base[..i], url.trim_start_matches('/')),
        None => url.to_owned(),
    }
}

/// Checks a minisign signature. `public_key` is the base64 key (the
/// second line of a `.pub` file).
pub fn verify(public_key: &str, data: &[u8], signature: &str) -> Result<(), String> {
    let key = minisign_verify::PublicKey::from_base64(public_key.trim())
        .map_err(|e| format!("The public key of the release source is not valid: {e}"))?;
    let signature = minisign_verify::Signature::decode(signature)
        .map_err(|e| format!("The release signature is not valid: {e}"))?;
    key.verify(data, &signature, false)
        .map_err(|_| "The release signature is not correct. tmploc did not install it.".to_owned())
}

/// Reads and checks signed metadata.
pub fn parse_signed(public_key: &str, data: &[u8], signature: &str) -> Result<Release, String> {
    verify(public_key, data, signature)?;
    let release: Release =
        serde_json::from_slice(data).map_err(|e| format!("The release data is not valid: {e}"))?;
    if release.version().is_none() {
        return Err(format!(
            "The release version '{}' is not valid",
            release.version
        ));
    }
    Ok(release)
}

// ---- downloads ------------------------------------------------------------

fn download(url: &str, dest: &Path, max_bytes: u64) -> Result<(), String> {
    crate::net::download(url, dest, DOWNLOAD_TIMEOUT, max_bytes)
}

/// A file in a temporary directory that goes away when it is dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!(
            "tmploc-update-{}-{}",
            std::process::id(),
            crate::storage::now()
        ));
        fs::create_dir_all(&dir).map_err(|e| format!("Could not make a temporary folder: {e}"))?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Downloads and checks the newest release metadata.
pub fn fetch(source: &Source) -> Result<Release, String> {
    let dir = TempDir::new()?;
    let data_path = dir.0.join("latest.json");
    let sig_path = dir.0.join("latest.json.minisig");
    download(&source.url, &data_path, MAX_METADATA_BYTES)?;
    download(
        &format!("{}.minisig", source.url),
        &sig_path,
        MAX_METADATA_BYTES,
    )?;
    let data = fs::read(&data_path).map_err(|e| e.to_string())?;
    let signature = fs::read_to_string(&sig_path).map_err(|e| e.to_string())?;
    parse_signed(&source.public_key, &data, &signature)
}

/// The result of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    UpToDate,
    Available(Release),
}

pub fn check(source: &Source) -> Result<Check, String> {
    let release = fetch(source)?;
    let newer = release.version().is_some_and(|v| v > Version::current());
    Ok(if newer {
        Check::Available(release)
    } else {
        Check::UpToDate
    })
}

// ---- the saved state ------------------------------------------------------

/// What the last check found. Kept in `~/.local/state/tmploc/update.json`,
/// so the launcher can show an update without a new check.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// Unix time of the last successful check.
    #[serde(default)]
    pub last_check: i64,
    #[serde(default)]
    pub available: Option<Release>,
    /// A version that the user does not want.
    #[serde(default)]
    pub skipped: Option<String>,
}

fn saved_file() -> PathBuf {
    paths::state_dir().join("update.json")
}

impl Saved {
    pub fn load() -> Self {
        fs::read(saved_file())
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let result = fs::create_dir_all(paths::state_dir()).and_then(|()| {
            fs::write(
                saved_file(),
                serde_json::to_vec_pretty(self).unwrap_or_default(),
            )
        });
        if let Err(e) = result {
            tracing::warn!("cannot save the update state: {e}");
        }
    }

    /// The update to show: newer than this version and not skipped.
    pub fn pending(&self) -> Option<&Release> {
        let release = self.available.as_ref()?;
        let newer = release.version().is_some_and(|v| v > Version::current());
        (newer && self.skipped.as_deref() != Some(release.version.as_str())).then_some(release)
    }

    pub fn record(&mut self, check: &Check, now: i64) {
        self.last_check = now;
        self.available = match check {
            Check::Available(release) => Some(release.clone()),
            Check::UpToDate => None,
        };
    }

    pub fn is_due(&self, interval_hours: u64, now: i64) -> bool {
        let interval = i64::try_from(interval_hours.saturating_mul(3600)).unwrap_or(i64::MAX);
        now.saturating_sub(self.last_check) >= interval
    }
}

// ---- install --------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    /// A pacman package owns the binary.
    Package { package: String },
    /// A binary that the user can replace, for example in `~/.local/bin`.
    Standalone { exe: PathBuf },
    /// tmploc cannot replace the binary.
    ReadOnly { exe: PathBuf },
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package { package } => write!(f, "pacman package {package}"),
            Self::Standalone { exe } => write!(f, "standalone ({})", paths::display(exe)),
            Self::ReadOnly { exe } => write!(f, "read-only ({})", paths::display(exe)),
        }
    }
}

/// The path of the running binary, without the " (deleted)" mark that
/// Linux adds after a replace.
pub fn current_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot find the tmploc binary: {e}"))?;
    let text = exe.to_string_lossy();
    Ok(match text.strip_suffix(" (deleted)") {
        Some(clean) => PathBuf::from(clean),
        None => exe,
    })
}

pub fn method() -> Result<Method, String> {
    let exe = current_exe()?;
    if paths::find_program("pacman").is_some() {
        let owner = Command::new("pacman").arg("-Qqo").arg(&exe).output();
        if let Ok(output) = owner
            && output.status.success()
        {
            let package = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !package.is_empty() {
                return Ok(Method::Package { package });
            }
        }
    }
    let dir_writable = exe.parent().is_some_and(|dir| {
        let probe = dir.join(format!(".tmploc-write-test-{}", std::process::id()));
        let ok = fs::write(&probe, b"").is_ok();
        let _ = fs::remove_file(&probe);
        ok
    });
    Ok(if dir_writable {
        Method::Standalone { exe }
    } else {
        Method::ReadOnly { exe }
    })
}

/// True if the Nomarchy installer built this tmploc from its branch.
/// Then "nomarchy update" updates tmploc, and the releases do not apply:
/// a release would replace the build, and the next install would put
/// the build back.
pub fn managed_by_nomarchy() -> bool {
    paths::nomarchy_build_stamp().is_file()
}

/// The command that updates Nomarchy and tmploc together.
pub fn nomarchy_command() -> Vec<String> {
    vec!["nomarchy".into(), "--pause".into(), "update".into()]
}

/// The command that updates a pacman package. An AUR helper is used if
/// one is installed.
pub fn package_command(package: &str) -> Vec<String> {
    let helper = ["paru", "yay"]
        .into_iter()
        .find(|h| paths::find_program(h).is_some());
    match helper {
        Some(helper) => vec![helper.into(), "-Syu".into(), package.into()],
        None => vec![
            "sudo".into(),
            "pacman".into(),
            "-Syu".into(),
            package.into(),
        ],
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut hex, b| {
            use std::fmt::Write;
            let _ = write!(hex, "{b:02x}");
            hex
        }))
}

/// The path of the old binary while an update is not finished.
pub fn previous_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".previous");
    exe.with_file_name(name)
}

/// Downloads, checks and installs a release over `exe`. The old binary
/// stays at [`previous_path`] until [`finish`] or [`rollback`].
///
/// If a step fails, the current binary does not change.
pub fn install(source: &Source, release: &Release, exe: &Path) -> Result<(), String> {
    let asset = release.asset().ok_or_else(|| {
        format!(
            "Release {} has no binary for this computer ({})",
            release.version,
            target()
        )
    })?;
    let dir = exe
        .parent()
        .ok_or_else(|| "The tmploc binary has no folder".to_owned())?;
    // A file in the same folder, so that the rename is atomic.
    let new = dir.join(format!(".tmploc-new-{}", std::process::id()));
    let result = (|| {
        download(&resolve(&source.url, &asset.url), &new, MAX_BINARY_BYTES)?;
        let sum = sha256_file(&new)?;
        if !sum.eq_ignore_ascii_case(asset.sha256.trim()) {
            return Err(
                "The checksum of the download is not correct. tmploc did not install it."
                    .to_owned(),
            );
        }
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Could not make the download executable: {e}"))?;
        // The new binary must start and give the expected version.
        let output = Command::new(&new)
            .arg("--version")
            .output()
            .map_err(|e| format!("The new binary does not start: {e}"))?;
        let reported = String::from_utf8_lossy(&output.stdout);
        let expected = format!("tmploc {}", release.version);
        if !output.status.success() || reported.trim() != expected {
            return Err(format!(
                "The new binary gives '{}', not '{expected}'. tmploc did not install it.",
                reported.trim()
            ));
        }
        let previous = previous_path(exe);
        fs::rename(exe, &previous).map_err(|e| format!("Could not keep the old binary: {e}"))?;
        if let Err(e) = fs::rename(&new, exe) {
            let _ = fs::rename(&previous, exe);
            return Err(format!("Could not put the new binary in place: {e}"));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&new);
    }
    result
}

/// Removes the old binary after the new one started.
pub fn finish(exe: &Path) {
    let _ = fs::remove_file(previous_path(exe));
}

/// Puts the old binary back.
pub fn rollback(exe: &Path) -> Result<(), String> {
    fs::rename(previous_path(exe), exe)
        .map_err(|e| format!("Could not restore the old binary: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_parse_and_compare() {
        assert_eq!(v("v1.2.3").to_string(), "1.2.3");
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("0.10.0") > v("0.9.0"));
        assert!(v("1.0.0") > v("1.0.0-rc.2"));
        assert!(v("1.0.0-rc.10") > v("1.0.0-rc.2"));
        assert!(v("1.0.0-beta") > v("1.0.0-alpha"));
        assert_eq!(v("1.0.0+build.5"), v("1.0.0"));
        for bad in ["1.2", "1.2.3.4", "a.b.c", "1.2.3-", ""] {
            assert!(Version::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_official_source_is_valid() {
        let source = Source::from_config(&crate::config::UpdatesConfig::default()).unwrap();
        assert!(source.url.starts_with("https://"));
        assert!(minisign_verify::PublicKey::from_base64(&source.public_key).is_ok());
        // An empty setting means the official value.
        let config = crate::config::UpdatesConfig {
            url: "  ".into(),
            ..Default::default()
        };
        assert_eq!(Source::from_config(&config), Some(source));
    }

    #[test]
    fn relative_asset_urls() {
        assert_eq!(
            resolve("https://x.org/r/latest.json", "tmploc-1"),
            "https://x.org/r/tmploc-1"
        );
        assert_eq!(
            resolve("https://x.org/r/latest.json", "https://y.org/b"),
            "https://y.org/b"
        );
    }

    struct Keys {
        public: String,
        secret: minisign::SecretKey,
    }

    fn keys() -> Keys {
        let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
            .unwrap();
        Keys {
            public: pair.pk.to_base64(),
            secret: pair.sk,
        }
    }

    fn sign(keys: &Keys, data: &[u8]) -> String {
        minisign::sign(None, &keys.secret, std::io::Cursor::new(data), None, None)
            .unwrap()
            .to_string()
    }

    fn metadata(version: &str, sha: &str) -> Vec<u8> {
        format!(
            r#"{{"version":"{version}","notes":"https://x.org/n",
                "assets":{{"{}":{{"url":"bin","sha256":"{sha}"}}}}}}"#,
            target()
        )
        .into_bytes()
    }

    #[test]
    fn only_signed_metadata_is_accepted() {
        let keys = keys();
        let data = metadata("9.0.0", "00");
        let signature = sign(&keys, &data);
        let release = parse_signed(&keys.public, &data, &signature).unwrap();
        assert_eq!(release.version, "9.0.0");
        assert!(release.asset().is_some());

        // Changed data, or a different key, fails.
        let changed = metadata("9.0.1", "00");
        assert!(parse_signed(&keys.public, &changed, &signature).is_err());
        let other = keys_public_other();
        assert!(parse_signed(&other, &data, &signature).is_err());
        assert!(parse_signed(&keys.public, &data, "garbage").is_err());
    }

    fn keys_public_other() -> String {
        keys().public
    }

    #[test]
    fn saved_state_shows_only_newer_unskipped_releases() {
        let release = |version: &str| Release {
            version: version.into(),
            notes: String::new(),
            assets: BTreeMap::new(),
        };
        let now = 1_800_000_000;
        let mut saved = Saved::default();
        assert!(saved.is_due(24, now));
        saved.record(&Check::Available(release("99.0.0")), now);
        assert!(!saved.is_due(24, now + 3600));
        assert!(saved.is_due(24, now + 24 * 3600));
        assert!(saved.pending().is_some());
        saved.skipped = Some("99.0.0".into());
        assert!(saved.pending().is_none());
        saved.record(&Check::Available(release("0.0.1")), 2000);
        saved.skipped = None;
        assert!(saved.pending().is_none());
        saved.record(&Check::UpToDate, 3000);
        assert!(saved.available.is_none());
    }

    /// A full install from `file://` URLs in a temporary folder.
    #[test]
    fn install_checks_the_download_and_keeps_the_old_binary() {
        let dir = std::env::temp_dir().join(format!("tmploc-install-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let exe = dir.join("bin/tmploc");
        fs::write(&exe, "#!/bin/sh\necho 'tmploc 0.0.1'\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let new_binary = "#!/bin/sh\necho 'tmploc 9.0.0'\n";
        fs::write(dir.join("bin-new"), new_binary).unwrap();
        let sha = sha256_file(&dir.join("bin-new")).unwrap();
        let source = Source {
            url: format!("file://{}/latest.json", dir.display()),
            public_key: String::new(),
        };
        let release = |sha: &str| Release {
            version: "9.0.0".into(),
            notes: String::new(),
            assets: [(
                target(),
                Asset {
                    url: "bin-new".into(),
                    sha256: sha.into(),
                },
            )]
            .into(),
        };

        // A wrong checksum changes nothing.
        let err = install(&source, &release("ab"), &exe).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        assert!(fs::read_to_string(&exe).unwrap().contains("0.0.1"));
        assert!(!previous_path(&exe).exists());

        // A correct download replaces the binary and keeps the old one.
        install(&source, &release(&sha), &exe).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), new_binary);
        assert!(previous_path(&exe).exists());
        rollback(&exe).unwrap();
        assert!(fs::read_to_string(&exe).unwrap().contains("0.0.1"));

        install(&source, &release(&sha), &exe).unwrap();
        finish(&exe);
        assert!(!previous_path(&exe).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}

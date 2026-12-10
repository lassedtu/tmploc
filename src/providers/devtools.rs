//! Developer utilities, started by a word at the start of the query:
//!
//! - `uuid`: a new random UUID (version 4).
//! - `base64 TEXT`, `base64d TEXT`: encode and decode Base64.
//! - `sha256 TEXT`, `sha512 TEXT`: hash the text.
//! - `url TEXT`, `urld TEXT`: percent-encode and decode.
//! - A Unix time (10 or 13 digits), or `now`: the date and time.
//!
//! The JSON tools are commands that change the clipboard text.

use crate::search::{Action, ActionKind, Category, Icon, Item};

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Decodes standard or URL-safe Base64. Spaces and missing `=` are
/// allowed.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut bits: u32 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        if c == '=' {
            break;
        }
        let value = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' | '-' => 62,
            '/' | '_' => 63,
            _ => return None,
        };
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count & 0xff) as u8);
        }
    }
    // A single character after a full group is not valid.
    (count < 6).then_some(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn url_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let pair = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(pair, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// A random version 4 UUID.
pub fn uuid_v4() -> Option<String> {
    use std::io::Read;
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    Some(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

/// The local date and time of a Unix time in seconds.
fn local_time(seconds: i64) -> Option<String> {
    let time = gtk4::glib::DateTime::from_unix_local(seconds).ok()?;
    time.format("%Y-%m-%d %H:%M:%S %Z")
        .ok()
        .map(|s| s.to_string())
}

fn item(id: &str, title: String, subtitle: &str, sensitive: bool) -> Item {
    Item {
        id: format!("dev:{id}"),
        title: title.clone(),
        subtitle: subtitle.into(),
        icon: Icon::Named("utilities-terminal"),
        category: Category::Developer,
        keywords: Vec::new(),
        actions: vec![Action::new("Copy Result", ActionKind::Copy(title))],
        track_usage: false,
        confirm: None,
        sensitive,
        section: "Developer",
    }
}

/// Splits `word rest` at the first space. The word is in lower case.
fn command(query: &str) -> (String, &str) {
    let query = query.trim_start();
    match query.split_once(char::is_whitespace) {
        Some((word, rest)) => (word.to_lowercase(), rest.trim()),
        None => (query.to_lowercase(), ""),
    }
}

pub fn items(query: &str) -> Vec<Item> {
    use sha2::{Digest, Sha256, Sha512};
    let (word, rest) = command(query);
    let mut items = Vec::new();
    match (word.as_str(), rest.is_empty()) {
        ("uuid", true) => {
            if let Some(uuid) = uuid_v4() {
                items.push(item("uuid", uuid, "New UUID (version 4)", false));
            }
        }
        ("base64", false) => items.push(item(
            "base64",
            base64_encode(rest.as_bytes()),
            "Base64 encoded",
            true,
        )),
        ("base64d" | "unbase64", false) => match base64_decode(rest).map(String::from_utf8) {
            Some(Ok(text)) => items.push(item("base64d", text, "Base64 decoded", true)),
            Some(Err(e)) => items.push(item(
                "base64d",
                base64_encode(e.as_bytes()),
                "The decoded data is not text",
                true,
            )),
            None => {}
        },
        ("sha256", false) => items.push(item(
            "sha256",
            hex(&Sha256::digest(rest.as_bytes())),
            "SHA-256",
            true,
        )),
        ("sha512", false) => items.push(item(
            "sha512",
            hex(&Sha512::digest(rest.as_bytes())),
            "SHA-512",
            true,
        )),
        ("url", false) => items.push(item("url", url_encode(rest), "URL encoded", true)),
        ("urld" | "urldecode", false) => {
            if let Some(text) = url_decode(rest) {
                items.push(item("urld", text, "URL decoded", true));
            }
        }
        ("now" | "timestamp", true) => {
            let now = crate::storage::now();
            items.push(item("now", now.to_string(), "Unix time now", false));
            if let Some(local) = local_time(now) {
                items.push(item("now-local", local, "Local time now", false));
            }
        }
        _ => {}
    }
    // A bare Unix time: 10 digits (seconds) or 13 digits (milliseconds).
    let trimmed = query.trim();
    if items.is_empty()
        && matches!(trimmed.len(), 10 | 13)
        && trimmed.chars().all(|c| c.is_ascii_digit())
        && let Ok(value) = trimmed.parse::<i64>()
    {
        let seconds = if trimmed.len() == 13 {
            value / 1000
        } else {
            value
        };
        if let Some(local) = local_time(seconds) {
            items.push(item("time", local, "Unix time as local time", false));
        }
    }
    items
}

/// Formats (`pretty`) or minifies JSON.
pub fn reformat_json(text: &str, pretty: bool) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("The clipboard is not JSON: {e}"))?;
    if pretty {
        serde_json::to_string_pretty(&value)
    } else {
        serde_json::to_string(&value)
    }
    .map_err(|e| e.to_string())
}

/// Reads the clipboard text.
pub fn read_clipboard() -> Result<String, String> {
    let output = std::process::Command::new("wl-paste")
        .args(["--no-newline", "--type", "text"])
        .output()
        .map_err(|e| format!("Could not run wl-paste: {e}"))?;
    if output.status.success() {
        String::from_utf8(output.stdout).map_err(|_| "The clipboard is not text".to_owned())
    } else {
        Err("The clipboard is empty".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip() {
        for (plain, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("hello world", "aGVsbG8gd29ybGQ="),
        ] {
            assert_eq!(base64_encode(plain.as_bytes()), encoded);
            assert_eq!(base64_decode(encoded).unwrap(), plain.as_bytes());
        }
        assert_eq!(base64_decode("Zm9v YmFy").unwrap(), b"foobar");
        assert_eq!(base64_decode("_-8").unwrap(), [0xff, 0xef]);
        assert!(base64_decode("Zm9v!").is_none());
    }

    #[test]
    fn url_round_trip() {
        assert_eq!(url_encode("a b&c=ø"), "a%20b%26c%3D%C3%B8");
        assert_eq!(url_decode("a%20b%26c%3D%C3%B8").unwrap(), "a b&c=ø");
        assert_eq!(url_decode("a+b").unwrap(), "a b");
        assert!(url_decode("%zz").is_none());
    }

    #[test]
    fn uuids_are_version_4() {
        let a = uuid_v4().unwrap();
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"));
        assert_ne!(a, uuid_v4().unwrap());
    }

    #[test]
    fn query_words() {
        assert_eq!(
            items("sha256 abc")[0].title,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(items("BASE64 hi")[0].title, "aGk=");
        assert_eq!(items("base64d aGk=")[0].title, "hi");
        assert!(items("base64").is_empty());
        assert!(items("uuidx").is_empty());
        assert_eq!(items("uuid").len(), 1);
        assert_eq!(items("1700000000").len(), 1);
        assert_eq!(items("1700000000000").len(), 1);
        assert!(items("12345").is_empty());
        assert!(items("sha256 secret")[0].sensitive);
    }

    #[test]
    fn json() {
        assert_eq!(
            reformat_json("{\"a\": [1, 2]}", false).unwrap(),
            "{\"a\":[1,2]}"
        );
        assert_eq!(
            reformat_json("{\"a\":1}", true).unwrap(),
            "{\n  \"a\": 1\n}"
        );
        assert!(reformat_json("{a:1}", true).is_err());
    }
}

//! The protocol between the `tmploc` command and the daemon.
//!
//! The client sends one line with a request name. The daemon answers with
//! `ok` or `error: <message>` on the first line. More lines can follow
//! (for example the status report).

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

/// The longest request line that the daemon reads.
pub const MAX_REQUEST: u64 = 64;

/// The error for a client that connects and sends nothing, for example
/// the start-up check of the client.
pub const EMPTY_REQUEST: &str = "empty request";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Toggle,
    Show,
    Hide,
    Reload,
    Status,
    Quit,
    /// Open the launcher in the emoji view.
    Emoji,
    /// Open the launcher in the clipboard view.
    Clipboard,
    /// Open the launcher with this text in the search field.
    Query(String),
}

impl Request {
    pub const ALL: [Self; 8] = [
        Self::Toggle,
        Self::Show,
        Self::Hide,
        Self::Reload,
        Self::Status,
        Self::Quit,
        Self::Emoji,
        Self::Clipboard,
    ];

    /// The request name. A query also sends its text: see `encode`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Show => "show",
            Self::Hide => "hide",
            Self::Reload => "reload",
            Self::Status => "status",
            Self::Quit => "quit",
            Self::Emoji => "emoji",
            Self::Clipboard => "clipboard",
            Self::Query(_) => "query",
        }
    }

    /// The request line, without the newline.
    pub fn encode(&self) -> String {
        match self {
            Self::Query(text) => format!("query {text}"),
            other => other.as_str().to_owned(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        // The text of a query keeps its spaces: "nm theme " is not "nm theme".
        let line = text.trim_end_matches(['\n', '\r']);
        if let Some(query) = line.strip_prefix("query ") {
            return Some(Self::Query(query.to_owned()));
        }
        Self::ALL.into_iter().find(|r| r.as_str() == text.trim())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Ok(String),
    Error(String),
}

impl Reply {
    pub fn encode(&self) -> String {
        match self {
            Self::Ok(body) if body.is_empty() => "ok\n".into(),
            Self::Ok(body) => format!("ok\n{body}\n"),
            Self::Error(message) => format!("error: {message}\n"),
        }
    }

    pub fn decode(text: &str) -> Self {
        let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
        match first.strip_prefix("error: ") {
            Some(message) => Self::Error(message.to_owned()),
            None if first == "ok" => Self::Ok(rest.trim_end().to_owned()),
            None => Self::Error(format!("unexpected reply '{first}'")),
        }
    }
}

/// Reads one request line from a client. Used by the daemon.
pub fn read_request(stream: &UnixStream) -> Result<Request, String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(1)))
        .map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream.take(MAX_REQUEST))
        .read_line(&mut line)
        .map_err(|e| format!("read failed: {e}"))?;
    if line.trim().is_empty() {
        return Err(EMPTY_REQUEST.into());
    }
    Request::parse(&line).ok_or_else(|| format!("unknown request '{}'", line.trim()))
}

/// Sends a request and waits for the reply. Used by the client.
pub fn send(socket: &Path, request: &Request) -> std::io::Result<Reply> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.write_all(format!("{}\n", request.encode()).as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut text = String::new();
    stream.read_to_string(&mut text)?;
    Ok(Reply::decode(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_round_trip() {
        for r in Request::ALL {
            assert_eq!(Request::parse(r.as_str()), Some(r.clone()));
            assert_eq!(Request::parse(&format!("{}\n", r.as_str())), Some(r));
        }
        assert_eq!(Request::parse("rm -rf"), None);
        let query = Request::Query("nm theme ".into());
        assert_eq!(
            Request::parse(&format!("{}\n", query.encode())),
            Some(query)
        );
        assert_eq!(Request::parse(""), None);
    }

    #[test]
    fn replies_round_trip() {
        for reply in [
            Reply::Ok(String::new()),
            Reply::Ok("a: 1\nb: 2".into()),
            Reply::Error("nope".into()),
        ] {
            assert_eq!(Reply::decode(&reply.encode()), reply);
        }
        assert!(matches!(Reply::decode("garbage"), Reply::Error(_)));
    }

    #[test]
    fn request_over_a_socket_pair() {
        let (client, server) = UnixStream::pair().unwrap();
        let handle = std::thread::spawn(move || read_request(&server));
        (&client).write_all(b"status\n").unwrap();
        assert_eq!(handle.join().unwrap(), Ok(Request::Status));
    }

    #[test]
    fn overlong_requests_are_rejected() {
        let (client, server) = UnixStream::pair().unwrap();
        let handle = std::thread::spawn(move || read_request(&server));
        (&client).write_all(&[b'a'; 200]).unwrap();
        drop(client);
        assert!(handle.join().unwrap().is_err());
    }
}

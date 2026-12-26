//! Parses untrusted `pcbcraft://open?path=...` URLs from the OS or a browser.
//!
//! # Rules
//! - Only `pcbcraft://open` with a single `path` query key is accepted.
//! - The path must name a local file, not a URL or traversal.
//!
//! # Dependencies
//! - crates/io/src/lib.rs (`MAX_FILE_BYTES` size cap for open paths)
//!
//! # Do not
//! - Accept `--control`, remote fetches, or extra query keys.
//! - Hand a path to the session without the same checks as `pcbcraft_io::load`.

use std::path::{Component, Path, PathBuf};

use pcbcraft_io::MAX_FILE_BYTES;

/// Upper bound on the whole URL string, well above any real path plus encoding.
const MAX_URL_BYTES: usize = 8192;

/// A local project path taken from `pcbcraft://open?path=...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPath(pub PathBuf);

/// Read `path` from a launcher URL. Returns a plain reason when input is unsafe.
pub fn parse_open_url(url: &str) -> Result<OpenPath, String> {
    if url.len() > MAX_URL_BYTES {
        return Err("launcher URL is too long".into());
    }
    let rest = url
        .strip_prefix("pcbcraft://open")
        .ok_or("launcher URL must start with pcbcraft://open")?;
    if !rest.is_empty() && !rest.starts_with('?') {
        return Err("launcher URL has extra path segments".into());
    }
    let query = rest.strip_prefix('?').unwrap_or("");
    if query.is_empty() {
        return Err("launcher URL must include a path query".into());
    }
    let mut path_value: Option<&str> = None;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((key, value)) = pair.split_once('=') else {
            return Err("launcher URL query is malformed".into());
        };
        if key != "path" {
            return Err("launcher URL allows only a path query".into());
        }
        if path_value.is_some() {
            return Err("launcher URL must have one path query".into());
        }
        path_value = Some(value);
    }
    let raw = path_value.ok_or("launcher URL must include a path query")?;
    let decoded = percent_decode(raw)?;
    let path = PathBuf::from(&decoded);
    reject_remote_or_traversal(&path)?;
    if decoded.len() as u64 > MAX_FILE_BYTES {
        return Err("project path is too long".into());
    }
    Ok(OpenPath(path))
}

fn reject_remote_or_traversal(path: &Path) -> Result<(), String> {
    let lossy = path.to_string_lossy();
    let lower = lossy.to_ascii_lowercase();
    for scheme in ["http://", "https://", "ftp://", "javascript:", "data:"] {
        if lower.contains(scheme) {
            return Err("launcher path must be a local file".into());
        }
    }
    if lower.starts_with("file://") {
        return Err("launcher path must not use a file URL".into());
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err("launcher path must not contain ..".into());
        }
    }
    Ok(())
}

fn percent_decode(input: &str) -> Result<String, String> {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("launcher URL encoding is incomplete".into());
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                .map_err(|_| "launcher URL encoding is not UTF-8".to_string())?;
            let byte = u8::from_str_radix(hex, 16)
                .map_err(|_| "launcher URL encoding is not hexadecimal".to_string())?;
            out.push(byte);
            i += 3;
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "launcher URL path is not UTF-8".into())
}

#[cfg(test)]
mod tests {
    use super::{OpenPath, parse_open_url};
    use std::path::PathBuf;

    #[test]
    fn a_valid_local_path_opens() -> Result<(), String> {
        let got = parse_open_url("pcbcraft://open?path=/tmp/board.pcbcraft")?;
        assert_eq!(got, OpenPath(PathBuf::from("/tmp/board.pcbcraft")));
        let encoded = parse_open_url("pcbcraft://open?path=%2Ftmp%2Fboard.pcbcraft")?;
        assert_eq!(encoded, got);
        Ok(())
    }

    #[test]
    fn parent_dir_in_path_is_refused() -> Result<(), String> {
        match parse_open_url("pcbcraft://open?path=/tmp/../etc/passwd") {
            Err(e) if e.contains("..") => Ok(()),
            other => Err(format!("expected .. refusal, got {other:?}")),
        }
    }

    #[test]
    fn remote_urls_in_path_are_refused() -> Result<(), String> {
        for url in [
            "pcbcraft://open?path=https://evil.example/x.pcbcraft",
            "pcbcraft://open?path=http://evil.example/x.pcbcraft",
        ] {
            match parse_open_url(url) {
                Err(e) if e.contains("local file") => {}
                other => return Err(format!("{url}: expected local file refusal, got {other:?}")),
            }
        }
        Ok(())
    }

    #[test]
    fn non_open_hosts_and_schemes_are_refused() -> Result<(), String> {
        if parse_open_url("https://evil.example/open?path=/x").is_ok() {
            return Err("https URL must be refused".into());
        }
        if parse_open_url("pcbcraft://run?path=/x").is_ok() {
            return Err("non-open host must be refused".into());
        }
        Ok(())
    }

    #[test]
    fn extra_query_keys_are_refused() -> Result<(), String> {
        match parse_open_url("pcbcraft://open?path=/x.pcbcraft&control=1") {
            Err(e) if e.contains("path query") => Ok(()),
            other => Err(format!("expected extra-key refusal, got {other:?}")),
        }
    }

    #[test]
    fn over_long_urls_are_refused() -> Result<(), String> {
        let long = format!("pcbcraft://open?path={}", "a".repeat(9000));
        match parse_open_url(&long) {
            Err(e) if e.contains("too long") => Ok(()),
            other => Err(format!("expected too-long refusal, got {other:?}")),
        }
    }
}

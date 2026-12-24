//! Periodic intake from explicitly registered HTTPS text sources.
use crate::{
    config::Config,
    data::{AddOutcome, DataCloud},
    harness::{Harness, SourceKind},
    validate,
};
use std::io::Read;
use std::process::{Command, Stdio};

const MAX_BYTES: u64 = 2_097_152;
const REFRESH_SECONDS: u64 = 3600;
const RETRY_SECONDS: u64 = 60;
const MAX_CHUNKS: usize = 12;

pub fn valid_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.contains('@') && !url.chars().any(char::is_whitespace)
}

pub(crate) fn fetch(url: &str) -> Result<String, String> {
    fetch_inner(url, false)
}

/// Fetch HTTPS text or XML API payloads (e.g. arXiv Atom feeds), still rejecting HTML pages.
pub(crate) fn fetch_allow_xml(url: &str) -> Result<String, String> {
    fetch_inner(url, true)
}

fn fetch_inner(url: &str, allow_xml: bool) -> Result<String, String> {
    if !valid_url(url) {
        return Err("expected an HTTPS URL".into());
    }
    // curl is an optional runtime dependency. Redirects are not followed.
    let mut child = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--user-agent",
            "FibU/0.7 (https://github.com/yaratul2005/FibU)",
            "--max-time",
            "20",
            "--max-filesize",
            "2097152",
            "--proto",
            "=https",
            "--write-out",
            "\nFIBU_HTTP_STATUS:%{http_code}",
            "--url",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start curl: {e}"))?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or("missing curl output")?
        .take(MAX_BYTES + 128)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 >= MAX_BYTES + 128 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("response exceeds size limit or could not be read".into());
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("curl failed ({status})"));
    }
    let body = String::from_utf8(bytes).map_err(|_| "source is not UTF-8 text")?;
    let (body, code) = body
        .rsplit_once("\nFIBU_HTTP_STATUS:")
        .ok_or("missing HTTP status")?;
    if !code.starts_with('2') {
        return Err(format!("HTTP {code} (redirects are not followed)"));
    }
    if body.len() as u64 > MAX_BYTES {
        return Err("response exceeds size limit".into());
    }
    let head = body
        .trim_start()
        .chars()
        .take(512)
        .collect::<String>()
        .to_lowercase();
    if head.contains("<html") || (!allow_xml && head.starts_with('<')) || (allow_xml && head.starts_with("<!doctype")) {
        return Err("expected plain text, received markup".into());
    }
    Ok(body.to_string())
}

/// Split text into short chunks while preserving source attribution.
pub(crate) fn chunks(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = 0;
    for word in body.split_whitespace() {
        let len = word.chars().count();
        if len > 700 {
            continue;
        }
        if chars + len + usize::from(!current.is_empty()) > 700 {
            out.push(std::mem::take(&mut current));
            chars = 0;
        }
        if !current.is_empty() {
            current.push(' ');
            chars += 1;
        }
        current.push_str(word);
        chars += len;
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub(crate) fn ingest(pieces: &[String], url: &str, data: &mut DataCloud) -> (usize, usize, usize) {
    let (mut added, mut duplicate, mut denied) = (0, 0, 0);
    for chunk in pieces {
        if !validate::validate_text(chunk).is_accept() {
            denied += 1;
            continue;
        }
        match data.add_checked(chunk, url) {
            AddOutcome::Added(_) => added += 1,
            _ => duplicate += 1,
        }
    }
    (added, duplicate, denied)
}

fn due(state: &str, now: u64) -> Option<u64> {
    if let Some(t) = state
        .strip_prefix("page:")
        .and_then(|s| s.split(':').next()?.parse::<u64>().ok())
    {
        return Some(t);
    }
    if let Some(t) = state
        .strip_prefix("fetched:")
        .and_then(|v| v.parse::<u64>().ok())
    {
        if now.saturating_sub(t) >= REFRESH_SECONDS {
            Some(t)
        } else {
            None
        }
    } else if let Some(t) = state
        .strip_prefix("retry:")
        .and_then(|v| v.split(':').next()?.parse::<u64>().ok())
    {
        if now.saturating_sub(t) >= RETRY_SECONDS {
            Some(t)
        } else {
            None
        }
    } else {
        Some(0)
    }
}

fn cursor(state: &str) -> Option<(usize, &str)> {
    let mut parts = state.split(':');
    match parts.next()? {
        "page" | "retry" => {
            parts.next()?.parse::<u64>().ok()?;
            Some((parts.next()?.parse().ok()?, parts.next()?))
        }
        _ => None,
    }
}

/// Fetch at most one due source per cycle, preferring the oldest.
pub fn step(harness: &mut Harness, data: &mut DataCloud) -> Option<String> {
    let now = crate::self_state::now_unix();
    let (url, previous) = harness
        .sources
        .iter()
        .filter(|s| s.kind == SourceKind::Url)
        .filter_map(|s| due(&s.state, now).map(|t| (t, s.locator.clone(), s.state.clone())))
        .min_by_key(|(t, _, _)| *t)
        .map(|(_, url, state)| (url, state))?;
    match fetch(&url) {
        Ok(body) => {
            let hash = crate::galaxy::fingerprint(body.as_bytes());
            let pieces = chunks(&body);
            let start = cursor(&previous)
                .filter(|(_, h)| *h == hash)
                .map(|(offset, _)| offset)
                .unwrap_or(0)
                .min(pieces.len());
            let end = start.saturating_add(MAX_CHUNKS).min(pieces.len());
            let (added, duplicates, denied) = ingest(&pieces[start..end], &url, data);
            let state = if end < pieces.len() {
                format!("page:{now}:{end}:{hash}")
            } else {
                format!("fetched:{now}")
            };
            harness.set_url_state(&url, &state);
            Some(format!(
                "research {url}: {added} added, {duplicates} duplicates, {denied} denied (chunks {end}/{})", pieces.len()
            ))
        }
        Err(e) => {
            let state = cursor(&previous)
                .map(|(offset, hash)| format!("retry:{now}:{offset}:{hash}"))
                .unwrap_or_else(|| format!("retry:{now}"));
            harness.set_url_state(&url, &state);
            Some(format!("research {url}: {e}; retry after {RETRY_SECONDS}s"))
        }
    }
}

pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let (mut cycles, mut interval) = (1u64, 60000u64);
    let mut i = 0;
    while i < args.len() {
        let n = args
            .get(i + 1)
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("expected numeric option")?;
        match args[i].as_str() {
            "--cycles" => cycles = n,
            "--interval-ms" if n >= 1000 => interval = n,
            _ => {
                return Err("usage: harness research [--cycles N] [--interval-ms N >=1000]".into())
            }
        }
        i += 2;
    }
    let mut done = 0u64;
    loop {
        let mut harness = Harness::load(&cfg.harness_path);
        let mut data = DataCloud::load(&cfg.data_path);
        println!(
            "{}",
            step(&mut harness, &mut data).unwrap_or_else(|| "research: no sources due".into())
        );
        done = done.saturating_add(1);
        if cycles != 0 && done >= cycles {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(interval));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intake_tracks_source_and_deduplicates() {
        let mut data = DataCloud::load("");
        let text = "Mars has a thin atmosphere composed mostly of carbon dioxide";
        let pieces = chunks(text);
        assert_eq!(ingest(&pieces, "https://example.org/text", &mut data).0, 1);
        assert_eq!(data.chunks[0].source, "https://example.org/text");
        assert_eq!(ingest(&pieces, "https://example.org/text", &mut data).1, 1);
        assert!(chunks(&"word ".repeat(10000)).len() > MAX_CHUNKS);
    }
    #[test]
    fn source_schedule_and_url_validation() {
        assert!(valid_url("https://example.org/text"));
        assert!(!valid_url("file:///tmp/a"));
        assert!(!valid_url("https://user@example.org"));
        assert_eq!(due("fetched:100", 200), None);
        assert_eq!(due("fetched:100", 3700), Some(100));
        assert_eq!(due("retry:100", 160), Some(100));
        assert_eq!(due("retry:100:12:abcd", 160), Some(100));
        assert_eq!(due("page:100:12:abcd", 100), Some(100));
        assert_eq!(cursor("page:100:12:abcd"), Some((12, "abcd")));
    }
}

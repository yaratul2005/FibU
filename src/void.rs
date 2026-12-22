//! The Endless Void — FibU's realtime hunger loop.
//!
//! The Void never stops being hungry: cycle after cycle it crawls every
//! registered source (harness files, plus any roots given to the run),
//! feeds what it finds through validate -> DNA -> anti-duplication ->
//! store, and sustains every error instead of dying on it. Each loop is
//! a BlackSID (Blackhole Scan ID): `BLACKS-000001`, `BLACKS-000002`, ...
//! monotonically increasing for the whole life of the state file.
//!
//! Bounds are honest: the Void crawls LOCAL files and registered
//! sources, capped per cycle. It does not crawl the whole internet —
//! URL fetching joins through the harness when that milestone lands.
//! Run bounded cycles for tests; `--cycles 0` loops until Ctrl+C.

use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_FILES_PER_CYCLE: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct VoidState {
    pub cycles: u64,
    pub last_blacksid: u64,
    pub files_seen: u64,
    pub accepted: u64,
    pub denied: u64,
    pub duplicates: u64,
    path: String,
}

/// Format a BlackSID: BLACKS-000042.
pub fn blacksid(n: u64) -> String { format!("BLACKS-{n:06}") }

impl VoidState {
    pub fn load(path: &str) -> Self {
        let mut s = Self { path: path.to_string(), ..Default::default() };
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let mut parts = line.splitn(2, '=');
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    let n: u64 = v.parse().unwrap_or(0);
                    match k {
                        "cycles" => s.cycles = n,
                        "last_blacksid" => s.last_blacksid = n,
                        "files_seen" => s.files_seen = n,
                        "accepted" => s.accepted = n,
                        "denied" => s.denied = n,
                        "duplicates" => s.duplicates = n,
                        _ => {}
                    }
                }
            }
        }
        s
    }

    pub fn save(&self) {
        let body = format!("cycles={}\nlast_blacksid={}\nfiles_seen={}\naccepted={}\ndenied={}\nduplicates={}\n", self.cycles, self.last_blacksid, self.files_seen, self.accepted, self.denied, self.duplicates);
        let _ = fs::write(&self.path, body);
    }

    /// Claim the next BlackSID for a new loop.
    pub fn next_blacksid(&mut self) -> String {
        self.last_blacksid += 1;
        blacksid(self.last_blacksid)
    }

    pub fn status(&self) -> String {
        format!("endless void: {} cycles completed, last {}, files seen {}, accepted {}, denied {}, duplicates refused {} — hunger continues", self.cycles, blacksid(self.last_blacksid), self.files_seen, self.accepted, self.denied, self.duplicates)
    }
}

/// Crawl roots (files or directories, recursive) for .txt/.md data
/// files. Sorted for determinism, capped at MAX_FILES_PER_CYCLE.
pub fn gather_files(roots: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    while let Some(p) = stack.pop() {
        if p.is_file() {
            if is_data_file(&p) { out.push(p); }
        } else if p.is_dir() {
            if let Ok(entries) = fs::read_dir(&p) {
                for e in entries.flatten() { stack.push(e.path()); }
            }
        }
        if out.len() >= MAX_FILES_PER_CYCLE * 4 { break; }
    }
    out.sort();
    out.dedup();
    out.truncate(MAX_FILES_PER_CYCLE);
    out
}

fn is_data_file(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()), Some("txt") | Some("md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blacksid_format_is_monotonic() {
        assert_eq!(blacksid(1), "BLACKS-000001");
        assert_eq!(blacksid(42), "BLACKS-000042");
    }

    #[test]
    fn state_survives_reload() {
        let p = std::env::temp_dir().join(format!("fibu-void-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let path = p.to_str().unwrap().to_string();
        {
            let mut s = VoidState::load(&path);
            assert_eq!(s.next_blacksid(), "BLACKS-000001");
            s.cycles = 1;
            s.save();
        }
        let s = VoidState::load(&path);
        assert_eq!(s.cycles, 1);
        assert_eq!(s.last_blacksid, 1);
    }
}

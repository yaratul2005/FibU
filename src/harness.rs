//! Internet data harness — intake management for external data.
//!
//! The harness is the managed doorway between the outside world and
//! FibU's validated core. Sources are registered first (a local file or
//! a URL), then `run` stages file sources through the same pipeline as
//! `fibu import`: parse -> validate (accept/deny) -> DNA anti-duplication
//! -> data cloud / rules / galaxy.
//!
//! Registered URL sources are fetched by the research runner.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum SourceKind { File, Url }

impl SourceKind {
    pub fn as_str(&self) -> &'static str { match self { Self::File => "file", Self::Url => "url" } }
    fn parse(s: &str) -> Self { if s == "url" { Self::Url } else { Self::File } }
}

#[derive(Debug, Clone)]
pub struct Source {
    pub kind: SourceKind,
    pub locator: String,
    pub state: String, // registered | processed
}

#[derive(Debug)]
pub struct Harness {
    pub sources: Vec<Source>,
    path: String,
}

fn esc(s: &str) -> String { s.replace('%', "%25").replace('|', "%7C").replace('\n', " ") }
fn unesc(s: &str) -> String { s.replace("%7C", "|").replace("%25", "%") }

impl Harness {
    pub fn load(path: &str) -> Self {
        let mut sources = Vec::new();
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let f: Vec<&str> = line.split('|').collect();
                if f.len() == 4 && f[0] == "H" {
                    sources.push(Source { kind: SourceKind::parse(f[1]), state: unesc(f[2]), locator: unesc(f[3]) });
                }
            }
        }
        Self { sources, path: path.to_string() }
    }

    fn save(&self) {
        let body = self.sources.iter().map(|s| format!("H|{}|{}|{}", s.kind.as_str(), esc(&s.state), esc(&s.locator))).collect::<Vec<_>>().join("\n");
        let _ = fs::write(&self.path, body);
    }

    pub fn register(&mut self, kind: SourceKind, locator: &str) -> bool {
        if self.sources.iter().any(|s| s.kind == kind && s.locator == locator) { return false; }
        self.sources.push(Source { kind, locator: locator.to_string(), state: "registered".to_string() });
        self.save();
        true
    }

    pub fn mark_processed(&mut self, locator: &str) {
        for s in self.sources.iter_mut() {
            if s.locator == locator { s.state = "processed".to_string(); }
        }
        self.save();
    }

    pub fn set_url_state(&mut self, locator: &str, state: &str) {
        for s in self.sources.iter_mut() {
            if s.kind == SourceKind::Url && s.locator == locator {
                s.state = state.to_string();
            }
        }
        self.save();
    }

    pub fn remove_url(&mut self, locator: &str) -> bool {
        let before = self.sources.len();
        self.sources.retain(|s| !(s.kind == SourceKind::Url && s.locator == locator));
        let removed = self.sources.len() != before;
        if removed { self.save(); }
        removed
    }

    pub fn list(&self) -> String {
        if self.sources.is_empty() { return "harness is empty — register a source: fibu harness add-file <path> | add-url <url>".to_string(); }
        self.sources.iter().enumerate().map(|(i, s)| format!("#{:<3} [{:<4}] {:<11} {}", i + 1, s.kind.as_str(), s.state, s.locator)).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_dedupes_sources() {
        let p = std::env::temp_dir().join(format!("fibu-harness-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let mut h = Harness::load(p.to_str().unwrap());
        assert!(h.register(SourceKind::Url, "https://example.org/data.txt"));
        assert!(!h.register(SourceKind::Url, "https://example.org/data.txt"));
        assert_eq!(h.sources.len(), 1);
        assert!(h.remove_url("https://example.org/data.txt"));
        assert!(!h.remove_url("https://example.org/data.txt"));
    }
}

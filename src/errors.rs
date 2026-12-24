//! Smart error logic — problem dictionary + error sustain.
//!
//! Problem dictionary: known failures are catalogued with a stable ID,
//! a plain-language cause, and a concrete fix. `diagnose` matches raw
//! error text against the catalog so any failure explains itself.
//!
//! Error sustain: FibU never dies on bad data. Every sustained error is
//! appended to the error log (`kind|count|P-ID|message`) and processing
//! continues; repeats of the same problem increment its count instead
//! of flooding the log, and high counts escalate the severity in reports.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Problem {
    pub id: &'static str,
    pub pattern: &'static str,
    pub cause: &'static str,
    pub fix: &'static str,
    pub severity: &'static str,
}

pub const DICTIONARY: &[Problem] = &[
    Problem { id: "P001", pattern: "unrecognized format", cause: "a contribution line is not DATA/RULE/PLANET shaped", fix: "rewrite the line as DATA|source|text, RULE|trigger|response, or PLANET|text (docs/DATA_ENRICHMENT.md)", severity: "data" },
    Problem { id: "P002", pattern: "too short", cause: "input is under the 3-character validation minimum", fix: "submit a complete fact or sentence, not a fragment", severity: "data" },
    Problem { id: "P003", pattern: "too long", cause: "input exceeds the 2000-character validation maximum", fix: "split the text into atomic one-idea chunks", severity: "data" },
    Problem { id: "P004", pattern: "no meaningful word", cause: "no word of 3+ letters/digits was found", fix: "use real words; symbols and single letters carry no knowledge", severity: "data" },
    Problem { id: "P005", pattern: "spam run", cause: "one character repeated 21+ times", fix: "remove filler repetition; the black hole compresses real runs itself", severity: "data" },
    Problem { id: "P006", pattern: "must differ", cause: "a rule's trigger and response are identical", fix: "teach trigger => a different response", severity: "data" },
    Problem { id: "P007", pattern: "duplicate", cause: "DNA fingerprint or RNA match says this knowledge already exists", fix: "nothing to fix — cite the original chunk; add only new facts", severity: "info" },
    Problem { id: "P010", pattern: "not a GGUF", cause: "the file does not start with the GGUF magic bytes", fix: "supply a real .gguf model file", severity: "model" },
    Problem { id: "P011", pattern: "model file not found", cause: "the --model path does not exist", fix: "check the path, or run without --model to use the bootstrap engine", severity: "model" },
    Problem { id: "P020", pattern: "the end is final", cause: "the galaxy already reached The End and is immutable", fix: "start a new galaxy file (FIBU_GALAXY) if a new life is intended", severity: "lifecycle" },
    Problem { id: "P021", pattern: "expansion has stopped", cause: "the galaxy is Mature; growth stopped before death by design", fix: "collapse and end this galaxy, or start a new one", severity: "lifecycle" },
    Problem { id: "P030", pattern: "cannot read", cause: "a registered harness/import file is missing or unreadable", fix: "check the path in fibu harness list; re-register the correct file", severity: "harness" },
    Problem { id: "P031", pattern: "integrity tag mismatch", cause: "vault data is corrupted or the passphrase is wrong", fix: "re-check FIBU_VAULT_KEY; corrupted sealed data cannot be recovered", severity: "vault" },
    Problem { id: "P040", pattern: "unknown command", cause: "the CLI word is not a FibU command", fix: "run fibu --help and use a listed command", severity: "usage" },
    Problem { id: "P050", pattern: "not writable", cause: "the state directory cannot be written (permissions or sandbox)", fix: "point FIBU_* state files at a writable folder", severity: "hardware" },
    Problem { id: "P051", pattern: "cargo not on PATH", cause: "the Rust toolchain bin directory is not on PATH", fix: "add %USERPROFILE%\\.cargo\\bin (or your rustup bin) to PATH", severity: "hardware" },
    Problem { id: "P052", pattern: "freehand is off", cause: "free-hand driver access was requested while the mode is disabled", fix: "enable deliberately: fibu hardware freehand enable", severity: "hardware" },
    Problem { id: "P053", pattern: "timed out", cause: "a free-hand command exceeded the 30 second cap", fix: "run long driver operations in your own terminal; free-hand is for quick probes", severity: "hardware" },
];

/// Match raw error text against the dictionary (first hit wins).
pub fn diagnose(text: &str) -> Option<&'static Problem> {
    let lower = text.to_lowercase();
    DICTIONARY.iter().find(|p| lower.contains(p.pattern))
}

pub fn explain(text: &str) -> String {
    match diagnose(text) {
        Some(p) => format!("[{} · {}] cause: {}. fix: {}", p.id, p.severity, p.cause, p.fix),
        None => "no dictionary entry matches — log it with fibu errors and describe the exact command that produced it".to_string(),
    }
}

/// Append-only sustained error log with per-problem counts.
#[derive(Debug)]
pub struct ErrorLog { path: String }

impl ErrorLog {
    pub fn new(path: &str) -> Self { Self { path: path.to_string() } }

    /// Record an error; returns its dictionary ID (or "P999" unknown).
    /// Sustains the caller: logging itself never fails the operation.
    pub fn record(&self, kind: &str, message: &str) -> String {
        let id = diagnose(message).map(|p| p.id).unwrap_or("P999");
        let mut counts: Vec<(String, String, u64, String)> = Vec::new();
        if Path::new(&self.path).exists() {
            for line in fs::read_to_string(&self.path).unwrap_or_default().lines() {
                let f: Vec<&str> = line.splitn(4, '|').collect();
                if f.len() == 4 {
                    counts.push((f[0].to_string(), f[1].to_string(), f[2].parse().unwrap_or(1), f[3].to_string()));
                }
            }
        }
        let clean = message.replace('|', "/").replace('\n', " ");
        if let Some(e) = counts.iter_mut().find(|e| e.0 == kind && e.3 == clean) {
            e.2 += 1;
        } else {
            counts.push((kind.to_string(), id.to_string(), 1, clean));
        }
        let body = counts.iter().map(|e| format!("{}|{}|{}|{}", e.0, e.1, e.2, e.3)).collect::<Vec<_>>().join("\n");
        let _ = fs::write(&self.path, body);
        id.to_string()
    }

    pub fn kind_count(&self) -> usize {
        if !Path::new(&self.path).exists() { return 0; }
        fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count()
    }

    pub fn list(&self) -> String {
        if !Path::new(&self.path).exists() { return "no sustained errors recorded".to_string(); }
        let body = fs::read_to_string(&self.path).unwrap_or_default();
        if body.trim().is_empty() { return "no sustained errors recorded".to_string(); }
        body.lines().map(|line| {
            let f: Vec<&str> = line.splitn(4, '|').collect();
            if f.len() == 4 {
                let level = if f[2].parse::<u64>().unwrap_or(0) >= 5 { "ESCALATED" } else { "sustained" };
                format!("{:<10} {:<5} x{:<3} [{}] {}", f[0], f[1], f[2], level, f[3])
            } else { line.to_string() }
        }).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_diagnoses_known_problems() {
        assert_eq!(diagnose("DENIED (R2: too short (2 chars))").unwrap().id, "P002");
        assert_eq!(diagnose("error: the end is final").unwrap().id, "P020");
        assert!(diagnose("something never seen before").is_none());
    }

    #[test]
    fn error_log_counts_repeats() {
        let p = std::env::temp_dir().join(format!("fibu-errors-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let log = ErrorLog::new(p.to_str().unwrap());
        log.record("import", "line denied: too short");
        log.record("import", "line denied: too short");
        assert!(log.list().contains("x2"));
    }
}
